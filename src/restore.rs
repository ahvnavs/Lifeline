use crate::config::Config;
use crate::error::LifelineError;
use crate::fs_safety::{
    inspect_entry, replace_file_atomic, verify_no_symlink_components, EntryKind,
};
use crate::snapshot::{create_checkpoint, validate_relative_path, verify_checkpoint, Manifest};
use crate::store::{blob_path, journal_dir, sha256_bytes};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreActionKind {
    Create,
    Replace,
    Unchanged,
    PreserveNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalStatus {
    Applying,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePlanItem {
    pub path: String,
    pub action: RestoreActionKind,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestorePlan {
    pub checkpoint_id: String,
    pub label: String,
    pub items: Vec<RestorePlanItem>,
    pub create_count: usize,
    pub replace_count: usize,
    pub unchanged_count: usize,
    pub preserve_new_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedFileRecord {
    #[serde(default)]
    pub executable: Option<bool>,
    pub path: String,
    pub digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreJournal {
    pub op_id: String,
    pub status: JournalStatus,
    pub target_checkpoint: String,
    pub recovery_checkpoint: String,
    pub completed_at_unix: u64,
    pub restored_files: usize,
    #[serde(default)]
    pub timestamp_ns: u64,
    #[serde(default)]
    pub replaced: Option<Vec<String>>,
    #[serde(default)]
    pub created_files: Vec<CreatedFileRecord>,
}

fn write_journal(project_root: &Path, journal: &RestoreJournal) -> Result<(), LifelineError> {
    let dir = journal_dir(project_root);
    fs::create_dir_all(&dir)
        .map_err(|e| LifelineError::from_io("failed to create journal dir", e))?;
    let target = dir.join(format!("{}.json", journal.op_id));
    let json = serde_json::to_string_pretty(journal)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize journal: {e}")))?;
    replace_file_atomic(&dir, &target, "journal", json.as_bytes(), false)
}

pub fn plan_restore(
    project_root: &Path,
    cfg: &Config,
    target: &Manifest,
    selective_paths: &[String],
) -> Result<RestorePlan, LifelineError> {
    let filter: Option<BTreeSet<String>> = if selective_paths.is_empty() {
        None
    } else {
        let mut set = BTreeSet::new();
        for p in selective_paths {
            let _ = validate_relative_path(p)?;
            set.insert(p.replace('\\', "/"));
        }
        Some(set)
    };

    let mut items = Vec::new();
    let mut create_count = 0usize;
    let mut replace_count = 0usize;
    let mut unchanged_count = 0usize;

    for f in &target.files {
        if let Some(ref set) = filter {
            if !set.contains(&f.path) {
                continue;
            }
        }
        if crate::snapshot::is_excluded(&f.path, false, &cfg.exclusions.patterns)
            || f.size > cfg.storage.max_file_size_bytes
        {
            return Err(LifelineError::Integrity(format!(
                "outside current capture policy: {}",
                f.path
            )));
        }
        let rel = validate_relative_path(&f.path)?;
        verify_no_symlink_components(project_root, &rel)?;
        let abs = project_root.join(rel);
        match inspect_entry(&abs)? {
            EntryKind::Missing => {
                create_count += 1;
                items.push(RestorePlanItem {
                    path: f.path.clone(),
                    action: RestoreActionKind::Create,
                });
            }
            EntryKind::File => {
                if fs::metadata(&abs)
                    .map_err(|e| LifelineError::from_io("stat restore target", e))?
                    .len()
                    > cfg.storage.max_file_size_bytes
                {
                    return Err(LifelineError::Integrity(
                        "restore target exceeds backup limit".into(),
                    ));
                }
                let bytes = fs::read(&abs)
                    .map_err(|e| LifelineError::from_io("failed to read target file", e))?;
                let digest = sha256_bytes(&bytes);
                if digest == f.digest && crate::snapshot::is_executable(&abs) == f.executable {
                    unchanged_count += 1;
                    items.push(RestorePlanItem {
                        path: f.path.clone(),
                        action: RestoreActionKind::Unchanged,
                    });
                } else {
                    replace_count += 1;
                    items.push(RestorePlanItem {
                        path: f.path.clone(),
                        action: RestoreActionKind::Replace,
                    });
                }
            }
            EntryKind::Symlink => {
                return Err(LifelineError::Integrity(format!(
                    "refusing to restore over symbolic link: {}",
                    f.path
                )));
            }
            EntryKind::Directory | EntryKind::Other => {
                return Err(LifelineError::Integrity(format!(
                    "target path conflict (not a regular file): {}",
                    f.path
                )));
            }
        }
    }

    if filter.as_ref().is_some_and(|s| s.len() != items.len()) {
        return Err(LifelineError::InvalidInput(
            "requested path absent from checkpoint".into(),
        ));
    }
    Ok(RestorePlan {
        checkpoint_id: target.id.clone(),
        label: target.label.clone(),
        items,
        create_count,
        replace_count,
        unchanged_count,
        preserve_new_count: 0,
    })
}

/// Applies a conservative restore:
/// 1. Verifies target checkpoint & all blobs.
/// 2. Builds restore plan (rejecting symlinks/conflicts in target and all parents).
/// 3. Creates & verifies a mandatory pre-restoration recovery checkpoint.
/// 4. Persists a durable `Applying` journal BEFORE the first project mutation.
/// 5. Atomically replaces each file via temp-file + sync + rename (new inode; never
///    mutates hard-linked external files or truncates in place).
/// 6. Verifies restored digests and updates the journal to `Completed`.
pub fn apply_restore(
    project_root: &Path,
    cfg: &Config,
    query: &str,
    selective_paths: &[String],
) -> Result<(RestorePlan, RestoreJournal), LifelineError> {
    let target = verify_checkpoint(project_root, query)?;
    apply_selected(project_root, cfg, &target, selective_paths, &[])
}

fn apply_selected(
    project_root: &Path,
    cfg: &Config,
    target: &Manifest,
    selective_paths: &[String],
    remove: &[CreatedFileRecord],
) -> Result<(RestorePlan, RestoreJournal), LifelineError> {
    let plan = plan_restore(project_root, cfg, target, selective_paths)?;

    let recovery_label = format!("auto: before restoring {}", target.id);
    let recovery = create_checkpoint(project_root, cfg, &recovery_label)?;

    verify_checkpoint(project_root, &recovery.id)?;
    let replaced: Vec<_> = plan
        .items
        .iter()
        .filter(|i| i.action == RestoreActionKind::Replace)
        .map(|i| i.path.clone())
        .collect();
    if replaced
        .iter()
        .any(|p| !recovery.files.iter().any(|f| &f.path == p))
    {
        return Err(LifelineError::Integrity(
            "missing recovery data for replacement".into(),
        ));
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let op_id = format!(
        "op_{ts}_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    );

    let created_files: Vec<CreatedFileRecord> = plan
        .items
        .iter()
        .filter(|i| i.action == RestoreActionKind::Create)
        .filter_map(|i| {
            target
                .files
                .iter()
                .find(|f| f.path == i.path)
                .map(|f| CreatedFileRecord {
                    executable: Some(f.executable),
                    path: f.path.clone(),
                    digest: f.digest.clone(),
                })
        })
        .collect();

    let mut journal = RestoreJournal {
        op_id,
        status: JournalStatus::Applying,
        target_checkpoint: target.id.clone(),
        recovery_checkpoint: recovery.id,
        completed_at_unix: ts,
        restored_files: 0,
        timestamp_ns: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64,
        replaced: Some(replaced),
        created_files,
    };
    write_journal(project_root, &journal)?;

    let mut restored_files = 0usize;
    let apply_res: Result<(), LifelineError> = (|| {
        for item in &plan.items {
            if item.action == RestoreActionKind::Unchanged {
                continue;
            }
            let f = target
                .files
                .iter()
                .find(|e| e.path == item.path)
                .ok_or_else(|| {
                    LifelineError::Internal("plan item missing in manifest".to_string())
                })?;
            let rel = validate_relative_path(&f.path)?;
            verify_no_symlink_components(project_root, &rel)?;
            let abs = project_root.join(&rel);
            let parent = abs
                .parent()
                .ok_or_else(|| LifelineError::Integrity("target file has no parent".to_string()))?;
            fs::create_dir_all(parent)
                .map_err(|e| LifelineError::from_io("failed to create parent directory", e))?;
            verify_no_symlink_components(project_root, &rel)?;

            let bpath = blob_path(project_root, &f.digest)?;
            let data = fs::read(&bpath)
                .map_err(|e| LifelineError::from_io("failed to read blob for restore", e))?;
            if sha256_bytes(&data) != f.digest {
                return Err(LifelineError::Integrity(
                    "blob changed before restore".into(),
                ));
            }
            replace_file_atomic(parent, &abs, "restore", &data, f.executable)?;

            // Post-restore digest verification.
            let verify_bytes = fs::read(&abs)
                .map_err(|e| LifelineError::from_io("failed to verify restored file", e))?;
            if sha256_bytes(&verify_bytes) != f.digest {
                return Err(LifelineError::Integrity(format!(
                    "post-restore verification failed for {}",
                    f.path
                )));
            }
            restored_files += 1;
        }
        for rec in remove {
            let rel = validate_relative_path(&rec.path)?;
            verify_no_symlink_components(project_root, &rel)?;
            let abs = project_root.join(rel);
            if inspect_entry(&abs)? == EntryKind::File
                && rec.executable == Some(crate::snapshot::is_executable(&abs))
                && recovery
                    .files
                    .iter()
                    .any(|f| f.path == rec.path && f.digest == rec.digest)
                && sha256_bytes(
                    &fs::read(&abs)
                        .map_err(|e| LifelineError::from_io("inspect recreated file", e))?,
                ) == rec.digest
            {
                fs::remove_file(abs)
                    .map_err(|e| LifelineError::from_io("undo file creation", e))?;
            }
        }
        Ok(())
    })();

    journal.restored_files = restored_files;
    if let Err(err) = apply_res {
        journal.status = JournalStatus::Failed;
        let _ = write_journal(project_root, &journal);
        return Err(err);
    }

    journal.status = JournalStatus::Completed;
    write_journal(project_root, &journal)?;

    Ok((plan, journal))
}

pub fn undo_last_restore(
    project_root: &Path,
    cfg: &Config,
) -> Result<(RestorePlan, RestoreJournal), LifelineError> {
    let dir = journal_dir(project_root);
    if inspect_entry(&dir)? != EntryKind::Directory {
        return Err(LifelineError::InvalidInput(
            "no previous restoration found to undo".to_string(),
        ));
    }
    let mut journals = Vec::new();
    for entry in
        fs::read_dir(&dir).map_err(|e| LifelineError::from_io("failed to read journal dir", e))?
    {
        let entry = entry.map_err(|e| LifelineError::from_io("enumerate directory", e))?;
        if entry.path().extension().and_then(|s| s.to_str()) == Some("json") {
            let raw = crate::fs_safety::read_regular_file_limited(
                &entry.path(),
                "journal",
                crate::store::MAX_MANIFEST_BYTES,
            )?;
            let j: RestoreJournal = serde_json::from_str(&raw)
                .map_err(|e| LifelineError::Integrity(format!("corrupt journal: {e}")))?;
            journals.push(j);
        }
    }
    journals.sort_by_key(|j| (j.completed_at_unix, j.timestamp_ns, j.op_id.clone()));
    let last = journals.last().ok_or_else(|| {
        LifelineError::InvalidInput("no eligible completed restoration found to undo".to_string())
    })?;

    if last.status != JournalStatus::Completed {
        return Err(LifelineError::Integrity(format!(
            "latest restore incomplete. Inspect recovery checkpoint {}",
            last.recovery_checkpoint
        )));
    }
    let paths = last.replaced.as_ref().ok_or_else(|| {
        LifelineError::InvalidInput(format!(
            "legacy journal lacks path selection. Inspect recovery checkpoint {}",
            last.recovery_checkpoint
        ))
    })?;
    let mut recovery = verify_checkpoint(project_root, &last.recovery_checkpoint)?;
    let original = verify_checkpoint(project_root, &last.target_checkpoint)?;
    for rec in &last.created_files {
        if !original
            .files
            .iter()
            .any(|f| f.path == rec.path && f.digest == rec.digest)
            || recovery.files.iter().any(|f| f.path == rec.path)
        {
            return Err(LifelineError::Integrity(
                "invalid journal creation record".into(),
            ));
        }
    }
    recovery.files.retain(|f| paths.contains(&f.path));
    if recovery.files.len() != paths.len() {
        return Err(LifelineError::Integrity("invalid replacement list".into()));
    }
    for f in &recovery.files {
        let rel = validate_relative_path(&f.path)?;
        verify_no_symlink_components(project_root, &rel)?;
        let abs = project_root.join(rel);
        let current =
            fs::read(&abs).map_err(|e| LifelineError::from_io("inspect undo target", e))?;
        if !original.files.iter().any(|o| {
            o.path == f.path
                && o.digest == sha256_bytes(&current)
                && o.executable == crate::snapshot::is_executable(&abs)
        }) {
            return Err(LifelineError::Integrity(format!(
                "file changed since restore: {}",
                f.path
            )));
        }
    }
    apply_selected(project_root, cfg, &recovery, &[], &last.created_files)
}
