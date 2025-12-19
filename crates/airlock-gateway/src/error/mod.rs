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
use orthic_common::{BizError, ErrorCode, IntoBizError};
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

    /// Numeric error code for API responses.
    pub fn error_code(&self) -> i32 {
        match self {
            Self::Domain(e) => e.clone().into_biz_error().error_code(),
            Self::Infra(e) => e.biz_error_code(),
            Self::Pipeline(_) => ErrorCode::PIPELINE.code(),
            Self::Internal(_) => ErrorCode::INTERNAL.code(),
        }
    }

    /// Convert to BizError.
    pub fn into_biz_error(self) -> BizError {
        match self {
            Self::Domain(e) => e.into_biz_error(),
            Self::Infra(e) => e.into_biz_error(),
            Self::Pipeline(e) => BizError::new(ErrorCode::PIPELINE, e.to_string()),
            Self::Internal(msg) => BizError::new(ErrorCode::INTERNAL, msg),
        }
    }

    /// Convert to HookError for use in hooks.
    pub fn into_hook_error(self) -> HookError {
        let biz = self.into_biz_error();
        let code = biz.error_code();
        let status = biz.status().as_u16();
        HookError::with_code(code, biz.message, status)
    }
}

/// Convenience conversion from AppError to HookError.
impl From<AppError> for HookError {
    fn from(e: AppError) -> Self {
        e.into_hook_error()
    }
}
