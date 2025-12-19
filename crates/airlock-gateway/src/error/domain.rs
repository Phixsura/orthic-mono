//! Domain layer errors - business logic failures.
//!
//! These errors represent business rule violations, not infrastructure issues.

use orthic_common::{ErrorCode, FromBizError};
use thiserror::Error;

/// Domain errors for business logic failures.
#[derive(Debug, Clone, Error, FromBizError)]
pub enum DomainError {
    /// Entity not found (API key, endpoint, provider, etc.)
    #[error("not found: {0}")]
    #[biz_error(code = "ErrorCode::NOT_FOUND")]
    NotFound(String),

    /// Validation failed (invalid input, malformed request)
    #[error("validation failed: {0}")]
    #[biz_error(code = "ErrorCode::INVALID_PARAM")]
    ValidationFailed(String),

    /// Authentication failed (invalid API key)
    #[error("unauthorized: {0}")]
    #[biz_error(code = "ErrorCode::UNAUTHORIZED")]
    Unauthorized(String),

    /// Authorization failed (no permission)
    #[error("forbidden: {0}")]
    #[biz_error(code = "ErrorCode::FORBIDDEN")]
    Forbidden(String),

    /// Rate limit exceeded (RPM, TPM, etc.)
    #[error("rate limited: {0}")]
    #[biz_error(code = "ErrorCode::RATE_LIMITED")]
    RateLimited(String),

    /// Insufficient credits for operation
    #[error("insufficient credits")]
    #[biz_error(code = "ErrorCode::INSUFFICIENT_CREDITS", message = "Insufficient credits for this operation")]
    InsufficientCredits,

    /// Content blocked by filter (PII, injection, sensitive words)
    #[error("content blocked: {0}")]
    #[biz_error(code = "ErrorCode::CONTENT_BLOCKED")]
    ContentBlocked(String),
}

impl DomainError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::NotFound(_) => 404,
            Self::ValidationFailed(_) => 400,
            Self::Unauthorized(_) => 401,
            Self::Forbidden(_) => 403,
            Self::RateLimited(_) => 429,
            Self::InsufficientCredits => 402,
            Self::ContentBlocked(_) => 400,
        }
    }

    /// Machine-readable error code.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::ValidationFailed(_) => "validation_failed",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::RateLimited(_) => "rate_limited",
            Self::InsufficientCredits => "insufficient_credits",
            Self::ContentBlocked(_) => "content_blocked",
        }
    }
}
