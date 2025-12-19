//! Storage error types.

use thiserror::Error;

#[derive(Error, Debug)]
pub enum StorageError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("invalid input: {0}")]
    Invalid(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("pool error: {0}")]
    Pool(String),

    #[error("config error: {0}")]
    Config(String),
}

impl StorageError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Database(_) => 500,
            Self::NotFound(_) => 404,
            Self::Invalid(_) => 400,
            Self::Serialization(_) => 500,
            Self::Pool(_) => 503,
            Self::Config(_) => 500,
        }
    }

    /// Machine-readable error code.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Database(_) => "database_error",
            Self::NotFound(_) => "not_found",
            Self::Invalid(_) => "invalid_input",
            Self::Serialization(_) => "serialization_error",
            Self::Pool(_) => "pool_error",
            Self::Config(_) => "config_error",
        }
    }
}
