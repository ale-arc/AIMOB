use thiserror::Error;

/// Domain, integrity, storage, and persistence errors returned by `aimob-core`.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Integrity(String),
    #[error("{0}")]
    Storage(String),
    #[error("{0}")]
    Persistence(String),
    /// The run was stopped on request; nothing was written.
    #[error("Execução cancelada; nada foi gravado.")]
    Cancelled,
}

impl CoreError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict(message.into())
    }

    pub fn integrity(message: impl Into<String>) -> Self {
        Self::Integrity(message.into())
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::Storage(message.into())
    }

    pub fn persistence(message: impl Into<String>) -> Self {
        Self::Persistence(message.into())
    }

    /// Stable category name, safe to record where the message (which may echo input) is not.
    pub fn category(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::Integrity(_) => "integrity",
            Self::Storage(_) => "storage",
            Self::Persistence(_) => "persistence",
            Self::Cancelled => "cancelled",
        }
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;

impl From<serde_json::Error> for CoreError {
    fn from(_: serde_json::Error) -> Self {
        Self::invalid("Documento inválido para este comando.")
    }
}

impl From<rusqlite::Error> for CoreError {
    fn from(error: rusqlite::Error) -> Self {
        if matches!(error, rusqlite::Error::QueryReturnedNoRows) {
            return Self::not_found("Registro não encontrado.");
        }
        if let rusqlite::Error::SqliteFailure(sqlite_err, _) = &error
            && sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation
        {
            return Self::conflict("Conflito de integridade ou unicidade no banco local.");
        }
        Self::persistence(format!("Não foi possível persistir a operação local: {error}"))
    }
}

impl From<std::io::Error> for CoreError {
    fn from(error: std::io::Error) -> Self {
        Self::storage(format!("Falha de armazenamento local: {error}"))
    }
}

impl From<aimob_engine::EngineError> for CoreError {
    fn from(error: aimob_engine::EngineError) -> Self {
        if matches!(error, aimob_engine::EngineError::Cancelled) {
            return Self::Cancelled;
        }
        Self::invalid(error.to_string())
    }
}
