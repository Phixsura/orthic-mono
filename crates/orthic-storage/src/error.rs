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

    #[error("conflict: {0}")]
    Conflict(String),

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
            StorageError::Conflict(s) => (ErrorCode::DUPLICATE, s.clone()),
            StorageError::Serialization(_) => (ErrorCode::SERIALIZATION, e.to_string()),
            StorageError::Pool(s) => (ErrorCode::POOL, s.clone()),
            StorageError::Config(s) => (ErrorCode::CONFIG, s.clone()),
            StorageError::Redis(s) => (ErrorCode::CACHE, s.clone()),
        };
        OrthicError::new(code, msg)
    }
}

// Note: HTTP status codes and error codes are derived from OrthicError
// via `From<StorageError> for OrthicError` conversion.
