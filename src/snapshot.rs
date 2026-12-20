use crate::config::Config;
use crate::error::LifelineError;
use crate::fs_safety::{inspect_entry, EntryKind};
use crate::project::load_state;
use crate::store::{
    manifests_dir, publish_manifest, read_manifest_raw, sha256_bytes, store_blob_from_file,
    verify_blob,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureConsistency {
    Complete,
    Incomplete,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub path: String,
    pub digest: String,
    pub size: u64,
    pub executable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    pub id: String,
    pub project_id: String,
    pub created_at_unix: u64,
    #[serde(default)]
    pub created_at_nanos: u32,
    pub label: String,
    pub parent_id: Option<String>,
    pub consistency: CaptureConsistency,
    pub exclusion_patterns: Vec<String>,
    pub files: Vec<FileEntry>,
    pub excluded_count: u64,
    pub unsupported_paths: Vec<String>,
    pub total_bytes: u64,
    pub deduplicated_files: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    Added,
    Modified,
    Deleted,
    Unchanged,
    Excluded,
    Unsupported,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffEntry {
    pub path: String,
    pub kind: DiffKind,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffReport {
    pub from: String,
    pub to: String,
    pub entries: Vec<DiffEntry>,
}

/// Validates that a relative manifest path has no absolute prefix, parent traversal (`..`),
/// or empty components.
pub(crate) fn device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| {
            matches!(
                n,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

pub fn validate_relative_path(rel: &str) -> Result<PathBuf, LifelineError> {
    if rel.contains(['\\', ':'])
        || rel.split('/').any(|part| {
            device_name(part)
                || part.is_empty()
                || part.ends_with([' ', '.'])
                || part.eq_ignore_ascii_case(".git")
                || part.eq_ignore_ascii_case(".lifeline")
        })
    {
        return Err(LifelineError::Integrity(format!(
            "unsafe or reserved path: {rel}"
        )));
    }
    if rel.is_empty() {
        return Err(LifelineError::Integrity(
            "manifest contains empty path".to_string(),
        ));
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return Err(LifelineError::Integrity(format!(
            "manifest contains absolute path: {rel}"
        )));
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(LifelineError::Integrity(format!(
                    "manifest contains unsafe path component: {rel}"
                )));
            }
            Component::CurDir => {
                return Err(LifelineError::Integrity(format!(
                    "manifest contains non-canonical '.' component: {rel}"
                )));
            }
        }
    }
    Ok(path.to_path_buf())
}

/// Simple deterministic exclusion matcher supporting:
/// - directory prefixes ending in `/` (e.g. `.git/`, `node_modules/`)
/// - extension globs starting with `*.` (e.g. `*.pem`)
/// - exact basename or relative-path matches (e.g. `.env`)
/// - prefix globs like `.env.*`
pub fn is_excluded(rel_path: &str, is_dir: bool, patterns: &[String]) -> bool {
    let base = rel_path.rsplit('/').next().unwrap_or(rel_path);
    // Always exclude Lifeline metadata and Git internals.
    if rel_path
        .split('/')
        .any(|p| p.eq_ignore_ascii_case(".git") || p.eq_ignore_ascii_case(".lifeline"))
        || rel_path == ".lifeline"
        || rel_path.starts_with(".lifeline/")
        || rel_path == ".git"
        || rel_path.starts_with(".git/")
    {
        return true;
    }

    for pat in patterns {
        if let Some(dir_pat) = pat.strip_suffix('/') {
            if is_dir && (base == dir_pat || rel_path == dir_pat) {
                return true;
            }
            if rel_path == dir_pat
                || rel_path.starts_with(&format!("{dir_pat}/"))
                || rel_path.contains(&format!("/{dir_pat}/"))
            {
                return true;
            }
        } else if let Some(ext) = pat.strip_prefix("*.") {
            if base.ends_with(&format!(".{ext}")) {
                return true;
            }
        } else if let Some(prefix) = pat.strip_suffix(".*") {
            if base.starts_with(&format!("{prefix}.")) {
                return true;
            }
        } else if base == pat || rel_path == pat {
            return true;
        }
    }
    false
}

pub(crate) fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::symlink_metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

struct WalkResult {
    files: Vec<(String, PathBuf, u64, bool)>,
    excluded_count: u64,
    unsupported_paths: Vec<String>,
}

fn walk_project(
    root: &Path,
    dir: &Path,
    patterns: &[String],
    max_file_size: u64,
    out: &mut WalkResult,
) -> Result<(), LifelineError> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| LifelineError::from_io(&format!("failed to read {}", dir.display()), e))?
        .collect::<Result<_, _>>()
        .map_err(|e| LifelineError::from_io("enumerating project", e))?;
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .map_err(|_| LifelineError::Internal("path escaped project root".to_string()))?;
        let Some(rel_str) = rel.to_str() else {
            out.unsupported_paths
                .push(rel.to_string_lossy().into_owned());
            continue;
        };
        #[cfg(unix)]
        if rel_str.contains('\\') {
            out.unsupported_paths.push(rel_str.into());
            continue;
        }
        let norm = rel_str.replace('\\', "/");

        let kind = inspect_entry(&path)?;
        let is_dir = kind == EntryKind::Directory;
        if is_excluded(&norm, is_dir, patterns) {
            out.excluded_count = out.excluded_count.saturating_add(1);
            continue;
        }

        match kind {
            EntryKind::Directory => {
                walk_project(root, &path, patterns, max_file_size, out)?;
            }
            EntryKind::File => {
                let meta = fs::symlink_metadata(&path)
                    .map_err(|e| LifelineError::from_io("failed to stat file", e))?;
                if meta.len() > max_file_size {
                    out.unsupported_paths
                        .push(format!("{norm} (exceeds max_file_size_bytes)"));
                    continue;
                }
                let exec = is_executable(&path);
                out.files.push((norm, path, meta.len(), exec));
            }
            EntryKind::Symlink | EntryKind::Other => {
                out.unsupported_paths.push(norm);
            }
            EntryKind::Missing => {}
        }
    }
    Ok(())
}

pub fn create_checkpoint(
    project_root: &Path,
    cfg: &Config,
    label: &str,
) -> Result<Manifest, LifelineError> {
    let _guard = crate::store::writer_lock(project_root, "capture.lock")?;
    crate::store::ensure_store_layout(project_root)?;
    let state = load_state(&project_root.join(".lifeline/state.json"))?;
    let existing = list_checkpoints(project_root)?;
    let parent_id = existing.last().map(|m| m.id.clone());

    let mut walk = WalkResult {
        files: Vec::new(),
        excluded_count: 0,
        unsupported_paths: Vec::new(),
    };
    walk_project(
        project_root,
        project_root,
        &cfg.exclusions.patterns,
        cfg.storage.max_file_size_bytes,
        &mut walk,
    )?;

    let mut entries = Vec::with_capacity(walk.files.len());
    let mut total_bytes: u64 = 0;
    let mut dedup: u64 = 0;

    for (norm, path, expected_len, executable) in walk.files {
        let (digest, written, was_dedup) = store_blob_from_file(project_root, &path, expected_len)?;
        total_bytes = total_bytes.saturating_add(written);
        if was_dedup {
            dedup = dedup.saturating_add(1);
        }
        entries.push(FileEntry {
            path: norm,
            digest,
            size: written,
            executable,
        });
    }

    entries.sort_by(|a, b| a.path.cmp(&b.path));
    walk.unsupported_paths.sort();

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let created_at_unix = now.as_secs();
    let created_at_nanos = now.subsec_nanos();

    let mut id_input = format!(
        "{}\n{}\n{}.{created_at_nanos}\n{}\n",
        MANIFEST_SCHEMA_VERSION, state.project_id, created_at_unix, label
    );
    for e in &entries {
        id_input.push_str(&format!("{}:{}:{}\n", e.path, e.digest, e.executable));
    }
    let id_hash = sha256_bytes(id_input.as_bytes());
    let id = format!("cp_{}", &id_hash[..12]);

    let manifest = Manifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        id: id.clone(),
        project_id: state.project_id,
        created_at_unix,
        created_at_nanos,
        label: label.to_string(),
        parent_id,
        consistency: CaptureConsistency::Complete,
        exclusion_patterns: cfg.exclusions.patterns.clone(),
        files: entries,
        excluded_count: walk.excluded_count,
        unsupported_paths: walk.unsupported_paths,
        total_bytes,
        deduplicated_files: dedup,
    };

    validate_manifest(&manifest)?;
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize manifest: {e}")))?;
    publish_manifest(project_root, &id, json.as_bytes())?;
    Ok(manifest)
}

pub fn validate_manifest(m: &Manifest) -> Result<(), LifelineError> {
    if m.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(LifelineError::Integrity(format!(
            "unsupported manifest schema_version {}",
            m.schema_version
        )));
    }
    if m.consistency != CaptureConsistency::Complete
        || m.files.iter().try_fold(0u64, |n, f| n.checked_add(f.size)) != Some(m.total_bytes)
    {
        return Err(LifelineError::Integrity(
            "incomplete or inconsistent manifest".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    for f in &m.files {
        let _ = validate_relative_path(&f.path)?;
        if !seen.insert(f.path.to_lowercase()) {
            return Err(LifelineError::Integrity(format!(
                "duplicate path in manifest: {}",
                f.path
            )));
        }
        if !crate::store::is_valid_digest(&f.digest) {
            return Err(LifelineError::Integrity(format!(
                "invalid digest for {} in manifest",
                f.path
            )));
        }
    }
    Ok(())
}

pub fn list_checkpoints(project_root: &Path) -> Result<Vec<Manifest>, LifelineError> {
    let dir = manifests_dir(project_root);
    if inspect_entry(&dir)? != EntryKind::Directory {
        return Ok(Vec::new());
    }
    let mut manifests = Vec::new();
    for entry in
        fs::read_dir(&dir).map_err(|e| LifelineError::from_io("failed to read manifests dir", e))?
    {
        let entry = entry.map_err(|e| LifelineError::from_io("enumerating manifests", e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".json") {
            let raw = read_manifest_raw(project_root, id)?;
            let m: Manifest = serde_json::from_str(&raw)
                .map_err(|e| LifelineError::Integrity(format!("corrupt manifest {id}: {e}")))?;
            validate_manifest(&m)?;
            if m.id != id
                || m.project_id
                    != load_state(&project_root.join(".lifeline/state.json"))?.project_id
            {
                return Err(LifelineError::Integrity(
                    "manifest identity mismatch".into(),
                ));
            }
            manifests.push(m);
        }
    }
    manifests.sort_by_key(|m| (m.created_at_unix, m.created_at_nanos, m.id.clone()));
    Ok(manifests)
}

pub fn resolve_checkpoint(project_root: &Path, query: &str) -> Result<Manifest, LifelineError> {
    if query.is_empty() {
        return Err(LifelineError::InvalidInput("empty checkpoint id".into()));
    }
    let all = list_checkpoints(project_root)?;
    let matches: Vec<_> = all
        .into_iter()
        .filter(|m| m.id == query || m.id.starts_with(query))
        .collect();
    match matches.len() {
        0 => Err(LifelineError::InvalidInput(format!(
            "no checkpoint found matching '{query}'"
        ))),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Err(LifelineError::InvalidInput(format!(
            "ambiguous checkpoint prefix '{query}' matches multiple checkpoints"
        ))),
    }
}

pub fn verify_checkpoint(project_root: &Path, query: &str) -> Result<Manifest, LifelineError> {
    let m = resolve_checkpoint(project_root, query)?;
    validate_manifest(&m)?;
    if m.consistency != CaptureConsistency::Complete {
        return Err(LifelineError::Integrity(format!(
            "checkpoint {} is not complete ({:?})",
            m.id, m.consistency
        )));
    }
    for f in &m.files {
        verify_blob(project_root, &f.digest, f.size)?;
    }
    Ok(m)
}

pub fn diff_manifests(from: &Manifest, to: &Manifest) -> DiffReport {
    let a: BTreeMap<&str, &FileEntry> = from.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let b: BTreeMap<&str, &FileEntry> = to.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let all_keys: BTreeSet<&str> = a.keys().chain(b.keys()).copied().collect();

    let mut entries = Vec::new();
    for path in all_keys {
        match (a.get(path), b.get(path)) {
            (None, Some(_)) => entries.push(DiffEntry {
                path: path.to_string(),
                kind: DiffKind::Added,
                detail: "added".to_string(),
            }),
            (Some(_), None) => entries.push(DiffEntry {
                path: path.to_string(),
                kind: DiffKind::Deleted,
                detail: "deleted".to_string(),
            }),
            (Some(fa), Some(fb)) => {
                if fa.digest != fb.digest {
                    entries.push(DiffEntry {
                        path: path.to_string(),
                        kind: DiffKind::Modified,
                        detail: format!("{} -> {} bytes", fa.size, fb.size),
                    });
                } else if fa.executable != fb.executable {
                    entries.push(DiffEntry {
                        path: path.to_string(),
                        kind: DiffKind::Modified,
                        detail: format!("executable {} -> {}", fa.executable, fb.executable),
                    });
                }
            }
            (None, None) => {}
        }
    }

    DiffReport {
        from: from.id.clone(),
        to: to.id.clone(),
        entries,
    }
}

pub fn diff_working_tree(
    project_root: &Path,
    cfg: &Config,
    base: &Manifest,
) -> Result<DiffReport, LifelineError> {
    let mut walk = WalkResult {
        files: Vec::new(),
        excluded_count: 0,
        unsupported_paths: Vec::new(),
    };
    walk_project(
        project_root,
        project_root,
        &cfg.exclusions.patterns,
        cfg.storage.max_file_size_bytes,
        &mut walk,
    )?;
    let mut current_files = BTreeMap::new();
    for (norm, path, _len, exec) in walk.files {
        let bytes = fs::read(&path)
            .map_err(|e| LifelineError::from_io(&format!("failed to read {norm}"), e))?;
        let digest = sha256_bytes(&bytes);
        current_files.insert(norm, (digest, bytes.len() as u64, exec));
    }

    let base_map: BTreeMap<&str, &FileEntry> =
        base.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let all_keys: BTreeSet<String> = base_map
        .keys()
        .map(|s| s.to_string())
        .chain(current_files.keys().cloned())
        .collect();

    let mut entries = Vec::new();
    for path in all_keys {
        if is_excluded(&path, false, &cfg.exclusions.patterns) {
            continue;
        }
        match (base_map.get(path.as_str()), current_files.get(&path)) {
            (None, Some(_)) => entries.push(DiffEntry {
                path,
                kind: DiffKind::Added,
                detail: "added in working tree".to_string(),
            }),
            (Some(_), None) => entries.push(DiffEntry {
                path,
                kind: DiffKind::Deleted,
                detail: "deleted from working tree".to_string(),
            }),
            (Some(fb), Some((d, sz, exec))) => {
                if &fb.digest != d {
                    entries.push(DiffEntry {
                        path,
                        kind: DiffKind::Modified,
                        detail: format!("{} -> {} bytes", fb.size, sz),
                    });
                } else if fb.executable != *exec {
                    entries.push(DiffEntry {
                        path,
                        kind: DiffKind::Modified,
                        detail: format!("executable {} -> {}", fb.executable, exec),
                    });
                }
            }
            (None, None) => {}
        }
    }

    Ok(DiffReport {
        from: base.id.clone(),
        to: "working-tree".to_string(),
        entries,
    })
}
