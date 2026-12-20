use crate::capabilities::{probe_all, CapabilityInfo};
use crate::config::Config;
use crate::error::LifelineError;
use crate::fs_safety::{
    ensure_real_dir, inspect_entry, read_regular_file_limited, require_real_dir,
    write_new_file_atomic, EntryKind,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const LIFELINE_DIR: &str = ".lifeline";
pub const CONFIG_FILE: &str = "config.toml";
pub const STATE_FILE: &str = "state.json";
pub const STORE_DIR: &str = "store";
pub const STATE_SCHEMA_VERSION: u32 = 1;
pub const MAX_STATE_FILE_BYTES: u64 = 1024 * 1024; // 1 MiB

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectState {
    pub schema_version: u32,
    pub project_id: String,
    pub created_at_unix: u64,
    pub checkpoint_count: u64,
    pub session_count: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct InitResult {
    pub project_root: PathBuf,
    pub lifeline_dir: PathBuf,
    pub already_initialized: bool,
    pub schema_version: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusReport {
    pub initialized: bool,
    pub project_root: PathBuf,
    pub schema_version: Option<u32>,
    pub project_id: Option<String>,
    pub storage_ready: bool,
    pub checkpoint_count: u64,
    pub session_count: u64,
    pub exclusion_count: Option<usize>,
    pub isolation: Vec<CapabilityInfo>,
}

/// Walks upward from `start` looking for an existing `.lifeline` entry.
/// Does NOT follow symlinks: a symlinked `.lifeline` is still returned so callers
/// reject it loudly instead of silently skipping over it.
pub fn discover_project_root(start: &Path) -> Option<PathBuf> {
    let mut current = start;
    loop {
        let candidate = current.join(LIFELINE_DIR);
        match inspect_entry(&candidate) {
            Ok(EntryKind::Missing) => {}
            Ok(_) => return Some(current.to_path_buf()),
            Err(_) => return Some(current.to_path_buf()),
        }
        current = current.parent()?;
    }
}

fn generate_project_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("proj_{now:x}_{pid:x}")
}

fn set_dir_permissions(path: &Path) -> Result<(), LifelineError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Double-check `path` is a real directory before modifying permissions.
        require_real_dir(path, ".lifeline")?;
        let perms = fs::Permissions::from_mode(0o700);
        fs::set_permissions(path, perms)
            .map_err(|e| LifelineError::from_io("failed to set .lifeline permissions", e))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

/// Safely and idempotently initializes `.lifeline/` in `target_dir`.
///
/// Rejects symlinks (including dangling ones) and unexpected object types at
/// `.lifeline`, `store`, `config.toml`, and `state.json`. Never modifies Git
/// config, Git history, or unrelated files.
pub fn init_project(target_dir: &Path) -> Result<InitResult, LifelineError> {
    let lifeline_dir = target_dir.join(LIFELINE_DIR);
    let config_path = lifeline_dir.join(CONFIG_FILE);
    let state_path = lifeline_dir.join(STATE_FILE);
    let store_dir = lifeline_dir.join(STORE_DIR);

    // 1. Ensure `.lifeline` is a real directory (never follow symlinks).
    let created_dir = ensure_real_dir(&lifeline_dir, ".lifeline")?;
    if created_dir {
        set_dir_permissions(&lifeline_dir)?;
    }

    // 2. Ensure `.lifeline/store` is a real directory (never follow symlinks).
    let _ = ensure_real_dir(&store_dir, ".lifeline/store")?;

    let config_existed = match inspect_entry(&config_path)? {
        EntryKind::File => true,
        EntryKind::Missing => false,
        EntryKind::Symlink => {
            return Err(LifelineError::Integrity(format!(
                "refusing to follow symbolic link at config.toml ({})",
                config_path.display()
            )));
        }
        EntryKind::Directory => {
            return Err(LifelineError::Storage(format!(
                "config.toml path is a directory ({})",
                config_path.display()
            )));
        }
        EntryKind::Other => {
            return Err(LifelineError::Integrity(format!(
                "config.toml path has an unsupported filesystem object type ({})",
                config_path.display()
            )));
        }
    };

    let state_existed = match inspect_entry(&state_path)? {
        EntryKind::File => true,
        EntryKind::Missing => false,
        EntryKind::Symlink => {
            return Err(LifelineError::Integrity(format!(
                "refusing to follow symbolic link at state.json ({})",
                state_path.display()
            )));
        }
        EntryKind::Directory => {
            return Err(LifelineError::Storage(format!(
                "state.json path is a directory ({})",
                state_path.display()
            )));
        }
        EntryKind::Other => {
            return Err(LifelineError::Integrity(format!(
                "state.json path has an unsupported filesystem object type ({})",
                state_path.display()
            )));
        }
    };

    let already_initialized = config_existed && state_existed;

    // 3. Publish config.toml atomically if missing; validate without overwriting if present.
    if !config_existed {
        let content = Config::default().to_toml_string()?;
        let _ = write_new_file_atomic(
            &lifeline_dir,
            &config_path,
            "config.toml",
            content.as_bytes(),
        )?;
    }
    let _ = Config::load_from_path(&config_path)?;

    // 4. Publish state.json atomically if missing; validate without overwriting if present.
    if !state_existed {
        let created_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let state = ProjectState {
            schema_version: STATE_SCHEMA_VERSION,
            project_id: generate_project_id(),
            created_at_unix,
            checkpoint_count: 0,
            session_count: 0,
        };
        let content = serde_json::to_string_pretty(&state)
            .map_err(|e| LifelineError::Internal(format!("failed to serialize state: {e}")))?;
        let _ =
            write_new_file_atomic(&lifeline_dir, &state_path, "state.json", content.as_bytes())?;
    }
    let _ = load_state(&state_path)?;

    Ok(InitResult {
        project_root: target_dir.to_path_buf(),
        lifeline_dir,
        already_initialized,
        schema_version: STATE_SCHEMA_VERSION,
    })
}

pub fn load_state(path: &Path) -> Result<ProjectState, LifelineError> {
    let raw = read_regular_file_limited(path, "state.json", MAX_STATE_FILE_BYTES)?;
    let state: ProjectState = serde_json::from_str(&raw)
        .map_err(|e| LifelineError::Integrity(format!("corrupt state.json: {e}")))?;
    if state.schema_version != STATE_SCHEMA_VERSION {
        return Err(LifelineError::Config(format!(
            "unsupported state schema_version {} (supported: {})",
            state.schema_version, STATE_SCHEMA_VERSION
        )));
    }
    Ok(state)
}

pub fn load_status(start_dir: &Path) -> Result<StatusReport, LifelineError> {
    let caps = probe_all();
    let Some(root) = discover_project_root(start_dir) else {
        return Ok(StatusReport {
            initialized: false,
            project_root: start_dir.to_path_buf(),
            schema_version: None,
            project_id: None,
            storage_ready: false,
            checkpoint_count: 0,
            session_count: 0,
            exclusion_count: None,
            isolation: caps.isolation,
        });
    };

    let lifeline_dir = root.join(LIFELINE_DIR);
    require_real_dir(&lifeline_dir, ".lifeline")?;

    let config_path = lifeline_dir.join(CONFIG_FILE);
    let state_path = lifeline_dir.join(STATE_FILE);
    let store_dir = lifeline_dir.join(STORE_DIR);

    let cfg = Config::load_from_path(&config_path)?;
    let state = load_state(&state_path)?;
    require_real_dir(&store_dir, ".lifeline/store")?;

    Ok(StatusReport {
        initialized: true,
        project_root: root.clone(),
        schema_version: Some(state.schema_version),
        project_id: Some(state.project_id),
        storage_ready: true,

        checkpoint_count: crate::snapshot::list_checkpoints(&root)?.len() as u64,
        session_count: crate::session::list_sessions(&root)?.len() as u64,
        exclusion_count: Some(cfg.exclusions.patterns.len()),
        isolation: caps.isolation,
    })
}
