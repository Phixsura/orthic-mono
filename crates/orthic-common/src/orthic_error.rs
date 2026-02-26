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
//! - 100-199: Orthic Gateway (LLM Gateway)
//!   - 100_xxxx: General/validation errors
//!   - 101_xxxx: Authentication/authorization errors
//!   - 102_xxxx: Compliance/filter errors
//!   - 103_xxxx: Billing/quota errors
//! - 200-299: Helix (Agent Framework) - reserved
//! - 300-399: Nexus (Orchestration) - reserved
//! - 400-499: User (Authentication & Identity)
//!   - 401_xxxx: User/Organization management
//!   - 402_xxxx: Authentication/session errors
//!   - 403_xxxx: RBAC (Role-Based Access Control)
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
// Orthic Gateway 100_xxxx: General/validation errors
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
// Orthic Gateway 101_xxxx: Authentication/authorization errors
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
    /// Route not found.
    pub const ROUTE_NOT_FOUND: ErrorCode = ErrorCode(1010007, StatusCode::NOT_FOUND);
    /// Route is disabled.
    pub const ROUTE_DISABLED: ErrorCode = ErrorCode(1010008, StatusCode::FORBIDDEN);
    /// Route config is inactive.
    pub const ROUTE_CONFIG_INACTIVE: ErrorCode = ErrorCode(1010009, StatusCode::FORBIDDEN);
    /// Invalid configuration.
    pub const INVALID_CONFIG: ErrorCode = ErrorCode(1010010, StatusCode::BAD_REQUEST);
}

// ============================================================================
// Orthic Gateway 102_xxxx: Compliance/filter errors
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
// Orthic Gateway 103_xxxx: Billing/quota errors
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
// User 401_xxxx: User and organization management errors
// ============================================================================

impl ErrorCode {
    /// User not found.
    pub const USER_NOT_FOUND: ErrorCode = ErrorCode(4010001, StatusCode::NOT_FOUND);
    /// User already exists.
    pub const USER_ALREADY_EXISTS: ErrorCode = ErrorCode(4010002, StatusCode::CONFLICT);
    /// User account suspended.
    pub const USER_SUSPENDED: ErrorCode = ErrorCode(4010003, StatusCode::FORBIDDEN);
    /// User account locked.
    pub const USER_LOCKED: ErrorCode = ErrorCode(4010004, StatusCode::FORBIDDEN);
    /// Email not verified.
    pub const USER_EMAIL_NOT_VERIFIED: ErrorCode = ErrorCode(4010005, StatusCode::FORBIDDEN);
    /// Invalid user status transition.
    pub const USER_INVALID_STATUS: ErrorCode = ErrorCode(4010006, StatusCode::BAD_REQUEST);
    /// User update failed.
    pub const USER_UPDATE_FAILED: ErrorCode = ErrorCode(4010007, StatusCode::INTERNAL_SERVER_ERROR);
    /// User delete failed.
    pub const USER_DELETE_FAILED: ErrorCode = ErrorCode(4010008, StatusCode::INTERNAL_SERVER_ERROR);

    /// Organization not found.
    pub const ORG_NOT_FOUND: ErrorCode = ErrorCode(4011001, StatusCode::NOT_FOUND);
    /// Organization already exists.
    pub const ORG_ALREADY_EXISTS: ErrorCode = ErrorCode(4011002, StatusCode::CONFLICT);
    /// Cannot delete personal workspace.
    pub const ORG_CANNOT_DELETE_PERSONAL: ErrorCode = ErrorCode(4011003, StatusCode::FORBIDDEN);
    /// Organization member not found.
    pub const ORG_MEMBER_NOT_FOUND: ErrorCode = ErrorCode(4011004, StatusCode::NOT_FOUND);
    /// Already a member of this organization.
    pub const ORG_MEMBER_ALREADY_EXISTS: ErrorCode = ErrorCode(4011005, StatusCode::CONFLICT);
    /// Invitation invalid or expired.
    pub const ORG_INVITATION_INVALID: ErrorCode = ErrorCode(4011006, StatusCode::BAD_REQUEST);
    /// Invitation expired.
    pub const ORG_INVITATION_EXPIRED: ErrorCode = ErrorCode(4011007, StatusCode::GONE);
    /// Cannot remove last owner.
    pub const ORG_LAST_OWNER: ErrorCode = ErrorCode(4011008, StatusCode::FORBIDDEN);
    /// Not authorized for organization operation.
    pub const ORG_NOT_AUTHORIZED: ErrorCode = ErrorCode(4011009, StatusCode::FORBIDDEN);
    /// Organization limit exceeded.
    pub const ORG_LIMIT_EXCEEDED: ErrorCode = ErrorCode(4011010, StatusCode::BAD_REQUEST);
    /// Invalid organization data.
    pub const ORG_INVALID_DATA: ErrorCode = ErrorCode(4011011, StatusCode::BAD_REQUEST);
    /// Invitation not found.
    pub const ORG_INVITATION_NOT_FOUND: ErrorCode = ErrorCode(4011012, StatusCode::NOT_FOUND);
    /// Invitation email mismatch.
    pub const ORG_INVITATION_EMAIL_MISMATCH: ErrorCode = ErrorCode(4011013, StatusCode::FORBIDDEN);
}

// ============================================================================
// Auth 402_xxxx: Authentication and session errors
// ============================================================================

impl ErrorCode {
    /// Invalid credentials (email/password).
    pub const AUTH_INVALID_CREDENTIALS: ErrorCode = ErrorCode(4020001, StatusCode::UNAUTHORIZED);
    /// Token expired.
    pub const AUTH_TOKEN_EXPIRED: ErrorCode = ErrorCode(4020002, StatusCode::UNAUTHORIZED);
    /// Token invalid (malformed, wrong signature).
    pub const AUTH_TOKEN_INVALID: ErrorCode = ErrorCode(4020003, StatusCode::UNAUTHORIZED);
    /// Token revoked.
    pub const AUTH_TOKEN_REVOKED: ErrorCode = ErrorCode(4020004, StatusCode::UNAUTHORIZED);
    /// Session not found.
    pub const AUTH_SESSION_NOT_FOUND: ErrorCode = ErrorCode(4020005, StatusCode::UNAUTHORIZED);
    /// Session expired.
    pub const AUTH_SESSION_EXPIRED: ErrorCode = ErrorCode(4020006, StatusCode::UNAUTHORIZED);
    /// MFA required.
    pub const AUTH_MFA_REQUIRED: ErrorCode = ErrorCode(4020007, StatusCode::FORBIDDEN);
    /// Invalid MFA code.
    pub const AUTH_MFA_INVALID_CODE: ErrorCode = ErrorCode(4020008, StatusCode::UNAUTHORIZED);
    /// Password too weak.
    pub const AUTH_PASSWORD_TOO_WEAK: ErrorCode = ErrorCode(4020009, StatusCode::BAD_REQUEST);
    /// Password reset token expired.
    pub const AUTH_PASSWORD_RESET_EXPIRED: ErrorCode = ErrorCode(4020010, StatusCode::GONE);
    /// Invalid phone verification code.
    pub const AUTH_PHONE_CODE_INVALID: ErrorCode = ErrorCode(4020011, StatusCode::BAD_REQUEST);
    /// Phone verification code expired.
    pub const AUTH_PHONE_CODE_EXPIRED: ErrorCode = ErrorCode(4020012, StatusCode::GONE);
    /// SSO required for this organization.
    pub const AUTH_SSO_REQUIRED: ErrorCode = ErrorCode(4020013, StatusCode::FORBIDDEN);
    /// SSO authentication failed.
    pub const AUTH_SSO_FAILED: ErrorCode = ErrorCode(4020014, StatusCode::UNAUTHORIZED);
    /// Account locked due to too many failed attempts.
    pub const AUTH_ACCOUNT_LOCKED: ErrorCode = ErrorCode(4020015, StatusCode::FORBIDDEN);
    /// Refresh token reused (potential theft).
    pub const AUTH_REFRESH_TOKEN_REUSED: ErrorCode = ErrorCode(4020016, StatusCode::UNAUTHORIZED);
    /// Session limit exceeded for user.
    pub const AUTH_SESSION_LIMIT_EXCEEDED: ErrorCode =
        ErrorCode(4020017, StatusCode::TOO_MANY_REQUESTS);
    /// Account suspended by administrator.
    pub const AUTH_ACCOUNT_SUSPENDED: ErrorCode = ErrorCode(4020018, StatusCode::FORBIDDEN);
    /// Account not activated (email verification required).
    pub const AUTH_ACCOUNT_NOT_ACTIVATED: ErrorCode = ErrorCode(4020019, StatusCode::FORBIDDEN);
    /// Invalid or expired password reset token.
    pub const AUTH_PASSWORD_RESET_INVALID: ErrorCode = ErrorCode(4020020, StatusCode::BAD_REQUEST);
    /// Password reset token already used.
    pub const AUTH_PASSWORD_RESET_USED: ErrorCode = ErrorCode(4020021, StatusCode::GONE);
    /// Email already verified.
    pub const AUTH_EMAIL_ALREADY_VERIFIED: ErrorCode = ErrorCode(4020022, StatusCode::CONFLICT);
    /// Invalid or expired email verification token.
    pub const AUTH_EMAIL_VERIFICATION_INVALID: ErrorCode =
        ErrorCode(4020023, StatusCode::BAD_REQUEST);
    /// Email verification token expired.
    pub const AUTH_EMAIL_VERIFICATION_EXPIRED: ErrorCode = ErrorCode(4020024, StatusCode::GONE);
    /// Email verification token already used.
    pub const AUTH_EMAIL_VERIFICATION_USED: ErrorCode = ErrorCode(4020025, StatusCode::GONE);
    /// Invalid phone number format.
    pub const AUTH_PHONE_FORMAT_INVALID: ErrorCode = ErrorCode(4020026, StatusCode::BAD_REQUEST);
    /// Phone verification code rate limited.
    pub const AUTH_PHONE_CODE_RATE_LIMITED: ErrorCode =
        ErrorCode(4020027, StatusCode::TOO_MANY_REQUESTS);
    /// Phone verification code already used.
    pub const AUTH_PHONE_CODE_ALREADY_USED: ErrorCode = ErrorCode(4020028, StatusCode::GONE);
    /// Phone verification code max attempts exceeded.
    pub const AUTH_PHONE_CODE_MAX_ATTEMPTS: ErrorCode =
        ErrorCode(4020029, StatusCode::TOO_MANY_REQUESTS);
    /// MFA is already enabled.
    pub const AUTH_MFA_ALREADY_ENABLED: ErrorCode = ErrorCode(4020030, StatusCode::CONFLICT);
    /// MFA is not enabled.
    pub const AUTH_MFA_NOT_ENABLED: ErrorCode = ErrorCode(4020031, StatusCode::BAD_REQUEST);
    /// Invalid MFA secret format.
    pub const AUTH_MFA_INVALID_SECRET: ErrorCode = ErrorCode(4020032, StatusCode::BAD_REQUEST);
    /// No recovery codes remaining.
    pub const AUTH_MFA_NO_RECOVERY_CODES: ErrorCode = ErrorCode(4020033, StatusCode::FORBIDDEN);
    /// Social login failed.
    pub const AUTH_SOCIAL_LOGIN_FAILED: ErrorCode = ErrorCode(4020034, StatusCode::UNAUTHORIZED);
}

// ============================================================================
// RBAC 403_xxxx: Role-based access control errors
// ============================================================================

impl ErrorCode {
    /// Permission denied.
    pub const RBAC_PERMISSION_DENIED: ErrorCode = ErrorCode(4030001, StatusCode::FORBIDDEN);
    /// Role not found.
    pub const RBAC_ROLE_NOT_FOUND: ErrorCode = ErrorCode(4030002, StatusCode::NOT_FOUND);
    /// Role already assigned.
    pub const RBAC_ROLE_ALREADY_ASSIGNED: ErrorCode = ErrorCode(4030003, StatusCode::CONFLICT);
    /// Cannot modify built-in role.
    pub const RBAC_CANNOT_MODIFY_BUILTIN: ErrorCode = ErrorCode(4030004, StatusCode::FORBIDDEN);
    /// Invalid scope for role assignment.
    pub const RBAC_INVALID_SCOPE: ErrorCode = ErrorCode(4030005, StatusCode::BAD_REQUEST);
    /// Permission not found.
    pub const RBAC_PERMISSION_NOT_FOUND: ErrorCode = ErrorCode(4030006, StatusCode::NOT_FOUND);
    /// Role name already exists.
    pub const RBAC_ROLE_DUPLICATE: ErrorCode = ErrorCode(4030007, StatusCode::CONFLICT);
    /// Role is still in use (has active assignments).
    pub const RBAC_ROLE_IN_USE: ErrorCode = ErrorCode(4030008, StatusCode::CONFLICT);
}

// ============================================================================
// Console 500_xxxx: General Console errors
// ============================================================================

impl ErrorCode {
    /// Token missing in Authorization header.
    pub const CONSOLE_TOKEN_MISSING: ErrorCode = ErrorCode(5000101, StatusCode::UNAUTHORIZED);
    /// Token invalid or malformed.
    pub const CONSOLE_TOKEN_INVALID: ErrorCode = ErrorCode(5000102, StatusCode::UNAUTHORIZED);
    /// Token expired.
    pub const CONSOLE_TOKEN_EXPIRED: ErrorCode = ErrorCode(5000103, StatusCode::UNAUTHORIZED);
    /// Organization context missing (X-Org-Id header).
    pub const CONSOLE_ORG_CONTEXT_MISSING: ErrorCode =
        ErrorCode(5000106, StatusCode::UNPROCESSABLE_ENTITY);
    /// Workspace context missing (X-Workspace-Id header).
    pub const CONSOLE_WORKSPACE_CONTEXT_MISSING: ErrorCode =
        ErrorCode(5000107, StatusCode::UNPROCESSABLE_ENTITY);
}

// ============================================================================
// Console 501_xxxx: API Key errors
// ============================================================================

impl ErrorCode {
    /// API key not found.
    pub const CONSOLE_API_KEY_NOT_FOUND: ErrorCode = ErrorCode(5010001, StatusCode::NOT_FOUND);
    /// API key revoked.
    pub const CONSOLE_API_KEY_REVOKED: ErrorCode = ErrorCode(5010003, StatusCode::FORBIDDEN);
    /// API key expired.
    pub const CONSOLE_API_KEY_EXPIRED: ErrorCode = ErrorCode(5010004, StatusCode::FORBIDDEN);
}

// ============================================================================
// Console 502_xxxx: Endpoint/Route errors
// ============================================================================

impl ErrorCode {
    /// Endpoint not found.
    pub const CONSOLE_ENDPOINT_NOT_FOUND: ErrorCode = ErrorCode(5020001, StatusCode::NOT_FOUND);
    /// Endpoint has associations and cannot be deleted.
    pub const CONSOLE_ENDPOINT_HAS_ASSOCIATIONS: ErrorCode =
        ErrorCode(5020006, StatusCode::CONFLICT);
}

// ============================================================================
// Console 503_xxxx: Provider errors
// ============================================================================

impl ErrorCode {
    /// Provider not found.
    pub const CONSOLE_PROVIDER_NOT_FOUND: ErrorCode = ErrorCode(5030001, StatusCode::NOT_FOUND);
    /// Provider has endpoints and cannot be deleted.
    pub const CONSOLE_PROVIDER_HAS_ENDPOINTS: ErrorCode = ErrorCode(5030006, StatusCode::CONFLICT);
    /// Provider name already exists.
    pub const CONSOLE_PROVIDER_NAME_EXISTS: ErrorCode = ErrorCode(5030007, StatusCode::CONFLICT);
    /// Provider connection failed.
    pub const CONSOLE_PROVIDER_CONNECTION_FAILED: ErrorCode =
        ErrorCode(5030004, StatusCode::INTERNAL_SERVER_ERROR);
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

    // ========================================================================
    // Console-specific constructors
    // ========================================================================

    /// Create a token missing error.
    pub fn token_missing() -> Self {
        Self::new(
            ErrorCode::CONSOLE_TOKEN_MISSING,
            "Authorization header is required",
        )
    }

    /// Create a token invalid error.
    pub fn token_invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::CONSOLE_TOKEN_INVALID, message)
    }

    /// Create a token expired error.
    pub fn token_expired() -> Self {
        Self::new(ErrorCode::CONSOLE_TOKEN_EXPIRED, "Token has expired")
    }

    /// Create an organization context missing error.
    pub fn org_context_missing() -> Self {
        Self::new(
            ErrorCode::CONSOLE_ORG_CONTEXT_MISSING,
            "X-Org-Id header is required",
        )
    }

    /// Create a workspace context missing error.
    pub fn workspace_context_missing() -> Self {
        Self::new(
            ErrorCode::CONSOLE_WORKSPACE_CONTEXT_MISSING,
            "X-Workspace-Id header is required",
        )
    }

    /// Create a validation error.
    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::INVALID_PARAM, message)
    }

    /// Create an API key not found error.
    pub fn api_key_not_found(key_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_API_KEY_NOT_FOUND,
            format!("API key '{}' not found", key_id),
        )
    }

    /// Create an API key revoked error.
    pub fn api_key_revoked(key_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_API_KEY_REVOKED,
            format!("API key '{}' has been revoked", key_id),
        )
    }

    /// Create an API key expired error.
    pub fn api_key_expired(key_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_API_KEY_EXPIRED,
            format!("API key '{}' has expired", key_id),
        )
    }

    /// Create a route not found error.
    pub fn route_not_found(route_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_ENDPOINT_NOT_FOUND,
            format!("Route '{}' not found", route_id),
        )
    }

    /// Create a console provider not found error.
    pub fn console_provider_not_found(provider_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_PROVIDER_NOT_FOUND,
            format!("Provider '{}' not found", provider_id),
        )
    }

    /// Create a route has associations error.
    pub fn route_has_associations(route_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_ENDPOINT_HAS_ASSOCIATIONS,
            format!(
                "Route '{}' has associated API keys. Remove associations first.",
                route_id
            ),
        )
    }

    /// Create a provider has routes error.
    pub fn provider_has_routes(provider_id: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_PROVIDER_HAS_ENDPOINTS,
            format!(
                "Provider '{}' has associated routes. Remove routes first.",
                provider_id
            ),
        )
    }

    /// Create a provider name exists error.
    pub fn provider_name_exists(name: &str) -> Self {
        Self::new(
            ErrorCode::CONSOLE_PROVIDER_NAME_EXISTS,
            format!(
                "Provider with name '{}' already exists in this workspace",
                name
            ),
        )
    }

    /// Create a provider connection failed error.
    pub fn provider_connection_failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::CONSOLE_PROVIDER_CONNECTION_FAILED, message)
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
        // Orthic Gateway general (100_xxxx)
        assert!(
            ErrorCode::INVALID_PARAM.code() >= 1000000 && ErrorCode::INVALID_PARAM.code() < 1010000
        );
        // Orthic Gateway auth (101_xxxx)
        assert!(
            ErrorCode::UNAUTHORIZED.code() >= 1010000 && ErrorCode::UNAUTHORIZED.code() < 1020000
        );
        // Orthic Gateway compliance (102_xxxx)
        assert!(
            ErrorCode::CONTENT_BLOCKED.code() >= 1020000
                && ErrorCode::CONTENT_BLOCKED.code() < 1030000
        );
        // Orthic Gateway billing (103_xxxx)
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
        assert_eq!(
            OrthicError::unauthorized("test").code,
            ErrorCode::UNAUTHORIZED
        );
        assert_eq!(OrthicError::forbidden("test").code, ErrorCode::FORBIDDEN);
        assert_eq!(OrthicError::not_found("test").code, ErrorCode::NOT_FOUND);
        assert_eq!(
            OrthicError::rate_limited("test").code,
            ErrorCode::RATE_LIMITED
        );
        assert_eq!(OrthicError::internal("test").code, ErrorCode::INTERNAL);
    }

    #[test]
    fn test_error_display_format() {
        let err = OrthicError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");
        let display = format!("{}", err);
        assert_eq!(display, "[1010001] Invalid API key");
    }

    #[test]
    fn test_error_display_includes_code_and_message() {
        let err = OrthicError::new(ErrorCode::RATE_LIMITED, "rpm limit exceeded");
        let display = format!("{}", err);
        assert!(display.contains("1030001"));
        assert!(display.contains("rpm limit exceeded"));
    }

    #[test]
    fn test_error_json_structure() {
        let err = OrthicError::new(ErrorCode::FORBIDDEN, "access denied");
        let json = err.to_json();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["error"]["code"], 1010002);
        assert_eq!(parsed["error"]["message"], "access denied");
    }

    #[test]
    fn test_error_json_bytes() {
        let err = OrthicError::new(ErrorCode::NOT_FOUND, "not found");
        let bytes = err.to_json_bytes();
        assert!(!bytes.is_empty());
        let json_str = std::str::from_utf8(&bytes).unwrap();
        assert!(json_str.contains("\"code\":1000002"));
        assert!(json_str.contains("\"message\":\"not found\""));
    }

    #[test]
    fn test_error_code_http_status_mapping_gateway_general() {
        assert_eq!(ErrorCode::INVALID_PARAM.status(), StatusCode::BAD_REQUEST);
        assert_eq!(ErrorCode::NOT_FOUND.status(), StatusCode::NOT_FOUND);
        assert_eq!(ErrorCode::INVALID_REQUEST.status(), StatusCode::BAD_REQUEST);
        assert_eq!(ErrorCode::DUPLICATE.status(), StatusCode::CONFLICT);
    }

    #[test]
    fn test_error_code_http_status_mapping_gateway_auth() {
        assert_eq!(ErrorCode::UNAUTHORIZED.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(ErrorCode::FORBIDDEN.status(), StatusCode::FORBIDDEN);
        assert_eq!(ErrorCode::KEY_EXPIRED.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            ErrorCode::ENDPOINT_NOT_FOUND.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ErrorCode::PROVIDER_NOT_FOUND.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ErrorCode::MODEL_NOT_SUPPORTED.status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(ErrorCode::ROUTE_NOT_FOUND.status(), StatusCode::NOT_FOUND);
        assert_eq!(ErrorCode::ROUTE_DISABLED.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            ErrorCode::ROUTE_CONFIG_INACTIVE.status(),
            StatusCode::FORBIDDEN
        );
    }

    #[test]
    fn test_error_code_http_status_mapping_compliance() {
        assert_eq!(ErrorCode::CONTENT_BLOCKED.status(), StatusCode::FORBIDDEN);
        assert_eq!(ErrorCode::POLICY_VIOLATION.status(), StatusCode::FORBIDDEN);
        assert_eq!(ErrorCode::SENSITIVE_CONTENT.status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn test_error_code_http_status_mapping_billing() {
        assert_eq!(
            ErrorCode::RATE_LIMITED.status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            ErrorCode::QUOTA_EXCEEDED.status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            ErrorCode::INSUFFICIENT_CREDITS.status(),
            StatusCode::PAYMENT_REQUIRED
        );
        assert_eq!(
            ErrorCode::BUDGET_EXCEEDED.status(),
            StatusCode::PAYMENT_REQUIRED
        );
    }

    #[test]
    fn test_error_code_http_status_mapping_system() {
        assert_eq!(
            ErrorCode::INTERNAL.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            ErrorCode::DATABASE.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(ErrorCode::CACHE.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(ErrorCode::PROVIDER_ERROR.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(
            ErrorCode::PROVIDER_TIMEOUT.status(),
            StatusCode::GATEWAY_TIMEOUT
        );
        assert_eq!(
            ErrorCode::PROVIDER_RATE_LIMITED.status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            ErrorCode::PROVIDER_UNAVAILABLE.status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(ErrorCode::NETWORK.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(
            ErrorCode::PIPELINE.status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn test_error_category_ranges() {
        // User management (401_xxxx)
        assert!(
            ErrorCode::USER_NOT_FOUND.code() >= 4010000
                && ErrorCode::USER_NOT_FOUND.code() < 4020000
        );
        assert!(ErrorCode::USER_ALREADY_EXISTS.code() >= 4010000);
        assert!(
            ErrorCode::ORG_NOT_FOUND.code() >= 4011000 && ErrorCode::ORG_NOT_FOUND.code() < 4012000
        );

        // Auth (402_xxxx)
        assert!(
            ErrorCode::AUTH_INVALID_CREDENTIALS.code() >= 4020000
                && ErrorCode::AUTH_INVALID_CREDENTIALS.code() < 4030000
        );
        assert!(ErrorCode::AUTH_TOKEN_EXPIRED.code() >= 4020000);
        assert!(ErrorCode::AUTH_MFA_REQUIRED.code() >= 4020000);

        // RBAC (403_xxxx)
        assert!(
            ErrorCode::RBAC_PERMISSION_DENIED.code() >= 4030000
                && ErrorCode::RBAC_PERMISSION_DENIED.code() < 4040000
        );

        // Settings (900_xxxx)
        assert!(
            ErrorCode::SETTINGS_UNKNOWN_KEY.code() >= 9000000
                && ErrorCode::SETTINGS_UNKNOWN_KEY.code() < 9010000
        );
    }

    #[test]
    fn test_internal_error_constructor() {
        let err = OrthicError::internal("something broke");
        assert_eq!(err.code, ErrorCode::INTERNAL);
        assert_eq!(err.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(err.message, "something broke");
        assert_eq!(err.error_code(), 8880001);
    }

    #[test]
    fn test_database_error_constructor() {
        let err = OrthicError::database("connection failed");
        assert_eq!(err.code, ErrorCode::DATABASE);
        assert_eq!(err.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(err.message, "connection failed");
    }

    #[test]
    fn test_cache_error_constructor() {
        let err = OrthicError::cache("redis timeout");
        assert_eq!(err.code, ErrorCode::CACHE);
        assert_eq!(err.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[test]
    fn test_provider_error_constructor() {
        let err = OrthicError::provider_error("upstream 502");
        assert_eq!(err.code, ErrorCode::PROVIDER_ERROR);
        assert_eq!(err.status(), StatusCode::BAD_GATEWAY);
    }

    #[test]
    fn test_invalid_param_constructor() {
        let err = OrthicError::invalid_param("bad input");
        assert_eq!(err.code, ErrorCode::INVALID_PARAM);
        assert_eq!(err.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn test_console_error_constructors() {
        let err = OrthicError::token_missing();
        assert_eq!(err.code, ErrorCode::CONSOLE_TOKEN_MISSING);
        assert_eq!(err.status(), StatusCode::UNAUTHORIZED);

        let err = OrthicError::token_invalid("bad token");
        assert_eq!(err.code, ErrorCode::CONSOLE_TOKEN_INVALID);

        let err = OrthicError::token_expired();
        assert_eq!(err.code, ErrorCode::CONSOLE_TOKEN_EXPIRED);

        let err = OrthicError::org_context_missing();
        assert_eq!(err.code, ErrorCode::CONSOLE_ORG_CONTEXT_MISSING);

        let err = OrthicError::workspace_context_missing();
        assert_eq!(err.code, ErrorCode::CONSOLE_WORKSPACE_CONTEXT_MISSING);
    }

    #[test]
    fn test_api_key_error_constructors() {
        let err = OrthicError::api_key_not_found("key-123");
        assert_eq!(err.code, ErrorCode::CONSOLE_API_KEY_NOT_FOUND);
        assert!(err.message.contains("key-123"));

        let err = OrthicError::api_key_revoked("key-456");
        assert_eq!(err.code, ErrorCode::CONSOLE_API_KEY_REVOKED);
        assert!(err.message.contains("key-456"));

        let err = OrthicError::api_key_expired("key-789");
        assert_eq!(err.code, ErrorCode::CONSOLE_API_KEY_EXPIRED);
        assert!(err.message.contains("key-789"));
    }

    #[test]
    fn test_route_error_constructors() {
        let err = OrthicError::route_not_found("route-abc");
        assert_eq!(err.code, ErrorCode::CONSOLE_ENDPOINT_NOT_FOUND);
        assert!(err.message.contains("route-abc"));

        let err = OrthicError::route_has_associations("route-def");
        assert_eq!(err.code, ErrorCode::CONSOLE_ENDPOINT_HAS_ASSOCIATIONS);
        assert!(err.message.contains("route-def"));
    }

    #[test]
    fn test_provider_error_constructors() {
        let err = OrthicError::console_provider_not_found("prv-123");
        assert_eq!(err.code, ErrorCode::CONSOLE_PROVIDER_NOT_FOUND);
        assert!(err.message.contains("prv-123"));

        let err = OrthicError::provider_has_routes("prv-456");
        assert_eq!(err.code, ErrorCode::CONSOLE_PROVIDER_HAS_ENDPOINTS);

        let err = OrthicError::provider_name_exists("my-provider");
        assert_eq!(err.code, ErrorCode::CONSOLE_PROVIDER_NAME_EXISTS);
        assert!(err.message.contains("my-provider"));

        let err = OrthicError::provider_connection_failed("timeout");
        assert_eq!(err.code, ErrorCode::CONSOLE_PROVIDER_CONNECTION_FAILED);
    }

    #[test]
    fn test_error_source_chain() {
        let io_err = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "refused");
        let err = OrthicError::internal("db failed").with_source(io_err);
        assert!(err.source().is_some());
        let src = err.source().unwrap();
        assert!(src.to_string().contains("refused"));
    }

    #[test]
    fn test_error_without_source() {
        let err = OrthicError::internal("simple error");
        assert!(err.source().is_none());
    }

    #[test]
    fn test_error_code_equality() {
        assert_eq!(ErrorCode::UNAUTHORIZED, ErrorCode::UNAUTHORIZED);
        assert_ne!(ErrorCode::UNAUTHORIZED, ErrorCode::FORBIDDEN);
    }

    #[test]
    fn test_error_code_clone() {
        let code = ErrorCode::RATE_LIMITED;
        let cloned = code;
        assert_eq!(code, cloned);
        assert_eq!(code.code(), cloned.code());
        assert_eq!(code.status(), cloned.status());
    }

    #[test]
    fn test_validation_error_constructor() {
        let err = OrthicError::validation("field is required");
        assert_eq!(err.code, ErrorCode::INVALID_PARAM);
        assert_eq!(err.message, "field is required");
    }
}
