//! HTTP error handling.
//!
//! Converts internal errors to HTTP responses with proper status codes.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

use crate::error::{AuthError, RbacError, UserError};

/// API error response.
#[derive(Debug, Serialize)]
pub struct ApiError {
    /// Error code (machine-readable).
    pub code: String,

    /// Error message (human-readable).
    pub message: String,

    /// Additional error details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl ApiError {
    /// Create a new API error.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: None,
        }
    }

    /// Add details to the error.
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // Determine status code based on error code
        let status = match self.code.as_str() {
            "unauthorized" | "invalid_credentials" | "token_expired" | "token_invalid" => {
                StatusCode::UNAUTHORIZED
            }
            "forbidden" | "permission_denied" => StatusCode::FORBIDDEN,
            "not_found" | "user_not_found" | "org_not_found" | "session_not_found" => {
                StatusCode::NOT_FOUND
            }
            "validation_error" | "invalid_request" => StatusCode::BAD_REQUEST,
            "rate_limited" => StatusCode::TOO_MANY_REQUESTS,
            "account_locked" => StatusCode::LOCKED,
            "conflict" | "already_exists" => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };

        (status, Json(self)).into_response()
    }
}

impl From<AuthError> for ApiError {
    fn from(err: AuthError) -> Self {
        match err {
            AuthError::InvalidCredentials => {
                ApiError::new("invalid_credentials", "Invalid email or password")
            }
            AuthError::TokenExpired => ApiError::new("token_expired", "Token has expired"),
            AuthError::TokenInvalid(msg) => {
                ApiError::new("token_invalid", format!("Invalid token: {}", msg))
            }
            AuthError::TokenRevoked => ApiError::new("token_revoked", "Token has been revoked"),
            AuthError::SessionNotFound(_) => {
                ApiError::new("session_not_found", "Session not found")
            }
            AuthError::SessionExpired => ApiError::new("session_expired", "Session has expired"),
            AuthError::SessionLimitExceeded(limit) => ApiError::new(
                "session_limit",
                format!("Maximum session limit ({}) exceeded", limit),
            ),
            AuthError::AccountLocked(until) => {
                ApiError::new("account_locked", "Account is locked").with_details(
                    serde_json::json!({
                        "locked_until": until.to_rfc3339()
                    }),
                )
            }
            AuthError::AccountSuspended => {
                ApiError::new("account_suspended", "Account has been suspended")
            }
            AuthError::AccountNotActivated(reason) => ApiError::new(
                "account_not_activated",
                format!("Account not activated: {}", reason),
            ),
            AuthError::MfaRequired => {
                ApiError::new("mfa_required", "Multi-factor authentication required")
            }
            AuthError::MfaInvalidCode => ApiError::new("mfa_invalid", "Invalid MFA code"),
            AuthError::MfaNotEnabled => {
                ApiError::new("mfa_not_enabled", "MFA is not enabled for this account")
            }
            AuthError::MfaAlreadyEnabled => {
                ApiError::new("mfa_already_enabled", "MFA is already enabled for this account")
            }
            AuthError::MfaInvalidSecret => {
                ApiError::new("mfa_invalid_secret", "Invalid MFA secret format")
            }
            AuthError::MfaNoRecoveryCodes => {
                ApiError::new("mfa_no_recovery_codes", "No recovery codes remaining")
            }
            AuthError::PasswordResetExpired | AuthError::InvalidResetToken => {
                ApiError::new("reset_invalid", "Invalid or expired password reset token")
            }
            AuthError::ResetTokenUsed => {
                ApiError::new("reset_used", "Password reset token has already been used")
            }
            AuthError::PasswordTooWeak(msg) => ApiError::new("password_policy", msg),
            AuthError::InvalidPhoneFormat => {
                ApiError::new("invalid_phone", "Invalid phone number format")
            }
            AuthError::PhoneCodeExpired => {
                ApiError::new("phone_code_expired", "Phone verification code has expired")
            }
            AuthError::PhoneCodeInvalid => {
                ApiError::new("phone_code_invalid", "Invalid phone verification code")
            }
            AuthError::PhoneCodeRateLimited => ApiError::new(
                "rate_limited",
                "Please wait before requesting a new code",
            ),
            AuthError::PhoneCodeAlreadyUsed => {
                ApiError::new("phone_code_used", "Phone verification code already used")
            }
            AuthError::PhoneCodeMaxAttemptsExceeded => {
                ApiError::new("max_attempts", "Maximum verification attempts exceeded")
            }
            AuthError::SsoRequired(org) => ApiError::new(
                "sso_required",
                format!("SSO is required for organization: {}", org),
            ),
            AuthError::SsoFailed(msg) => {
                ApiError::new("sso_failed", format!("SSO authentication failed: {}", msg))
            }
            AuthError::SocialLoginFailed(msg) => {
                ApiError::new("social_login_failed", format!("Social login failed: {}", msg))
            }
            AuthError::UserNotFound(id) => {
                ApiError::new("user_not_found", format!("User not found: {}", id))
            }
            AuthError::EmailAlreadyVerified => {
                ApiError::new("already_verified", "Email is already verified")
            }
            AuthError::InvalidVerificationToken => {
                ApiError::new("invalid_verification_token", "Invalid email verification token")
            }
            AuthError::VerificationTokenExpired => {
                ApiError::new("verification_token_expired", "Email verification token has expired")
            }
            AuthError::VerificationTokenUsed => {
                ApiError::new("verification_token_used", "Email verification token has already been used")
            }
            AuthError::RefreshTokenReused => {
                ApiError::new("token_reused", "Refresh token has been reused (potential security issue)")
            }
            AuthError::Internal(msg) => {
                tracing::error!(error = %msg, "Internal error");
                ApiError::new("internal_error", "An internal error occurred")
            }
        }
    }
}

impl From<UserError> for ApiError {
    fn from(err: UserError) -> Self {
        match err {
            UserError::NotFound(id) => {
                ApiError::new("not_found", format!("Resource not found: {}", id))
            }
            UserError::AlreadyExists(msg) => ApiError::new("already_exists", msg),
            UserError::NotAuthorized(msg) => ApiError::new("forbidden", msg),
            UserError::LimitExceeded(msg) => ApiError::new("limit_exceeded", msg),
            UserError::InvalidData(msg) => ApiError::new("validation_error", msg),
            UserError::InvitationNotFound(_) => {
                ApiError::new("invitation_not_found", "Invitation not found or revoked")
            }
            UserError::InvitationExpired(_) => {
                ApiError::new("invitation_expired", "Invitation has expired")
            }
            UserError::InvitationEmailMismatch { .. } => {
                ApiError::new("invitation_email_mismatch", "Email does not match invitation")
            }
            UserError::OrganizationNotFound(id) => {
                ApiError::new("org_not_found", format!("Organization not found: {}", id))
            }
            UserError::OrganizationAlreadyExists(name) => {
                ApiError::new("already_exists", format!("Organization already exists: {}", name))
            }
            UserError::CannotDeletePersonalWorkspace => {
                ApiError::new("forbidden", "Cannot delete personal workspace")
            }
            UserError::MemberNotFound { org_id, user_id } => ApiError::new(
                "member_not_found",
                format!("Member {} not found in organization {}", user_id, org_id),
            ),
            UserError::AlreadyMember { org_id, user_id } => ApiError::new(
                "already_member",
                format!("User {} is already a member of organization {}", user_id, org_id),
            ),
            UserError::InvalidInvitation(msg) => ApiError::new("invalid_invitation", msg),
            UserError::LastOwner(org) => ApiError::new(
                "forbidden",
                format!("Cannot remove the last owner of organization {}", org),
            ),
            UserError::Suspended(id) => {
                ApiError::new("account_suspended", format!("User {} is suspended", id))
            }
            UserError::Locked { user_id, until } => {
                let msg = if let Some(until) = until {
                    format!("User {} is locked until {}", user_id, until)
                } else {
                    format!("User {} is locked", user_id)
                };
                ApiError::new("account_locked", msg)
            }
            UserError::EmailNotVerified(id) => {
                ApiError::new("email_not_verified", format!("Email not verified for user {}", id))
            }
            UserError::InvalidStatus { from, to } => ApiError::new(
                "invalid_status",
                format!("Cannot transition from {} to {}", from, to),
            ),
            UserError::UpdateFailed(msg) | UserError::DeleteFailed(msg) => {
                tracing::error!(error = %msg, "Operation failed");
                ApiError::new("internal_error", "An internal error occurred")
            }
            UserError::Database(msg) | UserError::Internal(msg) => {
                tracing::error!(error = %msg, "Internal error");
                ApiError::new("internal_error", "An internal error occurred")
            }
        }
    }
}

impl From<RbacError> for ApiError {
    fn from(err: RbacError) -> Self {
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
                ApiError::new("permission_denied", msg)
            }
            RbacError::RoleNotFound(id) => {
                ApiError::new("role_not_found", format!("Role not found: {}", id))
            }
            RbacError::RoleAlreadyAssigned { user_id, role_id } => ApiError::new(
                "role_already_assigned",
                format!("User {} already has role {}", user_id, role_id),
            ),
            RbacError::CannotModifyBuiltin(role) => ApiError::new(
                "cannot_modify_builtin",
                format!("Cannot modify built-in role: {}", role),
            ),
            RbacError::InvalidScope { scope_type, scope_id } => ApiError::new(
                "invalid_scope",
                format!("Invalid scope: {}:{}", scope_type, scope_id),
            ),
            RbacError::PermissionNotFound(name) => {
                ApiError::new("permission_not_found", format!("Permission not found: {}", name))
            }
            RbacError::RoleDuplicate { name, org_id } => ApiError::new(
                "role_duplicate",
                format!("Role '{}' already exists in organization {:?}", name, org_id),
            ),
            RbacError::RoleInUse(role) => ApiError::new(
                "role_in_use",
                format!("Role {} is in use and cannot be deleted", role),
            ),
            RbacError::Database(msg) | RbacError::Internal(msg) => {
                tracing::error!(error = %msg, "Internal error");
                ApiError::new("internal_error", "An internal error occurred")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_error_new() {
        let err = ApiError::new("test_code", "Test message");
        assert_eq!(err.code, "test_code");
        assert_eq!(err.message, "Test message");
        assert!(err.details.is_none());
    }

    #[test]
    fn test_api_error_with_details() {
        let err =
            ApiError::new("test", "message").with_details(serde_json::json!({"key": "value"}));
        assert!(err.details.is_some());
    }

    #[test]
    fn test_auth_error_conversion() {
        let err: ApiError = AuthError::InvalidCredentials.into();
        assert_eq!(err.code, "invalid_credentials");

        let err: ApiError = AuthError::TokenExpired.into();
        assert_eq!(err.code, "token_expired");

        let err: ApiError = AuthError::MfaRequired.into();
        assert_eq!(err.code, "mfa_required");
    }

    #[test]
    fn test_user_error_conversion() {
        let err: ApiError = UserError::NotFound("user_123".into()).into();
        assert_eq!(err.code, "not_found");

        let err: ApiError = UserError::NotAuthorized("access denied".into()).into();
        assert_eq!(err.code, "forbidden");
    }
}
