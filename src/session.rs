use crate::config::Config;
use crate::error::LifelineError;
use crate::fs_safety::{inspect_entry, replace_file_atomic, EntryKind};
use crate::project::load_state;
use crate::snapshot::{
    create_checkpoint, diff_manifests, resolve_checkpoint, verify_checkpoint, DiffKind,
};
use crate::store::store_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const SESSION_SCHEMA_VERSION: u32 = 1;
pub const SESSIONS_DIR: &str = "sessions";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Preparing,
    Running,
    Completed,
    Failed,
    CaptureFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub schema_version: u32,
    pub id: String,
    pub project_id: String,
    pub executable: String,
    pub label: String,
    pub started_at_unix: u64,
    pub ended_at_unix: Option<u64>,
    pub duration_ms: u64,
    pub initial_checkpoint: String,
    pub final_checkpoint: Option<String>,
    pub exit_code: Option<i32>,
    pub status: SessionStatus,
    pub files_added: usize,
    pub files_modified: usize,
    pub files_deleted: usize,
    pub protection: String,
    #[serde(default)]
    pub error: Option<String>,
}

pub fn sessions_dir(project_root: &Path) -> PathBuf {
    store_dir(project_root).join(SESSIONS_DIR)
}

fn write_session(project_root: &Path, record: &SessionRecord) -> Result<(), LifelineError> {
    crate::store::check_layout(project_root)?;
    let dir = sessions_dir(project_root);
    fs::create_dir_all(&dir)
        .map_err(|e| LifelineError::from_io("failed to create sessions dir", e))?;
    let target = dir.join(format!("{}.json", record.id));
    let json = serde_json::to_string_pretty(record)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize session: {e}")))?;
    replace_file_atomic(&dir, &target, "session", json.as_bytes(), false)
}

/// Runs `executable` with `args` directly (no shell) wrapped by mandatory
/// pre- and post-session checkpoints. Does NOT persist command arguments or
/// environment variables.
pub fn run_command_session(
    project_root: &Path,
    cfg: &Config,
    executable: &str,
    args: &[String],
    quiet: bool,
) -> Result<SessionRecord, LifelineError> {
    let state = load_state(&project_root.join(".lifeline/state.json"))?;
    let exec_name = Path::new(executable)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(executable)
        .to_string();

    if !quiet {
        eprintln!("Lifeline is preparing a recovery point...");
    }

    // 1. Mandatory pre-session checkpoint.
    let start_label = format!("session-start: {exec_name}");
    let initial = create_checkpoint(project_root, cfg, &start_label)?;
    let _ = verify_checkpoint(project_root, &initial.id)?;

    let started_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let id = format!("sess_{started_at_unix}_{nanos:x}");

    let mut record = SessionRecord {
        schema_version: SESSION_SCHEMA_VERSION,
        id,
        project_id: state.project_id,
        executable: exec_name.clone(),
        label: format!("{exec_name} session"),
        started_at_unix,
        ended_at_unix: None,
        duration_ms: 0,
        initial_checkpoint: initial.id.clone(),
        final_checkpoint: None,
        exit_code: None,
        status: SessionStatus::Running,
        files_added: 0,
        files_modified: 0,
        files_deleted: 0,
        protection: "none (Milestone 3 session wrapper is not an OS sandbox)".to_string(),
        error: None,
    };
    write_session(project_root, &record)?;

    if !quiet {
        eprintln!(
            "[OK] Starting checkpoint saved: {}\n     Security isolation: Not enabled\n     Launching {exec_name}...",
            initial.id
        );
    }

    // 2. Execute child process directly (no shell, inherited streams).
    let timer = Instant::now();
    let spawn_res = Command::new(executable)
        .args(args)
        .current_dir(project_root)
        .stdin(Stdio::inherit())
        .stdout(if quiet {
            Stdio::null()
        } else {
            Stdio::inherit()
        })
        .stderr(Stdio::inherit())
        .status();
    let duration_ms = timer.elapsed().as_millis() as u64;
    let ended_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    record.ended_at_unix = Some(ended_at_unix);
    record.duration_ms = duration_ms;

    match spawn_res {
        Ok(status) => {
            record.exit_code = status.code();
            #[cfg(unix)]
            if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
                record.exit_code = Some(128 + signal);
            }
            // 3. Always attempt final checkpoint even if child failed.
            let end_label = format!("session-end: {exec_name}");
            match create_checkpoint(project_root, cfg, &end_label) {
                Ok(final_cp) => {
                    let report = diff_manifests(&initial, &final_cp);
                    for e in &report.entries {
                        match e.kind {
                            DiffKind::Added => record.files_added += 1,
                            DiffKind::Modified => record.files_modified += 1,
                            DiffKind::Deleted => record.files_deleted += 1,
                            _ => {}
                        }
                    }
                    record.final_checkpoint = Some(final_cp.id);
                    record.status = if status.success() {
                        SessionStatus::Completed
                    } else {
                        SessionStatus::Failed
                    };
                }
                Err(err) => {
                    record.status = SessionStatus::CaptureFailed;
                    record.error = Some(err.to_string());
                }
            }
            write_session(project_root, &record)?;
            Ok(record)
        }
        Err(err) => {
            record.status = SessionStatus::Failed;
            record.error = Some(format!("failed to launch '{executable}': {err}"));
            write_session(project_root, &record)?;
            Err(LifelineError::from_io(
                &format!("failed to launch '{executable}'"),
                err,
            ))
        }
    }
}

pub fn list_sessions(project_root: &Path) -> Result<Vec<SessionRecord>, LifelineError> {
    crate::store::check_layout(project_root)?;
    let dir = sessions_dir(project_root);
    if inspect_entry(&dir)? != EntryKind::Directory {
        return Ok(Vec::new());
    }
    let mut records = Vec::new();
    for entry in
        fs::read_dir(&dir).map_err(|e| LifelineError::from_io("failed to read sessions dir", e))?
    {
        let entry = entry.map_err(|e| LifelineError::from_io("enumerate directory", e))?;
        if entry.path().extension().and_then(|s| s.to_str()) == Some("json") {
            let raw =
                crate::fs_safety::read_regular_file_limited(&entry.path(), "metadata", 16 << 20)?;
            let r: SessionRecord = serde_json::from_str(&raw)
                .map_err(|e| LifelineError::Integrity(format!("corrupt session record: {e}")))?;
            records.push(r);
        }
    }
    records.sort_by_key(|r| (r.started_at_unix, r.id.clone()));
    Ok(records)
}

pub fn resolve_session(project_root: &Path, query: &str) -> Result<SessionRecord, LifelineError> {
    let all = list_sessions(project_root)?;
    let matches: Vec<_> = all
        .into_iter()
        .filter(|s| s.id == query || s.id.starts_with(query))
        .collect();
    match matches.len() {
        0 => Err(LifelineError::InvalidInput(format!(
            "no session found matching '{query}'"
        ))),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Err(LifelineError::InvalidInput(format!(
            "ambiguous session prefix '{query}'"
        ))),
    }
}

pub fn session_checkpoint_exists(project_root: &Path, id: &str) -> bool {
    resolve_checkpoint(project_root, id).is_ok()
}
