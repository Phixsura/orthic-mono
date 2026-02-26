//! HTTP error handling.
//!
//! Converts internal errors to HTTP responses with proper status codes.
//! Uses numeric error codes from OrthicError for consistency.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use orthic_common::ErrorCode;
use orthic_storage::StorageError;
use orthic_telemetry::error_;
use serde::Serialize;

use crate::error::{AuthError, RbacError, UserError};

/// API error response with numeric error code.
#[derive(Debug, Serialize)]
pub struct ApiError {
    /// Numeric error code (machine-readable).
    pub code: i32,

    /// Error message (human-readable).
    pub message: String,

    /// Additional error details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,

    /// HTTP status code (not serialized, used internally).
    #[serde(skip)]
    status: StatusCode,
}

impl ApiError {
    /// Create a new API error from ErrorCode.
    pub fn new(error_code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code: error_code.code(),
            message: message.into(),
            details: None,
            status: error_code.status(),
        }
    }

    /// Add details to the error.
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    /// Create a not found error.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NOT_FOUND, message)
    }

    /// Create a forbidden error.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::FORBIDDEN, message)
    }

    /// Create an internal server error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::INTERNAL, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self)).into_response()
    }
}

impl From<AuthError> for ApiError {
    fn from(err: AuthError) -> Self {
        let error_code = err.error_code();
        match err {
            AuthError::InvalidCredentials => ApiError::new(error_code, "Invalid email or password"),
            AuthError::TokenExpired => ApiError::new(error_code, "Token has expired"),
            AuthError::TokenInvalid(msg) => {
                ApiError::new(error_code, format!("Invalid token: {}", msg))
            }
            AuthError::TokenRevoked => ApiError::new(error_code, "Token has been revoked"),
            AuthError::SessionNotFound(_) => ApiError::new(error_code, "Session not found"),
            AuthError::SessionExpired => ApiError::new(error_code, "Session has expired"),
            AuthError::SessionLimitExceeded(limit) => ApiError::new(
                error_code,
                format!("Maximum session limit ({}) exceeded", limit),
            ),
            AuthError::AccountLocked(until) => ApiError::new(error_code, "Account is locked")
                .with_details(serde_json::json!({
                    "locked_until": until.to_rfc3339()
                })),
            AuthError::AccountSuspended => ApiError::new(error_code, "Account has been suspended"),
            AuthError::AccountNotActivated(reason) => {
                ApiError::new(error_code, format!("Account not activated: {}", reason))
            }
            AuthError::MfaRequired => {
                ApiError::new(error_code, "Multi-factor authentication required")
            }
            AuthError::MfaInvalidCode => ApiError::new(error_code, "Invalid MFA code"),
            AuthError::MfaNotEnabled => {
                ApiError::new(error_code, "MFA is not enabled for this account")
            }
            AuthError::MfaAlreadyEnabled => {
                ApiError::new(error_code, "MFA is already enabled for this account")
            }
            AuthError::MfaInvalidSecret => ApiError::new(error_code, "Invalid MFA secret format"),
            AuthError::MfaNoRecoveryCodes => {
                ApiError::new(error_code, "No recovery codes remaining")
            }
            AuthError::PasswordResetExpired => {
                ApiError::new(error_code, "Password reset link has expired")
            }
            AuthError::InvalidResetToken => {
                ApiError::new(error_code, "Invalid or expired password reset token")
            }
            AuthError::ResetTokenUsed => {
                ApiError::new(error_code, "Password reset token has already been used")
            }
            AuthError::PasswordTooWeak(msg) => ApiError::new(error_code, msg),
            AuthError::InvalidPhoneFormat => {
                ApiError::new(error_code, "Invalid phone number format")
            }
            AuthError::PhoneCodeExpired => {
                ApiError::new(error_code, "Phone verification code has expired")
            }
            AuthError::PhoneCodeInvalid => {
                ApiError::new(error_code, "Invalid phone verification code")
            }
            AuthError::PhoneCodeRateLimited => {
                ApiError::new(error_code, "Please wait before requesting a new code")
            }
            AuthError::PhoneCodeAlreadyUsed => {
                ApiError::new(error_code, "Phone verification code already used")
            }
            AuthError::PhoneCodeMaxAttemptsExceeded => {
                ApiError::new(error_code, "Maximum verification attempts exceeded")
            }
            AuthError::SsoRequired(org) => ApiError::new(
                error_code,
                format!("SSO is required for organization: {}", org),
            ),
            AuthError::SsoFailed(msg) => {
                ApiError::new(error_code, format!("SSO authentication failed: {}", msg))
            }
            AuthError::SocialLoginFailed(msg) => {
                ApiError::new(error_code, format!("Social login failed: {}", msg))
            }
            AuthError::UserNotFound(_id) => {
                // SECURITY: Don't expose user ID to prevent user enumeration
                ApiError::new(error_code, "User not found")
            }
            AuthError::EmailAlreadyVerified => {
                ApiError::new(error_code, "Email is already verified")
            }
            AuthError::InvalidVerificationToken => {
                ApiError::new(error_code, "Invalid email verification token")
            }
            AuthError::VerificationTokenExpired => {
                ApiError::new(error_code, "Email verification token has expired")
            }
            AuthError::VerificationTokenUsed => {
                ApiError::new(error_code, "Email verification token has already been used")
            }
            AuthError::RefreshTokenReused => ApiError::new(
                error_code,
                "Refresh token has been reused (potential security issue)",
            ),
            AuthError::Internal(msg) => {
                error_!(error = %msg, "Internal error");
                ApiError::new(error_code, "An internal error occurred")
            }
        }
    }
}

impl From<UserError> for ApiError {
    fn from(err: UserError) -> Self {
        let error_code = err.error_code();
        match err {
            UserError::NotFound(_id) => {
                // SECURITY: Don't expose resource ID to prevent enumeration
                ApiError::new(error_code, "Resource not found")
            }
            UserError::AlreadyExists(msg) => ApiError::new(error_code, msg),
            UserError::NotAuthorized(msg) => ApiError::new(error_code, msg),
            UserError::LimitExceeded(msg) => ApiError::new(error_code, msg),
            UserError::InvalidData(msg) => ApiError::new(error_code, msg),
            UserError::InvitationNotFound(_) => {
                ApiError::new(error_code, "Invitation not found or revoked")
            }
            UserError::InvitationExpired(_) => ApiError::new(error_code, "Invitation has expired"),
            UserError::InvitationEmailMismatch { .. } => {
                ApiError::new(error_code, "Email does not match invitation")
            }
            UserError::OrganizationNotFound(_id) => {
                // SECURITY: Don't expose org ID to prevent enumeration
                ApiError::new(error_code, "Organization not found")
            }
            UserError::OrganizationAlreadyExists(name) => {
                ApiError::new(error_code, format!("Organization already exists: {}", name))
            }
            UserError::CannotDeletePersonalWorkspace => {
                ApiError::new(error_code, "Cannot delete personal workspace")
            }
            UserError::MemberNotFound { .. } => {
                // SECURITY: Don't expose IDs to prevent enumeration
                ApiError::new(error_code, "Member not found in organization")
            }
            UserError::AlreadyMember { org_id, user_id } => ApiError::new(
                error_code,
                format!(
                    "User {} is already a member of organization {}",
                    user_id, org_id
                ),
            ),
            UserError::InvalidInvitation(msg) => ApiError::new(error_code, msg),
            UserError::LastOwner(org) => ApiError::new(
                error_code,
                format!("Cannot remove the last owner of organization {}", org),
            ),
            UserError::Suspended(id) => {
                ApiError::new(error_code, format!("User {} is suspended", id))
            }
            UserError::Locked { user_id, until } => {
                let msg = if let Some(until) = until {
                    format!("User {} is locked until {}", user_id, until)
                } else {
                    format!("User {} is locked", user_id)
                };
                ApiError::new(error_code, msg)
            }
            UserError::EmailNotVerified(id) => {
                ApiError::new(error_code, format!("Email not verified for user {}", id))
            }
            UserError::InvalidStatus { from, to } => ApiError::new(
                error_code,
                format!("Cannot transition from {} to {}", from, to),
            ),
            UserError::UpdateFailed(msg) | UserError::DeleteFailed(msg) => {
                error_!(error = %msg, "Operation failed");
                ApiError::new(error_code, "An internal error occurred")
            }
            UserError::Database(msg) | UserError::Internal(msg) => {
                error_!(error = %msg, "Internal error");
                ApiError::new(error_code, "An internal error occurred")
            }
        }
    }
}

impl From<RbacError> for ApiError {
    fn from(err: RbacError) -> Self {
        let error_code = err.error_code();
        match err {
            RbacError::PermissionDenied {
                user_id,
                permission,
                resource,
            } => {
                let msg = if let Some(res) = resource {
                    format!(
                        "User {} does not have permission '{}' on {}",
                        user_id, permission, res
                    )
                } else {
                    format!("User {} does not have permission '{}'", user_id, permission)
                };
                ApiError::new(error_code, msg)
            }
            RbacError::RoleNotFound(id) => {
                ApiError::new(error_code, format!("Role not found: {}", id))
            }
            RbacError::RoleAlreadyAssigned { user_id, role_id } => ApiError::new(
                error_code,
                format!("User {} already has role {}", user_id, role_id),
            ),
            RbacError::CannotModifyBuiltin(role) => {
                ApiError::new(error_code, format!("Cannot modify built-in role: {}", role))
            }
            RbacError::InvalidScope {
                scope_type,
                scope_id,
            } => ApiError::new(
                error_code,
                format!("Invalid scope: {}:{}", scope_type, scope_id),
            ),
            RbacError::PermissionNotFound(name) => {
                ApiError::new(error_code, format!("Permission not found: {}", name))
            }
            RbacError::RoleDuplicate { name, org_id } => ApiError::new(
                error_code,
                format!(
                    "Role '{}' already exists in organization {:?}",
                    name, org_id
                ),
            ),
            RbacError::RoleInUse(role) => ApiError::new(
                error_code,
                format!("Role {} is in use and cannot be deleted", role),
            ),
            RbacError::Database(msg) | RbacError::Internal(msg) => {
                error_!(error = %msg, "Internal error");
                ApiError::new(error_code, "An internal error occurred")
            }
        }
    }
}

impl From<StorageError> for ApiError {
    fn from(err: StorageError) -> Self {
        match &err {
            StorageError::NotFound(msg) => ApiError::new(ErrorCode::NOT_FOUND, msg.clone()),
            StorageError::Invalid(msg) => ApiError::new(ErrorCode::INVALID_PARAM, msg.clone()),
            StorageError::InvalidOperation(msg) => {
                ApiError::new(ErrorCode::INVALID_PARAM, msg.clone())
            }
            StorageError::Conflict(msg) => ApiError::new(ErrorCode::INVALID_PARAM, msg.clone()),
            StorageError::Database(_)
            | StorageError::Serialization(_)
            | StorageError::Pool(_)
            | StorageError::Config(_)
            | StorageError::Redis(_) => {
                error_!(error = %err, "Storage error");
                ApiError::new(ErrorCode::INTERNAL, "An internal error occurred")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_error_new() {
        let err = ApiError::new(ErrorCode::INTERNAL, "Test message");
        assert_eq!(err.code, ErrorCode::INTERNAL.code());
        assert_eq!(err.message, "Test message");
        assert!(err.details.is_none());
    }

    #[test]
    fn test_api_error_with_details() {
        let err = ApiError::new(ErrorCode::INTERNAL, "message")
            .with_details(serde_json::json!({"key": "value"}));
        assert!(err.details.is_some());
    }

    #[test]
    fn test_auth_error_conversion() {
        let err: ApiError = AuthError::InvalidCredentials.into();
        assert_eq!(err.code, ErrorCode::AUTH_INVALID_CREDENTIALS.code());

        let err: ApiError = AuthError::TokenExpired.into();
        assert_eq!(err.code, ErrorCode::AUTH_TOKEN_EXPIRED.code());

        let err: ApiError = AuthError::MfaRequired.into();
        assert_eq!(err.code, ErrorCode::AUTH_MFA_REQUIRED.code());
    }

    #[test]
    fn test_user_error_conversion() {
        let err: ApiError = UserError::NotFound("user_123".into()).into();
        assert_eq!(err.code, ErrorCode::USER_NOT_FOUND.code());

        let err: ApiError = UserError::NotAuthorized("access denied".into()).into();
        assert_eq!(err.code, ErrorCode::ORG_NOT_AUTHORIZED.code());
    }

    #[test]
    fn test_rbac_error_conversion() {
        let err: ApiError = RbacError::PermissionDenied {
            user_id: "usr_123".into(),
            permission: "read".into(),
            resource: None,
        }
        .into();
        assert_eq!(err.code, ErrorCode::RBAC_PERMISSION_DENIED.code());
    }
}
