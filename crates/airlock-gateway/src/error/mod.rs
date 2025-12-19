//! Layered error handling for airlock-gateway.
//!
//! Error architecture:
//! ```text
//! ┌─────────────────────────────────────────┐
//! │  AppError (Application Layer)           │
//! │  - Aggregates Domain + Infra errors     │
//! │  - Maps to HTTP responses               │
//! ├─────────────────────────────────────────┤
//! │  DomainError (Domain Layer)             │
//! │  - Business logic errors                │
//! │  - NotFound, Unauthorized, RateLimited  │
//! ├─────────────────────────────────────────┤
//! │  InfraError (Infrastructure Layer)      │
//! │  - External system errors               │
//! │  - Database, Cache, Provider            │
//! └─────────────────────────────────────────┘
//! ```

mod domain;
mod infra;

pub use domain::DomainError;
pub use infra::InfraError;

use airlock_core::HookError;
use orthic_pipeline::StepError;
use thiserror::Error;

/// Application-level error aggregating domain and infrastructure errors.
///
/// This is the top-level error type used in API handlers.
#[derive(Debug, Error)]
pub enum AppError {
    /// Business logic error.
    #[error(transparent)]
    Domain(#[from] DomainError),

    /// Infrastructure error.
    #[error(transparent)]
    Infra(#[from] InfraError),

    /// Pipeline step error.
    #[error("pipeline: {0}")]
    Pipeline(#[from] StepError),

    /// Internal/unexpected error.
    #[error("internal: {0}")]
    Internal(String),
}

impl AppError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Domain(e) => e.status_code(),
            Self::Infra(e) => e.status_code(),
            Self::Pipeline(e) => e.status,
            Self::Internal(_) => 500,
        }
    }

    /// Machine-readable error code for API responses.
    pub fn error_code(&self) -> &str {
        match self {
            Self::Domain(e) => e.error_code(),
            Self::Infra(e) => e.error_code(),
            Self::Pipeline(e) => &e.code,
            Self::Internal(_) => "internal_error",
        }
    }

    /// Convert to HookError for use in hooks.
    pub fn into_hook_error(self) -> HookError {
        HookError::new(self.error_code(), self.to_string(), self.status_code())
    }
}

/// Convenience conversion from AppError to HookError.
impl From<AppError> for HookError {
    fn from(e: AppError) -> Self {
        e.into_hook_error()
    }
}
