use crate::error::LifelineError;
use crate::fs_safety::{inspect_entry, read_regular_file_limited, EntryKind};
use crate::store::sha256_bytes;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const POLICY_SCHEMA_VERSION: u32 = 1;
pub const POLICY_FILE: &str = "policy.toml";
pub const MAX_POLICY_FILE_BYTES: u64 = 256 * 1024; // 256 KiB

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Profile {
    RecoveryOnly,
    Guarded,
    Offline,
    ReadOnly,
}

impl Profile {
    pub fn parse(s: &str) -> Result<Self, LifelineError> {
        match s {
            "recovery-only" => Ok(Self::RecoveryOnly),
            "guarded" => Ok(Self::Guarded),
            "offline" => Ok(Self::Offline),
            "read-only" => Ok(Self::ReadOnly),
            other => Err(LifelineError::Config(format!(
                "unknown security profile '{other}' (expected: recovery-only, guarded, offline, read-only)"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::RecoveryOnly => "recovery-only",
            Self::Guarded => "guarded",
            Self::Offline => "offline",
            Self::ReadOnly => "read-only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkMode {
    Allowed,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecurityPolicy {
    pub schema_version: u32,
    pub profile: Profile,
    pub network: NetworkMode,
    pub project_write: bool,
    pub protect_lifeline_dir: bool,
    pub require_enforcement: bool,
}

impl SecurityPolicy {
    pub fn from_profile(profile: Profile) -> Self {
        match profile {
            Profile::RecoveryOnly => Self {
                schema_version: POLICY_SCHEMA_VERSION,
                profile,
                network: NetworkMode::Allowed,
                project_write: true,
                protect_lifeline_dir: false,
                require_enforcement: false,
            },
            Profile::Guarded => Self {
                schema_version: POLICY_SCHEMA_VERSION,
                profile,
                network: NetworkMode::Allowed,
                project_write: true,
                protect_lifeline_dir: true,
                require_enforcement: true,
            },
            Profile::Offline => Self {
                schema_version: POLICY_SCHEMA_VERSION,
                profile,
                network: NetworkMode::Denied,
                project_write: true,
                protect_lifeline_dir: true,
                require_enforcement: true,
            },
            Profile::ReadOnly => Self {
                schema_version: POLICY_SCHEMA_VERSION,
                profile,
                network: NetworkMode::Allowed,
                project_write: false,
                protect_lifeline_dir: true,
                require_enforcement: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), LifelineError> {
        if self.schema_version != POLICY_SCHEMA_VERSION {
            return Err(LifelineError::Config(format!(
                "unsupported policy schema_version {} (supported: {})",
                self.schema_version, POLICY_SCHEMA_VERSION
            )));
        }
        if self.profile != Profile::RecoveryOnly && !self.protect_lifeline_dir {
            return Err(LifelineError::Config(
                "enforced profiles must keep protect_lifeline_dir = true".to_string(),
            ));
        }
        if self.profile == Profile::ReadOnly && self.project_write {
            return Err(LifelineError::Config(
                "read-only profile cannot set project_write = true".to_string(),
            ));
        }
        if self.profile == Profile::Offline && self.network == NetworkMode::Allowed {
            return Err(LifelineError::Config(
                "offline profile cannot set network = 'allowed'".to_string(),
            ));
        }
        if *self != Self::from_profile(self.profile) {
            return Err(LifelineError::Config(
                "policy must match a built-in profile".into(),
            ));
        }
        Ok(())
    }

    pub fn digest(&self) -> String {
        let canonical = serde_json::to_string(self).unwrap_or_default();
        sha256_bytes(canonical.as_bytes())
    }

    pub fn explain(&self) -> String {
        format!(
            "Requested policy (OS enforcement inactive)\nProfile:              {}\nPolicy digest:        {}\nProject writes:       {}\nLifeline dir protect: {}\nNetwork:              {}\nRequire enforcement:  {}",
            self.profile.as_str(),
            &self.digest()[..12],
            if self.project_write { "allowed" } else { "denied" },
            if self.protect_lifeline_dir { "protected" } else { "not enforced" },
            match self.network {
                NetworkMode::Allowed => "allowed",
                NetworkMode::Denied => "denied",
            },
            self.require_enforcement
        )
    }
}

pub fn load_project_policy(project_root: &Path) -> Result<Option<SecurityPolicy>, LifelineError> {
    let path = project_root.join(".lifeline").join(POLICY_FILE);
    if inspect_entry(&path)? == EntryKind::Missing {
        return Ok(None);
    }
    let raw = read_regular_file_limited(&path, POLICY_FILE, MAX_POLICY_FILE_BYTES)?;
    let policy: SecurityPolicy = toml::from_str(&raw)
        .map_err(|e| LifelineError::Config(format!("invalid policy.toml: {e}")))?;
    policy.validate()?;
    Ok(Some(policy))
}

pub fn resolve_policy(
    project_root: &Path,
    profile_override: Option<&str>,
) -> Result<SecurityPolicy, LifelineError> {
    if let Some(name) = profile_override {
        let p = SecurityPolicy::from_profile(Profile::parse(name)?);
        p.validate()?;
        return Ok(p);
    }
    if let Some(proj) = load_project_policy(project_root)? {
        return Ok(proj);
    }
    Ok(SecurityPolicy::from_profile(Profile::RecoveryOnly))
}

pub fn all_profiles() -> Vec<SecurityPolicy> {
    vec![
        SecurityPolicy::from_profile(Profile::RecoveryOnly),
        SecurityPolicy::from_profile(Profile::Guarded),
        SecurityPolicy::from_profile(Profile::Offline),
        SecurityPolicy::from_profile(Profile::ReadOnly),
    ]
}
