use crate::error::LifelineError;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Observed filesystem entry classification without following symlinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Missing,
    File,
    Directory,
    Symlink,
    Other,
}

/// Inspects `path` using `symlink_metadata` so symlinks (including dangling ones)
/// are never followed and permission/other errors are never mistaken for `Missing`.
pub fn inspect_entry(path: &Path) -> Result<EntryKind, LifelineError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            let ft = meta.file_type();
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Ok(EntryKind::Symlink);
                }
            }
            if ft.is_symlink() {
                Ok(EntryKind::Symlink)
            } else if ft.is_dir() {
                Ok(EntryKind::Directory)
            } else if ft.is_file() {
                Ok(EntryKind::File)
            } else {
                Ok(EntryKind::Other)
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(EntryKind::Missing),
        Err(err) => Err(LifelineError::from_io(
            &format!("failed to inspect {}", path.display()),
            err,
        )),
    }
}

/// Ensures `path` is an existing real directory (not a symlink or file).
pub fn ensure_real_dir(path: &Path, label: &str) -> Result<bool, LifelineError> {
    match inspect_entry(path)? {
        EntryKind::Missing => {
            fs::create_dir(path).map_err(|err| {
                // Handle benign race if another init process created the directory first.
                if err.kind() == io::ErrorKind::AlreadyExists {
                    return LifelineError::Storage(format!(
                        "{label} appeared concurrently at {}",
                        path.display()
                    ));
                }
                LifelineError::from_io(&format!("failed to create {label}"), err)
            })?;
            // Re-inspect immediately to confirm the created entry is a real directory.
            if inspect_entry(path)? != EntryKind::Directory {
                return Err(LifelineError::Integrity(format!(
                    "{label} at {} is not a regular directory",
                    path.display()
                )));
            }
            Ok(true)
        }
        EntryKind::Directory => Ok(false),
        EntryKind::Symlink => Err(LifelineError::Integrity(format!(
            "refusing to follow symbolic link at {label} ({})",
            path.display()
        ))),
        EntryKind::File => Err(LifelineError::Storage(format!(
            "{label} path is occupied by a file ({})",
            path.display()
        ))),
        EntryKind::Other => Err(LifelineError::Integrity(format!(
            "{label} path has an unsupported filesystem object type ({})",
            path.display()
        ))),
    }
}

/// Validates that `path` is a real existing directory (read-only check).
pub fn require_real_dir(path: &Path, label: &str) -> Result<(), LifelineError> {
    match inspect_entry(path)? {
        EntryKind::Directory => Ok(()),
        EntryKind::Missing => Err(LifelineError::Storage(format!(
            "missing {label} directory ({})",
            path.display()
        ))),
        EntryKind::Symlink => Err(LifelineError::Integrity(format!(
            "refusing to follow symbolic link at {label} ({})",
            path.display()
        ))),
        EntryKind::File => Err(LifelineError::Storage(format!(
            "{label} path is occupied by a file ({})",
            path.display()
        ))),
        EntryKind::Other => Err(LifelineError::Integrity(format!(
            "{label} path has an unsupported filesystem object type ({})",
            path.display()
        ))),
    }
}

/// Opens a regular file without following symlinks (using `O_NOFOLLOW` on Unix)
/// and reads up to `max_bytes` UTF-8 text.
pub fn read_regular_file_limited(
    path: &Path,
    label: &str,
    max_bytes: u64,
) -> Result<String, LifelineError> {
    match inspect_entry(path)? {
        EntryKind::File => {}
        EntryKind::Missing => {
            return Err(LifelineError::Storage(format!(
                "missing {label} file ({})",
                path.display()
            )));
        }
        EntryKind::Symlink => {
            return Err(LifelineError::Integrity(format!(
                "refusing to follow symbolic link at {label} ({})",
                path.display()
            )));
        }
        EntryKind::Directory => {
            return Err(LifelineError::Storage(format!(
                "{label} path is a directory, expected a file ({})",
                path.display()
            )));
        }
        EntryKind::Other => {
            return Err(LifelineError::Integrity(format!(
                "{label} path has an unsupported filesystem object type ({})",
                path.display()
            )));
        }
    }

    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc_o_nofollow());
    }

    let file = opts
        .open(path)
        .map_err(|e| LifelineError::from_io(&format!("failed to open {label}"), e))?;
    let meta = file
        .metadata()
        .map_err(|e| LifelineError::from_io(&format!("failed to stat {label}"), e))?;
    if !meta.file_type().is_file() {
        return Err(LifelineError::Integrity(format!(
            "{label} is not a regular file ({})",
            path.display()
        )));
    }
    if meta.len() > max_bytes {
        return Err(LifelineError::Config(format!(
            "{label} exceeds maximum allowed size ({} > {} bytes)",
            meta.len(),
            max_bytes
        )));
    }

    let mut buf = String::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_string(&mut buf)
        .map_err(|e| LifelineError::from_io(&format!("failed to read {label}"), e))?;
    if buf.len() as u64 > max_bytes {
        return Err(LifelineError::Config(format!(
            "{label} exceeds maximum allowed size ({} bytes)",
            max_bytes
        )));
    }
    Ok(buf)
}

#[cfg(unix)]
fn libc_o_nofollow() -> i32 {
    // Standard O_NOFOLLOW constant on Linux (0o400000) and macOS/BSD (0x0100).
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        0o400000
    }
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    {
        0x0100
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )))]
    {
        0
    }
}

fn unique_temp_name(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(".{prefix}.tmp.{pid}.{nanos:x}.{seq}")
}

/// Atomically creates a new file at `target` without overwriting an existing file
/// and without following symbolic links. Cleans up its own temporary file on error.
///
/// Returns `Ok(true)` if this call published `target`, or `Ok(false)` if `target`
/// already existed when publication was attempted.
pub fn write_new_file_atomic(
    parent_dir: &Path,
    target: &Path,
    label: &str,
    contents: &[u8],
) -> Result<bool, LifelineError> {
    let tmp_path = parent_dir.join(unique_temp_name(label));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut file: File = opts.open(&tmp_path).map_err(|e| {
        LifelineError::from_io(&format!("failed to create temp file for {label}"), e)
    })?;

    let write_res = (|| -> io::Result<()> {
        file.write_all(contents)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();

    drop(file);
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(LifelineError::from_io(
            &format!("failed to write temp file for {label}"),
            err,
        ));
    }

    // `hard_link` atomically creates `target` only if it does not already exist.
    match fs::hard_link(&tmp_path, target) {
        Ok(()) => {
            let _ = fs::remove_file(&tmp_path);
            Ok(true)
        }
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            let _ = fs::remove_file(&tmp_path);
            Ok(false)
        }
        Err(err) => {
            let _ = fs::remove_file(&tmp_path);
            Err(LifelineError::from_io(
                &format!("failed to publish {label}"),
                err,
            ))
        }
    }
}

/// Validates that no component of `rel_path` under `root` is a symbolic link.
pub fn verify_no_symlink_components(root: &Path, rel_path: &Path) -> Result<(), LifelineError> {
    let mut cur = root.to_path_buf();
    for comp in rel_path.components() {
        cur.push(comp);
        match inspect_entry(&cur)? {
            EntryKind::Symlink => {
                return Err(LifelineError::Integrity(format!(
                    "refusing to traverse symbolic link at {}",
                    cur.display()
                )));
            }
            EntryKind::Other => {
                return Err(LifelineError::Integrity(format!(
                    "unsupported filesystem object type at {}",
                    cur.display()
                )));
            }
            EntryKind::Missing | EntryKind::File | EntryKind::Directory => {}
        }
    }
    Ok(())
}

/// Atomically replaces `target` with a newly created file inode via temp-file + sync + rename.
/// Never truncates an existing file in place and never mutates hard-linked external inodes.
pub fn replace_file_atomic(
    parent_dir: &Path,
    target: &Path,
    label: &str,
    contents: &[u8],
    executable: bool,
) -> Result<(), LifelineError> {
    let tmp_path = parent_dir.join(unique_temp_name(label));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(if executable { 0o755 } else { 0o644 });
    }
    #[cfg(not(unix))]
    {
        let _ = executable;
    }

    let mut file: File = opts.open(&tmp_path).map_err(|e| {
        LifelineError::from_io(&format!("failed to create temp file for {label}"), e)
    })?;

    let write_res = (|| -> io::Result<()> {
        file.write_all(contents)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(LifelineError::from_io(
            &format!("failed to write temp file for {label}"),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(LifelineError::from_io(
            &format!("failed to atomically replace {label}"),
            err,
        ));
    }
    Ok(())
}
