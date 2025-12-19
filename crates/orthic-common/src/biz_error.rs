//! Unified business error handling.
//!
//! This module provides a structured error system for the gateway:
//! - `ErrorCode`: Typed error codes with HTTP status mapping
//! - `BizError`: Business error with code, message, and optional source
//!
//! Error code format: `MMM_EEEE` (7 digits)
//! - MMM (3 digits): Module identifier
//! - EEEE (4 digits): Error code within module
//!
//! Module allocation:
//! - 100-199: Airlock (LLM Gateway)
//!   - 100_xxxx: General/validation errors
//!   - 101_xxxx: Authentication/authorization errors
//!   - 102_xxxx: Compliance/filter errors
//!   - 103_xxxx: Billing/quota errors
//! - 200-299: Helix (Agent Framework) - reserved
//! - 300-399: Nexus (Orchestration) - reserved
//! - 888_xxxx: System/infrastructure errors (shared)

use http::StatusCode;
use serde::Serialize;
use std::error::Error as StdError;
use std::fmt;

/// Structured error code with HTTP status mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorCode(pub i32, pub StatusCode);

impl ErrorCode {
    /// Returns the numeric error code.
    pub fn code(&self) -> i32 {
        self.0
    }

    /// Returns the HTTP status code.
    pub fn status(&self) -> StatusCode {
        self.1
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ============================================================================
// Airlock 100_xxxx: General/validation errors
// ============================================================================

impl ErrorCode {
    /// Invalid parameter or validation failed.
    pub const INVALID_PARAM: ErrorCode = ErrorCode(1000001, StatusCode::BAD_REQUEST);
    /// Resource not found.
    pub const NOT_FOUND: ErrorCode = ErrorCode(1000002, StatusCode::NOT_FOUND);
    /// Invalid request format.
    pub const INVALID_REQUEST: ErrorCode = ErrorCode(1000003, StatusCode::BAD_REQUEST);
    /// Duplicate resource.
    pub const DUPLICATE: ErrorCode = ErrorCode(1000004, StatusCode::CONFLICT);
}

// ============================================================================
// Airlock 101_xxxx: Authentication/authorization errors
// ============================================================================

impl ErrorCode {
    /// Authentication failed - invalid or missing API key.
    pub const UNAUTHORIZED: ErrorCode = ErrorCode(1010001, StatusCode::UNAUTHORIZED);
    /// Permission denied.
    pub const FORBIDDEN: ErrorCode = ErrorCode(1010002, StatusCode::FORBIDDEN);
    /// API key expired.
    pub const KEY_EXPIRED: ErrorCode = ErrorCode(1010003, StatusCode::UNAUTHORIZED);
    /// Endpoint not found or disabled.
    pub const ENDPOINT_NOT_FOUND: ErrorCode = ErrorCode(1010004, StatusCode::NOT_FOUND);
    /// Provider not configured.
    pub const PROVIDER_NOT_FOUND: ErrorCode = ErrorCode(1010005, StatusCode::NOT_FOUND);
    /// Model not supported by endpoint.
    pub const MODEL_NOT_SUPPORTED: ErrorCode = ErrorCode(1010006, StatusCode::BAD_REQUEST);
}

// ============================================================================
// Airlock 102_xxxx: Compliance/filter errors
// ============================================================================

impl ErrorCode {
    /// Request blocked by content filter.
    pub const CONTENT_BLOCKED: ErrorCode = ErrorCode(1020001, StatusCode::FORBIDDEN);
    /// Request blocked by policy.
    pub const POLICY_VIOLATION: ErrorCode = ErrorCode(1020002, StatusCode::FORBIDDEN);
    /// Sensitive content detected.
    pub const SENSITIVE_CONTENT: ErrorCode = ErrorCode(1020003, StatusCode::FORBIDDEN);
}

// ============================================================================
// Airlock 103_xxxx: Billing/quota errors
// ============================================================================

impl ErrorCode {
    /// Rate limit exceeded (RPM/RPD).
    pub const RATE_LIMITED: ErrorCode = ErrorCode(1030001, StatusCode::TOO_MANY_REQUESTS);
    /// Token quota exceeded (TPM/TPD).
    pub const QUOTA_EXCEEDED: ErrorCode = ErrorCode(1030002, StatusCode::TOO_MANY_REQUESTS);
    /// Insufficient credits.
    pub const INSUFFICIENT_CREDITS: ErrorCode = ErrorCode(1030003, StatusCode::PAYMENT_REQUIRED);
    /// Budget exceeded.
    pub const BUDGET_EXCEEDED: ErrorCode = ErrorCode(1030004, StatusCode::PAYMENT_REQUIRED);
}

// ============================================================================
// System 888_xxxx: Infrastructure errors (shared across all modules)
// ============================================================================

impl ErrorCode {
    /// Internal server error.
    pub const INTERNAL: ErrorCode = ErrorCode(8880001, StatusCode::INTERNAL_SERVER_ERROR);
    /// Database error.
    pub const DATABASE: ErrorCode = ErrorCode(8880002, StatusCode::INTERNAL_SERVER_ERROR);
    /// Cache/Redis error.
    pub const CACHE: ErrorCode = ErrorCode(8880003, StatusCode::SERVICE_UNAVAILABLE);
    /// Upstream provider error.
    pub const PROVIDER_ERROR: ErrorCode = ErrorCode(8880004, StatusCode::BAD_GATEWAY);
    /// Provider timeout.
    pub const PROVIDER_TIMEOUT: ErrorCode = ErrorCode(8880005, StatusCode::GATEWAY_TIMEOUT);
    /// Provider rate limited.
    pub const PROVIDER_RATE_LIMITED: ErrorCode = ErrorCode(8880006, StatusCode::TOO_MANY_REQUESTS);
    /// Provider unavailable.
    pub const PROVIDER_UNAVAILABLE: ErrorCode = ErrorCode(8880007, StatusCode::SERVICE_UNAVAILABLE);
    /// Network error.
    pub const NETWORK: ErrorCode = ErrorCode(8880008, StatusCode::BAD_GATEWAY);
    /// Serialization error.
    pub const SERIALIZATION: ErrorCode = ErrorCode(8880009, StatusCode::INTERNAL_SERVER_ERROR);
    /// Configuration error.
    pub const CONFIG: ErrorCode = ErrorCode(8880010, StatusCode::INTERNAL_SERVER_ERROR);
    /// Pipeline execution error.
    pub const PIPELINE: ErrorCode = ErrorCode(8880011, StatusCode::INTERNAL_SERVER_ERROR);
    /// Pool connection error.
    pub const POOL: ErrorCode = ErrorCode(8880012, StatusCode::SERVICE_UNAVAILABLE);
}

/// Business error with structured code, message, and optional source.
///
/// This is the unified error type returned by API handlers.
#[derive(Debug)]
pub struct BizError {
    /// Structured error code.
    pub code: ErrorCode,
    /// Human-readable error message.
    pub message: String,
    /// Optional source error for debugging.
    source: Option<Box<dyn StdError + Send + Sync + 'static>>,
}

impl BizError {
    /// Create a new business error.
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            source: None,
        }
    }

    /// Attach a source error for debugging.
    pub fn with_source<E>(mut self, source: E) -> Self
    where
        E: StdError + Send + Sync + 'static,
    {
        self.source = Some(Box::new(source));
        self
    }

    /// Returns the HTTP status code.
    pub fn status(&self) -> StatusCode {
        self.code.status()
    }

    /// Returns the numeric error code.
    pub fn error_code(&self) -> i32 {
        self.code.code()
    }

    /// Convert to JSON response body.
    pub fn to_json(&self) -> String {
        let response = ErrorResponse {
            error: ErrorDetail {
                code: self.error_code(),
                message: &self.message,
            },
        };
        serde_json::to_string(&response).unwrap_or_else(|_| {
            format!(r#"{{"error":{{"code":{},"message":"{}"}}}}"#, self.error_code(), self.message)
        })
    }

    /// Convert to JSON bytes for HTTP response body.
    pub fn to_json_bytes(&self) -> bytes::Bytes {
        bytes::Bytes::from(self.to_json())
    }
}

/// JSON response structure for API errors.
#[derive(Serialize)]
struct ErrorResponse<'a> {
    error: ErrorDetail<'a>,
}

/// Error detail in JSON response.
#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: i32,
    message: &'a str,
}

impl fmt::Display for BizError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl StdError for BizError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source.as_ref().map(|e| e.as_ref() as &(dyn StdError + 'static))
    }
}

/// Trait for types that can be converted to BizError.
///
/// This is implemented by the `FromBizError` derive macro.
pub trait IntoBizError {
    /// Convert to a BizError.
    fn into_biz_error(self) -> BizError;
}

impl<T: IntoBizError> From<T> for BizError {
    fn from(e: T) -> Self {
        e.into_biz_error()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_code_display() {
        assert_eq!(format!("{}", ErrorCode::UNAUTHORIZED), "1010001");
        assert_eq!(ErrorCode::UNAUTHORIZED.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn test_biz_error_creation() {
        let err = BizError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");
        assert_eq!(err.error_code(), 1010001);
        assert_eq!(err.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(err.message, "Invalid API key");
    }

    #[test]
    fn test_biz_error_with_source() {
        let source = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err = BizError::new(ErrorCode::NOT_FOUND, "Resource not found").with_source(source);
        assert!(err.source().is_some());
    }

    #[test]
    fn test_error_code_segments() {
        // Airlock general (100_xxxx)
        assert!(ErrorCode::INVALID_PARAM.code() >= 1000000 && ErrorCode::INVALID_PARAM.code() < 1010000);
        // Airlock auth (101_xxxx)
        assert!(ErrorCode::UNAUTHORIZED.code() >= 1010000 && ErrorCode::UNAUTHORIZED.code() < 1020000);
        // Airlock compliance (102_xxxx)
        assert!(ErrorCode::CONTENT_BLOCKED.code() >= 1020000 && ErrorCode::CONTENT_BLOCKED.code() < 1030000);
        // Airlock billing (103_xxxx)
        assert!(ErrorCode::RATE_LIMITED.code() >= 1030000 && ErrorCode::RATE_LIMITED.code() < 1040000);
        // System (888_xxxx)
        assert!(ErrorCode::DATABASE.code() >= 8880000 && ErrorCode::DATABASE.code() < 8890000);
    }

    #[test]
    fn test_biz_error_to_json() {
        let err = BizError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");
        let json = err.to_json();
        assert!(json.contains(r#""code":1010001"#));
        assert!(json.contains(r#""message":"Invalid API key""#));
    }
}
