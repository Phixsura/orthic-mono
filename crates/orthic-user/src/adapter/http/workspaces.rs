//! Workspace HTTP routes.
//!
//! Provides RESTful API endpoints for workspace management.
//! Workspaces are resource isolation units within an organization.

use axum::{
    extract::{Path, State},
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::error::ApiError;
use super::extract::AuthUser;
use super::AppState;
use orthic_common::ErrorCode;
use orthic_storage::{Workspace, WorkspaceChangeset, WorkspaceMemberChangeset};

// ============================================================
// Request/Response Types
// ============================================================

/// Path parameters for workspace routes.
#[derive(Debug, Deserialize)]
pub struct WorkspacePath {
    pub workspace_id: String,
}

/// Path parameters for workspace member routes.
#[derive(Debug, Deserialize)]
pub struct WorkspaceMemberPath {
    pub workspace_id: String,
    pub user_id: String,
}

/// Request body for creating a workspace.
#[derive(Debug, Deserialize)]
pub struct CreateWorkspaceRequest {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    #[serde(default = "default_workspace_type")]
    pub workspace_type: String,
    #[serde(default = "default_environment")]
    pub environment: String,
}

fn default_workspace_type() -> String {
    "team".to_string()
}

fn default_environment() -> String {
    "development".to_string()
}

/// Request body for updating a workspace.
#[derive(Debug, Deserialize)]
pub struct UpdateWorkspaceRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub environment: Option<String>,
    pub settings: Option<serde_json::Value>,
}

/// Request body for adding a member to a workspace.
#[derive(Debug, Deserialize)]
pub struct AddWorkspaceMemberRequest {
    pub user_id: String,
    pub role_id: String,
}

/// Request body for updating a workspace member's role.
#[derive(Debug, Deserialize)]
pub struct UpdateWorkspaceMemberRoleRequest {
    pub role_id: String,
}

/// Request body for switching workspace.
#[derive(Debug, Deserialize)]
pub struct SwitchWorkspaceRequest {
    pub workspace_id: String,
}

/// Workspace response DTO.
#[derive(Debug, Serialize)]
pub struct WorkspaceResponse {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub workspace_type: String,
    pub environment: String,
    pub is_default: bool,
    pub settings: Option<serde_json::Value>,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Workspace> for WorkspaceResponse {
    fn from(w: Workspace) -> Self {
        Self {
            id: w.id,
            organization_id: w.organization_id,
            name: w.name,
            slug: w.slug,
            description: w.description,
            workspace_type: w.workspace_type,
            environment: w.environment,
            is_default: w.is_default,
            settings: w.settings,
            creator_id: w.creator_id,
            created_at: w.created_at,
            updated_at: w.updated_at,
        }
    }
}

/// Workspace member response DTO.
#[derive(Debug, Serialize)]
pub struct WorkspaceMemberResponse {
    pub id: String,
    pub workspace_id: String,
    pub user_id: String,
    pub role_id: String,
    pub team_id: Option<String>,
    pub invited_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List workspaces response.
#[derive(Debug, Serialize)]
pub struct ListWorkspacesResponse {
    pub workspaces: Vec<WorkspaceResponse>,
}

/// List workspace members response.
#[derive(Debug, Serialize)]
pub struct ListWorkspaceMembersResponse {
    pub members: Vec<WorkspaceMemberResponse>,
}

/// Switch workspace response.
#[derive(Debug, Serialize)]
pub struct SwitchWorkspaceResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: String,
    pub workspace_id: String,
}

/// Generic success response.
#[derive(Debug, Serialize)]
pub struct SuccessResponse {
    pub success: bool,
}

// ============================================================
// Invitation Request/Response Types
// ============================================================

/// Path parameters for invitation routes.
#[derive(Debug, Deserialize)]
pub struct InvitationPath {
    pub workspace_id: String,
    pub invitation_id: String,
}

/// Request body for creating an invitation.
#[derive(Debug, Deserialize)]
pub struct CreateInvitationRequest {
    pub invitee_email: String,
    pub role_id: String,
    pub message: Option<String>,
    /// Expiration in days (default: 7)
    #[serde(default = "default_expiration_days")]
    pub expires_in_days: i64,
}

fn default_expiration_days() -> i64 {
    7
}

/// Request body for accepting an invitation.
#[derive(Debug, Deserialize)]
pub struct AcceptInvitationRequest {
    pub token: String,
}

/// Workspace invitation response DTO.
#[derive(Debug, Serialize)]
pub struct InvitationResponse {
    pub id: String,
    pub workspace_id: String,
    pub inviter_id: String,
    pub invitee_email: String,
    pub invitee_user_id: Option<String>,
    pub role_id: String,
    pub status: String,
    pub message: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub responded_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// List invitations response.
#[derive(Debug, Serialize)]
pub struct ListInvitationsResponse {
    pub invitations: Vec<InvitationResponse>,
}

/// Accept invitation response.
#[derive(Debug, Serialize)]
pub struct AcceptInvitationResponse {
    pub workspace: WorkspaceResponse,
    pub member: WorkspaceMemberResponse,
}

// ============================================================
// Handlers
// ============================================================

/// List workspaces for the current user in their current organization.
async fn list_workspaces_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ListWorkspacesResponse>, ApiError> {
    // Get org_id from claims (required for this operation)
    let org_id = claims.org_id.as_ref().ok_or_else(|| {
        ApiError::new(
            ErrorCode::INVALID_PARAM,
            "No organization context. Please select an organization.",
        )
    })?;

    let workspaces = state
        .workspace_store
        .get_user_workspaces(org_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(ListWorkspacesResponse {
        workspaces: workspaces
            .into_iter()
            .map(WorkspaceResponse::from)
            .collect(),
    }))
}

/// Get a specific workspace.
async fn get_workspace_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
) -> Result<Json<WorkspaceResponse>, ApiError> {
    // Check access
    let has_access = state
        .workspace_store
        .has_access(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if !has_access {
        return Err(ApiError::new(
            ErrorCode::RBAC_PERMISSION_DENIED,
            "You don't have access to this workspace",
        ));
    }

    let workspace = state
        .workspace_store
        .get_workspace(&path.workspace_id)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Workspace not found")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    Ok(Json(WorkspaceResponse::from(workspace)))
}

/// Create a new workspace.
async fn create_workspace_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<CreateWorkspaceRequest>,
) -> Result<Json<WorkspaceResponse>, ApiError> {
    // Get org_id from claims
    let org_id = claims.org_id.as_ref().ok_or_else(|| {
        ApiError::new(
            ErrorCode::INVALID_PARAM,
            "No organization context. Please select an organization.",
        )
    })?;

    // Personal workspaces can only be created during registration
    if body.workspace_type == "personal" {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Personal workspaces are created automatically during registration",
        ));
    }

    // Create workspace
    let changeset = WorkspaceChangeset::new()
        .organization_id(org_id)
        .name(&body.name)
        .slug(&body.slug)
        .description(body.description)
        .workspace_type(&body.workspace_type)
        .environment(&body.environment)
        .creator_id(&claims.sub);

    let workspace = state
        .workspace_store
        .create_workspace(changeset)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    // Add creator as owner
    let member_changeset = WorkspaceMemberChangeset::new()
        .workspace_id(&workspace.id)
        .user_id(&claims.sub)
        .role_id("role_ws_owner");

    state
        .workspace_store
        .add_workspace_member(member_changeset)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(WorkspaceResponse::from(workspace)))
}

/// Update a workspace.
async fn update_workspace_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
    Json(body): Json<UpdateWorkspaceRequest>,
) -> Result<Json<WorkspaceResponse>, ApiError> {
    // Check access and role (need owner or admin role)
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        Some(_) => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "Only owners and admins can update workspaces",
            ));
        }
        None => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "You don't have access to this workspace",
            ));
        }
    }

    let workspace = state
        .workspace_store
        .update_workspace(
            &path.workspace_id,
            body.name.as_deref(),
            body.description.as_deref(),
            body.environment.as_deref(),
            body.settings,
            None, // max_routes
            None, // max_api_keys
            None, // max_providers
        )
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Workspace not found")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    Ok(Json(WorkspaceResponse::from(workspace)))
}

/// Delete a workspace (soft delete).
async fn delete_workspace_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
) -> Result<Json<SuccessResponse>, ApiError> {
    // Check that user is owner
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if role.as_deref() != Some("owner") {
        return Err(ApiError::new(
            ErrorCode::RBAC_PERMISSION_DENIED,
            "Only owners can delete workspaces".to_string(),
        ));
    }

    // Cannot delete personal workspaces
    let workspace = state
        .workspace_store
        .get_workspace(&path.workspace_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if workspace.workspace_type == "personal" {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Personal workspaces cannot be deleted".to_string(),
        ));
    }

    state
        .workspace_store
        .delete_workspace(&path.workspace_id)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Workspace not found")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    Ok(Json(SuccessResponse { success: true }))
}

/// List members of a workspace.
async fn list_workspace_members_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
) -> Result<Json<ListWorkspaceMembersResponse>, ApiError> {
    // Check access
    let has_access = state
        .workspace_store
        .has_access(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if !has_access {
        return Err(ApiError::new(
            ErrorCode::RBAC_PERMISSION_DENIED,
            "You don't have access to this workspace".to_string(),
        ));
    }

    let members = state
        .workspace_store
        .list_workspace_members(&path.workspace_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(ListWorkspaceMembersResponse {
        members: members
            .into_iter()
            .map(|m| WorkspaceMemberResponse {
                id: m.id,
                workspace_id: m.workspace_id,
                user_id: m.user_id,
                role_id: m.role_id,
                team_id: m.team_id,
                invited_by: m.invited_by,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect(),
    }))
}

/// Add a member to a workspace.
async fn add_workspace_member_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
    Json(body): Json<AddWorkspaceMemberRequest>,
) -> Result<Json<WorkspaceMemberResponse>, ApiError> {
    // Check that user is owner or admin
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        Some(_) => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "Only owners and admins can add members".to_string(),
            ));
        }
        None => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "You don't have access to this workspace".to_string(),
            ));
        }
    }

    // Cannot add members to personal workspaces
    let workspace = state
        .workspace_store
        .get_workspace(&path.workspace_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if workspace.workspace_type == "personal" {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Cannot add members to personal workspaces".to_string(),
        ));
    }

    let changeset = WorkspaceMemberChangeset::new()
        .workspace_id(&path.workspace_id)
        .user_id(&body.user_id)
        .role_id(&body.role_id)
        .invited_by(Some(claims.sub.clone()));

    let member = state
        .workspace_store
        .add_workspace_member(changeset)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(WorkspaceMemberResponse {
        id: member.id,
        workspace_id: member.workspace_id,
        user_id: member.user_id,
        role_id: member.role_id,
        team_id: member.team_id,
        invited_by: member.invited_by,
        created_at: member.created_at,
        updated_at: member.updated_at,
    }))
}

/// Remove a member from a workspace.
async fn remove_workspace_member_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspaceMemberPath>,
) -> Result<Json<SuccessResponse>, ApiError> {
    // Check that user is owner or admin
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        Some(_) => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "Only owners and admins can remove members".to_string(),
            ));
        }
        None => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "You don't have access to this workspace".to_string(),
            ));
        }
    }

    // Cannot remove the owner
    let target_role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &path.user_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if target_role.as_deref() == Some("owner") {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Cannot remove the owner from a workspace".to_string(),
        ));
    }

    state
        .workspace_store
        .remove_workspace_member(&path.workspace_id, &path.user_id)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Member not found in workspace")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    Ok(Json(SuccessResponse { success: true }))
}

/// Update a workspace member's role.
async fn update_workspace_member_role_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspaceMemberPath>,
    Json(body): Json<UpdateWorkspaceMemberRoleRequest>,
) -> Result<Json<WorkspaceMemberResponse>, ApiError> {
    // Check that user is owner
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if role.as_deref() != Some("owner") {
        return Err(ApiError::new(
            ErrorCode::RBAC_PERMISSION_DENIED,
            "Only owners can change member roles".to_string(),
        ));
    }

    // Cannot change owner's role
    let target_role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &path.user_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if target_role.as_deref() == Some("owner") {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Cannot change the owner's role".to_string(),
        ));
    }

    let member = state
        .workspace_store
        .update_workspace_member_role(&path.workspace_id, &path.user_id, &body.role_id)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Member not found in workspace")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    Ok(Json(WorkspaceMemberResponse {
        id: member.id,
        workspace_id: member.workspace_id,
        user_id: member.user_id,
        role_id: member.role_id,
        team_id: member.team_id,
        invited_by: member.invited_by,
        created_at: member.created_at,
        updated_at: member.updated_at,
    }))
}

/// Switch to a different workspace.
async fn switch_workspace_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<SwitchWorkspaceRequest>,
) -> Result<Json<SwitchWorkspaceResponse>, ApiError> {
    // Check access to target workspace
    let has_access = state
        .workspace_store
        .has_access(&body.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if !has_access {
        return Err(ApiError::new(
            ErrorCode::RBAC_PERMISSION_DENIED,
            "You don't have access to this workspace".to_string(),
        ));
    }

    // Get the workspace
    let workspace = state
        .workspace_store
        .get_workspace(&body.workspace_id)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Workspace not found")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    // Get session ID - required for token generation
    let session_id = claims
        .sid
        .as_deref()
        .ok_or_else(|| ApiError::new(ErrorCode::INTERNAL, "Missing session ID in claims"))?;

    // Generate new tokens with the new workspace context
    let token_pair = state
        .jwt_service
        .generate_token_pair(
            &claims.sub,
            &claims.email,
            Some(&workspace.organization_id),
            Some(&workspace.id),
            claims.roles.clone(),
            session_id,
        )
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    // Convert Unix timestamp to ISO 8601 string
    let expires_at = DateTime::<Utc>::from_timestamp(token_pair.access_token.expires_at, 0)
        .unwrap_or_else(Utc::now)
        .to_rfc3339();

    Ok(Json(SwitchWorkspaceResponse {
        access_token: token_pair.access_token.token,
        refresh_token: token_pair.refresh_token.token,
        expires_at,
        workspace_id: workspace.id,
    }))
}

// ============================================================
// Invitation Handlers
// ============================================================

/// Create a workspace invitation.
async fn create_invitation_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
    Json(body): Json<CreateInvitationRequest>,
) -> Result<Json<InvitationResponse>, ApiError> {
    // Check that user is owner or admin
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        Some(_) => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "Only owners and admins can create invitations",
            ));
        }
        None => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "You don't have access to this workspace",
            ));
        }
    }

    // Cannot invite to personal workspaces
    let workspace = state
        .workspace_store
        .get_workspace(&path.workspace_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    if workspace.workspace_type == "personal" {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "Cannot invite members to personal workspaces",
        ));
    }

    // Calculate expiration
    let expires_at = chrono::Utc::now() + chrono::Duration::days(body.expires_in_days);

    let invitation = state
        .workspace_store
        .create_invitation(
            &path.workspace_id,
            &claims.sub,
            &body.invitee_email,
            &body.role_id,
            body.message.as_deref(),
            expires_at,
        )
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(InvitationResponse {
        id: invitation.id,
        workspace_id: invitation.workspace_id,
        inviter_id: invitation.inviter_id,
        invitee_email: invitation.invitee_email,
        invitee_user_id: invitation.invitee_user_id,
        role_id: invitation.role_id,
        status: invitation.status,
        message: invitation.message,
        expires_at: invitation.expires_at,
        responded_at: invitation.responded_at,
        created_at: invitation.created_at,
    }))
}

/// List invitations for a workspace.
async fn list_invitations_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<WorkspacePath>,
) -> Result<Json<ListInvitationsResponse>, ApiError> {
    // Check that user is owner or admin
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        Some(_) => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "Only owners and admins can view invitations",
            ));
        }
        None => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "You don't have access to this workspace",
            ));
        }
    }

    let invitations = state
        .workspace_store
        .list_workspace_invitations(&path.workspace_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(ListInvitationsResponse {
        invitations: invitations
            .into_iter()
            .map(|inv| InvitationResponse {
                id: inv.id,
                workspace_id: inv.workspace_id,
                inviter_id: inv.inviter_id,
                invitee_email: inv.invitee_email,
                invitee_user_id: inv.invitee_user_id,
                role_id: inv.role_id,
                status: inv.status,
                message: inv.message,
                expires_at: inv.expires_at,
                responded_at: inv.responded_at,
                created_at: inv.created_at,
            })
            .collect(),
    }))
}

/// Cancel (revoke) an invitation.
async fn cancel_invitation_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<InvitationPath>,
) -> Result<Json<SuccessResponse>, ApiError> {
    // Check that user is owner or admin
    let role = state
        .workspace_store
        .get_user_role(&path.workspace_id, &claims.sub)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    match role.as_deref() {
        Some("owner") | Some("admin") => {}
        Some(_) => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "Only owners and admins can cancel invitations",
            ));
        }
        None => {
            return Err(ApiError::new(
                ErrorCode::RBAC_PERMISSION_DENIED,
                "You don't have access to this workspace",
            ));
        }
    }

    state
        .workspace_store
        .cancel_invitation(&path.invitation_id)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => ApiError::new(
                ErrorCode::NOT_FOUND,
                "Invitation not found or already responded",
            ),
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    Ok(Json(SuccessResponse { success: true }))
}

/// Accept an invitation by token.
async fn accept_invitation_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<AcceptInvitationRequest>,
) -> Result<Json<AcceptInvitationResponse>, ApiError> {
    // Get invitation by token
    let invitation = state
        .workspace_store
        .get_invitation_by_token(&body.token)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Invalid or expired invitation token")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    // Verify the invitation is for this user's email
    if invitation.invitee_email.to_lowercase() != claims.email.to_lowercase() {
        return Err(ApiError::new(
            ErrorCode::INVALID_PARAM,
            "This invitation is for a different email address",
        ));
    }

    // Accept the invitation (this also adds the user as a member)
    let member = state
        .workspace_store
        .accept_invitation(&invitation.id, &claims.sub)
        .await
        .map_err(|e| match e {
            orthic_storage::StorageError::InvalidOperation(msg) => {
                ApiError::new(ErrorCode::INVALID_PARAM, msg)
            }
            orthic_storage::StorageError::NotFound(_) => {
                ApiError::new(ErrorCode::NOT_FOUND, "Invitation not found")
            }
            _ => ApiError::new(ErrorCode::INTERNAL, e.to_string()),
        })?;

    // Get the workspace
    let workspace = state
        .workspace_store
        .get_workspace(&invitation.workspace_id)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(AcceptInvitationResponse {
        workspace: WorkspaceResponse::from(workspace),
        member: WorkspaceMemberResponse {
            id: member.id,
            workspace_id: member.workspace_id,
            user_id: member.user_id,
            role_id: member.role_id,
            team_id: member.team_id,
            invited_by: member.invited_by,
            created_at: member.created_at,
            updated_at: member.updated_at,
        },
    }))
}

/// List pending invitations for the current user.
async fn list_my_invitations_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ListInvitationsResponse>, ApiError> {
    let invitations = state
        .workspace_store
        .list_pending_invitations_for_email(&claims.email)
        .await
        .map_err(|e| ApiError::new(ErrorCode::INTERNAL, e.to_string()))?;

    Ok(Json(ListInvitationsResponse {
        invitations: invitations
            .into_iter()
            .map(|inv| InvitationResponse {
                id: inv.id,
                workspace_id: inv.workspace_id,
                inviter_id: inv.inviter_id,
                invitee_email: inv.invitee_email,
                invitee_user_id: inv.invitee_user_id,
                role_id: inv.role_id,
                status: inv.status,
                message: inv.message,
                expires_at: inv.expires_at,
                responded_at: inv.responded_at,
                created_at: inv.created_at,
            })
            .collect(),
    }))
}

// ============================================================
// Router
// ============================================================

/// Build workspace routes.
///
/// Routes:
/// - GET    /                              - List user's workspaces
/// - POST   /                              - Create workspace
/// - GET    /:workspace_id                 - Get workspace
/// - PUT    /:workspace_id                 - Update workspace
/// - DELETE /:workspace_id                 - Delete workspace
/// - GET    /:workspace_id/members         - List members
/// - POST   /:workspace_id/members         - Add member
/// - DELETE /:workspace_id/members/:user_id - Remove member
/// - PUT    /:workspace_id/members/:user_id/role - Update member role
/// - POST   /switch                        - Switch workspace
pub fn workspaces_routes(state: AppState) -> Router {
    Router::new()
        // Workspace CRUD
        .route("/", get(list_workspaces_handler))
        .route("/", post(create_workspace_handler))
        .route("/{workspace_id}", get(get_workspace_handler))
        .route("/{workspace_id}", put(update_workspace_handler))
        .route("/{workspace_id}", delete(delete_workspace_handler))
        // Members
        .route(
            "/{workspace_id}/members",
            get(list_workspace_members_handler),
        )
        .route(
            "/{workspace_id}/members",
            post(add_workspace_member_handler),
        )
        .route(
            "/{workspace_id}/members/{user_id}",
            delete(remove_workspace_member_handler),
        )
        .route(
            "/{workspace_id}/members/{user_id}/role",
            put(update_workspace_member_role_handler),
        )
        // Invitations (workspace-scoped)
        .route(
            "/{workspace_id}/invitations",
            post(create_invitation_handler),
        )
        .route("/{workspace_id}/invitations", get(list_invitations_handler))
        .route(
            "/{workspace_id}/invitations/{invitation_id}",
            delete(cancel_invitation_handler),
        )
        // Invitations (user-scoped)
        .route("/invitations/pending", get(list_my_invitations_handler))
        .route("/invitations/accept", post(accept_invitation_handler))
        // Switch workspace
        .route("/switch", post(switch_workspace_handler))
        .with_state(state)
}
