//! Organization HTTP handlers.
//!
//! Provides request/response types and handler for organization management.

use std::sync::Arc;

use orthic_telemetry::warn_;
use serde::{Deserialize, Serialize};

use super::OrganizationService;
use crate::error::UserError;
use crate::types::OrganizationMember;

// ============================================================
// Common Types
// ============================================================

/// Organization info in responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationInfo {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub org_type: String,
    pub sso_required: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// Member info in responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberInfo {
    pub user_id: String,
    pub role: String,
    pub joined_at: String,
    pub invited_by: Option<String>,
}

impl From<OrganizationMember> for MemberInfo {
    fn from(m: OrganizationMember) -> Self {
        Self {
            user_id: m.user_id,
            role: m.role_id, // role_id stores the role name directly (admin/member/viewer)
            joined_at: m.joined_at.to_rfc3339(),
            invited_by: m.invited_by,
        }
    }
}

// ============================================================
// Create Organization
// ============================================================

/// Request to create an organization.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateOrganizationRequest {
    pub name: String,
    pub description: Option<String>,
}

/// Response for create organization.
#[derive(Debug, Clone, Serialize)]
pub struct CreateOrganizationResponse {
    pub organization: OrganizationInfo,
}

// ============================================================
// Get Organization
// ============================================================

/// Request to get an organization.
#[derive(Debug, Clone, Deserialize)]
pub struct GetOrganizationRequest {
    pub organization_id: String,
}

/// Response for get organization.
#[derive(Debug, Clone, Serialize)]
pub struct GetOrganizationResponse {
    pub organization: OrganizationInfo,
}

// ============================================================
// List Organizations
// ============================================================

/// Request to list organizations.
#[derive(Debug, Clone, Deserialize)]
pub struct ListOrganizationsRequest {
    // User ID is extracted from JWT
}

/// Response for list organizations.
#[derive(Debug, Clone, Serialize)]
pub struct ListOrganizationsResponse {
    pub organizations: Vec<OrganizationInfo>,
}

// ============================================================
// Update Organization
// ============================================================

/// Request to update an organization.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateOrganizationRequest {
    pub organization_id: String,
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Response for update organization.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateOrganizationResponse {
    pub organization: OrganizationInfo,
}

// ============================================================
// Delete Organization
// ============================================================

/// Request to delete an organization.
#[derive(Debug, Clone, Deserialize)]
pub struct DeleteOrganizationRequest {
    pub organization_id: String,
}

/// Response for delete organization.
#[derive(Debug, Clone, Serialize)]
pub struct DeleteOrganizationResponse {
    pub success: bool,
}

// ============================================================
// List Members
// ============================================================

/// Request to list members.
#[derive(Debug, Clone, Deserialize)]
pub struct ListMembersRequest {
    pub organization_id: String,
}

/// Response for list members.
#[derive(Debug, Clone, Serialize)]
pub struct ListMembersResponse {
    pub members: Vec<MemberInfo>,
}

// ============================================================
// Add Member
// ============================================================

/// Request to add a member.
#[derive(Debug, Clone, Deserialize)]
pub struct AddMemberRequest {
    pub organization_id: String,
    pub user_id: String,
    pub role: String,
}

/// Response for add member.
#[derive(Debug, Clone, Serialize)]
pub struct AddMemberResponse {
    pub member: MemberInfo,
}

// ============================================================
// Remove Member
// ============================================================

/// Request to remove a member.
#[derive(Debug, Clone, Deserialize)]
pub struct RemoveMemberRequest {
    pub organization_id: String,
    pub user_id: String,
}

/// Response for remove member.
#[derive(Debug, Clone, Serialize)]
pub struct RemoveMemberResponse {
    pub success: bool,
}

// ============================================================
// Update Member Role
// ============================================================

/// Request to update member role.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateMemberRoleRequest {
    pub organization_id: String,
    pub user_id: String,
    pub role: String,
}

/// Response for update member role.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateMemberRoleResponse {
    pub success: bool,
}

// ============================================================
// Create Invitation
// ============================================================

/// Request to create an invitation.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateInvitationRequest {
    pub organization_id: String,
    pub role: String,
    pub email: Option<String>,
    pub max_uses: Option<i32>,
}

/// Response for create invitation.
#[derive(Debug, Clone, Serialize)]
pub struct CreateInvitationResponse {
    pub invitation_code: String,
    pub expires_at: String,
}

// ============================================================
// Accept Invitation
// ============================================================

/// Request to accept an invitation.
#[derive(Debug, Clone, Deserialize)]
pub struct AcceptInvitationRequest {
    pub invitation_code: String,
}

/// Response for accept invitation.
#[derive(Debug, Clone, Serialize)]
pub struct AcceptInvitationResponse {
    pub member: MemberInfo,
    pub organization: OrganizationInfo,
}

// ============================================================
// List Invitations
// ============================================================

/// Request to list invitations.
#[derive(Debug, Clone, Deserialize)]
pub struct ListInvitationsRequest {
    pub organization_id: String,
}

/// Invitation info in responses.
///
/// Note: The invitation code is masked for security reasons.
/// Only the first 8 characters are shown.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvitationInfo {
    pub id: String,
    /// Masked invitation code (first 8 chars + "...").
    /// Use the full code from CreateInvitationResponse for sharing.
    pub code_preview: String,
    pub role: String,
    pub email: Option<String>,
    pub max_uses: Option<i32>,
    pub use_count: i32,
    pub expires_at: Option<String>,
    pub created_by: String,
    pub created_at: String,
}

impl InvitationInfo {
    /// Mask an invitation code to show only first 8 characters.
    fn mask_code(code: &str) -> String {
        if code.len() <= 8 {
            code.to_string()
        } else {
            format!("{}...", &code[..8])
        }
    }
}

/// Response for list invitations.
#[derive(Debug, Clone, Serialize)]
pub struct ListInvitationsResponse {
    pub invitations: Vec<InvitationInfo>,
}

// ============================================================
// Revoke Invitation
// ============================================================

/// Request to revoke an invitation.
#[derive(Debug, Clone, Deserialize)]
pub struct RevokeInvitationRequest {
    pub invitation_code: String,
}

/// Response for revoke invitation.
#[derive(Debug, Clone, Serialize)]
pub struct RevokeInvitationResponse {
    pub success: bool,
}

// ============================================================
// Switch Organization
// ============================================================

/// Request to switch organization.
#[derive(Debug, Clone, Deserialize)]
pub struct SwitchOrganizationRequest {
    pub organization_id: String,
}

/// Response for switch organization.
#[derive(Debug, Clone, Serialize)]
pub struct SwitchOrganizationResponse {
    pub access_token: String,
    pub organization: OrganizationInfo,
}

// ============================================================
// OrganizationHandler
// ============================================================

/// Handler for organization operations.
///
/// Uses trait objects for flexibility and to avoid generic parameters.
pub struct OrganizationHandler {
    service: Arc<OrganizationService>,
}

impl OrganizationHandler {
    /// Create a new handler.
    pub fn new(service: Arc<OrganizationService>) -> Self {
        Self { service }
    }

    /// Create a new organization.
    pub async fn create_organization(
        &self,
        owner_id: &str,
        request: CreateOrganizationRequest,
    ) -> Result<CreateOrganizationResponse, UserError> {
        let org = self
            .service
            .create_organization(owner_id, &request.name, request.description.as_deref())
            .await?;

        Ok(CreateOrganizationResponse {
            organization: OrganizationInfo {
                id: org.id,
                name: org.name,
                description: org.description,
                org_type: org.org_type.as_str().to_string(),
                sso_required: org.sso_required,
                created_at: org.created_at.to_rfc3339(),
                updated_at: org.updated_at.to_rfc3339(),
            },
        })
    }

    /// Get an organization.
    ///
    /// Requires the requester to be a member of the organization.
    pub async fn get_organization(
        &self,
        requester_id: &str,
        request: GetOrganizationRequest,
    ) -> Result<GetOrganizationResponse, UserError> {
        // Verify requester is a member
        if !self
            .service
            .is_member(&request.organization_id, requester_id)
            .await?
        {
            warn_!(org_id = %request.organization_id, requester_id = %requester_id, "Not a member of this organization");
            return Err(UserError::NotAuthorized(
                "Not a member of this organization".to_string(),
            ));
        }

        let org = self
            .service
            .get_organization_or_error(&request.organization_id)
            .await?;

        Ok(GetOrganizationResponse {
            organization: OrganizationInfo {
                id: org.id,
                name: org.name,
                description: org.description,
                org_type: org.org_type.as_str().to_string(),
                sso_required: org.sso_required,
                created_at: org.created_at.to_rfc3339(),
                updated_at: org.updated_at.to_rfc3339(),
            },
        })
    }

    /// List organizations for a user.
    pub async fn list_organizations(
        &self,
        user_id: &str,
    ) -> Result<ListOrganizationsResponse, UserError> {
        let orgs = self.service.list_user_organizations(user_id).await?;

        Ok(ListOrganizationsResponse {
            organizations: orgs
                .into_iter()
                .map(|org| OrganizationInfo {
                    id: org.id,
                    name: org.name,
                    description: org.description,
                    org_type: org.org_type.as_str().to_string(),
                    sso_required: org.sso_required,
                    created_at: org.created_at.to_rfc3339(),
                    updated_at: org.updated_at.to_rfc3339(),
                })
                .collect(),
        })
    }

    /// Update an organization.
    pub async fn update_organization(
        &self,
        requester_id: &str,
        request: UpdateOrganizationRequest,
    ) -> Result<UpdateOrganizationResponse, UserError> {
        let org = self
            .service
            .update_organization(
                &request.organization_id,
                request.name.as_deref(),
                request.description.as_deref(),
                requester_id,
            )
            .await?;

        Ok(UpdateOrganizationResponse {
            organization: OrganizationInfo {
                id: org.id,
                name: org.name,
                description: org.description,
                org_type: org.org_type.as_str().to_string(),
                sso_required: org.sso_required,
                created_at: org.created_at.to_rfc3339(),
                updated_at: org.updated_at.to_rfc3339(),
            },
        })
    }

    /// Delete an organization.
    pub async fn delete_organization(
        &self,
        requester_id: &str,
        request: DeleteOrganizationRequest,
    ) -> Result<DeleteOrganizationResponse, UserError> {
        self.service
            .delete_organization(&request.organization_id, requester_id)
            .await?;

        Ok(DeleteOrganizationResponse { success: true })
    }

    /// List members of an organization.
    ///
    /// Requires the requester to be a member of the organization.
    pub async fn list_members(
        &self,
        requester_id: &str,
        request: ListMembersRequest,
    ) -> Result<ListMembersResponse, UserError> {
        // Verify requester is a member
        if !self
            .service
            .is_member(&request.organization_id, requester_id)
            .await?
        {
            warn_!(org_id = %request.organization_id, requester_id = %requester_id, "Access denied: not a member");
            return Err(UserError::NotAuthorized(
                "Not a member of this organization".to_string(),
            ));
        }

        let members = self.service.get_members(&request.organization_id).await?;

        Ok(ListMembersResponse {
            members: members.into_iter().map(MemberInfo::from).collect(),
        })
    }

    /// Add a member to an organization.
    pub async fn add_member(
        &self,
        requester_id: &str,
        request: AddMemberRequest,
    ) -> Result<AddMemberResponse, UserError> {
        let member = self
            .service
            .add_member(
                &request.organization_id,
                &request.user_id,
                &request.role,
                requester_id,
            )
            .await?;

        Ok(AddMemberResponse {
            member: MemberInfo::from(member),
        })
    }

    /// Remove a member from an organization.
    pub async fn remove_member(
        &self,
        requester_id: &str,
        request: RemoveMemberRequest,
    ) -> Result<RemoveMemberResponse, UserError> {
        self.service
            .remove_member(&request.organization_id, &request.user_id, requester_id)
            .await?;

        Ok(RemoveMemberResponse { success: true })
    }

    /// Update a member's role.
    pub async fn update_member_role(
        &self,
        requester_id: &str,
        request: UpdateMemberRoleRequest,
    ) -> Result<UpdateMemberRoleResponse, UserError> {
        self.service
            .update_member_role(
                &request.organization_id,
                &request.user_id,
                &request.role,
                requester_id,
            )
            .await?;

        Ok(UpdateMemberRoleResponse { success: true })
    }

    /// Create an invitation.
    pub async fn create_invitation(
        &self,
        requester_id: &str,
        request: CreateInvitationRequest,
    ) -> Result<CreateInvitationResponse, UserError> {
        let invitation = self
            .service
            .create_invitation(
                &request.organization_id,
                &request.role,
                request.email.as_deref(),
                request.max_uses,
                requester_id,
            )
            .await?;

        Ok(CreateInvitationResponse {
            invitation_code: invitation.code,
            expires_at: invitation
                .expires_at
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_default(),
        })
    }

    /// List pending invitations for an organization.
    pub async fn list_invitations(
        &self,
        requester_id: &str,
        request: ListInvitationsRequest,
    ) -> Result<ListInvitationsResponse, UserError> {
        let invitations = self
            .service
            .list_invitations(&request.organization_id, requester_id)
            .await?;

        Ok(ListInvitationsResponse {
            invitations: invitations
                .into_iter()
                .map(|inv| InvitationInfo {
                    id: inv.id,
                    code_preview: InvitationInfo::mask_code(&inv.code),
                    role: inv.role,
                    email: inv.email,
                    max_uses: inv.max_uses,
                    use_count: inv.use_count,
                    expires_at: inv.expires_at.map(|dt| dt.to_rfc3339()),
                    created_by: inv.created_by,
                    created_at: inv.created_at.to_rfc3339(),
                })
                .collect(),
        })
    }

    /// Revoke an invitation.
    pub async fn revoke_invitation(
        &self,
        requester_id: &str,
        request: RevokeInvitationRequest,
    ) -> Result<RevokeInvitationResponse, UserError> {
        self.service
            .revoke_invitation(&request.invitation_code, requester_id)
            .await?;

        Ok(RevokeInvitationResponse { success: true })
    }

    /// Accept an invitation.
    pub async fn accept_invitation(
        &self,
        user_id: &str,
        request: AcceptInvitationRequest,
    ) -> Result<AcceptInvitationResponse, UserError> {
        let member = self
            .service
            .accept_invitation(&request.invitation_code, user_id)
            .await?;

        // Get the organization info
        let org = self
            .service
            .get_organization_or_error(&member.organization_id)
            .await?;

        Ok(AcceptInvitationResponse {
            member: MemberInfo::from(member),
            organization: OrganizationInfo {
                id: org.id,
                name: org.name,
                description: org.description,
                org_type: org.org_type.as_str().to_string(),
                sso_required: org.sso_required,
                created_at: org.created_at.to_rfc3339(),
                updated_at: org.updated_at.to_rfc3339(),
            },
        })
    }

    /// Switch to a different organization.
    pub async fn switch_organization(
        &self,
        user_id: &str,
        session_id: Option<&str>,
        request: SwitchOrganizationRequest,
    ) -> Result<SwitchOrganizationResponse, UserError> {
        let token = self
            .service
            .switch_organization(user_id, &request.organization_id, session_id)
            .await?;

        let org = self
            .service
            .get_organization_or_error(&request.organization_id)
            .await?;

        Ok(SwitchOrganizationResponse {
            access_token: token,
            organization: OrganizationInfo {
                id: org.id,
                name: org.name,
                description: org.description,
                org_type: org.org_type.as_str().to_string(),
                sso_required: org.sso_required,
                created_at: org.created_at.to_rfc3339(),
                updated_at: org.updated_at.to_rfc3339(),
            },
        })
    }

    /// Create a personal workspace for a user.
    pub async fn create_personal_workspace(
        &self,
        user_id: &str,
        username: &str,
    ) -> Result<OrganizationInfo, UserError> {
        let org = self
            .service
            .create_personal_workspace(user_id, username)
            .await?;

        Ok(OrganizationInfo {
            id: org.id,
            name: org.name,
            description: org.description,
            org_type: org.org_type.as_str().to_string(),
            sso_required: org.sso_required,
            created_at: org.created_at.to_rfc3339(),
            updated_at: org.updated_at.to_rfc3339(),
        })
    }
}
