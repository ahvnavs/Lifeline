use crate::error::LifelineError;
use crate::fs_safety::{inspect_entry, EntryKind};
use crate::session::list_sessions;
use crate::snapshot::list_checkpoints;
use crate::store::{blobs_dir, journal_dir, manifests_dir};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct StorageReport {
    pub checkpoint_count: usize,
    pub session_count: usize,
    pub logical_bytes: u64,
    pub physical_blob_bytes: u64,
    pub deduplicated_savings_bytes: u64,
    pub manifest_bytes: u64,
    pub journal_bytes: u64,
    pub blob_count: usize,
    pub orphaned_blob_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GcReport {
    pub applied: bool,
    pub referenced_blobs: usize,
    pub orphaned_blobs: usize,
    pub deleted_blobs: usize,
    pub reclaimed_bytes: u64,
}

fn dir_size(dir: &Path) -> u64 {
    if inspect_entry(dir).ok() != Some(EntryKind::Directory) {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if meta.file_type().is_file() {
                    total = total.saturating_add(meta.len());
                } else if meta.file_type().is_dir() {
                    total = total.saturating_add(dir_size(&p));
                }
            }
        }
    }
    total
}

fn collect_all_blobs(project_root: &Path) -> Vec<(String, PathBuf, u64)> {
    let root = blobs_dir(project_root);
    let mut out = Vec::new();
    if inspect_entry(&root).ok() != Some(EntryKind::Directory) {
        return out;
    }
    if let Ok(shards) = fs::read_dir(&root) {
        for shard in shards.filter_map(|e| e.ok()) {
            let sp = shard.path();
            if inspect_entry(&sp).ok() != Some(EntryKind::Directory) {
                continue;
            }
            if let Ok(files) = fs::read_dir(&sp) {
                for f in files.filter_map(|e| e.ok()) {
                    let fp = f.path();
                    if let Ok(meta) = fs::symlink_metadata(&fp) {
                        if meta.file_type().is_file() {
                            let name = f.file_name().to_string_lossy().into_owned();
                            if crate::store::is_valid_digest(&name) {
                                out.push((name, fp, meta.len()));
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn referenced_digests(project_root: &Path) -> Result<BTreeSet<String>, LifelineError> {
    let manifests = list_checkpoints(project_root)?;
    let mut set = BTreeSet::new();
    for m in manifests {
        for f in m.files {
            set.insert(f.digest);
        }
    }
    Ok(set)
}

pub fn compute_storage_report(project_root: &Path) -> Result<StorageReport, LifelineError> {
    let manifests = list_checkpoints(project_root)?;
    let sessions = list_sessions(project_root)?;
    let referenced = referenced_digests(project_root)?;
    let blobs = collect_all_blobs(project_root);

    let logical_bytes: u64 = manifests.iter().map(|m| m.total_bytes).sum();
    let physical_blob_bytes: u64 = blobs.iter().map(|(_, _, sz)| *sz).sum();
    let orphaned_blob_count = blobs
        .iter()
        .filter(|(digest, _, _)| !referenced.contains(digest))
        .count();

    Ok(StorageReport {
        checkpoint_count: manifests.len(),
        session_count: sessions.len(),
        logical_bytes,
        physical_blob_bytes,
        deduplicated_savings_bytes: logical_bytes.saturating_sub(
            blobs
                .iter()
                .filter(|(d, _, _)| referenced.contains(d))
                .map(|(_, _, n)| *n)
                .sum(),
        ),
        manifest_bytes: dir_size(&manifests_dir(project_root)),
        journal_bytes: dir_size(&journal_dir(project_root)),
        blob_count: blobs.len(),
        orphaned_blob_count,
    })
}

pub fn run_gc(project_root: &Path, apply: bool) -> Result<GcReport, LifelineError> {
    if inspect_entry(&manifests_dir(project_root))? != EntryKind::Directory
        && !collect_all_blobs(project_root).is_empty()
    {
        return Err(LifelineError::Integrity(
            "missing manifest directory".into(),
        ));
    }
    let _guard = if apply {
        Some(crate::store::writer_lock(project_root, "capture.lock")?)
    } else {
        None
    };
    let referenced = referenced_digests(project_root)?;
    let manifests = list_checkpoints(project_root)?;
    let ids: BTreeSet<_> = manifests.iter().map(|m| m.id.clone()).collect();
    let check = |id: &str| {
        if ids.contains(id) {
            Ok(())
        } else {
            Err(LifelineError::Integrity(format!("missing checkpoint {id}")))
        }
    };
    for ws in crate::workspace::list_workspaces(project_root)? {
        check(&ws.baseline_checkpoint)?;
    }
    for session in list_sessions(project_root)? {
        check(&session.initial_checkpoint)?;
        if let Some(id) = session.final_checkpoint {
            check(&id)?;
        }
    }
    let dir = journal_dir(project_root);
    if inspect_entry(&dir)? == EntryKind::Directory {
        for entry in fs::read_dir(dir).map_err(|e| LifelineError::from_io("read journals", e))? {
            let path = entry
                .map_err(|e| LifelineError::from_io("read journal entry", e))?
                .path();
            if path.extension().is_some_and(|x| x == "json") {
                let data = crate::fs_safety::read_regular_file_limited(&path, "journal", 16 << 20)?;
                let j: crate::restore::RestoreJournal = serde_json::from_str(&data)
                    .map_err(|e| LifelineError::Integrity(e.to_string()))?;
                check(&j.recovery_checkpoint)?;
                check(&j.target_checkpoint)?;
            }
        }
    }
    for m in manifests {
        if let Some(parent) = m.parent_id {
            check(&parent)?;
        }
        for f in m.files {
            crate::store::verify_blob(project_root, &f.digest, f.size)?;
        }
    }
    let blobs = collect_all_blobs(project_root);

    let mut orphaned_blobs = 0usize;
    let mut deleted_blobs = 0usize;
    let mut reclaimed_bytes = 0u64;

    for (digest, path, size) in blobs {
        if !referenced.contains(&digest) {
            orphaned_blobs += 1;
            if apply {
                fs::remove_file(&path)
                    .map_err(|e| LifelineError::from_io("failed to remove orphaned blob", e))?;
                deleted_blobs += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(size);
            } else {
                reclaimed_bytes = reclaimed_bytes.saturating_add(size);
            }
        }
    }

    Ok(GcReport {
        applied: apply,
        referenced_blobs: referenced.len(),
        orphaned_blobs,
        deleted_blobs,
        reclaimed_bytes,
    })
}
