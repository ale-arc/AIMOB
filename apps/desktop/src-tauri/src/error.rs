use aimob_core::CoreError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Machine-readable error categories returned by desktop IPC commands.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Invalid,
    NotFound,
    Conflict,
    Integrity,
    Storage,
    Persistence,
    Io,
    Internal,
    /// The professional stopped the run; nothing was written.
    Cancelled,
}

impl ErrorCode {
    /// Wire name of the category, as serialized across IPC and recorded in the diagnostic log.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::Integrity => "integrity",
            Self::Storage => "storage",
            Self::Persistence => "persistence",
            Self::Io => "io",
            Self::Internal => "internal",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Serializable error payload returned across the Tauri IPC boundary.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopError {
    pub code: ErrorCode,
    pub message: String,
}

/// Convenience result alias for desktop state and command operations.
pub type DesktopResult<T> = std::result::Result<T, DesktopError>;

impl DesktopError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Invalid, message: message.into() }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::NotFound, message: message.into() }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Conflict, message: message.into() }
    }

    pub fn integrity(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Integrity, message: message.into() }
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Storage, message: message.into() }
    }

    pub fn persistence(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Persistence, message: message.into() }
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Io, message: message.into() }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self { code: ErrorCode::Internal, message: message.into() }
    }
}

impl fmt::Display for DesktopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DesktopError {}

impl From<CoreError> for DesktopError {
    fn from(error: CoreError) -> Self {
        let message = error.to_string();
        let code = match error {
            CoreError::Invalid(_) => ErrorCode::Invalid,
            CoreError::NotFound(_) => ErrorCode::NotFound,
            CoreError::Conflict(_) => ErrorCode::Conflict,
            CoreError::Integrity(_) => ErrorCode::Integrity,
            CoreError::Storage(_) => ErrorCode::Storage,
            CoreError::Persistence(_) => ErrorCode::Persistence,
            CoreError::Cancelled => ErrorCode::Cancelled,
        };
        Self { code, message }
    }
}

impl From<std::io::Error> for DesktopError {
    fn from(error: std::io::Error) -> Self {
        Self::io(format!("Falha de acesso ao sistema de arquivos local: {error}"))
    }
}
