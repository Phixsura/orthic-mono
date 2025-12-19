//! Infrastructure layer errors - external system failures.
//!
//! These errors represent failures in external systems (database, cache, providers).

use airlock_providers::ProviderError;
use orthic_storage::StorageError;
use thiserror::Error;

/// Infrastructure errors for external system failures.
#[derive(Debug, Error)]
pub enum InfraError {
    /// Database operation failed.
    #[error("database error: {0}")]
    Database(#[from] StorageError),

    /// Redis/cache operation failed.
    #[error("cache error: {0}")]
    Cache(String),

    /// Upstream provider failed.
    #[error("provider error: {0}")]
    Provider(#[from] ProviderError),

    /// Network/connection error.
    #[error("network error: {0}")]
    Network(String),
}

impl InfraError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Database(e) => match e {
                StorageError::NotFound(_) => 404,
                StorageError::Invalid(_) => 400,
                _ => 500,
            },
            Self::Cache(_) => 503,
            Self::Provider(e) => e.status_code(),
            Self::Network(_) => 502,
        }
    }

    /// Machine-readable error code.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::Database(e) => match e {
                StorageError::NotFound(_) => "not_found",
                StorageError::Invalid(_) => "invalid_input",
                _ => "database_error",
            },
            Self::Cache(_) => "cache_error",
            Self::Provider(e) => e.error_code(),
            Self::Network(_) => "network_error",
        }
    }
}

impl From<redis::RedisError> for InfraError {
    fn from(e: redis::RedisError) -> Self {
        Self::Cache(e.to_string())
    }
}
