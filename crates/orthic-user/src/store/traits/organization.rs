//! Organization storage trait.

use async_trait::async_trait;

use crate::error::UserError;
use crate::types::{Organization, OrganizationInvitation, OrganizationMember, OrganizationType};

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
    pub offset: i64,

    /// Pagination limit.
    pub limit: i64,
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
    async fn update(&self, id: &str, update: UpdateOrganization)
        -> Result<Organization, UserError>;

    /// Soft delete an organization.
    async fn delete(&self, id: &str) -> Result<(), UserError>;

    /// List organizations.
    async fn list(&self, options: ListOrgsOptions) -> Result<Vec<Organization>, UserError>;

    /// Get user's personal workspace.
    async fn get_personal_workspace(
        &self,
        user_id: &str,
    ) -> Result<Option<Organization>, UserError>;

    /// Get the Platform Organization (singleton, org_type = 'platform').
    async fn get_platform_organization(&self) -> Result<Option<Organization>, UserError>;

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
    async fn list_invitations(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganizationInvitation>, UserError>;

    /// Count pending invitations for an organization.
    async fn count_invitations(&self, org_id: &str) -> Result<usize, UserError> {
        // Default implementation using list
        Ok(self.list_invitations(org_id).await?.len())
    }
}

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
