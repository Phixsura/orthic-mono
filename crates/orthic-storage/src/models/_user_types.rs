//! User-specific types, enums, and business logic extensions.
//!
//! This module provides:
//! - Enums with FromStr/as_str for database string ↔ Rust enum conversion
//! - ID prefix constants
//! - Business method extensions for entity types
//!
//! Guarded by `#[cfg(feature = "user")]` - only included when orthic-user depends on this crate.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

// Re-import entity types for extension
use super::{Organization, OrganizationInvitation, User, UserSession, UserSessionChangeset};

// Type aliases for compatibility with existing code
/// Alias for UserSession - used in orthic-user for backwards compatibility.
pub type Session = UserSession;
/// Alias for UserSessionChangeset - used in orthic-user for backwards compatibility.
pub type SessionChangeset = UserSessionChangeset;

// ============================================================
// ID Prefixes (consistent with orthic-common conventions)
// ============================================================

/// ID prefixes used throughout orthic-user.
pub mod id_prefix {
    pub const USER: &str = "usr_";
    pub const ORGANIZATION: &str = "org_";
    pub const ORGANIZATION_MEMBER: &str = "om_";
    pub const PROJECT: &str = "proj_";
    pub const PROJECT_MEMBER: &str = "pm_";
    pub const SESSION: &str = "sess_";
    pub const ROLE: &str = "role_";
    pub const PERMISSION: &str = "perm_";
    pub const ROLE_ASSIGNMENT: &str = "ra_";
    pub const IDENTITY_PROVIDER: &str = "idp_";
    pub const USER_IDENTITY: &str = "uid_";
    pub const INVITATION: &str = "inv_";
    pub const SOCIAL_ACCOUNT: &str = "sa_";
    pub const PASSWORD_RESET_TOKEN: &str = "prt_";
    pub const PHONE_VERIFICATION: &str = "pvc_";
    pub const AUTH_AUDIT_LOG: &str = "aal_";
    pub const RESOURCE_PERMISSION: &str = "rp_";
}

// ============================================================
// User Status
// ============================================================

/// User status in the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserStatus {
    /// Email verification pending.
    #[default]
    Pending,
    /// Active user.
    Active,
    /// Temporarily suspended by admin.
    Suspended,
    /// Locked due to failed login attempts.
    Locked,
}

impl UserStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            UserStatus::Pending => "pending",
            UserStatus::Active => "active",
            UserStatus::Suspended => "suspended",
            UserStatus::Locked => "locked",
        }
    }

    /// Returns true if the user can authenticate.
    pub fn can_authenticate(&self) -> bool {
        matches!(self, UserStatus::Active)
    }
}

impl FromStr for UserStatus {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(UserStatus::Pending),
            "active" => Ok(UserStatus::Active),
            "suspended" => Ok(UserStatus::Suspended),
            "locked" => Ok(UserStatus::Locked),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for UserStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// Organization Type
// ============================================================

/// Type of organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationType {
    /// Personal workspace (auto-created on registration).
    Personal,
    /// Team/group organization.
    #[default]
    Team,
    /// Enterprise organization with SSO.
    Enterprise,
}

impl OrganizationType {
    pub fn as_str(&self) -> &'static str {
        match self {
            OrganizationType::Personal => "personal",
            OrganizationType::Team => "team",
            OrganizationType::Enterprise => "enterprise",
        }
    }
}

impl FromStr for OrganizationType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "personal" => Ok(OrganizationType::Personal),
            "team" => Ok(OrganizationType::Team),
            "enterprise" => Ok(OrganizationType::Enterprise),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for OrganizationType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// Auth Method
// ============================================================

/// Authentication method used to create a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMethod {
    /// Password authentication.
    Password,
    /// SSO (OIDC/SAML).
    Sso,
    /// Phone verification code.
    Phone,
    /// Social login (Google, GitHub, etc).
    Social,
    /// API key authentication.
    ApiKey,
}

impl AuthMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthMethod::Password => "password",
            AuthMethod::Sso => "sso",
            AuthMethod::Phone => "phone",
            AuthMethod::Social => "social",
            AuthMethod::ApiKey => "api_key",
        }
    }
}

impl FromStr for AuthMethod {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "password" => Ok(AuthMethod::Password),
            "sso" => Ok(AuthMethod::Sso),
            "phone" => Ok(AuthMethod::Phone),
            "social" => Ok(AuthMethod::Social),
            "api_key" => Ok(AuthMethod::ApiKey),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for AuthMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// SSO Protocol
// ============================================================

/// SSO protocol type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SsoProtocol {
    /// OpenID Connect.
    Oidc,
    /// SAML 2.0.
    Saml,
}

impl SsoProtocol {
    pub fn as_str(&self) -> &'static str {
        match self {
            SsoProtocol::Oidc => "oidc",
            SsoProtocol::Saml => "saml",
        }
    }
}

impl FromStr for SsoProtocol {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "oidc" => Ok(SsoProtocol::Oidc),
            "saml" => Ok(SsoProtocol::Saml),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for SsoProtocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// IdP Status
// ============================================================

/// IdP status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdpStatus {
    /// Not yet configured.
    Inactive,
    /// Active and usable.
    Active,
    /// Temporarily disabled.
    Disabled,
}

impl IdpStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            IdpStatus::Inactive => "inactive",
            IdpStatus::Active => "active",
            IdpStatus::Disabled => "disabled",
        }
    }
}

impl FromStr for IdpStatus {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "inactive" => Ok(IdpStatus::Inactive),
            "active" => Ok(IdpStatus::Active),
            "disabled" => Ok(IdpStatus::Disabled),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for IdpStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// Social Provider
// ============================================================

/// Social login provider type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialProvider {
    Google,
    GitHub,
    WeChat,
    Apple,
}

impl SocialProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            SocialProvider::Google => "google",
            SocialProvider::GitHub => "github",
            SocialProvider::WeChat => "wechat",
            SocialProvider::Apple => "apple",
        }
    }
}

impl FromStr for SocialProvider {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "google" => Ok(SocialProvider::Google),
            "github" => Ok(SocialProvider::GitHub),
            "wechat" => Ok(SocialProvider::WeChat),
            "apple" => Ok(SocialProvider::Apple),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for SocialProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// Auth Audit Event
// ============================================================

/// Authentication audit event type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthAuditEvent {
    LoginSuccess,
    LoginFailed,
    Logout,
    TokenRefresh,
    PasswordChange,
    PasswordReset,
    MfaEnabled,
    MfaDisabled,
    SessionRevoked,
    UserLocked,
    UserUnlocked,
    SsoLogin,
    SocialLogin,
    /// Unknown event type (preserves original string for debugging).
    #[serde(other)]
    Unknown,
}

impl AuthAuditEvent {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthAuditEvent::LoginSuccess => "login_success",
            AuthAuditEvent::LoginFailed => "login_failed",
            AuthAuditEvent::Logout => "logout",
            AuthAuditEvent::TokenRefresh => "token_refresh",
            AuthAuditEvent::PasswordChange => "password_change",
            AuthAuditEvent::PasswordReset => "password_reset",
            AuthAuditEvent::MfaEnabled => "mfa_enabled",
            AuthAuditEvent::MfaDisabled => "mfa_disabled",
            AuthAuditEvent::SessionRevoked => "session_revoked",
            AuthAuditEvent::UserLocked => "user_locked",
            AuthAuditEvent::UserUnlocked => "user_unlocked",
            AuthAuditEvent::SsoLogin => "sso_login",
            AuthAuditEvent::SocialLogin => "social_login",
            AuthAuditEvent::Unknown => "unknown",
        }
    }
}

impl FromStr for AuthAuditEvent {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "login_success" => Ok(AuthAuditEvent::LoginSuccess),
            "login_failed" => Ok(AuthAuditEvent::LoginFailed),
            "logout" => Ok(AuthAuditEvent::Logout),
            "token_refresh" => Ok(AuthAuditEvent::TokenRefresh),
            "password_change" => Ok(AuthAuditEvent::PasswordChange),
            "password_reset" => Ok(AuthAuditEvent::PasswordReset),
            "mfa_enabled" => Ok(AuthAuditEvent::MfaEnabled),
            "mfa_disabled" => Ok(AuthAuditEvent::MfaDisabled),
            "session_revoked" => Ok(AuthAuditEvent::SessionRevoked),
            "user_locked" => Ok(AuthAuditEvent::UserLocked),
            "user_unlocked" => Ok(AuthAuditEvent::UserUnlocked),
            "sso_login" => Ok(AuthAuditEvent::SsoLogin),
            "social_login" => Ok(AuthAuditEvent::SocialLogin),
            _ => Ok(AuthAuditEvent::Unknown),
        }
    }
}

impl std::fmt::Display for AuthAuditEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================
// Business Method Extensions
// ============================================================

/// Extension trait for User entity.
pub trait UserExt {
    /// Get parsed status enum.
    fn status_enum(&self) -> UserStatus;

    /// Check if user can currently authenticate.
    fn can_authenticate(&self) -> bool;

    /// Check if user is soft-deleted.
    fn is_deleted(&self) -> bool;
}

impl UserExt for User {
    fn status_enum(&self) -> UserStatus {
        self.status.parse().unwrap_or_default()
    }

    fn can_authenticate(&self) -> bool {
        let status = self.status_enum();
        if !status.can_authenticate() {
            return false;
        }

        if let Some(locked_until) = self.locked_until {
            if locked_until > Utc::now() {
                return false;
            }
        }

        true
    }

    fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}

/// Extension trait for UserSession entity.
pub trait UserSessionExt {
    /// Get parsed auth method enum.
    fn auth_method_enum(&self) -> AuthMethod;

    /// Check if session is currently valid.
    fn is_valid(&self) -> bool;
}

impl UserSessionExt for UserSession {
    fn auth_method_enum(&self) -> AuthMethod {
        self.auth_method.parse().unwrap_or(AuthMethod::Password)
    }

    fn is_valid(&self) -> bool {
        self.revoked_at.is_none() && self.expires_at > Utc::now()
    }
}

/// Extension trait for Organization entity.
pub trait OrganizationExt {
    /// Get parsed status enum.
    fn status_enum(&self) -> OrganizationStatus;

    /// Get parsed org_type enum.
    fn org_type_enum(&self) -> OrganizationType;

    /// Check if this is a personal workspace.
    fn is_personal(&self) -> bool;
}

/// Organization status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrganizationStatus {
    #[default]
    Active,
    Suspended,
    Deleted,
}

impl OrganizationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            OrganizationStatus::Active => "active",
            OrganizationStatus::Suspended => "suspended",
            OrganizationStatus::Deleted => "deleted",
        }
    }
}

impl FromStr for OrganizationStatus {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "active" => Ok(OrganizationStatus::Active),
            "suspended" => Ok(OrganizationStatus::Suspended),
            "deleted" => Ok(OrganizationStatus::Deleted),
            _ => Err(()),
        }
    }
}

impl OrganizationExt for Organization {
    fn status_enum(&self) -> OrganizationStatus {
        self.status.parse().unwrap_or_default()
    }

    fn org_type_enum(&self) -> OrganizationType {
        self.org_type.parse().unwrap_or_default()
    }

    fn is_personal(&self) -> bool {
        self.org_type_enum() == OrganizationType::Personal
    }
}

/// Extension trait for OrganizationInvitation entity.
pub trait OrganizationInvitationExt {
    /// Check if invitation is still valid.
    fn is_valid(&self) -> bool;
}

impl OrganizationInvitationExt for OrganizationInvitation {
    fn is_valid(&self) -> bool {
        // Check expiration
        if let Some(expires) = self.expires_at {
            if expires < Utc::now() {
                return false;
            }
        }

        // Check use count
        if let Some(max) = self.max_uses {
            if self.use_count >= max {
                return false;
            }
        }

        true
    }
}

// NOTE: RoleAssignmentExt removed - no role_assignments table yet.
// Add back when role_assignments table is created.

// ============================================================
// Helper Types (not database-backed)
// ============================================================

/// Data for creating a new user.
#[derive(Debug, Clone)]
pub struct CreateUser {
    pub email: String,
    pub display_name: Option<String>,
    pub password_hash: Option<String>,
    pub locale: Option<String>,
    pub phone: Option<String>,
}

/// Data for updating a user.
#[derive(Debug, Clone, Default)]
pub struct UpdateUser {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub locale: Option<String>,
    pub phone: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_status_conversion() {
        assert_eq!(UserStatus::Active.as_str(), "active");
        assert_eq!(
            "locked".parse::<UserStatus>().ok(),
            Some(UserStatus::Locked)
        );
        assert_eq!("invalid".parse::<UserStatus>().ok(), None);
    }

    #[test]
    fn test_organization_type_conversion() {
        assert_eq!(OrganizationType::Personal.as_str(), "personal");
        assert_eq!(
            "enterprise".parse::<OrganizationType>().ok(),
            Some(OrganizationType::Enterprise)
        );
    }

    #[test]
    fn test_auth_method_conversion() {
        assert_eq!(AuthMethod::Password.as_str(), "password");
        assert_eq!("sso".parse::<AuthMethod>().ok(), Some(AuthMethod::Sso));
    }

    #[test]
    fn test_social_provider_conversion() {
        assert_eq!(SocialProvider::Google.as_str(), "google");
        assert_eq!(SocialProvider::GitHub.as_str(), "github");
        assert_eq!(
            "wechat".parse::<SocialProvider>().ok(),
            Some(SocialProvider::WeChat)
        );
        assert_eq!("invalid".parse::<SocialProvider>().ok(), None);
    }

    #[test]
    fn test_sso_protocol_conversion() {
        assert_eq!(SsoProtocol::Oidc.as_str(), "oidc");
        assert_eq!(SsoProtocol::Saml.as_str(), "saml");
        assert_eq!("oidc".parse::<SsoProtocol>().ok(), Some(SsoProtocol::Oidc));
    }

    #[test]
    fn test_idp_status_conversion() {
        assert_eq!(IdpStatus::Active.as_str(), "active");
        assert_eq!(
            "disabled".parse::<IdpStatus>().ok(),
            Some(IdpStatus::Disabled)
        );
    }

    #[test]
    fn test_auth_audit_event_as_str() {
        assert_eq!(AuthAuditEvent::LoginSuccess.as_str(), "login_success");
        assert_eq!(AuthAuditEvent::MfaEnabled.as_str(), "mfa_enabled");
        assert_eq!(AuthAuditEvent::Unknown.as_str(), "unknown");
    }

    #[test]
    fn test_user_status_default() {
        assert_eq!(UserStatus::default(), UserStatus::Pending);
    }

    #[test]
    fn test_organization_type_default() {
        assert_eq!(OrganizationType::default(), OrganizationType::Team);
    }
}
