//! Organization service layer.
//!
//! Provides business logic for organization management.

use std::sync::Arc;

use chrono::{Duration, Utc};

use crate::auth::JwtService;
use crate::error::UserError;
use crate::store::{CreateOrganization, OrganizationStore, UpdateOrganization, UserStore};
use crate::types::{Organization, OrganizationInvitation, OrganizationInvitationExt, OrganizationMember, OrganizationType};

// ============================================================
// Configuration
// ============================================================

/// Organization service configuration.
#[derive(Debug, Clone)]
pub struct OrganizationServiceConfig {
    /// Default invitation expiry duration.
    pub invitation_expires_in: Duration,

    /// Maximum invitations per organization.
    pub max_invitations_per_org: usize,

    /// Maximum members per organization.
    pub max_members_per_org: usize,

    /// Whether to auto-create personal workspace on user registration.
    pub auto_create_personal_workspace: bool,

    /// Default personal workspace name format.
    pub personal_workspace_name_format: String,
}

impl Default for OrganizationServiceConfig {
    fn default() -> Self {
        Self {
            invitation_expires_in: Duration::days(7),
            max_invitations_per_org: 100,
            max_members_per_org: 1000,
            auto_create_personal_workspace: true,
            personal_workspace_name_format: "{username}'s Workspace".to_string(),
        }
    }
}

// ============================================================
// OrganizationService
// ============================================================

/// Service for organization management.
///
/// Uses trait objects for flexibility and to avoid generic parameters.
pub struct OrganizationService {
    org_store: Arc<dyn OrganizationStore>,
    user_store: Arc<dyn UserStore>,
    jwt_service: Option<Arc<JwtService>>,
    config: OrganizationServiceConfig,
}

impl OrganizationService {
    /// Create a new organization service.
    pub fn new(org_store: Arc<dyn OrganizationStore>, user_store: Arc<dyn UserStore>) -> Self {
        Self {
            org_store,
            user_store,
            jwt_service: None,
            config: OrganizationServiceConfig::default(),
        }
    }

    /// Create with configuration.
    pub fn with_config(mut self, config: OrganizationServiceConfig) -> Self {
        self.config = config;
        self
    }

    /// Set the JWT service for organization switching.
    pub fn with_jwt_service(mut self, jwt_service: Arc<JwtService>) -> Self {
        self.jwt_service = Some(jwt_service);
        self
    }

    /// Get the configuration.
    pub fn config(&self) -> &OrganizationServiceConfig {
        &self.config
    }

    // ========================================================
    // Personal Workspace
    // ========================================================

    /// Create a personal workspace for a user.
    ///
    /// This is typically called during user registration.
    pub async fn create_personal_workspace(
        &self,
        user_id: &str,
        username: &str,
    ) -> Result<Organization, UserError> {
        // Check if user already has a personal workspace
        if let Some(existing) = self.org_store.get_personal_workspace(user_id).await? {
            return Ok(existing);
        }

        // Create the personal workspace
        let name = self
            .config
            .personal_workspace_name_format
            .replace("{username}", username);

        let org = self
            .org_store
            .create(CreateOrganization {
                name,
                description: Some("Personal workspace".to_string()),
                owner_user_id: user_id.to_string(),
                org_type: OrganizationType::Personal,
            })
            .await?;

        Ok(org)
    }

    /// Get the user's personal workspace.
    pub async fn get_personal_workspace(
        &self,
        user_id: &str,
    ) -> Result<Option<Organization>, UserError> {
        self.org_store.get_personal_workspace(user_id).await
    }

    // ========================================================
    // Organization CRUD
    // ========================================================

    /// Create a new organization.
    pub async fn create_organization(
        &self,
        owner_id: &str,
        name: &str,
        description: Option<&str>,
    ) -> Result<Organization, UserError> {
        // Verify owner exists
        self.user_store
            .get_by_id(owner_id)
            .await?
            .ok_or_else(|| UserError::NotFound(owner_id.to_string()))?;

        let org = self
            .org_store
            .create(CreateOrganization {
                name: name.to_string(),
                description: description.map(|s| s.to_string()),
                owner_user_id: owner_id.to_string(),
                org_type: OrganizationType::Team,
            })
            .await?;

        Ok(org)
    }

    /// Get an organization by ID.
    pub async fn get_organization(&self, id: &str) -> Result<Option<Organization>, UserError> {
        self.org_store.get_by_id(id).await
    }

    /// Get an organization by ID, returning error if not found.
    pub async fn get_organization_or_error(&self, id: &str) -> Result<Organization, UserError> {
        self.org_store
            .get_by_id(id)
            .await?
            .ok_or_else(|| UserError::OrganizationNotFound(id.to_string()))
    }

    /// Update an organization.
    ///
    /// Only owner or admin can update organization.
    /// Personal workspaces cannot be updated.
    pub async fn update_organization(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        requester_id: &str,
    ) -> Result<Organization, UserError> {
        let org = self.get_organization_or_error(id).await?;

        // Cannot update personal workspace
        if org.org_type == OrganizationType::Personal.as_str() {
            return Err(UserError::NotAuthorized(
                "Cannot update personal workspace".to_string(),
            ));
        }

        // Check if requester has permission (owner or admin)
        let requester_role = self.org_store.get_member_role(id, requester_id).await?;
        match requester_role.as_deref() {
            Some("owner") | Some("admin") => {}
            _ => {
                return Err(UserError::NotAuthorized(
                    "Only owner or admin can update organization".to_string(),
                ));
            }
        }

        self.org_store
            .update(
                id,
                UpdateOrganization {
                    name: name.map(|s| s.to_string()),
                    description: description.map(|s| s.to_string()),
                    sso_required: None,
                    allowed_email_domains: None,
                },
            )
            .await
    }

    /// Delete an organization.
    ///
    /// Personal workspaces cannot be deleted.
    pub async fn delete_organization(
        &self,
        id: &str,
        requester_id: &str,
    ) -> Result<(), UserError> {
        let org = self.get_organization_or_error(id).await?;

        // Cannot delete personal workspace
        if org.org_type == OrganizationType::Personal.as_str() {
            return Err(UserError::CannotDeletePersonalWorkspace);
        }

        // Check if requester is owner
        let role = self.org_store.get_member_role(id, requester_id).await?;
        if role.as_deref() != Some("owner") {
            return Err(UserError::NotAuthorized(
                "Only owner can delete organization".to_string(),
            ));
        }

        self.org_store.delete(id).await
    }

    /// List organizations for a user.
    pub async fn list_user_organizations(
        &self,
        user_id: &str,
    ) -> Result<Vec<Organization>, UserError> {
        self.org_store
            .list(crate::store::ListOrgsOptions {
                user_id: Some(user_id.to_string()),
                ..Default::default()
            })
            .await
    }

    // ========================================================
    // Member Management
    // ========================================================

    /// Get organization members.
    pub async fn get_members(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganizationMember>, UserError> {
        self.org_store.get_members(org_id).await
    }

    /// Add a member to an organization.
    ///
    /// Only owner or admin can add members directly.
    /// For invitation-based adds, use `add_member_via_invitation`.
    pub async fn add_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
        requester_id: &str,
    ) -> Result<OrganizationMember, UserError> {
        // Validate role
        if !["admin", "member", "viewer"].contains(&role) {
            return Err(UserError::InvalidData(format!("invalid role: {}", role)));
        }

        // Check if requester has permission (owner or admin)
        let requester_role = self.org_store.get_member_role(org_id, requester_id).await?;
        match requester_role.as_deref() {
            Some("owner") | Some("admin") => {}
            _ => {
                return Err(UserError::NotAuthorized(
                    "Only owner or admin can add members".to_string(),
                ));
            }
        }

        self.add_member_internal(org_id, user_id, role, Some(requester_id))
            .await
    }

    /// Internal method to add a member without authorization check.
    ///
    /// Used by `accept_invitation` where authorization was already verified.
    async fn add_member_internal(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
        invited_by: Option<&str>,
    ) -> Result<OrganizationMember, UserError> {
        // Verify user exists
        self.user_store
            .get_by_id(user_id)
            .await?
            .ok_or_else(|| UserError::NotFound(user_id.to_string()))?;

        // Check member limit
        let members = self.org_store.get_members(org_id).await?;
        if members.len() >= self.config.max_members_per_org {
            return Err(UserError::LimitExceeded(format!(
                "organization member limit: {}",
                self.config.max_members_per_org
            )));
        }

        // Check if already a member
        if self.org_store.is_member(org_id, user_id).await? {
            return Err(UserError::AlreadyMember {
                org_id: org_id.to_string(),
                user_id: user_id.to_string(),
            });
        }

        self.org_store
            .add_member(org_id, user_id, role, invited_by)
            .await
    }

    /// Remove a member from an organization.
    pub async fn remove_member(
        &self,
        org_id: &str,
        user_id: &str,
        requester_id: &str,
    ) -> Result<(), UserError> {
        let org = self.get_organization_or_error(org_id).await?;

        // Cannot remove from personal workspace
        if org.org_type == OrganizationType::Personal.as_str() {
            return Err(UserError::NotAuthorized(
                "Cannot remove members from personal workspace".to_string(),
            ));
        }

        // Check if target is owner
        let target_role = self.org_store.get_member_role(org_id, user_id).await?;
        if target_role.as_deref() == Some("owner") {
            return Err(UserError::NotAuthorized(
                "Cannot remove organization owner".to_string(),
            ));
        }

        // Check if requester has permission (owner or admin)
        let requester_role = self
            .org_store
            .get_member_role(org_id, requester_id)
            .await?;

        match requester_role.as_deref() {
            Some("owner") | Some("admin") => {
                // Can remove members
            }
            _ if requester_id == user_id => {
                // Can leave organization
            }
            _ => {
                return Err(UserError::NotAuthorized(
                    "Insufficient permissions to remove member".to_string(),
                ));
            }
        }

        self.org_store.remove_member(org_id, user_id).await
    }

    /// Update a member's role.
    pub async fn update_member_role(
        &self,
        org_id: &str,
        user_id: &str,
        new_role: &str,
        requester_id: &str,
    ) -> Result<(), UserError> {
        // Check if requester is owner
        let requester_role = self
            .org_store
            .get_member_role(org_id, requester_id)
            .await?;

        if requester_role.as_deref() != Some("owner") {
            return Err(UserError::NotAuthorized(
                "Only owner can change member roles".to_string(),
            ));
        }

        // Cannot change owner's role
        let target_role = self.org_store.get_member_role(org_id, user_id).await?;
        if target_role.as_deref() == Some("owner") {
            return Err(UserError::NotAuthorized(
                "Cannot change owner's role".to_string(),
            ));
        }

        // Validate role
        if !["admin", "member", "viewer"].contains(&new_role) {
            return Err(UserError::InvalidData(format!("invalid role: {}", new_role)));
        }

        self.org_store
            .update_member_role(org_id, user_id, new_role)
            .await
    }

    /// Check if user is a member of an organization.
    pub async fn is_member(&self, org_id: &str, user_id: &str) -> Result<bool, UserError> {
        self.org_store.is_member(org_id, user_id).await
    }

    /// Get user's role in an organization.
    pub async fn get_member_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, UserError> {
        self.org_store.get_member_role(org_id, user_id).await
    }

    // ========================================================
    // Invitations
    // ========================================================

    /// Create an invitation.
    pub async fn create_invitation(
        &self,
        org_id: &str,
        role: &str,
        email: Option<&str>,
        max_uses: Option<i32>,
        created_by: &str,
    ) -> Result<OrganizationInvitation, UserError> {
        // Verify organization exists
        self.get_organization_or_error(org_id).await?;

        // Check if creator has permission
        let creator_role = self.org_store.get_member_role(org_id, created_by).await?;
        match creator_role.as_deref() {
            Some("owner") | Some("admin") => {}
            _ => {
                return Err(UserError::NotAuthorized(
                    "Insufficient permissions to create invitation".to_string(),
                ));
            }
        }

        // Validate role
        if !["admin", "member", "viewer"].contains(&role) {
            return Err(UserError::InvalidData(format!("invalid role: {}", role)));
        }

        // Check invitation limit
        let invitation_count = self.org_store.count_invitations(org_id).await?;
        if invitation_count >= self.config.max_invitations_per_org {
            return Err(UserError::LimitExceeded(format!(
                "organization invitation limit: {}",
                self.config.max_invitations_per_org
            )));
        }

        let expires_at = Utc::now() + self.config.invitation_expires_in;

        self.org_store
            .create_invitation(org_id, role, email, max_uses, Some(expires_at), created_by)
            .await
    }

    /// Accept an invitation by code.
    pub async fn accept_invitation(
        &self,
        code: &str,
        user_id: &str,
    ) -> Result<OrganizationMember, UserError> {
        let invitation = self
            .org_store
            .get_invitation_by_code(code)
            .await?
            .ok_or_else(|| UserError::InvitationNotFound(code.to_string()))?;

        // Check if invitation is valid
        if !invitation.is_valid() {
            return Err(UserError::InvitationExpired(code.to_string()));
        }

        // Check email restriction
        if let Some(ref email) = invitation.email {
            let user = self
                .user_store
                .get_by_id(user_id)
                .await?
                .ok_or_else(|| UserError::NotFound(user_id.to_string()))?;

            if user.email.as_str() != email.as_str() {
                return Err(UserError::InvitationEmailMismatch {
                    expected: email.clone(),
                    actual: user.email.clone(),
                });
            }
        }

        // Use the invitation
        self.org_store.use_invitation(&invitation.id).await?;

        // Add member (using internal method since authorization was via invitation)
        self.add_member_internal(
            &invitation.organization_id,
            user_id,
            &invitation.role,
            Some(&invitation.created_by),
        )
        .await
    }

    /// Get an invitation by code.
    pub async fn get_invitation(
        &self,
        code: &str,
    ) -> Result<Option<OrganizationInvitation>, UserError> {
        self.org_store.get_invitation_by_code(code).await
    }

    /// List pending invitations for an organization.
    ///
    /// Only owner or admin can list invitations.
    pub async fn list_invitations(
        &self,
        org_id: &str,
        requester_id: &str,
    ) -> Result<Vec<OrganizationInvitation>, UserError> {
        // Verify organization exists
        self.get_organization_or_error(org_id).await?;

        // Check if requester has permission
        let requester_role = self.org_store.get_member_role(org_id, requester_id).await?;
        match requester_role.as_deref() {
            Some("owner") | Some("admin") => {}
            _ => {
                return Err(UserError::NotAuthorized(
                    "Only owner or admin can list invitations".to_string(),
                ));
            }
        }

        self.org_store.list_invitations(org_id).await
    }

    /// Revoke an invitation by code.
    pub async fn revoke_invitation(
        &self,
        invitation_code: &str,
        requester_id: &str,
    ) -> Result<(), UserError> {
        // Get the invitation first to check org
        let invitation = self
            .org_store
            .get_invitation_by_code(invitation_code)
            .await?
            .ok_or_else(|| UserError::InvitationNotFound(invitation_code.to_string()))?;

        // Check if requester has permission
        let role = self
            .org_store
            .get_member_role(&invitation.organization_id, requester_id)
            .await?;

        match role.as_deref() {
            Some("owner") | Some("admin") => {}
            _ => {
                return Err(UserError::NotAuthorized(
                    "Insufficient permissions to revoke invitation".to_string(),
                ));
            }
        }

        self.org_store.delete_invitation(&invitation.id).await
    }

    // ========================================================
    // Organization Switching
    // ========================================================

    /// Switch to a different organization.
    ///
    /// Returns a new JWT with the organization context.
    pub async fn switch_organization(
        &self,
        user_id: &str,
        org_id: &str,
    ) -> Result<String, UserError> {
        // Verify user is a member
        if !self.org_store.is_member(org_id, user_id).await? {
            return Err(UserError::MemberNotFound {
                org_id: org_id.to_string(),
                user_id: user_id.to_string(),
            });
        }

        // Get JWT service
        let jwt_service = self.jwt_service.as_ref().ok_or_else(|| {
            UserError::Internal("JWT service not configured".to_string())
        })?;

        // Get user info
        let user = self
            .user_store
            .get_by_id(user_id)
            .await?
            .ok_or_else(|| UserError::NotFound(user_id.to_string()))?;

        // Get user's role in the organization
        let role = self.org_store.get_member_role(org_id, user_id).await?;

        // Issue new token with organization context
        let token = jwt_service
            .issue_token_with_org(user_id, Some(&user.email), org_id, role.as_deref())
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(token)
    }
}
