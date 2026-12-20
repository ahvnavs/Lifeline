use serde::Serialize;
use std::io;
use thiserror::Error;

/// Deterministic CLI exit codes documented in `docs/product/cli-design.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[repr(i32)]
pub enum ExitCode {
    Success = 0,
    Internal = 1,
    InvalidInput = 2,
    NotInitialized = 3,
    UnsupportedCapability = 4,
    ConfigError = 5,
    StorageError = 6,
    PermissionError = 7,
    IntegrityError = 8,
}

impl ExitCode {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Structured error categories for Lifeline.
#[derive(Debug, Error)]
pub enum LifelineError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Project is not initialized. Run `lifeline init` in the project directory first.")]
    NotInitialized,

    #[error("Unsupported capability: {0}")]
    UnsupportedCapability(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Permission denied: {0}")]
    Permission(String),

    #[error("Integrity error: {0}")]
    Integrity(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl LifelineError {
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::InvalidInput(_) => ExitCode::InvalidInput,
            Self::NotInitialized => ExitCode::NotInitialized,
            Self::UnsupportedCapability(_) => ExitCode::UnsupportedCapability,
            Self::Config(_) => ExitCode::ConfigError,
            Self::Storage(_) => ExitCode::StorageError,
            Self::Permission(_) => ExitCode::PermissionError,
            Self::Integrity(_) => ExitCode::IntegrityError,
            Self::Internal(_) => ExitCode::Internal,
        }
    }

    pub fn category(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalid_input",
            Self::NotInitialized => "not_initialized",
            Self::UnsupportedCapability(_) => "unsupported_capability",
            Self::Config(_) => "config_error",
            Self::Storage(_) => "storage_error",
            Self::Permission(_) => "permission_error",
            Self::Integrity(_) => "integrity_error",
            Self::Internal(_) => "internal_error",
        }
    }

    pub fn from_io(context: &str, err: io::Error) -> Self {
        match err.kind() {
            io::ErrorKind::PermissionDenied => Self::Permission(format!("{context}: {err}")),
            _ => Self::Storage(format!("{context}: {err}")),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct JsonError {
    pub error: JsonErrorBody,
}

#[derive(Debug, Serialize)]
pub struct JsonErrorBody {
    pub category: &'static str,
    pub exit_code: i32,
    pub message: String,
}

impl LifelineError {
    pub fn to_json(&self) -> JsonError {
        JsonError {
            error: JsonErrorBody {
                category: self.category(),
                exit_code: self.exit_code().as_i32(),
                message: self.to_string(),
            },
        }
    }
}
