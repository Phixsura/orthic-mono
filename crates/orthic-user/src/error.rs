//! Error types for orthic-user.
//!
//! Integrates with OrthicError from orthic-common for unified error handling.
//!
//! Error code ranges (using 401 as module prefix):
//! - 401_xxxx: User/Organization errors
//! - 402_xxxx: Authentication errors
//! - 403_xxxx: RBAC errors

use orthic_common::{ErrorCode, IntoOrthicError, OrthicError};
use std::fmt;

// ============================================================
// UserError
// ============================================================

/// Errors related to user management.
#[derive(Debug, Clone)]
pub enum UserError {
    /// User not found.
    NotFound(String),

    /// User with this email already exists.
    AlreadyExists(String),

    /// User account is suspended.
    Suspended(String),

    /// User account is locked.
    Locked {
        user_id: String,
        until: Option<String>,
    },

    /// Email not verified.
    EmailNotVerified(String),

    /// Invalid user status transition.
    InvalidStatus { from: String, to: String },

    /// Failed to update user.
    UpdateFailed(String),

    /// Failed to delete user.
    DeleteFailed(String),

    /// Organization not found.
    OrganizationNotFound(String),

    /// Organization already exists.
    OrganizationAlreadyExists(String),

    /// Cannot delete personal workspace.
    CannotDeletePersonalWorkspace,

    /// Organization member not found.
    MemberNotFound { org_id: String, user_id: String },

    /// Already a member of this organization.
    AlreadyMember { org_id: String, user_id: String },

    /// Invitation is invalid or expired.
    InvalidInvitation(String),

    /// Cannot remove the last owner.
    LastOwner(String),

    /// Not authorized for operation.
    NotAuthorized(String),

    /// Limit exceeded.
    LimitExceeded(String),

    /// Invalid data.
    InvalidData(String),

    /// Invitation not found.
    InvitationNotFound(String),

    /// Invitation expired.
    InvitationExpired(String),

    /// Invitation email mismatch.
    InvitationEmailMismatch { expected: String, actual: String },

    /// Database error.
    Database(String),

    /// Internal error.
    Internal(String),
}

impl UserError {
    /// Get the error code.
    pub fn error_code(&self) -> ErrorCode {
        match self {
            UserError::NotFound(_) => ErrorCode::USER_NOT_FOUND,
            UserError::AlreadyExists(_) => ErrorCode::USER_ALREADY_EXISTS,
            UserError::Suspended(_) => ErrorCode::USER_SUSPENDED,
            UserError::Locked { .. } => ErrorCode::USER_LOCKED,
            UserError::EmailNotVerified(_) => ErrorCode::USER_EMAIL_NOT_VERIFIED,
            UserError::InvalidStatus { .. } => ErrorCode::USER_INVALID_STATUS,
            UserError::UpdateFailed(_) => ErrorCode::USER_UPDATE_FAILED,
            UserError::DeleteFailed(_) => ErrorCode::USER_DELETE_FAILED,
            UserError::OrganizationNotFound(_) => ErrorCode::ORG_NOT_FOUND,
            UserError::OrganizationAlreadyExists(_) => ErrorCode::ORG_ALREADY_EXISTS,
            UserError::CannotDeletePersonalWorkspace => ErrorCode::ORG_CANNOT_DELETE_PERSONAL,
            UserError::MemberNotFound { .. } => ErrorCode::ORG_MEMBER_NOT_FOUND,
            UserError::AlreadyMember { .. } => ErrorCode::ORG_MEMBER_ALREADY_EXISTS,
            UserError::InvalidInvitation(_) => ErrorCode::ORG_INVITATION_INVALID,
            UserError::LastOwner(_) => ErrorCode::ORG_LAST_OWNER,
            UserError::NotAuthorized(_) => ErrorCode::ORG_NOT_AUTHORIZED,
            UserError::LimitExceeded(_) => ErrorCode::ORG_LIMIT_EXCEEDED,
            UserError::InvalidData(_) => ErrorCode::ORG_INVALID_DATA,
            UserError::InvitationNotFound(_) => ErrorCode::ORG_INVITATION_NOT_FOUND,
            UserError::InvitationExpired(_) => ErrorCode::ORG_INVITATION_EXPIRED,
            UserError::InvitationEmailMismatch { .. } => ErrorCode::ORG_INVITATION_EMAIL_MISMATCH,
            UserError::Database(_) => ErrorCode::DATABASE,
            UserError::Internal(_) => ErrorCode::INTERNAL,
        }
    }
}

impl fmt::Display for UserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UserError::NotFound(id) => write!(f, "user not found: {}", id),
            UserError::AlreadyExists(email) => write!(f, "user already exists: {}", email),
            UserError::Suspended(id) => write!(f, "user suspended: {}", id),
            UserError::Locked { user_id, until } => {
                if let Some(t) = until {
                    write!(f, "user locked until {}: {}", t, user_id)
                } else {
                    write!(f, "user locked: {}", user_id)
                }
            }
            UserError::EmailNotVerified(id) => write!(f, "email not verified: {}", id),
            UserError::InvalidStatus { from, to } => {
                write!(f, "invalid status transition: {} -> {}", from, to)
            }
            UserError::UpdateFailed(msg) => write!(f, "update failed: {}", msg),
            UserError::DeleteFailed(msg) => write!(f, "delete failed: {}", msg),
            UserError::OrganizationNotFound(id) => write!(f, "organization not found: {}", id),
            UserError::OrganizationAlreadyExists(name) => {
                write!(f, "organization already exists: {}", name)
            }
            UserError::CannotDeletePersonalWorkspace => {
                write!(f, "cannot delete personal workspace")
            }
            UserError::MemberNotFound { org_id, user_id } => {
                write!(f, "member not found: org={}, user={}", org_id, user_id)
            }
            UserError::AlreadyMember { org_id, user_id } => {
                write!(f, "already a member: org={}, user={}", org_id, user_id)
            }
            UserError::InvalidInvitation(code) => write!(f, "invalid invitation: {}", code),
            UserError::LastOwner(org_id) => write!(f, "cannot remove last owner: {}", org_id),
            UserError::NotAuthorized(msg) => write!(f, "not authorized: {}", msg),
            UserError::LimitExceeded(msg) => write!(f, "limit exceeded: {}", msg),
            UserError::InvalidData(msg) => write!(f, "invalid data: {}", msg),
            UserError::InvitationNotFound(code) => write!(f, "invitation not found: {}", code),
            UserError::InvitationExpired(code) => write!(f, "invitation expired: {}", code),
            UserError::InvitationEmailMismatch { .. } => {
                // Don't leak email addresses in error messages
                write!(f, "invitation email does not match the invited address")
            }
            UserError::Database(msg) => write!(f, "database error: {}", msg),
            UserError::Internal(msg) => write!(f, "internal error: {}", msg),
        }
    }
}

impl std::error::Error for UserError {}

impl IntoOrthicError for UserError {
    fn into_orthic_error(self) -> OrthicError {
        OrthicError::new(self.error_code(), self.to_string())
    }
}

impl From<UserError> for OrthicError {
    fn from(e: UserError) -> Self {
        e.into_orthic_error()
    }
}

// ============================================================
// AuthError
// ============================================================

/// Errors related to authentication.
#[derive(Debug, Clone)]
pub enum AuthError {
    /// Invalid email or password.
    InvalidCredentials,

    /// Token has expired.
    TokenExpired,

    /// Token is invalid (malformed, wrong signature, etc).
    TokenInvalid(String),

    /// Token has been revoked.
    TokenRevoked,

    /// Session not found.
    SessionNotFound(String),

    /// Session has expired.
    SessionExpired,

    /// MFA is required but not provided.
    MfaRequired,

    /// Invalid MFA code.
    MfaInvalidCode,

    /// Password does not meet requirements.
    PasswordTooWeak(String),

    /// Password reset token expired.
    PasswordResetExpired,

    /// Invalid phone verification code.
    PhoneCodeInvalid,

    /// Phone verification code expired.
    PhoneCodeExpired,

    /// Invalid phone number format.
    InvalidPhoneFormat,

    /// Phone verification code rate limited.
    PhoneCodeRateLimited,

    /// Phone verification code already used.
    PhoneCodeAlreadyUsed,

    /// Phone verification code max attempts exceeded.
    PhoneCodeMaxAttemptsExceeded,

    /// MFA is already enabled for this user.
    MfaAlreadyEnabled,

    /// MFA is not enabled for this user.
    MfaNotEnabled,

    /// Invalid MFA secret format.
    MfaInvalidSecret,

    /// No recovery codes remaining.
    MfaNoRecoveryCodes,

    /// SSO is required for this organization.
    SsoRequired(String),

    /// SSO authentication failed.
    SsoFailed(String),

    /// Social login failed.
    SocialLoginFailed(String),

    /// Account is locked due to too many failed attempts.
    AccountLocked(chrono::DateTime<chrono::Utc>),

    /// Account is suspended.
    AccountSuspended,

    /// Account has not been activated yet.
    AccountNotActivated(String),

    /// User not found.
    UserNotFound(String),

    /// Invalid password reset token.
    InvalidResetToken,

    /// Password reset token has been used.
    ResetTokenUsed,

    /// Email already verified.
    EmailAlreadyVerified,

    /// Invalid email verification token.
    InvalidVerificationToken,

    /// Email verification token expired.
    VerificationTokenExpired,

    /// Email verification token has been used.
    VerificationTokenUsed,

    /// Refresh token was reused (potential token theft).
    RefreshTokenReused,

    /// Session limit exceeded for user.
    SessionLimitExceeded(u32),

    /// Internal error.
    Internal(String),
}

impl AuthError {
    /// Get the error code.
    pub fn error_code(&self) -> ErrorCode {
        match self {
            AuthError::InvalidCredentials => ErrorCode::AUTH_INVALID_CREDENTIALS,
            AuthError::TokenExpired => ErrorCode::AUTH_TOKEN_EXPIRED,
            AuthError::TokenInvalid(_) => ErrorCode::AUTH_TOKEN_INVALID,
            AuthError::TokenRevoked => ErrorCode::AUTH_TOKEN_REVOKED,
            AuthError::SessionNotFound(_) => ErrorCode::AUTH_SESSION_NOT_FOUND,
            AuthError::SessionExpired => ErrorCode::AUTH_SESSION_EXPIRED,
            AuthError::MfaRequired => ErrorCode::AUTH_MFA_REQUIRED,
            AuthError::MfaInvalidCode => ErrorCode::AUTH_MFA_INVALID_CODE,
            AuthError::PasswordTooWeak(_) => ErrorCode::AUTH_PASSWORD_TOO_WEAK,
            AuthError::PasswordResetExpired => ErrorCode::AUTH_PASSWORD_RESET_EXPIRED,
            AuthError::PhoneCodeInvalid => ErrorCode::AUTH_PHONE_CODE_INVALID,
            AuthError::PhoneCodeExpired => ErrorCode::AUTH_PHONE_CODE_EXPIRED,
            AuthError::InvalidPhoneFormat => ErrorCode::AUTH_PHONE_FORMAT_INVALID,
            AuthError::PhoneCodeRateLimited => ErrorCode::AUTH_PHONE_CODE_RATE_LIMITED,
            AuthError::PhoneCodeAlreadyUsed => ErrorCode::AUTH_PHONE_CODE_ALREADY_USED,
            AuthError::PhoneCodeMaxAttemptsExceeded => ErrorCode::AUTH_PHONE_CODE_MAX_ATTEMPTS,
            AuthError::MfaAlreadyEnabled => ErrorCode::AUTH_MFA_ALREADY_ENABLED,
            AuthError::MfaNotEnabled => ErrorCode::AUTH_MFA_NOT_ENABLED,
            AuthError::MfaInvalidSecret => ErrorCode::AUTH_MFA_INVALID_SECRET,
            AuthError::MfaNoRecoveryCodes => ErrorCode::AUTH_MFA_NO_RECOVERY_CODES,
            AuthError::SsoRequired(_) => ErrorCode::AUTH_SSO_REQUIRED,
            AuthError::SsoFailed(_) => ErrorCode::AUTH_SSO_FAILED,
            AuthError::SocialLoginFailed(_) => ErrorCode::AUTH_SOCIAL_LOGIN_FAILED,
            AuthError::AccountLocked(_) => ErrorCode::AUTH_ACCOUNT_LOCKED,
            AuthError::AccountSuspended => ErrorCode::AUTH_ACCOUNT_SUSPENDED,
            AuthError::AccountNotActivated(_) => ErrorCode::AUTH_ACCOUNT_NOT_ACTIVATED,
            AuthError::UserNotFound(_) => ErrorCode::USER_NOT_FOUND,
            AuthError::InvalidResetToken => ErrorCode::AUTH_PASSWORD_RESET_INVALID,
            AuthError::ResetTokenUsed => ErrorCode::AUTH_PASSWORD_RESET_USED,
            AuthError::EmailAlreadyVerified => ErrorCode::AUTH_EMAIL_ALREADY_VERIFIED,
            AuthError::InvalidVerificationToken => ErrorCode::AUTH_EMAIL_VERIFICATION_INVALID,
            AuthError::VerificationTokenExpired => ErrorCode::AUTH_EMAIL_VERIFICATION_EXPIRED,
            AuthError::VerificationTokenUsed => ErrorCode::AUTH_EMAIL_VERIFICATION_USED,
            AuthError::RefreshTokenReused => ErrorCode::AUTH_REFRESH_TOKEN_REUSED,
            AuthError::SessionLimitExceeded(_) => ErrorCode::AUTH_SESSION_LIMIT_EXCEEDED,
            AuthError::Internal(_) => ErrorCode::INTERNAL,
        }
    }

    /// Returns true if this error should be logged at warn level (security concern).
    pub fn is_security_event(&self) -> bool {
        matches!(
            self,
            AuthError::InvalidCredentials
                | AuthError::TokenRevoked
                | AuthError::AccountLocked(_)
                | AuthError::AccountSuspended
                | AuthError::RefreshTokenReused
                | AuthError::MfaInvalidCode
        )
    }
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::InvalidCredentials => write!(f, "invalid email or password"),
            AuthError::TokenExpired => write!(f, "token expired"),
            AuthError::TokenInvalid(reason) => write!(f, "invalid token: {}", reason),
            AuthError::TokenRevoked => write!(f, "token revoked"),
            AuthError::SessionNotFound(id) => write!(f, "session not found: {}", id),
            AuthError::SessionExpired => write!(f, "session expired"),
            AuthError::MfaRequired => write!(f, "MFA required"),
            AuthError::MfaInvalidCode => write!(f, "invalid MFA code"),
            AuthError::PasswordTooWeak(reason) => write!(f, "password too weak: {}", reason),
            AuthError::PasswordResetExpired => write!(f, "password reset link expired"),
            AuthError::PhoneCodeInvalid => write!(f, "invalid verification code"),
            AuthError::PhoneCodeExpired => write!(f, "verification code expired"),
            AuthError::InvalidPhoneFormat => write!(f, "invalid phone number format"),
            AuthError::PhoneCodeRateLimited => {
                write!(f, "please wait before requesting another code")
            }
            AuthError::PhoneCodeAlreadyUsed => write!(f, "verification code already used"),
            AuthError::PhoneCodeMaxAttemptsExceeded => write!(f, "too many failed attempts"),
            AuthError::MfaAlreadyEnabled => write!(f, "MFA is already enabled"),
            AuthError::MfaNotEnabled => write!(f, "MFA is not enabled"),
            AuthError::MfaInvalidSecret => write!(f, "invalid MFA secret format"),
            AuthError::MfaNoRecoveryCodes => write!(f, "no recovery codes remaining"),
            AuthError::SsoRequired(org) => write!(f, "SSO required for organization: {}", org),
            AuthError::SsoFailed(reason) => write!(f, "SSO authentication failed: {}", reason),
            AuthError::SocialLoginFailed(reason) => write!(f, "social login failed: {}", reason),
            AuthError::AccountLocked(until) => write!(f, "account locked until {}", until),
            AuthError::AccountSuspended => write!(f, "account suspended"),
            AuthError::AccountNotActivated(msg) => write!(f, "account not activated: {}", msg),
            AuthError::UserNotFound(id) => write!(f, "user not found: {}", id),
            AuthError::InvalidResetToken => write!(f, "invalid or expired reset token"),
            AuthError::ResetTokenUsed => write!(f, "reset token already used"),
            AuthError::EmailAlreadyVerified => write!(f, "email already verified"),
            AuthError::InvalidVerificationToken => {
                write!(f, "invalid or expired verification token")
            }
            AuthError::VerificationTokenExpired => write!(f, "verification token expired"),
            AuthError::VerificationTokenUsed => write!(f, "verification token already used"),
            AuthError::RefreshTokenReused => write!(f, "refresh token reused (potential theft)"),
            AuthError::SessionLimitExceeded(max) => {
                write!(
                    f,
                    "session limit exceeded: maximum {} sessions allowed",
                    max
                )
            }
            AuthError::Internal(msg) => write!(f, "internal error: {}", msg),
        }
    }
}

impl std::error::Error for AuthError {}

impl IntoOrthicError for AuthError {
    fn into_orthic_error(self) -> OrthicError {
        OrthicError::new(self.error_code(), self.to_string())
    }
}

impl From<AuthError> for OrthicError {
    fn from(e: AuthError) -> Self {
        e.into_orthic_error()
    }
}

// ============================================================
// RbacError
// ============================================================

/// Errors related to RBAC (Role-Based Access Control).
#[derive(Debug, Clone)]
pub enum RbacError {
    /// Permission denied for the requested operation.
    PermissionDenied {
        user_id: String,
        permission: String,
        resource: Option<String>,
    },

    /// Role not found.
    RoleNotFound(String),

    /// Role is already assigned to this user.
    RoleAlreadyAssigned { user_id: String, role_id: String },

    /// Cannot modify built-in role.
    CannotModifyBuiltin(String),

    /// Invalid scope for role assignment.
    InvalidScope {
        scope_type: String,
        scope_id: String,
    },

    /// Permission not found.
    PermissionNotFound(String),

    /// Role name already exists.
    RoleDuplicate {
        name: String,
        org_id: Option<String>,
    },

    /// Role is still in use (has active assignments).
    RoleInUse(String),

    /// Database error.
    Database(String),

    /// Internal error.
    Internal(String),
}

impl RbacError {
    /// Get the error code.
    pub fn error_code(&self) -> ErrorCode {
        match self {
            RbacError::PermissionDenied { .. } => ErrorCode::RBAC_PERMISSION_DENIED,
            RbacError::RoleNotFound(_) => ErrorCode::RBAC_ROLE_NOT_FOUND,
            RbacError::RoleAlreadyAssigned { .. } => ErrorCode::RBAC_ROLE_ALREADY_ASSIGNED,
            RbacError::CannotModifyBuiltin(_) => ErrorCode::RBAC_CANNOT_MODIFY_BUILTIN,
            RbacError::InvalidScope { .. } => ErrorCode::RBAC_INVALID_SCOPE,
            RbacError::PermissionNotFound(_) => ErrorCode::RBAC_PERMISSION_NOT_FOUND,
            RbacError::RoleDuplicate { .. } => ErrorCode::RBAC_ROLE_DUPLICATE,
            RbacError::RoleInUse(_) => ErrorCode::RBAC_ROLE_IN_USE,
            RbacError::Database(_) => ErrorCode::DATABASE,
            RbacError::Internal(_) => ErrorCode::INTERNAL,
        }
    }
}

impl fmt::Display for RbacError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RbacError::PermissionDenied {
                user_id,
                permission,
                resource,
            } => {
                if let Some(res) = resource {
                    write!(
                        f,
                        "permission denied: user={} permission={} resource={}",
                        user_id, permission, res
                    )
                } else {
                    write!(
                        f,
                        "permission denied: user={} permission={}",
                        user_id, permission
                    )
                }
            }
            RbacError::RoleNotFound(id) => write!(f, "role not found: {}", id),
            RbacError::RoleAlreadyAssigned { user_id, role_id } => {
                write!(
                    f,
                    "role already assigned: user={} role={}",
                    user_id, role_id
                )
            }
            RbacError::CannotModifyBuiltin(id) => {
                write!(f, "cannot modify built-in role: {}", id)
            }
            RbacError::InvalidScope {
                scope_type,
                scope_id,
            } => {
                write!(f, "invalid scope: type={} id={}", scope_type, scope_id)
            }
            RbacError::PermissionNotFound(name) => write!(f, "permission not found: {}", name),
            RbacError::RoleDuplicate { name, org_id } => {
                if let Some(oid) = org_id {
                    write!(f, "role name already exists: {} in org={}", name, oid)
                } else {
                    write!(f, "role name already exists: {}", name)
                }
            }
            RbacError::RoleInUse(id) => write!(f, "role is still in use: {}", id),
            RbacError::Database(msg) => write!(f, "database error: {}", msg),
            RbacError::Internal(msg) => write!(f, "internal error: {}", msg),
        }
    }
}

impl std::error::Error for RbacError {}

impl IntoOrthicError for RbacError {
    fn into_orthic_error(self) -> OrthicError {
        OrthicError::new(self.error_code(), self.to_string())
    }
}

impl From<RbacError> for OrthicError {
    fn from(e: RbacError) -> Self {
        e.into_orthic_error()
    }
}

// ============================================================
// Conversions
// ============================================================

impl From<UserError> for AuthError {
    fn from(e: UserError) -> Self {
        match e {
            UserError::NotFound(id) => AuthError::UserNotFound(id),
            UserError::Suspended(_) => AuthError::AccountSuspended,
            UserError::Locked { user_id: _, until } => {
                // Parse the until string to DateTime if present, otherwise use current time
                if let Some(until_str) = until {
                    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&until_str) {
                        AuthError::AccountLocked(dt.with_timezone(&chrono::Utc))
                    } else {
                        AuthError::AccountLocked(chrono::Utc::now())
                    }
                } else {
                    AuthError::AccountLocked(chrono::Utc::now())
                }
            }
            _ => AuthError::Internal(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_error_codes() {
        assert_eq!(
            UserError::NotFound("test".into()).error_code(),
            ErrorCode::USER_NOT_FOUND
        );
        assert_eq!(
            UserError::AlreadyExists("test@example.com".into()).error_code(),
            ErrorCode::USER_ALREADY_EXISTS
        );
    }

    #[test]
    fn test_auth_error_codes() {
        assert_eq!(
            AuthError::InvalidCredentials.error_code(),
            ErrorCode::AUTH_INVALID_CREDENTIALS
        );
        assert_eq!(
            AuthError::TokenExpired.error_code(),
            ErrorCode::AUTH_TOKEN_EXPIRED
        );
        assert_eq!(
            AuthError::RefreshTokenReused.error_code(),
            ErrorCode::AUTH_REFRESH_TOKEN_REUSED
        );
    }

    #[test]
    fn test_rbac_error_codes() {
        assert_eq!(
            RbacError::PermissionDenied {
                user_id: "usr_test".into(),
                permission: "endpoint.create".into(),
                resource: None,
            }
            .error_code(),
            ErrorCode::RBAC_PERMISSION_DENIED
        );
    }

    #[test]
    fn test_auth_error_security_events() {
        assert!(AuthError::InvalidCredentials.is_security_event());
        assert!(AuthError::RefreshTokenReused.is_security_event());
        assert!(!AuthError::TokenExpired.is_security_event());
    }

    #[test]
    fn test_into_orthic_error() {
        let user_err = UserError::NotFound("usr_123".into());
        let orthic_err: OrthicError = user_err.into();
        assert_eq!(orthic_err.error_code(), 4010001);

        let auth_err = AuthError::TokenExpired;
        let orthic_err: OrthicError = auth_err.into();
        assert_eq!(orthic_err.error_code(), 4020002);

        let rbac_err = RbacError::PermissionDenied {
            user_id: "usr_test".into(),
            permission: "test".into(),
            resource: None,
        };
        let orthic_err: OrthicError = rbac_err.into();
        assert_eq!(orthic_err.error_code(), 4030001);
    }
}
