use crate::error::LifelineError;
use crate::fs_safety::{inspect_entry, EntryKind};
use crate::fs_safety::{read_regular_file_limited, replace_file_atomic};
use crate::policy::SecurityPolicy;
use crate::store::store_dir;
use serde::{Deserialize, Serialize};

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const AUDIT_FILE: &str = "audit.jsonl";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub timestamp_unix: u64,
    pub event: String,
    pub profile: String,
    pub policy_digest: String,
    pub backend: String,
    pub enforced: bool,
    pub detail: String,
}

pub fn audit_path(project_root: &Path) -> PathBuf {
    store_dir(project_root).join(AUDIT_FILE)
}

pub fn append_audit_event(
    project_root: &Path,
    event: &str,
    policy: &SecurityPolicy,
    backend: &str,
    enforced: bool,
    detail: &str,
) -> Result<(), LifelineError> {
    let dir = store_dir(project_root);
    let _guard = crate::store::writer_lock(project_root, "audit.lock")?;
    let path = audit_path(project_root);
    let rec = AuditEvent {
        timestamp_unix: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        event: event.to_string(),
        profile: policy.profile.as_str().to_string(),
        policy_digest: policy.digest(),
        backend: backend.to_string(),
        enforced,
        detail: detail.to_string(),
    };
    let line = serde_json::to_string(&rec)
        .map_err(|e| LifelineError::Internal(format!("failed to serialize audit event: {e}")))?;
    let mut data = if inspect_entry(&path)? == EntryKind::Missing {
        String::new()
    } else {
        read_regular_file_limited(&path, "audit", 16 << 20)?
    };
    data.push_str(&line);
    data.push('\n');
    replace_file_atomic(&dir, &path, "audit", data.as_bytes(), false)
}

pub fn read_audit_events(project_root: &Path) -> Result<Vec<AuditEvent>, LifelineError> {
    let path = audit_path(project_root);
    if inspect_entry(&path)? == EntryKind::Missing {
        return Ok(Vec::new());
    }
    let raw = read_regular_file_limited(&path, "audit", 16 << 20)?;
    let mut events = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let rec: AuditEvent = serde_json::from_str(line)
            .map_err(|e| LifelineError::Integrity(format!("corrupt audit event: {e}")))?;
        events.push(rec);
    }
    Ok(events)
}

/// Fail-closed enforcement gate.
///
/// Honest contract: if `policy.require_enforcement` is `true`, Lifeline refuses
/// to launch the command unrestricted unless a genuinely enforced OS backend is
/// available and active on the current host.
pub fn enforce_or_fail_closed(
    project_root: &Path,
    policy: &SecurityPolicy,
) -> Result<(), LifelineError> {
    let _ = append_audit_event(
        project_root,
        "POLICY_RESOLVED",
        policy,
        "none",
        false,
        &format!("profile={}", policy.profile.as_str()),
    );

    if !policy.require_enforcement {
        return Ok(());
    }

    let msg = format!(
        "Protection could not be established for profile '{}'. No verified OS isolation backend is active on this host. Your command was NOT executed.",
        policy.profile.as_str()
    );
    let _ = append_audit_event(
        project_root,
        "ENFORCEMENT_FAILED",
        policy,
        "none",
        false,
        &msg,
    );
    Err(LifelineError::UnsupportedCapability(msg))
}
