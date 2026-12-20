use crate::error::LifelineError;
use crate::fs_safety::{
    ensure_real_dir, inspect_entry, read_regular_file_limited, require_real_dir,
    write_new_file_atomic, EntryKind,
};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub const BLOBS_DIR: &str = "blobs";
pub const MANIFESTS_DIR: &str = "manifests";
pub const JOURNAL_DIR: &str = "journal";
pub const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_encode(&hasher.finalize())
}

pub fn is_valid_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn store_dir(project_root: &Path) -> PathBuf {
    project_root.join(".lifeline").join("store")
}

pub fn blobs_dir(project_root: &Path) -> PathBuf {
    store_dir(project_root).join(BLOBS_DIR)
}

pub fn manifests_dir(project_root: &Path) -> PathBuf {
    store_dir(project_root).join(MANIFESTS_DIR)
}

pub fn journal_dir(project_root: &Path) -> PathBuf {
    store_dir(project_root).join(JOURNAL_DIR)
}

pub fn ensure_store_layout(project_root: &Path) -> Result<(), LifelineError> {
    let lifeline = project_root.join(".lifeline");
    require_real_dir(&lifeline, ".lifeline")?;
    let store = store_dir(project_root);
    let _ = ensure_real_dir(&store, ".lifeline/store")?;
    let _ = ensure_real_dir(&blobs_dir(project_root), ".lifeline/store/blobs")?;
    let _ = ensure_real_dir(&manifests_dir(project_root), ".lifeline/store/manifests")?;
    let _ = ensure_real_dir(&journal_dir(project_root), ".lifeline/store/journal")?;
    Ok(())
}

pub fn blob_path(project_root: &Path, digest: &str) -> Result<PathBuf, LifelineError> {
    if !is_valid_digest(digest) {
        return Err(LifelineError::Integrity(format!(
            "invalid SHA-256 blob digest: {digest}"
        )));
    }
    let shard = &digest[..2];
    let dir = blobs_dir(project_root).join(shard);
    require_real_dir(&dir, "blob shard")?;
    Ok(dir.join(digest))
}

/// Streams `src_path` into a temporary file, computes SHA-256 while reading,
/// verifies the size matches `expected_len` (to detect mid-read changes), and
/// atomically publishes the blob without overwriting existing verified content.
///
/// Returns `(digest, bytes_written, deduplicated)`.
pub fn store_blob_from_file(
    project_root: &Path,
    src_path: &Path,
    expected_len: u64,
) -> Result<(String, u64, bool), LifelineError> {
    ensure_store_layout(project_root)?;
    let mut reader = File::open(src_path).map_err(|e| {
        LifelineError::from_io(&format!("failed to open {}", src_path.display()), e)
    })?;

    let modified = reader.metadata().and_then(|m| m.modified()).ok();
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut total: u64 = 0;

    // Buffer into memory only up to reasonable size? No—stream to a staging buffer for small
    // files or direct temp file. Here we write directly to a temp file in `.lifeline/store/blobs/`.
    let tmp_dir = blobs_dir(project_root);
    let tmp_name = format!(
        ".blob.tmp.{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let tmp_path = tmp_dir.join(tmp_name);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut tmp_file = opts
        .open(&tmp_path)
        .map_err(|e| LifelineError::from_io("failed to create temp blob", e))?;

    let copy_res = (|| -> io::Result<()> {
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            tmp_file.write_all(&buf[..n])?;
            total = total.saturating_add(n as u64);
        }
        tmp_file.flush()?;
        tmp_file.sync_all()?;
        Ok(())
    })();
    drop(tmp_file);

    if let Err(err) = copy_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(LifelineError::from_io("failed to stream blob", err));
    }

    if total != expected_len
        || fs::symlink_metadata(src_path)
            .and_then(|m| m.modified())
            .ok()
            != modified
    {
        let _ = fs::remove_file(&tmp_path);
        return Err(LifelineError::Integrity(format!(
            "file {} changed during capture (expected {} bytes, read {} bytes)",
            src_path.display(),
            expected_len,
            total
        )));
    }

    let digest = hex_encode(&hasher.finalize());
    let shard_dir = blobs_dir(project_root).join(&digest[..2]);
    let _ = ensure_real_dir(&shard_dir, "blob shard")?;
    let final_path = shard_dir.join(&digest);

    match fs::hard_link(&tmp_path, &final_path) {
        Ok(()) => {
            let _ = fs::remove_file(&tmp_path);
            Ok((digest, total, false))
        }
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            let _ = fs::remove_file(&tmp_path);
            // Verify existing blob integrity before trusting it.
            verify_blob(project_root, &digest, total)?;
            Ok((digest, total, true))
        }
        Err(err) => {
            let _ = fs::remove_file(&tmp_path);
            Err(LifelineError::from_io("failed to publish blob", err))
        }
    }
}

/// Reads and verifies that a stored blob exists, is a regular file (not a symlink),
/// matches `expected_size`, and hashes to `digest`.
pub fn verify_blob(
    project_root: &Path,
    digest: &str,
    expected_size: u64,
) -> Result<(), LifelineError> {
    let path = blob_path(project_root, digest)?;
    if inspect_entry(&path)? != EntryKind::File {
        return Err(LifelineError::Integrity(format!(
            "missing or non-regular blob for digest {digest}"
        )));
    }
    let mut file =
        File::open(&path).map_err(|e| LifelineError::from_io("failed to open blob", e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| LifelineError::from_io("failed to read blob", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }
    let actual_digest = hex_encode(&hasher.finalize());
    if total != expected_size {
        return Err(LifelineError::Integrity(format!(
            "blob {digest} size mismatch (expected {expected_size}, got {total})"
        )));
    }
    if actual_digest != digest {
        return Err(LifelineError::Integrity(format!(
            "blob corruption detected: expected {digest}, got {actual_digest}"
        )));
    }
    Ok(())
}

pub fn publish_manifest(
    project_root: &Path,
    id: &str,
    json_bytes: &[u8],
) -> Result<(), LifelineError> {
    ensure_store_layout(project_root)?;
    let dir = manifests_dir(project_root);
    let target = dir.join(format!("{id}.json"));
    if json_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(LifelineError::Integrity(
            "manifest exceeds read limit".into(),
        ));
    }
    let published = write_new_file_atomic(&dir, &target, "manifest", json_bytes)?;
    if !published {
        return Err(LifelineError::Integrity(format!(
            "checkpoint manifest {id} already exists"
        )));
    }
    Ok(())
}

pub fn read_manifest_raw(project_root: &Path, id: &str) -> Result<String, LifelineError> {
    let target = manifests_dir(project_root).join(format!("{id}.json"));
    read_regular_file_limited(&target, &format!("manifest {id}"), MAX_MANIFEST_BYTES)
}

pub fn publish_journal(
    project_root: &Path,
    op_id: &str,
    json_bytes: &[u8],
) -> Result<(), LifelineError> {
    ensure_store_layout(project_root)?;
    let dir = journal_dir(project_root);
    let target = dir.join(format!("{op_id}.json"));
    let _ = write_new_file_atomic(&dir, &target, "journal", json_bytes)?;
    Ok(())
}

/// Serialize cooperating writers. OS locks are released on process death.
pub fn writer_lock(root: &Path, name: &str) -> Result<File, LifelineError> {
    check_layout(root)?;
    require_real_dir(&store_dir(root), "store")?;
    let path = store_dir(root).join(name);
    if !matches!(inspect_entry(&path)?, EntryKind::File | EntryKind::Missing) {
        return Err(LifelineError::Integrity("invalid lock file".into()));
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| LifelineError::from_io("open writer lock", e))?;
    file.lock()
        .map_err(|e| LifelineError::from_io("lock store", e))?;
    Ok(file)
}

pub fn check_layout(root: &Path) -> Result<(), LifelineError> {
    require_real_dir(&root.join(".lifeline"), ".lifeline")?;
    for rel in [
        ".lifeline/store",
        ".lifeline/workspaces",
        ".lifeline/store/workspaces",
        ".lifeline/store/sessions",
        ".lifeline/store/journal",
        ".lifeline/store/blobs",
        ".lifeline/store/manifests",
    ] {
        if !matches!(
            inspect_entry(&root.join(rel))?,
            EntryKind::Directory | EntryKind::Missing
        ) {
            return Err(LifelineError::Integrity(format!(
                "unsafe metadata directory {rel}"
            )));
        }
    }
    Ok(())
}
