use crate::error::LifelineError;
use crate::fs_safety::read_regular_file_limited;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CONFIG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CONFIG_FILE_BYTES: u64 = 1024 * 1024; // 1 MiB
pub const MAX_EXCLUSION_PATTERNS: usize = 512;
pub const MAX_EXCLUSION_PATTERN_LEN: usize = 512;

/// Versioned, strictly validated Lifeline configuration (`config.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    #[serde(default)]
    pub exclusions: ExclusionsConfig,
    #[serde(default)]
    pub storage: StorageConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionsConfig {
    pub patterns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageConfig {
    pub max_file_size_bytes: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            exclusions: ExclusionsConfig::default(),
            storage: StorageConfig::default(),
        }
    }
}

impl Default for ExclusionsConfig {
    fn default() -> Self {
        Self {
            patterns: vec![
                ".lifeline/".to_string(),
                ".git/".to_string(),
                "node_modules/".to_string(),
                "target/".to_string(),
                ".env".to_string(),
                ".env.*".to_string(),
                "*.pem".to_string(),
                "*.key".to_string(),
            ],
        }
    }
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            // 50 MiB default per-file cap (used starting in Milestone 2).
            max_file_size_bytes: 50 * 1024 * 1024,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<(), LifelineError> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(LifelineError::Config(format!(
                "unsupported config schema_version {} (supported: {})",
                self.schema_version, CONFIG_SCHEMA_VERSION
            )));
        }
        if self.storage.max_file_size_bytes == 0 {
            return Err(LifelineError::Config(
                "storage.max_file_size_bytes must be greater than 0".to_string(),
            ));
        }
        if self.exclusions.patterns.len() > MAX_EXCLUSION_PATTERNS {
            return Err(LifelineError::Config(format!(
                "exclusions.patterns exceeds maximum count of {MAX_EXCLUSION_PATTERNS}"
            )));
        }
        for pattern in &self.exclusions.patterns {
            if pattern.is_empty() {
                return Err(LifelineError::Config(
                    "exclusions.patterns must not contain empty strings".to_string(),
                ));
            }
            if pattern.len() > MAX_EXCLUSION_PATTERN_LEN {
                return Err(LifelineError::Config(format!(
                    "exclusion pattern exceeds maximum length of {MAX_EXCLUSION_PATTERN_LEN} bytes"
                )));
            }
        }
        Ok(())
    }

    pub fn load_from_path(path: &Path) -> Result<Self, LifelineError> {
        let raw = read_regular_file_limited(path, "config.toml", MAX_CONFIG_FILE_BYTES)?;
        let cfg: Self = toml::from_str(&raw)
            .map_err(|e| LifelineError::Config(format!("invalid config.toml: {e}")))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_toml_string(&self) -> Result<String, LifelineError> {
        toml::to_string_pretty(self)
            .map_err(|e| LifelineError::Internal(format!("failed to serialize config: {e}")))
    }
}
