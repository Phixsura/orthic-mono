//! Storage layer for orthic-user.
//!
//! Defines traits for user, organization, and session storage.
//! Default implementations use PostgreSQL via sqlx.

pub mod postgres;

pub use async_trait::async_trait;
pub use postgres::{PgOrganizationStore, PgProjectStore, PgResetTokenStore, PgSessionStore, PgUserStore};

use crate::error::{AuthError, UserError};
use crate::types::{
    CreateUser, Organization, OrganizationInvitation, OrganizationMember, OrganizationType,
    Project, ProjectMember, Session, UpdateUser, User, UserStatus,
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
