//! Core types for orthic-user.
//!
//! This module re-exports shared types from `orthic-storage::models`
//! and defines user-specific types that don't match the database schema.

// Re-export shared enums and helper types from orthic-storage
pub use orthic_storage::models::user_types::{
    id_prefix,
    // Enums
    AuthAuditEvent,
    AuthMethod,
    // Helper types
    CreateUser,
    IdpStatus,
    // Extension traits (must be in scope for methods to work)
    OrganizationExt,
    OrganizationInvitationExt,
    OrganizationStatus,
    OrganizationType,
    SocialProvider,
    SsoProtocol,
    UpdateUser,
    UserExt,
    UserSessionExt,
    UserStatus,
};

// Type aliases for backwards compatibility
pub use orthic_storage::models::user_types::{Session, SessionChangeset};

// Re-export database entity types from orthic-storage
pub use orthic_storage::models::{
    IdentityProvider, IdentityProviderChangeset, Organization, OrganizationChangeset,
    OrganizationInvitation, OrganizationInvitationChangeset, OrganizationMember,
    OrganizationMemberChangeset, Project, ProjectChangeset, ProjectMember, ProjectMemberChangeset,
    RoleAssignment, RoleAssignmentChangeset, SocialAccount, SocialAccountChangeset, User,
    UserChangeset, UserPassword, UserPasswordChangeset, UserSession, UserSessionChangeset,
};

// Type aliases for incorrect plural handling in generated models
pub use orthic_storage::models::{
    UserIdentitie as UserIdentity, UserIdentitieChangeset as UserIdentityChangeset,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

// ============================================================
// RBAC: Roles and Permissions (local definitions)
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
// Audit
// ============================================================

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
    fn test_user_status_can_authenticate() {
        assert!(UserStatus::Active.can_authenticate());
        assert!(!UserStatus::Pending.can_authenticate());
        assert!(!UserStatus::Suspended.can_authenticate());
        assert!(!UserStatus::Locked.can_authenticate());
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
    fn test_social_provider_conversion() {
        assert_eq!(SocialProvider::Google.as_str(), "google");
        assert_eq!(SocialProvider::GitHub.as_str(), "github");
        assert_eq!(SocialProvider::WeChat.as_str(), "wechat");
        assert_eq!(SocialProvider::Apple.as_str(), "apple");

        assert_eq!(
            "google".parse::<SocialProvider>().ok(),
            Some(SocialProvider::Google)
        );
        assert_eq!(
            "github".parse::<SocialProvider>().ok(),
            Some(SocialProvider::GitHub)
        );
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
        assert_eq!(
            "inactive".parse::<IdpStatus>().ok(),
            Some(IdpStatus::Inactive)
        );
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
}
