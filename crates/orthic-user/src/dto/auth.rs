//! Authentication DTOs.

use serde::{Deserialize, Serialize};

use crate::types::User;

// ============================================================
// Login
// ============================================================

/// Login request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginDto {
    /// User email.
    pub email: String,

    /// User password.
    pub password: String,

    /// Optional organization ID.
    pub organization_id: Option<String>,

    /// Client IP address (for audit).
    pub ip_address: Option<String>,

    /// Client user agent (for audit).
    pub user_agent: Option<String>,
}

/// Login result DTO.
#[derive(Debug, Clone)]
pub enum LoginResultDto {
    /// Login successful.
    Success(LoginSuccessDto),

    /// MFA verification required.
    MfaRequired(MfaRequiredDto),

    /// Organization selection required.
    OrgSelectionRequired(OrgSelectionDto),
}

/// Successful login response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginSuccessDto {
    /// Access token.
    pub access_token: String,

    /// Access token expiration (Unix timestamp).
    pub access_token_expires_at: i64,

    /// Refresh token.
    pub refresh_token: String,

    /// Refresh token expiration (Unix timestamp).
    pub refresh_token_expires_at: i64,

    /// User information.
    pub user: UserInfoDto,
}

/// MFA required response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaRequiredDto {
    /// Temporary MFA token.
    pub mfa_token: String,

    /// Available MFA methods.
    pub methods: Vec<String>,

    /// Token expiration (Unix timestamp).
    pub expires_at: i64,
}

/// Organization selection required response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgSelectionDto {
    /// Temporary selection token.
    pub selection_token: String,

    /// Available organizations.
    pub organizations: Vec<OrgInfoDto>,

    /// Token expiration (Unix timestamp).
    pub expires_at: i64,
}

/// Organization info for selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgInfoDto {
    pub id: String,
    pub name: String,
    pub role: String,
}

// ============================================================
// Logout
// ============================================================

/// Logout request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogoutDto {
    /// Session ID to revoke.
    pub session_id: String,

    /// Revoke all sessions for this user.
    pub revoke_all: bool,
}

// ============================================================
// Token Refresh
// ============================================================

/// Refresh token request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshTokenDto {
    /// Refresh token.
    pub refresh_token: String,
}

/// Token pair response DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenPairDto {
    /// Access token.
    pub access_token: String,

    /// Access token expiration (Unix timestamp).
    pub access_token_expires_at: i64,

    /// Refresh token.
    pub refresh_token: String,

    /// Refresh token expiration (Unix timestamp).
    pub refresh_token_expires_at: i64,
}

// ============================================================
// MFA
// ============================================================

/// MFA verification request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaVerifyDto {
    /// MFA token from login.
    pub mfa_token: String,

    /// TOTP code.
    pub code: String,
}

/// MFA verification result.
#[derive(Debug, Clone)]
pub struct MfaVerifyResultDto {
    /// Token pair.
    pub tokens: TokenPairDto,

    /// User information.
    pub user: UserInfoDto,
}

/// MFA enable request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaEnableDto {
    /// User ID.
    pub user_id: String,
}

/// MFA enable response DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaEnableResultDto {
    /// TOTP secret (base32 encoded).
    pub secret: String,

    /// QR code URL for authenticator apps.
    pub qr_code_url: String,

    /// Recovery codes.
    pub recovery_codes: Vec<String>,
}

/// MFA disable request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MfaDisableDto {
    /// User ID.
    pub user_id: String,

    /// Current password for verification.
    pub password: String,
}

// ============================================================
// Password Reset
// ============================================================

/// Password reset request DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetRequestDto {
    /// User email.
    pub email: String,
}

/// Password reset confirm DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordResetConfirmDto {
    /// Reset token.
    pub token: String,

    /// New password.
    pub new_password: String,
}

// ============================================================
// User Info (shared response type)
// ============================================================

/// User information DTO.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfoDto {
    pub id: String,
    pub email: String,
    pub email_verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    pub phone_verified: bool,
    pub mfa_enabled: bool,
    pub locale: String,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<User> for UserInfoDto {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            email: user.email,
            email_verified: user.email_verified,
            display_name: user.display_name,
            avatar_url: user.avatar_url,
            phone: user.phone,
            phone_verified: user.phone_verified,
            mfa_enabled: user.mfa_enabled,
            locale: user.locale,
            status: user.status.as_str().to_string(),
            created_at: user.created_at.timestamp(),
            updated_at: user.updated_at.timestamp(),
        }
    }
}

impl From<&User> for UserInfoDto {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.clone(),
            email: user.email.clone(),
            email_verified: user.email_verified,
            display_name: user.display_name.clone(),
            avatar_url: user.avatar_url.clone(),
            phone: user.phone.clone(),
            phone_verified: user.phone_verified,
            mfa_enabled: user.mfa_enabled,
            locale: user.locale.clone(),
            status: user.status.as_str().to_string(),
            created_at: user.created_at.timestamp(),
            updated_at: user.updated_at.timestamp(),
        }
    }
}
