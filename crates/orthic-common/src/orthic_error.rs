//! Unified error handling for Orthic.
//!
//! This module provides a structured error system:
//! - `ErrorCode`: Typed error codes with HTTP status mapping
//! - `OrthicError`: Unified error type for all business and infrastructure errors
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
//! - 900-999: Orthic Common Components
//!   - 900_xxxx: Settings errors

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

/// Trait for converting error types to OrthicError.
pub trait IntoOrthicError {
    fn into_orthic_error(self) -> OrthicError;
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
// Settings 900_xxxx: Configuration management errors
// ============================================================================

impl ErrorCode {
    /// Setting key not found in definitions.
    pub const SETTINGS_UNKNOWN_KEY: ErrorCode = ErrorCode(9000001, StatusCode::NOT_FOUND);
    /// Scope not allowed for this setting.
    pub const SETTINGS_SCOPE_NOT_ALLOWED: ErrorCode = ErrorCode(9000003, StatusCode::BAD_REQUEST);
    /// Type mismatch between value and definition.
    pub const SETTINGS_TYPE_MISMATCH: ErrorCode = ErrorCode(9000004, StatusCode::BAD_REQUEST);
    /// Value validation failed.
    pub const SETTINGS_VALIDATION_FAILED: ErrorCode = ErrorCode(9000005, StatusCode::BAD_REQUEST);
    /// Setting is read-only and cannot be modified.
    pub const SETTINGS_READ_ONLY: ErrorCode = ErrorCode(9000006, StatusCode::FORBIDDEN);
    /// Enum value not in allowed list.
    pub const SETTINGS_INVALID_ENUM: ErrorCode = ErrorCode(9000007, StatusCode::BAD_REQUEST);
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

/// Unified error type for all Orthic services.
///
/// This is the single error type used across the entire Orthic platform.
/// All business logic and infrastructure errors should use this type.
#[derive(Debug)]
pub struct OrthicError {
    /// Structured error code.
    pub code: ErrorCode,
    /// Human-readable error message.
    pub message: String,
    /// Optional source error for debugging.
    source: Option<Box<dyn StdError + Send + Sync + 'static>>,
}

impl OrthicError {
    /// Create a new error.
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
            format!(
                r#"{{"error":{{"code":{},"message":"{}"}}}}"#,
                self.error_code(),
                self.message
            )
        })
    }

    /// Convert to JSON bytes for HTTP response body.
    pub fn to_json_bytes(&self) -> bytes::Bytes {
        bytes::Bytes::from(self.to_json())
    }

    // ========================================================================
    // Convenience constructors for common errors
    // ========================================================================

    /// Create an unauthorized error.
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UNAUTHORIZED, message)
    }

    /// Create a forbidden error.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::FORBIDDEN, message)
    }

    /// Create a not found error.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NOT_FOUND, message)
    }

    /// Create an invalid parameter error.
    pub fn invalid_param(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::INVALID_PARAM, message)
    }

    /// Create a rate limited error.
    pub fn rate_limited(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::RATE_LIMITED, message)
    }

    /// Create an internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::INTERNAL, message)
    }

    /// Create a database error.
    pub fn database(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::DATABASE, message)
    }

    /// Create a cache error.
    pub fn cache(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::CACHE, message)
    }

    /// Create a provider error.
    pub fn provider_error(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PROVIDER_ERROR, message)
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

impl fmt::Display for OrthicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl StdError for OrthicError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_ref()
            .map(|e| e.as_ref() as &(dyn StdError + 'static))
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
    fn test_orthic_error_creation() {
        let err = OrthicError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");
        assert_eq!(err.error_code(), 1010001);
        assert_eq!(err.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(err.message, "Invalid API key");
    }

    #[test]
    fn test_orthic_error_with_source() {
        let source = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err = OrthicError::new(ErrorCode::NOT_FOUND, "Resource not found").with_source(source);
        assert!(err.source().is_some());
    }

    #[test]
    fn test_error_code_segments() {
        // Airlock general (100_xxxx)
        assert!(
            ErrorCode::INVALID_PARAM.code() >= 1000000 && ErrorCode::INVALID_PARAM.code() < 1010000
        );
        // Airlock auth (101_xxxx)
        assert!(
            ErrorCode::UNAUTHORIZED.code() >= 1010000 && ErrorCode::UNAUTHORIZED.code() < 1020000
        );
        // Airlock compliance (102_xxxx)
        assert!(
            ErrorCode::CONTENT_BLOCKED.code() >= 1020000
                && ErrorCode::CONTENT_BLOCKED.code() < 1030000
        );
        // Airlock billing (103_xxxx)
        assert!(
            ErrorCode::RATE_LIMITED.code() >= 1030000 && ErrorCode::RATE_LIMITED.code() < 1040000
        );
        // System (888_xxxx)
        assert!(ErrorCode::DATABASE.code() >= 8880000 && ErrorCode::DATABASE.code() < 8890000);
    }

    #[test]
    fn test_orthic_error_to_json() {
        let err = OrthicError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");
        let json = err.to_json();
        assert!(json.contains(r#""code":1010001"#));
        assert!(json.contains(r#""message":"Invalid API key""#));
    }

    #[test]
    fn test_convenience_constructors() {
        assert_eq!(OrthicError::unauthorized("test").code, ErrorCode::UNAUTHORIZED);
        assert_eq!(OrthicError::forbidden("test").code, ErrorCode::FORBIDDEN);
        assert_eq!(OrthicError::not_found("test").code, ErrorCode::NOT_FOUND);
        assert_eq!(OrthicError::rate_limited("test").code, ErrorCode::RATE_LIMITED);
        assert_eq!(OrthicError::internal("test").code, ErrorCode::INTERNAL);
    }
}
