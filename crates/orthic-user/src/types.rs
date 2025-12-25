//! Core types for orthic-user.
//!
//! These types map directly to the database schema defined in
//! `orthic-storage/migrations/007_users.sql`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::str::FromStr;

// ============================================================
// Serde Helper Functions
// ============================================================

/// Serde default function that returns true.
fn default_true() -> bool {
    true
}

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
// User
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


/// A user in the system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    /// Unique identifier (usr_xxx).
    pub id: String,

    /// Primary email address.
    pub email: String,

    /// Whether email is verified.
    pub email_verified: bool,

    /// Display name (optional).
    pub display_name: Option<String>,

    /// Avatar URL (optional).
    pub avatar_url: Option<String>,

    /// Locale preference (e.g., "zh-CN", "en-US").
    pub locale: String,

    /// Phone number in E.164 format (optional).
    pub phone: Option<String>,

    /// Whether phone is verified.
    pub phone_verified: bool,

    /// Whether MFA is enabled.
    pub mfa_enabled: bool,

    /// Account status.
    pub status: UserStatus,

    /// Failed login attempt count.
    pub failed_login_count: i32,

    /// Account locked until this time (if locked).
    pub locked_until: Option<DateTime<Utc>>,

    /// Last successful login time.
    pub last_login_at: Option<DateTime<Utc>>,

    /// Last login IP address.
    pub last_login_ip: Option<IpAddr>,

    /// When the account was created.
    pub created_at: DateTime<Utc>,

    /// When the account was last updated.
    pub updated_at: DateTime<Utc>,

    /// Soft delete timestamp.
    pub deleted_at: Option<DateTime<Utc>>,
}

impl User {
    /// Check if user can currently authenticate.
    pub fn can_authenticate(&self) -> bool {
        if !self.status.can_authenticate() {
            return false;
        }

        if let Some(locked_until) = self.locked_until {
            if locked_until > Utc::now() {
                return false;
            }
        }

        true
    }

    /// Check if user is soft-deleted.
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }
}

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

// ============================================================
// Organization
// ============================================================

/// Type of organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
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


/// An organization (tenant) in the system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Organization {
    /// Unique identifier (org_xxx).
    pub id: String,

    /// Organization name.
    pub name: String,

    /// Optional description.
    pub description: Option<String>,

    /// Organization type.
    pub org_type: OrganizationType,

    /// Whether SSO is required for this organization.
    pub sso_required: bool,

    /// Allowed email domains for SSO.
    pub allowed_email_domains: Option<Vec<String>>,

    /// Security policy settings (JSON).
    pub security_policy: serde_json::Value,

    /// When the organization was created.
    pub created_at: DateTime<Utc>,

    /// When the organization was last updated.
    pub updated_at: DateTime<Utc>,

    /// Soft delete timestamp.
    pub deleted_at: Option<DateTime<Utc>>,
}

impl Organization {
    /// Check if this is a personal workspace.
    pub fn is_personal(&self) -> bool {
        self.org_type == OrganizationType::Personal
    }
}

/// A user's membership in an organization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationMember {
    /// Unique identifier (om_xxx).
    pub id: String,

    /// Organization ID.
    pub organization_id: String,

    /// User ID.
    pub user_id: String,

    /// Role within the organization (owner/admin/member).
    pub role: String,

    /// Who invited this member (optional).
    pub invited_by: Option<String>,

    /// When the user joined.
    pub joined_at: DateTime<Utc>,
}

/// An invitation to join an organization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationInvitation {
    /// Unique identifier (inv_xxx).
    pub id: String,

    /// Target organization.
    pub organization_id: String,

    /// Secure invitation code (32+ chars).
    pub code: String,

    /// Role the invitee will receive.
    pub role: String,

    /// Optional: restrict to specific email.
    pub email: Option<String>,

    /// Optional: max number of uses.
    pub max_uses: Option<i32>,

    /// Current use count.
    pub use_count: i32,

    /// Who created this invitation.
    pub created_by: String,

    /// Optional expiration time.
    pub expires_at: Option<DateTime<Utc>>,

    /// When invitation was created.
    pub created_at: DateTime<Utc>,
}

impl OrganizationInvitation {
    /// Check if invitation is still valid.
    pub fn is_valid(&self) -> bool {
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

// ============================================================
// Project
// ============================================================

/// A project within an organization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    /// Unique identifier (proj_xxx).
    pub id: String,

    /// Parent organization.
    pub organization_id: String,

    /// Project name.
    pub name: String,

    /// Optional description.
    pub description: Option<String>,

    /// Project owner user ID.
    pub owner_user_id: Option<String>,

    /// Whether this is the default project for the org.
    pub is_default: bool,

    /// Additional metadata.
    pub metadata: serde_json::Value,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,

    /// Updated timestamp.
    pub updated_at: DateTime<Utc>,

    /// Soft delete timestamp.
    pub deleted_at: Option<DateTime<Utc>>,
}

/// A user's membership in a project.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMember {
    /// Unique identifier (pm_xxx).
    pub id: String,

    /// Project ID.
    pub project_id: String,

    /// User ID.
    pub user_id: String,

    /// Role (owner/admin/member/viewer).
    pub role: String,

    /// Who invited this member.
    pub invited_by: Option<String>,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

// ============================================================
// Session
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
}

impl AuthMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthMethod::Password => "password",
            AuthMethod::Sso => "sso",
            AuthMethod::Phone => "phone",
            AuthMethod::Social => "social",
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
            _ => Err(()),
        }
    }
}

/// A user session (for refresh token tracking).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Unique identifier (sess_xxx).
    pub id: String,

    /// User who owns this session.
    pub user_id: String,

    /// Hash of the refresh token.
    pub token_hash: String,

    /// Token family for rotation detection.
    pub token_family: String,

    /// How the session was created.
    pub auth_method: AuthMethod,

    /// Current organization context (optional).
    pub organization_id: Option<String>,

    /// IP address of the client.
    pub ip_address: Option<IpAddr>,

    /// User agent string.
    pub user_agent: Option<String>,

    /// When the refresh token expires.
    pub expires_at: DateTime<Utc>,

    /// Last activity time.
    pub last_active_at: DateTime<Utc>,

    /// When the session was revoked (if revoked).
    pub revoked_at: Option<DateTime<Utc>>,

    /// When the session was created.
    pub created_at: DateTime<Utc>,
}

impl Session {
    /// Check if session is currently valid.
    pub fn is_valid(&self) -> bool {
        self.revoked_at.is_none() && self.expires_at > Utc::now()
    }
}

// ============================================================
// Identity Provider (SSO)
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

/// An identity provider configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityProvider {
    /// Unique identifier (idp_xxx).
    pub id: String,

    /// Parent organization.
    pub organization_id: String,

    /// Display name.
    pub name: String,

    /// SSO protocol.
    pub protocol: SsoProtocol,

    /// Current status.
    pub status: IdpStatus,

    /// OIDC: Issuer URL.
    pub oidc_issuer_url: Option<String>,

    /// OIDC: Client ID.
    pub oidc_client_id: Option<String>,

    /// OIDC: Requested scopes.
    pub oidc_scopes: Vec<String>,

    /// SAML: SP Entity ID.
    pub saml_entity_id: Option<String>,

    /// SAML: IdP SSO URL.
    pub saml_sso_url: Option<String>,

    /// SAML: IdP certificate (PEM).
    pub saml_certificate: Option<String>,

    /// SAML: NameID format.
    pub saml_nameid_format: String,

    /// SAML: Sign AuthnRequest.
    pub saml_sign_requests: bool,

    /// SAML: Require signed responses (default: true for security).
    /// Set to false only for testing or legacy IdPs that don't sign responses.
    #[serde(default = "default_true")]
    pub saml_require_signed_response: bool,

    /// Auto-provision users on first login.
    pub auto_provision_users: bool,

    /// Default role for auto-provisioned users.
    pub default_role_id: Option<String>,

    /// Restrict to specific email domains.
    pub email_domains: Option<Vec<String>>,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,

    /// Updated timestamp.
    pub updated_at: DateTime<Utc>,
}

/// A user's identity from an SSO provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserIdentity {
    /// Unique identifier (uid_xxx).
    pub id: String,

    /// Local user ID.
    pub user_id: String,

    /// Identity provider ID.
    pub provider_id: String,

    /// Subject identifier from the IdP.
    pub subject: String,

    /// Email from the IdP.
    pub email: Option<String>,

    /// Raw profile data (JSON).
    pub raw_profile: Option<serde_json::Value>,

    /// Last SSO login time.
    pub last_login_at: Option<DateTime<Utc>>,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

// ============================================================
// RBAC: Roles and Permissions
// ============================================================

/// A role in the RBAC system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    /// Unique identifier (role_xxx).
    pub id: String,

    /// Organization ID (NULL = system role).
    pub organization_id: Option<String>,

    /// Role name (e.g., "admin", "member").
    pub name: String,

    /// Display name.
    pub display_name: Option<String>,

    /// Description.
    pub description: Option<String>,

    /// Role type (builtin/custom).
    pub role_type: String,

    /// Whether the role is enabled.
    pub is_enabled: bool,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,

    /// Updated timestamp.
    pub updated_at: DateTime<Utc>,
}

impl Role {
    /// Check if this is a built-in role.
    pub fn is_builtin(&self) -> bool {
        self.role_type == "builtin"
    }

    /// Check if this is a system-wide role.
    pub fn is_system_role(&self) -> bool {
        self.organization_id.is_none()
    }
}

/// A permission in the RBAC system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Permission {
    /// Unique identifier (perm_xxx).
    pub id: String,

    /// Resource type (endpoint, api_key, user, etc.).
    pub resource_type: String,

    /// Action (create, read, update, delete, use).
    pub action: String,

    /// Full permission name (e.g., "endpoint.create").
    pub name: String,

    /// Display name.
    pub display_name: Option<String>,

    /// Category (gateway, admin, billing).
    pub category: Option<String>,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

/// Assignment of a role to a user.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleAssignment {
    /// Unique identifier (ra_xxx).
    pub id: String,

    /// User ID.
    pub user_id: String,

    /// Role ID.
    pub role_id: String,

    /// Scope type (organization, project, resource).
    pub scope_type: String,

    /// Scope ID (org_id, proj_id, etc.).
    pub scope_id: Option<String>,

    /// Who assigned this role.
    pub assigned_by: Option<String>,

    /// When the assignment becomes valid.
    pub valid_from: DateTime<Utc>,

    /// When the assignment expires (optional).
    pub valid_until: Option<DateTime<Utc>>,

    /// Whether the assignment is active.
    pub is_active: bool,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

impl RoleAssignment {
    /// Check if assignment is currently valid.
    pub fn is_valid(&self) -> bool {
        if !self.is_active {
            return false;
        }

        let now = Utc::now();

        if self.valid_from > now {
            return false;
        }

        if let Some(until) = self.valid_until {
            if until < now {
                return false;
            }
        }

        true
    }
}

/// Resource-level permission grant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourcePermission {
    /// Unique identifier (rp_xxx).
    pub id: String,

    /// User ID.
    pub user_id: String,

    /// Resource type.
    pub resource_type: String,

    /// Resource ID.
    pub resource_id: String,

    /// Action granted.
    pub action: String,

    /// Who granted this permission.
    pub granted_by: Option<String>,

    /// Expiration time (optional).
    pub valid_until: Option<DateTime<Utc>>,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

// ============================================================
// Social Login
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

/// A linked social account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialAccount {
    /// Unique identifier (sa_xxx).
    pub id: String,

    /// Local user ID.
    pub user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Email from provider (may be empty).
    pub email: Option<String>,

    /// Display name from provider.
    pub display_name: Option<String>,

    /// Avatar URL from provider.
    pub avatar_url: Option<String>,

    /// Token expiration (if stored).
    pub token_expires_at: Option<DateTime<Utc>>,

    /// Raw profile data (JSON).
    pub raw_profile: Option<serde_json::Value>,

    /// WeChat-specific: UnionID for cross-app identity.
    pub wechat_union_id: Option<String>,

    /// Last login time.
    pub last_login_at: Option<DateTime<Utc>>,

    /// Created timestamp.
    pub created_at: DateTime<Utc>,
}

// ============================================================
// Audit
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

/// An authentication audit log entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthAuditLog {
    /// Unique identifier (aal_xxx).
    pub id: String,

    /// Event type.
    pub event_type: AuthAuditEvent,

    /// User ID (may be null for failed login attempts).
    pub user_id: Option<String>,

    /// Organization context.
    pub organization_id: Option<String>,

    /// Additional event details (JSON).
    pub details: serde_json::Value,

    /// Client IP address.
    pub ip_address: Option<IpAddr>,

    /// User agent string.
    pub user_agent: Option<String>,

    /// Event timestamp.
    pub created_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_status_conversion() {
        assert_eq!(UserStatus::Active.as_str(), "active");
        assert_eq!("locked".parse::<UserStatus>().ok(), Some(UserStatus::Locked));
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
    fn test_user_can_authenticate() {
        let user = User {
            id: "usr_test".into(),
            email: "test@example.com".into(),
            email_verified: true,
            display_name: None,
            avatar_url: None,
            locale: "en-US".into(),
            phone: None,
            phone_verified: false,
            mfa_enabled: false,
            status: UserStatus::Active,
            failed_login_count: 0,
            locked_until: None,
            last_login_at: None,
            last_login_ip: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            deleted_at: None,
        };

        assert!(user.can_authenticate());
    }

    #[test]
    fn test_session_is_valid() {
        let session = Session {
            id: "sess_test".into(),
            user_id: "usr_test".into(),
            token_hash: "hash".into(),
            token_family: "family".into(),
            auth_method: AuthMethod::Password,
            organization_id: None,
            ip_address: None,
            user_agent: None,
            expires_at: Utc::now() + chrono::Duration::hours(1),
            last_active_at: Utc::now(),
            revoked_at: None,
            created_at: Utc::now(),
        };

        assert!(session.is_valid());
    }

    #[test]
    fn test_user_status_can_authenticate() {
        assert!(UserStatus::Active.can_authenticate());
        assert!(!UserStatus::Pending.can_authenticate());
        assert!(!UserStatus::Suspended.can_authenticate());
        assert!(!UserStatus::Locked.can_authenticate());
    }

    #[test]
    fn test_user_locked_until_prevents_authentication() {
        let future_lock = Utc::now() + chrono::Duration::hours(1);
        let user = User {
            id: "usr_test".into(),
            email: "test@example.com".into(),
            email_verified: true,
            display_name: None,
            avatar_url: None,
            locale: "en-US".into(),
            phone: None,
            phone_verified: false,
            mfa_enabled: false,
            status: UserStatus::Active,
            failed_login_count: 0,
            locked_until: Some(future_lock),
            last_login_at: None,
            last_login_ip: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            deleted_at: None,
        };

        assert!(!user.can_authenticate());
    }

    #[test]
    fn test_user_is_deleted() {
        let mut user = User {
            id: "usr_test".into(),
            email: "test@example.com".into(),
            email_verified: true,
            display_name: None,
            avatar_url: None,
            locale: "en-US".into(),
            phone: None,
            phone_verified: false,
            mfa_enabled: false,
            status: UserStatus::Active,
            failed_login_count: 0,
            locked_until: None,
            last_login_at: None,
            last_login_ip: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            deleted_at: None,
        };

        assert!(!user.is_deleted());

        user.deleted_at = Some(Utc::now());
        assert!(user.is_deleted());
    }

    #[test]
    fn test_session_expired() {
        let session = Session {
            id: "sess_test".into(),
            user_id: "usr_test".into(),
            token_hash: "hash".into(),
            token_family: "family".into(),
            auth_method: AuthMethod::Password,
            organization_id: None,
            ip_address: None,
            user_agent: None,
            expires_at: Utc::now() - chrono::Duration::hours(1), // Expired
            last_active_at: Utc::now(),
            revoked_at: None,
            created_at: Utc::now(),
        };

        assert!(!session.is_valid());
    }

    #[test]
    fn test_session_revoked() {
        let session = Session {
            id: "sess_test".into(),
            user_id: "usr_test".into(),
            token_hash: "hash".into(),
            token_family: "family".into(),
            auth_method: AuthMethod::Password,
            organization_id: None,
            ip_address: None,
            user_agent: None,
            expires_at: Utc::now() + chrono::Duration::hours(1),
            last_active_at: Utc::now(),
            revoked_at: Some(Utc::now()), // Revoked
            created_at: Utc::now(),
        };

        assert!(!session.is_valid());
    }

    #[test]
    fn test_role_is_builtin() {
        let builtin_role = Role {
            id: "role_admin".into(),
            organization_id: None,
            name: "admin".into(),
            display_name: Some("Administrator".into()),
            description: None,
            role_type: "builtin".into(),
            is_enabled: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        assert!(builtin_role.is_builtin());
        assert!(builtin_role.is_system_role());

        let custom_role = Role {
            id: "role_custom".into(),
            organization_id: Some("org_123".into()),
            name: "custom".into(),
            display_name: None,
            description: None,
            role_type: "custom".into(),
            is_enabled: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        assert!(!custom_role.is_builtin());
        assert!(!custom_role.is_system_role());
    }

    #[test]
    fn test_role_assignment_is_valid() {
        let valid_assignment = RoleAssignment {
            id: "ra_123".into(),
            user_id: "usr_123".into(),
            role_id: "role_member".into(),
            scope_type: "organization".into(),
            scope_id: Some("org_123".into()),
            assigned_by: Some("usr_admin".into()),
            valid_from: Utc::now() - chrono::Duration::hours(1),
            valid_until: Some(Utc::now() + chrono::Duration::days(30)),
            is_active: true,
            created_at: Utc::now(),
        };

        assert!(valid_assignment.is_valid());
    }

    #[test]
    fn test_role_assignment_not_yet_valid() {
        let future_assignment = RoleAssignment {
            id: "ra_123".into(),
            user_id: "usr_123".into(),
            role_id: "role_member".into(),
            scope_type: "organization".into(),
            scope_id: Some("org_123".into()),
            assigned_by: Some("usr_admin".into()),
            valid_from: Utc::now() + chrono::Duration::hours(1), // Future
            valid_until: None,
            is_active: true,
            created_at: Utc::now(),
        };

        assert!(!future_assignment.is_valid());
    }

    #[test]
    fn test_role_assignment_expired() {
        let expired_assignment = RoleAssignment {
            id: "ra_123".into(),
            user_id: "usr_123".into(),
            role_id: "role_member".into(),
            scope_type: "organization".into(),
            scope_id: Some("org_123".into()),
            assigned_by: Some("usr_admin".into()),
            valid_from: Utc::now() - chrono::Duration::days(30),
            valid_until: Some(Utc::now() - chrono::Duration::hours(1)), // Expired
            is_active: true,
            created_at: Utc::now(),
        };

        assert!(!expired_assignment.is_valid());
    }

    #[test]
    fn test_role_assignment_inactive() {
        let inactive_assignment = RoleAssignment {
            id: "ra_123".into(),
            user_id: "usr_123".into(),
            role_id: "role_member".into(),
            scope_type: "organization".into(),
            scope_id: Some("org_123".into()),
            assigned_by: Some("usr_admin".into()),
            valid_from: Utc::now() - chrono::Duration::hours(1),
            valid_until: None,
            is_active: false, // Inactive
            created_at: Utc::now(),
        };

        assert!(!inactive_assignment.is_valid());
    }

    #[test]
    fn test_social_provider_conversion() {
        assert_eq!(SocialProvider::Google.as_str(), "google");
        assert_eq!(SocialProvider::GitHub.as_str(), "github");
        assert_eq!(SocialProvider::WeChat.as_str(), "wechat");
        assert_eq!(SocialProvider::Apple.as_str(), "apple");

        assert_eq!("google".parse::<SocialProvider>().ok(), Some(SocialProvider::Google));
        assert_eq!("github".parse::<SocialProvider>().ok(), Some(SocialProvider::GitHub));
        assert_eq!("invalid".parse::<SocialProvider>().ok(), None);
    }

    #[test]
    fn test_sso_protocol_conversion() {
        assert_eq!(SsoProtocol::Oidc.as_str(), "oidc");
        assert_eq!(SsoProtocol::Saml.as_str(), "saml");

        assert_eq!("oidc".parse::<SsoProtocol>().ok(), Some(SsoProtocol::Oidc));
        assert_eq!("saml".parse::<SsoProtocol>().ok(), Some(SsoProtocol::Saml));
        assert_eq!("invalid".parse::<SsoProtocol>().ok(), None);
    }

    #[test]
    fn test_idp_status_conversion() {
        assert_eq!(IdpStatus::Active.as_str(), "active");
        assert_eq!(IdpStatus::Inactive.as_str(), "inactive");
        assert_eq!(IdpStatus::Disabled.as_str(), "disabled");

        assert_eq!("active".parse::<IdpStatus>().ok(), Some(IdpStatus::Active));
        assert_eq!("inactive".parse::<IdpStatus>().ok(), Some(IdpStatus::Inactive));
        assert_eq!("invalid".parse::<IdpStatus>().ok(), None);
    }

    #[test]
    fn test_auth_audit_event_as_str() {
        assert_eq!(AuthAuditEvent::LoginSuccess.as_str(), "login_success");
        assert_eq!(AuthAuditEvent::LoginFailed.as_str(), "login_failed");
        assert_eq!(AuthAuditEvent::Logout.as_str(), "logout");
        assert_eq!(AuthAuditEvent::TokenRefresh.as_str(), "token_refresh");
        assert_eq!(AuthAuditEvent::PasswordChange.as_str(), "password_change");
        assert_eq!(AuthAuditEvent::MfaEnabled.as_str(), "mfa_enabled");
        assert_eq!(AuthAuditEvent::SessionRevoked.as_str(), "session_revoked");
        assert_eq!(AuthAuditEvent::UserLocked.as_str(), "user_locked");
        assert_eq!(AuthAuditEvent::SsoLogin.as_str(), "sso_login");
        assert_eq!(AuthAuditEvent::SocialLogin.as_str(), "social_login");
    }

    #[test]
    fn test_user_status_default() {
        assert_eq!(UserStatus::default(), UserStatus::Pending);
    }

    #[test]
    fn test_organization_type_default() {
        assert_eq!(OrganizationType::default(), OrganizationType::Team);
    }

    #[test]
    fn test_update_user_default() {
        let update = UpdateUser::default();
        assert!(update.display_name.is_none());
        assert!(update.avatar_url.is_none());
        assert!(update.locale.is_none());
        assert!(update.phone.is_none());
    }

    #[test]
    fn test_organization_member_structure() {
        let member = OrganizationMember {
            id: "om_123".into(),
            organization_id: "org_123".into(),
            user_id: "usr_123".into(),
            role: "member".into(),
            invited_by: None,
            joined_at: Utc::now(),
        };

        // Test that the struct is properly constructed
        assert_eq!(member.organization_id, "org_123");
        assert_eq!(member.user_id, "usr_123");
        assert_eq!(member.role, "member");
    }

    #[test]
    fn test_organization_invitation_is_valid() {
        let valid_invitation = OrganizationInvitation {
            id: "inv_123".into(),
            organization_id: "org_123".into(),
            code: "secure_code_32_chars_or_more_here".into(),
            role: "member".into(),
            email: Some("test@example.com".into()),
            max_uses: Some(10),
            use_count: 5,
            created_by: "usr_owner".into(),
            expires_at: Some(Utc::now() + chrono::Duration::days(7)),
            created_at: Utc::now(),
        };

        assert!(valid_invitation.is_valid());
    }

    #[test]
    fn test_organization_invitation_expired() {
        let expired_invitation = OrganizationInvitation {
            id: "inv_123".into(),
            organization_id: "org_123".into(),
            code: "secure_code_32_chars_or_more_here".into(),
            role: "member".into(),
            email: None,
            max_uses: None,
            use_count: 0,
            created_by: "usr_owner".into(),
            expires_at: Some(Utc::now() - chrono::Duration::hours(1)), // Expired
            created_at: Utc::now(),
        };

        assert!(!expired_invitation.is_valid());
    }

    #[test]
    fn test_organization_invitation_max_uses_exceeded() {
        let maxed_invitation = OrganizationInvitation {
            id: "inv_123".into(),
            organization_id: "org_123".into(),
            code: "secure_code_32_chars_or_more_here".into(),
            role: "member".into(),
            email: None,
            max_uses: Some(5),
            use_count: 5, // At limit
            created_by: "usr_owner".into(),
            expires_at: None,
            created_at: Utc::now(),
        };

        assert!(!maxed_invitation.is_valid());
    }

    #[test]
    fn test_project_member_structure() {
        let pm = ProjectMember {
            id: "pm_123".into(),
            project_id: "proj_123".into(),
            user_id: "usr_123".into(),
            role: "member".into(),
            invited_by: Some("usr_owner".into()),
            created_at: Utc::now(),
        };

        assert_eq!(pm.project_id, "proj_123");
        assert_eq!(pm.user_id, "usr_123");
        assert_eq!(pm.invited_by, Some("usr_owner".into()));
    }
}
