use crate::config::Config;
use crate::error::LifelineError;
use crate::fs_safety::{
    inspect_entry, replace_file_atomic, verify_no_symlink_components, EntryKind,
};
use crate::project::load_state;
use crate::snapshot::{
    create_checkpoint, is_excluded, resolve_checkpoint, validate_relative_path, verify_checkpoint,
    FileEntry,
};
use crate::store::{blob_path, sha256_bytes, store_dir};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const WORKSPACE_SCHEMA_VERSION: u32 = 1;
pub const WORKSPACES_META_DIR: &str = "workspaces";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceStatus {
    Ready,
    Accepted,
    Discarded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceRecord {
    pub schema_version: u32,
    pub name: String,
    pub project_id: String,
    pub baseline_checkpoint: String,
    pub path: PathBuf,
    pub created_at_unix: u64,
    pub status: WorkspaceStatus,
    pub protection: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AcceptActionKind {
    Create,
    Replace,
    PreserveOriginal,
    Unchanged,
    Conflict,
}

#[derive(Debug, Clone, Serialize)]
pub struct AcceptPlanItem {
    pub path: String,
    pub action: AcceptActionKind,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AcceptPlan {
    pub workspace: String,
    pub baseline_checkpoint: String,
    pub items: Vec<AcceptPlanItem>,
    pub create_count: usize,
    pub replace_count: usize,
    pub preserve_original_count: usize,
    pub unchanged_count: usize,
    pub conflict_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceComparison {
    pub name: String,
    pub baseline_checkpoint: String,
    pub added: usize,
    pub modified: usize,
    pub deleted: usize,
}

pub fn validate_workspace_name(name: &str) -> Result<(), LifelineError> {
    if crate::snapshot::device_name(name) || name.is_empty() || name.len() > 64 {
        return Err(LifelineError::InvalidInput(
            "workspace name must be 1..=64 characters".to_string(),
        ));
    }
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(LifelineError::InvalidInput(format!(
            "invalid workspace name '{name}' (allowed: ASCII letters, digits, '-', '_')"
        )));
    }
    Ok(())
}

pub fn workspaces_dir(project_root: &Path) -> PathBuf {
    project_root.join(".lifeline").join(WORKSPACES_META_DIR)
}

pub fn workspaces_meta_dir(project_root: &Path) -> PathBuf {
    store_dir(project_root).join(WORKSPACES_META_DIR)
}

fn write_workspace_record(
    project_root: &Path,
    record: &WorkspaceRecord,
) -> Result<(), LifelineError> {
    let dir = workspaces_meta_dir(project_root);
    fs::create_dir_all(&dir)
        .map_err(|e| LifelineError::from_io("failed to create workspaces metadata dir", e))?;
    let target = dir.join(format!("{}.json", record.name));
    let json = serde_json::to_string_pretty(record)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize workspace: {e}")))?;
    replace_file_atomic(&dir, &target, "workspace", json.as_bytes(), false)
}

pub fn load_workspace(project_root: &Path, name: &str) -> Result<WorkspaceRecord, LifelineError> {
    validate_workspace_name(name)?;
    let path = workspaces_meta_dir(project_root).join(format!("{name}.json"));
    if inspect_entry(&path)? != EntryKind::File {
        return Err(LifelineError::InvalidInput(format!(
            "no workspace found named '{name}'"
        )));
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| LifelineError::from_io("failed to read workspace record", e))?;
    let rec: WorkspaceRecord = serde_json::from_str(&raw)
        .map_err(|e| LifelineError::Integrity(format!("corrupt workspace record: {e}")))?;
    if rec.name != name
        || rec.path != workspaces_dir(project_root).join(name)
        || rec.project_id != load_state(&project_root.join(".lifeline/state.json"))?.project_id
        || inspect_entry(&rec.path)? != EntryKind::Directory
    {
        return Err(LifelineError::Integrity(
            "workspace missing or identity mismatch".into(),
        ));
    }
    Ok(rec)
}

pub fn list_workspaces(project_root: &Path) -> Result<Vec<WorkspaceRecord>, LifelineError> {
    let dir = workspaces_meta_dir(project_root);
    if inspect_entry(&dir)? != EntryKind::Directory {
        return Ok(Vec::new());
    }
    let mut records = Vec::new();
    for entry in fs::read_dir(&dir)
        .map_err(|e| LifelineError::from_io("failed to read workspaces meta dir", e))?
    {
        let entry = entry.map_err(|e| LifelineError::from_io("enumerate directory", e))?;
        if entry.path().extension().and_then(|s| s.to_str()) == Some("json") {
            let raw =
                crate::fs_safety::read_regular_file_limited(&entry.path(), "metadata", 16 << 20)?;
            let rec: WorkspaceRecord = serde_json::from_str(&raw)
                .map_err(|e| LifelineError::Integrity(format!("corrupt workspace record: {e}")))?;
            records.push(rec);
        }
    }
    records.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(records)
}

/// Creates an independent experimental workspace under `.lifeline/workspaces/<name>`
/// materialized from a verified baseline checkpoint (NO writable hard links to the
/// original project).
pub fn create_workspace(
    project_root: &Path,
    cfg: &Config,
    name: &str,
    from_checkpoint: Option<&str>,
) -> Result<WorkspaceRecord, LifelineError> {
    validate_workspace_name(name)?;
    let ws_root = workspaces_dir(project_root).join(name);
    if inspect_entry(&ws_root)? != EntryKind::Missing {
        return Err(LifelineError::InvalidInput(format!(
            "workspace '{name}' already exists"
        )));
    }

    let baseline = match from_checkpoint {
        Some(q) => {
            let m = resolve_checkpoint(project_root, q)?;
            verify_checkpoint(project_root, &m.id)?
        }
        None => {
            let label = format!("fork-baseline: {name}");
            let m = create_checkpoint(project_root, cfg, &label)?;
            verify_checkpoint(project_root, &m.id)?
        }
    };

    fs::create_dir_all(&ws_root)
        .map_err(|e| LifelineError::from_io("failed to create workspace dir", e))?;

    for f in &baseline.files {
        let rel = validate_relative_path(&f.path)?;
        verify_no_symlink_components(&ws_root, &rel)?;
        let abs = ws_root.join(&rel);
        let parent = abs
            .parent()
            .ok_or_else(|| LifelineError::Integrity("invalid workspace file parent".to_string()))?;
        fs::create_dir_all(parent)
            .map_err(|e| LifelineError::from_io("failed to create workspace subdir", e))?;
        let bpath = blob_path(project_root, &f.digest)?;
        let data = fs::read(&bpath)
            .map_err(|e| LifelineError::from_io("failed to read baseline blob", e))?;
        replace_file_atomic(parent, &abs, "workspace-file", &data, f.executable)?;
    }

    let state = load_state(&project_root.join(".lifeline/state.json"))?;
    let created_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let rec = WorkspaceRecord {
        schema_version: WORKSPACE_SCHEMA_VERSION,
        name: name.to_string(),
        project_id: state.project_id,
        baseline_checkpoint: baseline.id,
        path: ws_root,
        created_at_unix,
        status: WorkspaceStatus::Ready,
        protection: "workspace separation only (NOT an OS security sandbox)".to_string(),
    };
    write_workspace_record(project_root, &rec)?;
    if rec.name != name
        || rec.path != workspaces_dir(project_root).join(name)
        || rec.project_id != load_state(&project_root.join(".lifeline/state.json"))?.project_id
        || inspect_entry(&rec.path)? != EntryKind::Directory
    {
        return Err(LifelineError::Integrity(
            "workspace missing or identity mismatch".into(),
        ));
    }
    Ok(rec)
}

fn scan_dir_digests(
    root: &Path,
    dir: &Path,
    patterns: &[String],
    max_bytes: u64,
    out: &mut BTreeMap<String, (String, bool)>,
) -> Result<(), LifelineError> {
    if inspect_entry(dir)? != EntryKind::Directory {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(|e| LifelineError::from_io("failed to read dir", e))? {
        let entry = entry.map_err(|e| LifelineError::from_io("enumerate directory", e))?;
        let p = entry.path();
        let rel = p
            .strip_prefix(root)
            .map_err(|_| LifelineError::Internal("path escaped root".to_string()))?;
        let Some(rel_str) = rel.to_str() else {
            continue;
        };
        #[cfg(unix)]
        if rel_str.contains('\\') {
            return Err(LifelineError::Integrity("nonportable filename".into()));
        }
        let norm = rel_str.replace('\\', "/");
        let kind = inspect_entry(&p)?;
        if is_excluded(&norm, kind == EntryKind::Directory, patterns) {
            continue;
        }
        match kind {
            EntryKind::Directory => scan_dir_digests(root, &p, patterns, max_bytes, out)?,
            EntryKind::File => {
                validate_relative_path(&norm)?;
                if fs::metadata(&p)
                    .map_err(|e| LifelineError::from_io("stat comparison file", e))?
                    .len()
                    > max_bytes
                {
                    return Err(LifelineError::Integrity(format!(
                        "comparison file exceeds capture limit: {norm}"
                    )));
                }
                let bytes =
                    fs::read(&p).map_err(|e| LifelineError::from_io("failed to read file", e))?;
                #[cfg(unix)]
                let exec = {
                    use std::os::unix::fs::PermissionsExt;
                    fs::symlink_metadata(&p)
                        .map(|m| m.permissions().mode() & 0o111 != 0)
                        .unwrap_or(false)
                };
                #[cfg(not(unix))]
                let exec = false;
                out.insert(norm, (sha256_bytes(&bytes), exec));
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn compare_workspace(
    project_root: &Path,
    cfg: &Config,
    name: &str,
) -> Result<WorkspaceComparison, LifelineError> {
    let ws = load_workspace(project_root, name)?;
    let baseline = resolve_checkpoint(project_root, &ws.baseline_checkpoint)?;
    let base_map: BTreeMap<&str, &FileEntry> = baseline
        .files
        .iter()
        .map(|f| (f.path.as_str(), f))
        .collect();
    let mut ws_map = BTreeMap::new();
    scan_dir_digests(
        &ws.path,
        &ws.path,
        &cfg.exclusions.patterns,
        cfg.storage.max_file_size_bytes,
        &mut ws_map,
    )?;

    let mut added = 0;
    let mut modified = 0;
    let mut deleted = 0;
    let all_keys: BTreeSet<String> = base_map
        .keys()
        .map(|s| s.to_string())
        .chain(ws_map.keys().cloned())
        .collect();
    for k in all_keys {
        match (base_map.get(k.as_str()), ws_map.get(&k)) {
            (None, Some(_)) => added += 1,
            (Some(_), None) => deleted += 1,
            (Some(b), Some((d, exec))) if &b.digest != d || b.executable != *exec => modified += 1,
            _ => {}
        }
    }
    Ok(WorkspaceComparison {
        name: ws.name,
        baseline_checkpoint: ws.baseline_checkpoint,
        added,
        modified,
        deleted,
    })
}

/// Three-way acceptance plan:
///   B = baseline checkpoint
///   O = current original project
///   W = experimental workspace
pub fn plan_accept(
    project_root: &Path,
    cfg: &Config,
    name: &str,
    selective_paths: &[String],
) -> Result<AcceptPlan, LifelineError> {
    let ws = load_workspace(project_root, name)?;
    let baseline = verify_checkpoint(project_root, &ws.baseline_checkpoint)?;
    let base_map: BTreeMap<&str, (&str, bool)> = baseline
        .files
        .iter()
        .map(|f| (f.path.as_str(), (f.digest.as_str(), f.executable)))
        .collect();

    let mut orig_map = BTreeMap::new();
    scan_dir_digests(
        project_root,
        project_root,
        &cfg.exclusions.patterns,
        cfg.storage.max_file_size_bytes,
        &mut orig_map,
    )?;
    let mut ws_map = BTreeMap::new();
    scan_dir_digests(
        &ws.path,
        &ws.path,
        &cfg.exclusions.patterns,
        cfg.storage.max_file_size_bytes,
        &mut ws_map,
    )?;

    let filter: Option<BTreeSet<String>> = if selective_paths.is_empty() {
        None
    } else {
        let mut s = BTreeSet::new();
        for p in selective_paths {
            let _ = validate_relative_path(p)?;
            s.insert(p.replace('\\', "/"));
        }
        Some(s)
    };

    let all_keys: BTreeSet<String> = base_map
        .keys()
        .map(|s| s.to_string())
        .chain(orig_map.keys().cloned())
        .chain(ws_map.keys().cloned())
        .collect();

    let mut items = Vec::new();
    let (mut create_c, mut replace_c, mut preserve_c, mut unchanged_c, mut conflict_c) =
        (0, 0, 0, 0, 0);

    for path in all_keys {
        if let Some(ref set) = filter {
            if !set.contains(&path) {
                continue;
            }
        }
        let b = base_map.get(path.as_str()).copied();
        let o = orig_map.get(&path).map(|(d, x)| (d.as_str(), *x));
        let w = ws_map.get(&path).map(|(d, x)| (d.as_str(), *x));

        if o == w {
            unchanged_c += 1;
            items.push(AcceptPlanItem {
                path,
                action: AcceptActionKind::Unchanged,
                reason: "original and workspace match".to_string(),
            });
        } else if w == b {
            // Only original changed — always preserve.
            preserve_c += 1;
            items.push(AcceptPlanItem {
                path,
                action: AcceptActionKind::PreserveOriginal,
                reason: "changed only in original project".to_string(),
            });
        } else if o == b {
            // Only workspace changed.
            match (o, w) {
                (None, Some(_)) => {
                    create_c += 1;
                    items.push(AcceptPlanItem {
                        path,
                        action: AcceptActionKind::Create,
                        reason: "created in workspace".to_string(),
                    });
                }
                (Some(_), Some(_)) => {
                    replace_c += 1;
                    items.push(AcceptPlanItem {
                        path,
                        action: AcceptActionKind::Replace,
                        reason: "modified only in workspace".to_string(),
                    });
                }
                (Some(_), None) => {
                    // Never silently delete original files.
                    preserve_c += 1;
                    items.push(AcceptPlanItem {
                        path,
                        action: AcceptActionKind::PreserveOriginal,
                        reason: "deleted in workspace; preserved conservatively".to_string(),
                    });
                }
                (None, None) => {}
            }
        } else {
            // Both O and W changed relative to B, and differ from each other.
            conflict_c += 1;
            items.push(AcceptPlanItem {
                path,
                action: AcceptActionKind::Conflict,
                reason: "modified differently in both original project and workspace".to_string(),
            });
        }
    }

    if filter.as_ref().is_some_and(|s| s.len() != items.len()) {
        return Err(LifelineError::InvalidInput(
            "requested path absent from comparison".into(),
        ));
    }
    Ok(AcceptPlan {
        workspace: ws.name,
        baseline_checkpoint: ws.baseline_checkpoint,
        items,
        create_count: create_c,
        replace_count: replace_c,
        preserve_original_count: preserve_c,
        unchanged_count: unchanged_c,
        conflict_count: conflict_c,
    })
}

pub fn apply_accept(
    project_root: &Path,
    cfg: &Config,
    name: &str,
    selective_paths: &[String],
) -> Result<(AcceptPlan, String), LifelineError> {
    let plan = plan_accept(project_root, cfg, name, selective_paths)?;
    if plan.conflict_count > 0 {
        return Err(LifelineError::Integrity(format!(
            "acceptance paused: {} conflict(s) detected between original project and workspace '{name}'",
            plan.conflict_count
        )));
    }
    let ws = load_workspace(project_root, name)?;
    let recovery = create_checkpoint(
        project_root,
        cfg,
        &format!("auto: before accepting workspace {name}"),
    )?;

    verify_checkpoint(project_root, &recovery.id)?;
    for item in &plan.items {
        if item.action == AcceptActionKind::Replace
            && !recovery.files.iter().any(|f| f.path == item.path)
        {
            return Err(LifelineError::Integrity(
                "missing recovery data for acceptance".into(),
            ));
        }
        if !matches!(
            item.action,
            AcceptActionKind::Create | AcceptActionKind::Replace
        ) {
            continue;
        }
        let rel = validate_relative_path(&item.path)?;
        verify_no_symlink_components(project_root, &rel)?;
        verify_no_symlink_components(&ws.path, &rel)?;
        let src = ws.path.join(&rel);
        let dst = project_root.join(&rel);
        let parent = dst
            .parent()
            .ok_or_else(|| LifelineError::Integrity("target has no parent".to_string()))?;
        fs::create_dir_all(parent)
            .map_err(|e| LifelineError::from_io("failed to create target parent", e))?;
        let data = fs::read(&src)
            .map_err(|e| LifelineError::from_io("failed to read workspace file", e))?;
        #[cfg(unix)]
        let exec = {
            use std::os::unix::fs::PermissionsExt;
            fs::symlink_metadata(&src)
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        };
        #[cfg(not(unix))]
        let exec = false;
        replace_file_atomic(parent, &dst, "accept", &data, exec)?;
    }

    let mut updated = ws;
    updated.status = WorkspaceStatus::Accepted;
    write_workspace_record(project_root, &updated)?;
    Ok((plan, recovery.id))
}

pub fn discard_workspace(
    project_root: &Path,
    name: &str,
    dry_run: bool,
) -> Result<WorkspaceRecord, LifelineError> {
    let mut ws = load_workspace(project_root, name)?;
    let expected = workspaces_dir(project_root).join(name);
    if ws.path != expected {
        return Err(LifelineError::Integrity(
            "workspace path escapes managed .lifeline/workspaces boundary".to_string(),
        ));
    }
    if !dry_run {
        if inspect_entry(&ws.path)? == EntryKind::Directory {
            fs::remove_dir_all(&ws.path)
                .map_err(|e| LifelineError::from_io("failed to remove workspace dir", e))?;
        }
        ws.status = WorkspaceStatus::Discarded;
        write_workspace_record(project_root, &ws)?;
    }
    Ok(ws)
}
