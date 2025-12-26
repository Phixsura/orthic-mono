//! Storage layer for orthic-user.
//!
//! Defines traits for user, organization, and session storage.
//! Default implementations use PostgreSQL via sqlx.

pub mod postgres;

#[cfg(feature = "redis")]
pub mod redis;

pub use async_trait::async_trait;
pub use postgres::{
    PgAuthAuditStore, PgIdentityProviderStore, PgOrganizationStore, PgPhoneCodeStore,
    PgProjectStore, PgResetTokenStore, PgRoleStore, PgSessionStore, PgSocialAccountStore,
    PgSocialMergeTokenStore, PgUserIdentityStore, PgUserStore,
};

#[cfg(feature = "redis")]
pub use redis::RedisOAuthStateStore;

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::error::{AuthError, UserError};
use crate::types::{
    CreateUser, Organization, OrganizationInvitation, OrganizationMember, OrganizationType,
    Project, ProjectMember, Session, SocialAccount, SocialProvider, UpdateUser, User, UserStatus,
};

// ============================================================
// UserStore
// ============================================================

/// Options for listing users.
#[derive(Debug, Clone, Default)]
pub struct ListUsersOptions {
    /// Filter by organization membership.
    pub organization_id: Option<String>,

    /// Filter by status.
    pub status: Option<UserStatus>,

    /// Search by email or display name.
    pub search: Option<String>,

    /// Pagination offset.
    pub offset: u32,

    /// Pagination limit.
    pub limit: u32,
}

/// User storage trait.
#[async_trait]
pub trait UserStore: Send + Sync {
    /// Get a user by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, UserError>;

    /// Get a user by email.
    async fn get_by_email(&self, email: &str) -> Result<Option<User>, UserError>;

    /// Get a user by phone number.
    async fn get_by_phone(&self, phone: &str) -> Result<Option<User>, UserError>;

    /// Create a new user.
    async fn create(&self, user: CreateUser) -> Result<User, UserError>;

    /// Update a user.
    async fn update(&self, id: &str, update: UpdateUser) -> Result<User, UserError>;

    /// Soft delete a user.
    async fn delete(&self, id: &str) -> Result<(), UserError>;

    /// List users with options.
    async fn list(&self, options: ListUsersOptions) -> Result<Vec<User>, UserError>;

    /// Count users matching options.
    async fn count(&self, options: ListUsersOptions) -> Result<u64, UserError>;

    /// Get user password hash.
    async fn get_password_hash(&self, id: &str) -> Result<Option<String>, UserError>;

    /// Update user password hash.
    async fn update_password(&self, id: &str, password_hash: &str) -> Result<(), UserError>;

    /// Update user status.
    async fn update_status(&self, id: &str, status: UserStatus) -> Result<(), UserError>;

    /// Increment failed login count.
    async fn increment_failed_logins(&self, id: &str) -> Result<i32, UserError>;

    /// Reset failed login count and update last login.
    async fn record_successful_login(
        &self,
        id: &str,
        ip: Option<std::net::IpAddr>,
    ) -> Result<(), UserError>;

    /// Lock user account until a specific time.
    async fn lock_until(
        &self,
        id: &str,
        until: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), UserError>;

    /// Unlock user account.
    async fn unlock(&self, id: &str) -> Result<(), UserError>;

    /// Verify user's email.
    async fn verify_email(&self, id: &str) -> Result<(), UserError>;

    /// Verify user's phone.
    async fn verify_phone(&self, id: &str) -> Result<(), UserError>;

    // MFA methods

    /// Enable MFA for user with secret and recovery codes.
    async fn enable_mfa(
        &self,
        id: &str,
        secret: &str,
        recovery_code_hashes: &[String],
    ) -> Result<(), UserError>;

    /// Get MFA secret for user.
    async fn get_mfa_secret(&self, id: &str) -> Result<Option<String>, UserError>;

    /// Disable MFA for user.
    async fn disable_mfa(&self, id: &str) -> Result<(), UserError>;

    /// Use a recovery code (returns true if code was valid and used).
    async fn use_recovery_code(&self, user_id: &str, code_hash: &str) -> Result<bool, UserError>;

    /// Count remaining recovery codes.
    async fn count_recovery_codes(&self, user_id: &str) -> Result<usize, UserError>;

    /// Replace all recovery codes with new ones.
    async fn replace_recovery_codes(
        &self,
        user_id: &str,
        code_hashes: &[String],
    ) -> Result<(), UserError>;
}

// ============================================================
// OrganizationStore
// ============================================================

/// Options for listing organizations.
#[derive(Debug, Clone, Default)]
pub struct ListOrgsOptions {
    /// Filter by user membership.
    pub user_id: Option<String>,

    /// Filter by organization type.
    pub org_type: Option<OrganizationType>,

    /// Search by name.
    pub search: Option<String>,

    /// Pagination offset.
    pub offset: u32,

    /// Pagination limit.
    pub limit: u32,
}

/// Data for creating an organization.
#[derive(Debug, Clone)]
pub struct CreateOrganization {
    pub name: String,
    pub description: Option<String>,
    pub org_type: OrganizationType,
    pub owner_user_id: String,
}

/// Data for updating an organization.
#[derive(Debug, Clone, Default)]
pub struct UpdateOrganization {
    pub name: Option<String>,
    pub description: Option<String>,
    pub sso_required: Option<bool>,
    pub allowed_email_domains: Option<Vec<String>>,
}

/// Organization storage trait.
#[async_trait]
pub trait OrganizationStore: Send + Sync {
    /// Get an organization by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<Organization>, UserError>;

    /// Create a new organization.
    async fn create(&self, org: CreateOrganization) -> Result<Organization, UserError>;

    /// Update an organization.
    async fn update(&self, id: &str, update: UpdateOrganization) -> Result<Organization, UserError>;

    /// Soft delete an organization.
    async fn delete(&self, id: &str) -> Result<(), UserError>;

    /// List organizations.
    async fn list(&self, options: ListOrgsOptions) -> Result<Vec<Organization>, UserError>;

    /// Get user's personal workspace.
    async fn get_personal_workspace(&self, user_id: &str) -> Result<Option<Organization>, UserError>;

    /// Get organization members.
    async fn get_members(&self, org_id: &str) -> Result<Vec<OrganizationMember>, UserError>;

    /// Add a member to an organization.
    async fn add_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
        invited_by: Option<&str>,
    ) -> Result<OrganizationMember, UserError>;

    /// Remove a member from an organization.
    async fn remove_member(&self, org_id: &str, user_id: &str) -> Result<(), UserError>;

    /// Update a member's role.
    async fn update_member_role(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<(), UserError>;

    /// Check if user is a member of an organization.
    async fn is_member(&self, org_id: &str, user_id: &str) -> Result<bool, UserError>;

    /// Get member's role in an organization.
    async fn get_member_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, UserError>;

    // Invitations

    /// Create an invitation.
    async fn create_invitation(
        &self,
        org_id: &str,
        role: &str,
        email: Option<&str>,
        max_uses: Option<i32>,
        expires_at: Option<chrono::DateTime<chrono::Utc>>,
        created_by: &str,
    ) -> Result<OrganizationInvitation, UserError>;

    /// Get invitation by code.
    async fn get_invitation_by_code(
        &self,
        code: &str,
    ) -> Result<Option<OrganizationInvitation>, UserError>;

    /// Use an invitation (increment use count).
    async fn use_invitation(&self, id: &str) -> Result<(), UserError>;

    /// Delete an invitation.
    async fn delete_invitation(&self, id: &str) -> Result<(), UserError>;

    /// List pending invitations for an organization.
    async fn list_invitations(&self, org_id: &str) -> Result<Vec<OrganizationInvitation>, UserError>;

    /// Count pending invitations for an organization.
    async fn count_invitations(&self, org_id: &str) -> Result<usize, UserError> {
        // Default implementation using list
        Ok(self.list_invitations(org_id).await?.len())
    }
}

// ============================================================
// ProjectStore
// ============================================================

/// Data for creating a project.
#[derive(Debug, Clone)]
pub struct CreateProject {
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub owner_user_id: Option<String>,
}

/// Project storage trait.
#[async_trait]
pub trait ProjectStore: Send + Sync {
    /// Get a project by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<Project>, UserError>;

    /// Create a new project.
    async fn create(&self, project: CreateProject) -> Result<Project, UserError>;

    /// Delete a project.
    async fn delete(&self, id: &str) -> Result<(), UserError>;

    /// List projects in an organization.
    async fn list_by_org(&self, org_id: &str) -> Result<Vec<Project>, UserError>;

    /// Get project members.
    async fn get_members(&self, project_id: &str) -> Result<Vec<ProjectMember>, UserError>;

    /// Add a member to a project.
    async fn add_member(
        &self,
        project_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<ProjectMember, UserError>;

    /// Remove a member from a project.
    async fn remove_member(&self, project_id: &str, user_id: &str) -> Result<(), UserError>;
}

// ============================================================
// SessionStore
// ============================================================

/// Options for listing sessions.
#[derive(Debug, Clone, Default)]
pub struct ListSessionsOptions {
    /// Filter by user ID.
    pub user_id: Option<String>,

    /// Include revoked sessions.
    pub include_revoked: bool,

    /// Include expired sessions.
    pub include_expired: bool,
}

/// Data for creating a session.
#[derive(Debug, Clone)]
pub struct CreateSession {
    pub id: String,
    pub user_id: String,
    pub token_hash: String,
    pub token_family: String,
    pub auth_method: crate::types::AuthMethod,
    pub organization_id: Option<String>,
    pub ip_address: Option<std::net::IpAddr>,
    pub user_agent: Option<String>,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Session storage trait.
#[async_trait]
pub trait SessionStore: Send + Sync {
    /// Get a session by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<Session>, AuthError>;

    /// Get a session by token hash.
    async fn get_by_token_hash(&self, hash: &str) -> Result<Option<Session>, AuthError>;

    /// Create a new session.
    async fn create(&self, session: CreateSession) -> Result<Session, AuthError>;

    /// Update session's last active time.
    async fn touch(&self, id: &str) -> Result<(), AuthError>;

    /// Update session's token (for rotation).
    async fn update_token(
        &self,
        id: &str,
        new_hash: &str,
        new_family: &str,
        new_expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), AuthError>;

    /// Revoke a session.
    async fn revoke(&self, id: &str) -> Result<(), AuthError>;

    /// Revoke all sessions for a user.
    async fn revoke_all_for_user(&self, user_id: &str) -> Result<u64, AuthError>;

    /// Revoke all sessions for a user except one.
    async fn revoke_all_except(&self, user_id: &str, keep_session_id: &str) -> Result<u64, AuthError>;

    /// List sessions.
    async fn list(&self, options: ListSessionsOptions) -> Result<Vec<Session>, AuthError>;

    /// Count active sessions for a user.
    async fn count_active_for_user(&self, user_id: &str) -> Result<u64, AuthError>;

    /// Clean up expired sessions.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;

    /// Check for token family reuse (security: detect token theft).
    async fn check_family_reuse(&self, family: &str, current_session_id: &str) -> Result<bool, AuthError>;
}

// ============================================================
// ResetTokenStore
// ============================================================

/// Data for creating a reset token.
#[derive(Debug, Clone)]
pub struct CreateResetToken {
    pub user_id: String,
    pub token_hash: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Password reset token storage trait.
#[async_trait]
pub trait ResetTokenStore: Send + Sync {
    /// Create a new reset token.
    async fn create(&self, token: CreateResetToken) -> Result<String, AuthError>;

    /// Find a reset token by hash.
    async fn find_by_hash(&self, hash: &str) -> Result<Option<crate::auth::ResetToken>, AuthError>;

    /// Mark token as used.
    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError>;

    /// Clean up expired tokens.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

// ============================================================
// PhoneCodeStore
// ============================================================

/// Data for creating a phone verification code.
#[derive(Debug, Clone)]
pub struct CreatePhoneCode {
    pub phone: String,
    pub code_hash: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Phone verification code storage trait.
#[async_trait]
pub trait PhoneCodeStore: Send + Sync {
    /// Create a new verification code.
    async fn create(&self, code: CreatePhoneCode) -> Result<String, AuthError>;

    /// Find most recent code for a phone number.
    async fn find_recent(&self, phone: &str) -> Result<Option<crate::auth::phone::PhoneCode>, AuthError>;

    /// Increment failed verification attempts.
    async fn increment_attempts(&self, id: &str) -> Result<(), AuthError>;

    /// Mark code as verified.
    async fn mark_as_verified(&self, id: &str) -> Result<(), AuthError>;

    /// Clean up expired/verified codes.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

// ============================================================
// SocialAccountStore
// ============================================================

/// Data for creating a social account link.
#[derive(Debug, Clone)]
pub struct CreateSocialAccount {
    /// Local user ID to link to.
    pub user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Email from provider.
    pub email: Option<String>,

    /// Display name from provider.
    pub display_name: Option<String>,

    /// Avatar URL from provider.
    pub avatar_url: Option<String>,

    /// Raw profile data (JSON).
    pub raw_profile: Option<serde_json::Value>,

    /// WeChat-specific: UnionID for cross-app identity.
    pub wechat_union_id: Option<String>,
}

/// Social account storage trait.
#[async_trait]
pub trait SocialAccountStore: Send + Sync {
    /// Find a social account by provider and provider user ID.
    async fn find_by_provider_id(
        &self,
        provider: SocialProvider,
        provider_user_id: &str,
    ) -> Result<Option<SocialAccount>, AuthError>;

    /// Find social accounts for a user.
    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<SocialAccount>, AuthError>;

    /// Find by WeChat UnionID (for cross-app WeChat login).
    async fn find_by_wechat_union_id(
        &self,
        union_id: &str,
    ) -> Result<Option<SocialAccount>, AuthError>;

    /// Link a social account to a user.
    async fn link(&self, account: CreateSocialAccount) -> Result<SocialAccount, AuthError>;

    /// Unlink a social account from a user.
    async fn unlink(&self, user_id: &str, provider: SocialProvider) -> Result<(), AuthError>;

    /// Update last login time for a social account.
    async fn update_last_login(&self, id: &str) -> Result<(), AuthError>;

    /// Update social account profile data.
    async fn update_profile(
        &self,
        id: &str,
        display_name: Option<String>,
        avatar_url: Option<String>,
        raw_profile: Option<serde_json::Value>,
    ) -> Result<(), AuthError>;
}

// ============================================================
// SocialMergeTokenStore
// ============================================================

/// Data for creating a social merge token.
#[derive(Debug, Clone)]
pub struct CreateSocialMergeToken {
    /// Existing user ID to merge into.
    pub existing_user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Cached social profile (serialized JSON).
    pub profile_json: serde_json::Value,

    /// Token hash (SHA256).
    pub token_hash: String,

    /// Expiration time.
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

/// Social merge token data.
#[derive(Debug, Clone)]
pub struct SocialMergeToken {
    /// Token ID.
    pub id: String,

    /// Existing user ID to merge into.
    pub existing_user_id: String,

    /// Social provider.
    pub provider: SocialProvider,

    /// Provider's user ID.
    pub provider_user_id: String,

    /// Cached social profile (serialized JSON).
    pub profile_json: serde_json::Value,

    /// Expiration time.
    pub expires_at: chrono::DateTime<chrono::Utc>,

    /// When the token was used.
    pub used_at: Option<chrono::DateTime<chrono::Utc>>,

    /// Created timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl SocialMergeToken {
    /// Check if token is expired.
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now() > self.expires_at
    }

    /// Check if token is used.
    pub fn is_used(&self) -> bool {
        self.used_at.is_some()
    }
}

/// Social merge token storage trait.
#[async_trait]
pub trait SocialMergeTokenStore: Send + Sync {
    /// Create a new merge token.
    async fn create(&self, token: CreateSocialMergeToken) -> Result<String, AuthError>;

    /// Find a merge token by hash.
    async fn find_by_hash(&self, hash: &str) -> Result<Option<SocialMergeToken>, AuthError>;

    /// Mark token as used.
    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError>;

    /// Clean up expired tokens.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

// ============================================================
// Extension traits
// ============================================================

/// Extension methods for UserStore.
#[async_trait]
pub trait UserStoreExt: UserStore {
    /// Get a user by ID, returning error if not found.
    async fn get_by_id_or_error(&self, id: &str) -> Result<User, UserError> {
        self.get_by_id(id)
            .await?
            .ok_or_else(|| UserError::NotFound(id.into()))
    }

    /// Get a user by email, returning error if not found.
    async fn get_by_email_or_error(&self, email: &str) -> Result<User, UserError> {
        self.get_by_email(email)
            .await?
            .ok_or_else(|| UserError::NotFound(email.into()))
    }
}

// Blanket implementation
impl<T: UserStore> UserStoreExt for T {}

/// Extension methods for OrganizationStore.
#[async_trait]
pub trait OrganizationStoreExt: OrganizationStore {
    /// Get an organization by ID, returning error if not found.
    async fn get_by_id_or_error(&self, id: &str) -> Result<Organization, UserError> {
        self.get_by_id(id)
            .await?
            .ok_or_else(|| UserError::OrganizationNotFound(id.into()))
    }
}

// Blanket implementation
impl<T: OrganizationStore> OrganizationStoreExt for T {}

// ============================================================
// MfaTokenStore - Temporary MFA Token Storage
// ============================================================

/// Temporary MFA token data.
#[derive(Debug, Clone)]
pub struct MfaTokenData {
    /// User ID associated with the token.
    pub user_id: String,

    /// User email for session creation.
    pub email: String,

    /// Available MFA methods.
    pub methods: Vec<String>,

    /// Token creation time.
    pub created_at: Instant,

    /// Token TTL.
    pub ttl: Duration,
}

impl MfaTokenData {
    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

/// Trait for temporary MFA token storage.
///
/// MFA tokens are short-lived (typically 5 minutes) and are used
/// to track the MFA verification state between the initial login
/// and the MFA code submission.
#[async_trait]
pub trait MfaTokenStore: Send + Sync {
    /// Store an MFA token.
    async fn store(&self, token: &str, data: MfaTokenData) -> Result<(), AuthError>;

    /// Get MFA token data.
    async fn get(&self, token: &str) -> Result<Option<MfaTokenData>, AuthError>;

    /// Remove an MFA token (after successful verification or expiration).
    async fn remove(&self, token: &str) -> Result<(), AuthError>;

    /// Cleanup expired tokens.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

/// In-memory MFA token store.
///
/// Suitable for single-instance deployments. For distributed systems,
/// use a Redis-backed implementation instead.
#[derive(Clone)]
pub struct InMemoryMfaTokenStore {
    tokens: Arc<RwLock<HashMap<String, MfaTokenData>>>,
}

// ============================================================
// OAuthStateStore - OAuth State Token Storage
// ============================================================

/// OAuth state data for CSRF protection.
#[derive(Debug, Clone)]
pub struct OAuthStateData {
    /// Provider being used.
    pub provider: SocialProvider,

    /// Nonce for OIDC (prevents replay attacks).
    pub nonce: Option<String>,

    /// Original redirect URL after login.
    pub redirect_url: Option<String>,

    /// Token creation time.
    pub created_at: Instant,

    /// Token TTL (typically 10 minutes).
    pub ttl: Duration,
}

impl OAuthStateData {
    /// Check if the state is expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

/// Trait for OAuth state token storage.
///
/// OAuth state tokens are used for CSRF protection during the OAuth flow.
/// They should be short-lived (typically 10 minutes).
#[async_trait]
pub trait OAuthStateStore: Send + Sync {
    /// Store an OAuth state.
    async fn store(&self, state: &str, data: OAuthStateData) -> Result<(), AuthError>;

    /// Get OAuth state data and remove it (single use).
    async fn get_and_remove(&self, state: &str) -> Result<Option<OAuthStateData>, AuthError>;

    /// Cleanup expired states.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

/// In-memory OAuth state store.
///
/// Suitable for single-instance deployments. For distributed systems,
/// use a Redis-backed implementation instead.
#[derive(Clone)]
pub struct InMemoryOAuthStateStore {
    states: Arc<RwLock<HashMap<String, OAuthStateData>>>,
}

impl Default for InMemoryMfaTokenStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryMfaTokenStore {
    /// Create a new in-memory MFA token store.
    pub fn new() -> Self {
        Self {
            tokens: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl MfaTokenStore for InMemoryMfaTokenStore {
    async fn store(&self, token: &str, data: MfaTokenData) -> Result<(), AuthError> {
        let mut tokens = self
            .tokens
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;
        tokens.insert(token.to_string(), data);
        Ok(())
    }

    async fn get(&self, token: &str) -> Result<Option<MfaTokenData>, AuthError> {
        let tokens = self
            .tokens
            .read()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;

        match tokens.get(token) {
            Some(data) if !data.is_expired() => Ok(Some(data.clone())),
            _ => Ok(None),
        }
    }

    async fn remove(&self, token: &str) -> Result<(), AuthError> {
        let mut tokens = self
            .tokens
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;
        tokens.remove(token);
        Ok(())
    }

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let mut tokens = self
            .tokens
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;

        let before = tokens.len();
        tokens.retain(|_, data| !data.is_expired());
        Ok((before - tokens.len()) as u64)
    }
}

// ============================================================
// InMemoryOAuthStateStore Implementation
// ============================================================

impl Default for InMemoryOAuthStateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryOAuthStateStore {
    /// Create a new in-memory OAuth state store.
    pub fn new() -> Self {
        Self {
            states: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl OAuthStateStore for InMemoryOAuthStateStore {
    async fn store(&self, state: &str, data: OAuthStateData) -> Result<(), AuthError> {
        let mut states = self
            .states
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;
        states.insert(state.to_string(), data);
        Ok(())
    }

    async fn get_and_remove(&self, state: &str) -> Result<Option<OAuthStateData>, AuthError> {
        let mut states = self
            .states
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;

        match states.remove(state) {
            Some(data) if !data.is_expired() => Ok(Some(data)),
            _ => Ok(None),
        }
    }

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let mut states = self
            .states
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;

        let before = states.len();
        states.retain(|_, data| !data.is_expired());
        Ok((before - states.len()) as u64)
    }
}

// ============================================================
// IdentityProviderStore (Enterprise SSO)
// ============================================================

use crate::types::{IdentityProvider, IdpStatus, UserIdentity};

/// Parameters for creating an identity provider.
#[derive(Debug, Clone)]
pub struct CreateIdentityProvider {
    /// Organization ID.
    pub organization_id: String,

    /// Display name.
    pub name: String,

    /// SSO protocol (oidc or saml).
    pub protocol: String,

    /// OIDC: Issuer URL.
    pub oidc_issuer_url: Option<String>,

    /// OIDC: Client ID.
    pub oidc_client_id: Option<String>,

    /// OIDC: Client secret (encrypted).
    pub oidc_client_secret_encrypted: Option<Vec<u8>>,

    /// OIDC: Client secret nonce.
    pub oidc_client_secret_nonce: Option<Vec<u8>>,

    /// OIDC: Requested scopes.
    pub oidc_scopes: Vec<String>,

    /// SAML: SP Entity ID.
    pub saml_entity_id: Option<String>,

    /// SAML: IdP SSO URL.
    pub saml_sso_url: Option<String>,

    /// SAML: IdP certificate (PEM).
    pub saml_certificate: Option<String>,

    /// Auto-provision users on first login.
    pub auto_provision_users: bool,

    /// Default role for auto-provisioned users.
    pub default_role_id: Option<String>,

    /// Restrict to specific email domains.
    pub email_domains: Option<Vec<String>>,
}

/// Parameters for updating an identity provider.
#[derive(Debug, Clone, Default)]
pub struct UpdateIdentityProvider {
    /// Display name.
    pub name: Option<String>,

    /// Status.
    pub status: Option<IdpStatus>,

    /// OIDC: Issuer URL.
    pub oidc_issuer_url: Option<String>,

    /// OIDC: Client ID.
    pub oidc_client_id: Option<String>,

    /// OIDC: Client secret (encrypted).
    pub oidc_client_secret_encrypted: Option<Vec<u8>>,

    /// OIDC: Client secret nonce.
    pub oidc_client_secret_nonce: Option<Vec<u8>>,

    /// OIDC: Requested scopes.
    pub oidc_scopes: Option<Vec<String>>,

    /// Auto-provision users on first login.
    pub auto_provision_users: Option<bool>,

    /// Default role for auto-provisioned users.
    pub default_role_id: Option<Option<String>>,

    /// Restrict to specific email domains.
    pub email_domains: Option<Option<Vec<String>>>,
}

/// Identity provider storage trait.
#[async_trait]
pub trait IdentityProviderStore: Send + Sync {
    /// Get an identity provider by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<IdentityProvider>, AuthError>;

    /// Get identity providers for an organization.
    async fn get_by_organization(&self, organization_id: &str) -> Result<Vec<IdentityProvider>, AuthError>;

    /// Get active identity providers for an organization.
    async fn get_active_by_organization(&self, organization_id: &str) -> Result<Vec<IdentityProvider>, AuthError>;

    /// Create a new identity provider.
    async fn create(&self, idp: CreateIdentityProvider) -> Result<IdentityProvider, AuthError>;

    /// Update an identity provider.
    async fn update(&self, id: &str, update: UpdateIdentityProvider) -> Result<IdentityProvider, AuthError>;

    /// Delete an identity provider.
    async fn delete(&self, id: &str) -> Result<(), AuthError>;

    /// Get the encrypted client secret.
    /// Returns (encrypted_data, nonce) for AES-256-GCM decryption.
    async fn get_client_secret(&self, id: &str) -> Result<Option<(Vec<u8>, Vec<u8>)>, AuthError>;

    /// Set the encrypted client secret.
    /// Stores (encrypted_data, nonce) from AES-256-GCM encryption.
    async fn set_client_secret(&self, id: &str, encrypted: Vec<u8>, nonce: Vec<u8>) -> Result<(), AuthError>;
}

// ============================================================
// UserIdentityStore (SSO User Linking)
// ============================================================

/// Parameters for creating a user identity (SSO link).
#[derive(Debug, Clone)]
pub struct CreateUserIdentity {
    /// Local user ID.
    pub user_id: String,

    /// Identity provider ID.
    pub provider_id: String,

    /// Subject identifier from the IdP.
    pub subject: String,

    /// User's email from the IdP.
    pub email: Option<String>,

    /// Raw profile data from the IdP.
    pub raw_profile: serde_json::Value,
}

/// User identity storage trait.
#[async_trait]
pub trait UserIdentityStore: Send + Sync {
    /// Find a user identity by provider and subject.
    async fn find_by_provider_subject(
        &self,
        provider_id: &str,
        subject: &str,
    ) -> Result<Option<UserIdentity>, AuthError>;

    /// Find all identities for a user.
    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<UserIdentity>, AuthError>;

    /// Create a new user identity.
    async fn create(&self, identity: CreateUserIdentity) -> Result<UserIdentity, AuthError>;

    /// Update last login time.
    async fn update_last_login(&self, id: &str) -> Result<(), AuthError>;

    /// Update profile data.
    async fn update_profile(&self, id: &str, raw_profile: serde_json::Value) -> Result<(), AuthError>;

    /// Delete a user identity.
    async fn delete(&self, id: &str) -> Result<(), AuthError>;

    /// Delete all identities for a user.
    async fn delete_by_user_id(&self, user_id: &str) -> Result<u64, AuthError>;
}

// ============================================================
// SsoStateStore (SSO CSRF/PKCE State)
// ============================================================

/// SSO state data for CSRF and PKCE protection.
#[derive(Debug, Clone)]
pub struct SsoStateData {
    /// Identity provider ID.
    pub idp_id: String,

    /// Organization ID.
    pub organization_id: String,

    /// PKCE code verifier.
    pub pkce_verifier: Option<String>,

    /// Nonce for ID token validation.
    pub nonce: Option<String>,

    /// Original redirect URL after login.
    pub redirect_url: Option<String>,

    /// Created timestamp.
    pub created_at: Instant,

    /// Time-to-live.
    pub ttl: Duration,
}

impl SsoStateData {
    /// Check if the state has expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() > self.ttl
    }
}

/// SSO state storage trait.
#[async_trait]
pub trait SsoStateStore: Send + Sync {
    /// Store SSO state.
    async fn store(&self, state: &str, data: SsoStateData) -> Result<(), AuthError>;

    /// Get and remove SSO state (single use).
    async fn get_and_remove(&self, state: &str) -> Result<Option<SsoStateData>, AuthError>;

    /// Clean up expired states.
    async fn cleanup_expired(&self) -> Result<u64, AuthError>;
}

/// In-memory SSO state store.
pub struct InMemorySsoStateStore {
    states: Arc<RwLock<HashMap<String, SsoStateData>>>,
}

impl Default for InMemorySsoStateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemorySsoStateStore {
    /// Create a new in-memory SSO state store.
    pub fn new() -> Self {
        Self {
            states: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl SsoStateStore for InMemorySsoStateStore {
    async fn store(&self, state: &str, data: SsoStateData) -> Result<(), AuthError> {
        let mut states = self
            .states
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;
        states.insert(state.to_string(), data);
        Ok(())
    }

    async fn get_and_remove(&self, state: &str) -> Result<Option<SsoStateData>, AuthError> {
        let mut states = self
            .states
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;

        match states.remove(state) {
            Some(data) if !data.is_expired() => Ok(Some(data)),
            _ => Ok(None),
        }
    }

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let mut states = self
            .states
            .write()
            .map_err(|_| AuthError::Internal("Lock poisoned".into()))?;

        let before = states.len();
        states.retain(|_, data| !data.is_expired());
        Ok((before - states.len()) as u64)
    }
}

// ============================================================
// AuthAuditStore
// ============================================================

use crate::types::{AuthAuditEvent, AuthAuditLog};
use chrono::{DateTime, Utc};
use std::net::IpAddr;

/// Request to create an audit log entry.
#[derive(Debug, Clone)]
pub struct CreateAuditLog {
    /// Event type.
    pub event_type: AuthAuditEvent,

    /// User ID (may be None for failed login attempts with invalid email).
    pub user_id: Option<String>,

    /// Organization context (if applicable).
    pub organization_id: Option<String>,

    /// Additional event details (JSON).
    pub details: serde_json::Value,

    /// Client IP address.
    pub ip_address: Option<IpAddr>,

    /// User agent string.
    pub user_agent: Option<String>,
}

/// Options for listing audit logs.
#[derive(Debug, Clone, Default)]
pub struct ListAuditLogsOptions {
    /// Filter by event type.
    pub event_type: Option<AuthAuditEvent>,

    /// Filter by user ID.
    pub user_id: Option<String>,

    /// Filter by organization ID.
    pub organization_id: Option<String>,

    /// Filter by IP address.
    pub ip_address: Option<IpAddr>,

    /// Filter by user agent (exact match).
    pub user_agent: Option<String>,

    /// Start time (inclusive).
    pub start_time: Option<DateTime<Utc>>,

    /// End time (exclusive).
    pub end_time: Option<DateTime<Utc>>,

    /// Pagination offset.
    pub offset: u32,

    /// Pagination limit.
    pub limit: u32,
}

/// Store trait for authentication audit logs.
#[async_trait]
pub trait AuthAuditStore: Send + Sync {
    /// Create a new audit log entry.
    async fn create(&self, log: CreateAuditLog) -> Result<AuthAuditLog, AuthError>;

    /// Get an audit log by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<AuthAuditLog>, AuthError>;

    /// List audit logs with filtering and pagination.
    async fn list(&self, options: ListAuditLogsOptions) -> Result<Vec<AuthAuditLog>, AuthError>;

    /// Count audit logs matching the filter.
    async fn count(&self, options: ListAuditLogsOptions) -> Result<u64, AuthError>;

    /// Count recent failed login attempts for a user (for brute force detection).
    async fn count_recent_failed_logins(
        &self,
        user_id: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, AuthError>;

    /// Count recent failed login attempts from an IP address.
    async fn count_recent_failed_logins_by_ip(
        &self,
        ip_address: IpAddr,
        since: DateTime<Utc>,
    ) -> Result<u64, AuthError>;

    /// Delete audit logs older than the specified time (for cleanup).
    async fn delete_older_than(&self, before: DateTime<Utc>) -> Result<u64, AuthError>;
}
