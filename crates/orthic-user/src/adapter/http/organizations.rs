//! Organization HTTP routes.
//!
//! Provides RESTful API endpoints for organization management.

use axum::{
    extract::{Path, State},
    routing::{delete, get, post, put},
    Json, Router,
};
use orthic_telemetry::{debug_, info_};
use serde::Deserialize;

use super::error::ApiError;
use super::extract::AuthUser;
use super::AppState;
use crate::org::{
    AcceptInvitationRequest, AcceptInvitationResponse, AddMemberRequest, AddMemberResponse,
    CreateInvitationRequest, CreateOrganizationRequest, CreateOrganizationResponse,
    DeleteOrganizationResponse, GetOrganizationResponse, ListInvitationsResponse,
    ListMembersResponse, ListOrganizationsResponse, OrganizationHandler, OrganizationService,
    RemoveMemberResponse, RevokeInvitationResponse, UpdateMemberRoleResponse,
    UpdateOrganizationResponse,
};

// ============================================================
// Request Types (for path/query parameters)
// ============================================================

/// Path parameters for organization routes.
#[derive(Debug, Deserialize)]
pub struct OrgPath {
    pub org_id: String,
}

/// Path parameters for member routes.
#[derive(Debug, Deserialize)]
pub struct MemberPath {
    pub org_id: String,
    pub user_id: String,
}

/// Path parameters for invitation routes.
#[derive(Debug, Deserialize)]
pub struct InvitationPath {
    pub code: String,
}

/// Request body for updating organization.
#[derive(Debug, Deserialize)]
pub struct UpdateOrgBody {
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Request body for adding member.
#[derive(Debug, Deserialize)]
pub struct AddMemberBody {
    pub user_id: String,
    pub role: String,
}

/// Request body for updating member role.
#[derive(Debug, Deserialize)]
pub struct UpdateRoleBody {
    pub role: String,
}

/// Request body for creating invitation.
#[derive(Debug, Deserialize)]
pub struct CreateInvitationBody {
    pub role: String,
    pub email: Option<String>,
    pub max_uses: Option<i32>,
}

/// Request body for accepting invitation.
#[derive(Debug, Deserialize)]
pub struct AcceptInvitationBody {
    pub invitation_code: String,
}

/// Request body for switching organization.
#[derive(Debug, Deserialize)]
pub struct SwitchOrgBody {
    pub organization_id: String,
}

// ============================================================
// Handlers
// ============================================================

/// Create a new organization.
async fn create_org_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<CreateOrganizationRequest>,
) -> Result<Json<CreateOrganizationResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_name = %body.name, "Create organization request");

    let handler = create_org_handler_instance(&state);
    let response = handler.create_organization(&claims.sub, body).await?;

    info_!(user_id = %claims.sub, org_id = %response.organization.id, "Organization created");
    Ok(Json(response))
}

/// List organizations for the current user.
async fn list_orgs_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ListOrganizationsResponse>, ApiError> {
    debug_!(user_id = %claims.sub, "List organizations request");

    let handler = create_org_handler_instance(&state);
    let response = handler.list_organizations(&claims.sub).await?;

    debug_!(user_id = %claims.sub, org_count = response.organizations.len(), "Organizations listed");
    Ok(Json(response))
}

/// Get a specific organization.
async fn get_org_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
) -> Result<Json<GetOrganizationResponse>, ApiError> {
    debug_!(user_id = %claims.sub, org_id = %path.org_id, "Get organization request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::GetOrganizationRequest {
        organization_id: path.org_id,
    };
    let response = handler.get_organization(&claims.sub, request).await?;
    Ok(Json(response))
}

/// Update an organization.
async fn update_org_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
    Json(body): Json<UpdateOrgBody>,
) -> Result<Json<UpdateOrganizationResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %path.org_id, "Update organization request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::UpdateOrganizationRequest {
        organization_id: path.org_id.clone(),
        name: body.name,
        description: body.description,
    };
    let response = handler.update_organization(&claims.sub, request).await?;

    info_!(user_id = %claims.sub, org_id = %path.org_id, "Organization updated");
    Ok(Json(response))
}

/// Delete an organization.
async fn delete_org_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
) -> Result<Json<DeleteOrganizationResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %path.org_id, "Delete organization request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::DeleteOrganizationRequest {
        organization_id: path.org_id.clone(),
    };
    let response = handler.delete_organization(&claims.sub, request).await?;

    info_!(user_id = %claims.sub, org_id = %path.org_id, "Organization deleted");
    Ok(Json(response))
}

/// List members of an organization.
async fn list_members_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
) -> Result<Json<ListMembersResponse>, ApiError> {
    debug_!(user_id = %claims.sub, org_id = %path.org_id, "List members request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::ListMembersRequest {
        organization_id: path.org_id,
    };
    let response = handler.list_members(&claims.sub, request).await?;

    debug_!(member_count = response.members.len(), "Members listed");
    Ok(Json(response))
}

/// Add a member to an organization.
async fn add_member_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
    Json(body): Json<AddMemberBody>,
) -> Result<Json<AddMemberResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %path.org_id, member_id = %body.user_id, role = %body.role, "Add member request");

    let handler = create_org_handler_instance(&state);
    let request = AddMemberRequest {
        organization_id: path.org_id.clone(),
        user_id: body.user_id.clone(),
        role: body.role,
    };
    let response = handler.add_member(&claims.sub, request).await?;

    info_!(org_id = %path.org_id, member_id = %body.user_id, "Member added");
    Ok(Json(response))
}

/// Remove a member from an organization.
async fn remove_member_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<MemberPath>,
) -> Result<Json<RemoveMemberResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %path.org_id, member_id = %path.user_id, "Remove member request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::RemoveMemberRequest {
        organization_id: path.org_id.clone(),
        user_id: path.user_id.clone(),
    };
    let response = handler.remove_member(&claims.sub, request).await?;

    info_!(org_id = %path.org_id, member_id = %path.user_id, "Member removed");
    Ok(Json(response))
}

/// Update a member's role.
async fn update_member_role_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<MemberPath>,
    Json(body): Json<UpdateRoleBody>,
) -> Result<Json<UpdateMemberRoleResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %path.org_id, member_id = %path.user_id, new_role = %body.role, "Update member role request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::UpdateMemberRoleRequest {
        organization_id: path.org_id.clone(),
        user_id: path.user_id.clone(),
        role: body.role,
    };
    let response = handler.update_member_role(&claims.sub, request).await?;

    info_!(org_id = %path.org_id, member_id = %path.user_id, "Member role updated");
    Ok(Json(response))
}

/// Create an invitation.
async fn create_invitation_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
    Json(body): Json<CreateInvitationBody>,
) -> Result<Json<crate::org::CreateInvitationResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %path.org_id, role = %body.role, "Create invitation request");

    let handler = create_org_handler_instance(&state);
    let request = CreateInvitationRequest {
        organization_id: path.org_id.clone(),
        role: body.role,
        email: body.email,
        max_uses: body.max_uses,
    };
    let response = handler.create_invitation(&claims.sub, request).await?;

    info_!(org_id = %path.org_id, code = %response.invitation_code, "Invitation created");
    Ok(Json(response))
}

/// List invitations for an organization.
async fn list_invitations_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgPath>,
) -> Result<Json<ListInvitationsResponse>, ApiError> {
    debug_!(user_id = %claims.sub, org_id = %path.org_id, "List invitations request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::ListInvitationsRequest {
        organization_id: path.org_id,
    };
    let response = handler.list_invitations(&claims.sub, request).await?;

    debug_!(
        invitation_count = response.invitations.len(),
        "Invitations listed"
    );
    Ok(Json(response))
}

/// Revoke an invitation.
async fn revoke_invitation_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<InvitationPath>,
) -> Result<Json<RevokeInvitationResponse>, ApiError> {
    info_!(user_id = %claims.sub, code = %path.code, "Revoke invitation request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::RevokeInvitationRequest {
        invitation_code: path.code.clone(),
    };
    let response = handler.revoke_invitation(&claims.sub, request).await?;

    info_!(code = %path.code, "Invitation revoked");
    Ok(Json(response))
}

/// Accept an invitation.
async fn accept_invitation_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<AcceptInvitationBody>,
) -> Result<Json<AcceptInvitationResponse>, ApiError> {
    info_!(user_id = %claims.sub, "Accept invitation request");

    let handler = create_org_handler_instance(&state);
    let request = AcceptInvitationRequest {
        invitation_code: body.invitation_code,
    };
    let response = handler.accept_invitation(&claims.sub, request).await?;

    info_!(user_id = %claims.sub, org_id = %response.organization.id, "Invitation accepted");
    Ok(Json(response))
}

/// Switch to a different organization.
async fn switch_org_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<SwitchOrgBody>,
) -> Result<Json<crate::org::SwitchOrganizationResponse>, ApiError> {
    info_!(user_id = %claims.sub, org_id = %body.organization_id, "Switch organization request");

    let handler = create_org_handler_instance(&state);
    let request = crate::org::SwitchOrganizationRequest {
        organization_id: body.organization_id.clone(),
    };
    let response = handler
        .switch_organization(&claims.sub, claims.sid.as_deref(), request)
        .await?;

    info_!(user_id = %claims.sub, org_id = %body.organization_id, "Organization switched");
    Ok(Json(response))
}

// ============================================================
// Helper Functions
// ============================================================

/// Create an OrganizationHandler instance from AppState.
fn create_org_handler_instance(state: &AppState) -> OrganizationHandler {
    use std::sync::Arc;

    let service = Arc::new(
        OrganizationService::new(state.org_store.clone(), state.user_store.clone())
            .with_jwt_service(state.jwt_service.clone())
            .with_workspace_store(state.workspace_store.clone()),
    );
    OrganizationHandler::new(service)
}

// ============================================================
// Router
// ============================================================

/// Build organization routes.
///
/// Routes:
/// - POST   /                     - Create organization
/// - GET    /                     - List user's organizations
/// - GET    /:org_id              - Get organization
/// - PUT    /:org_id              - Update organization
/// - DELETE /:org_id              - Delete organization
/// - GET    /:org_id/members      - List members
/// - POST   /:org_id/members      - Add member
/// - DELETE /:org_id/members/:user_id - Remove member
/// - PUT    /:org_id/members/:user_id/role - Update member role
/// - POST   /:org_id/invitations  - Create invitation
/// - GET    /:org_id/invitations  - List invitations
/// - DELETE /invitations/:code    - Revoke invitation
/// - POST   /invitations/accept   - Accept invitation
/// - POST   /switch               - Switch organization
pub fn organizations_routes(state: AppState) -> Router {
    Router::new()
        // Organization CRUD
        .route("/", post(create_org_handler))
        .route("/", get(list_orgs_handler))
        .route("/{org_id}", get(get_org_handler))
        .route("/{org_id}", put(update_org_handler))
        .route("/{org_id}", delete(delete_org_handler))
        // Members
        .route("/{org_id}/members", get(list_members_handler))
        .route("/{org_id}/members", post(add_member_handler))
        .route("/{org_id}/members/{user_id}", delete(remove_member_handler))
        .route(
            "/{org_id}/members/{user_id}/role",
            put(update_member_role_handler),
        )
        // Invitations
        .route("/{org_id}/invitations", post(create_invitation_handler))
        .route("/{org_id}/invitations", get(list_invitations_handler))
        .route("/invitations/{code}", delete(revoke_invitation_handler))
        .route("/invitations/accept", post(accept_invitation_handler))
        // Switch organization
        .route("/switch", post(switch_org_handler))
        .with_state(state)
}
