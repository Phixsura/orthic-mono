//! Storage error types.

use orthic_common::{ErrorCode, OrthicError};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("invalid input: {0}")]
    Invalid(String),

    #[error("invalid operation: {0}")]
    InvalidOperation(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("pool error: {0}")]
    Pool(String),

    #[error("config error: {0}")]
    Config(String),

    #[error("redis error: {0}")]
    Redis(String),
}

impl From<StorageError> for OrthicError {
    fn from(e: StorageError) -> Self {
        let (code, msg) = match &e {
            StorageError::Database(_) => (ErrorCode::DATABASE, e.to_string()),
            StorageError::NotFound(s) => (ErrorCode::NOT_FOUND, s.clone()),
            StorageError::Invalid(s) => (ErrorCode::INVALID_PARAM, s.clone()),
            StorageError::InvalidOperation(s) => (ErrorCode::INVALID_PARAM, s.clone()),
            StorageError::Serialization(_) => (ErrorCode::SERIALIZATION, e.to_string()),
            StorageError::Pool(s) => (ErrorCode::POOL, s.clone()),
            StorageError::Config(s) => (ErrorCode::CONFIG, s.clone()),
            StorageError::Redis(s) => (ErrorCode::CACHE, s.clone()),
        };
        OrthicError::new(code, msg)
    }
}

impl StorageError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Database(_) => 500,
            Self::NotFound(_) => 404,
            Self::Invalid(_) => 400,
            Self::InvalidOperation(_) => 400,
            Self::Serialization(_) => 500,
            Self::Pool(_) => 503,
            Self::Config(_) => 500,
            Self::Redis(_) => 503,
        }
    }

    /// Machine-readable error code.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Database(_) => "database_error",
            Self::NotFound(_) => "not_found",
            Self::Invalid(_) => "invalid_input",
            Self::InvalidOperation(_) => "invalid_operation",
            Self::Serialization(_) => "serialization_error",
            Self::Pool(_) => "pool_error",
            Self::Config(_) => "config_error",
            Self::Redis(_) => "redis_error",
        }
    }
}
