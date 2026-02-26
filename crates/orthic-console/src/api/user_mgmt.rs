//! User management API handlers.
//!
//! REST API endpoints for user management operations:
//! - GET /users - List users in workspace (requires membership)
//! - POST /users/invite - Invite user by email (requires admin)
//! - PATCH /users/:id/role - Update user role (requires admin)
//! - PATCH /users/:id/status - Enable/disable user (requires admin)
//!
//! These endpoints are backed by the UserMgmtService which
//! queries workspace_members and workspace_invitations tables.

use axum::{
    extract::{Path, Query, State},
    routing::{get, patch, post},
    Extension, Json, Router,
};
use orthic_telemetry::info_;
use std::sync::Arc;

use crate::dto::user_mgmt::{
    InviteUserRequest, InviteUserResponse, ListUsersParams, UpdateUserRoleRequest,
    UpdateUserStatusRequest, UserActionResponse, UserListResponse, UserResponse,
};
use crate::error::ConsoleResult;
use crate::middleware::{FallbackWorkspaceId, UserContext};
use crate::state::AppState;

/// Create user management routes.
pub fn user_mgmt_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/users", get(list_users))
        .route("/users/invite", post(invite_user))
        .route("/users/{id}/role", patch(update_user_role))
        .route("/users/{id}/status", patch(update_user_status))
}

/// GET /users
///
/// List users in the current workspace.
/// Supports search, role filter, status filter, and pagination.
/// Requires: workspace membership (any role).
async fn list_users(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<ListUsersParams>,
) -> ConsoleResult<Json<UserListResponse>> {
    state
        .user_mgmt_service
        .require_workspace_member(&workspace_id, &user.user_id)
        .await?;

    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(20).clamp(1, 100);

    let (members, total) = state
        .user_mgmt_service
        .list_members(
            &workspace_id,
            params.search.as_deref(),
            params.role.as_deref(),
            params.status.as_deref(),
            page,
            per_page,
        )
        .await?;

    let total_pages = if per_page > 0 {
        (total + per_page - 1) / per_page
    } else {
        0
    };

    let users: Vec<UserResponse> = members
        .into_iter()
        .map(|m| UserResponse {
            id: m.id,
            email: m.email,
            name: m.name,
            role: m.role,
            status: m.status,
            avatar_url: m.avatar_url,
            last_login_at: m.last_login_at,
            created_at: m.created_at,
            updated_at: m.updated_at,
        })
        .collect();

    let response = UserListResponse {
        users,
        total,
        page,
        per_page,
        total_pages,
    };

    Ok(Json(response))
}

/// POST /users/invite
///
/// Invite a user to the workspace by email.
/// Requires: workspace admin or owner role.
async fn invite_user(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<InviteUserRequest>,
) -> ConsoleResult<Json<InviteUserResponse>> {
    state
        .user_mgmt_service
        .require_workspace_admin(&workspace_id, &user.user_id)
        .await?;

    let invite = state
        .user_mgmt_service
        .invite_user(&workspace_id, &user.user_id, &req.email, &req.role)
        .await?;

    info_!(actor = %user.user_id, email = %req.email, role = %req.role, workspace = %workspace_id, "user invited");

    let response = InviteUserResponse {
        success: true,
        message: format!("Invitation sent to {} with role {}", req.email, req.role),
        invite_id: Some(invite.id),
    };

    Ok(Json(response))
}

/// PATCH /users/:id/role
///
/// Update a user's role in the workspace.
/// Requires: workspace admin or owner role.
async fn update_user_role(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(target_user_id): Path<String>,
    Json(req): Json<UpdateUserRoleRequest>,
) -> ConsoleResult<Json<UserActionResponse>> {
    state
        .user_mgmt_service
        .require_workspace_admin(&workspace_id, &user.user_id)
        .await?;

    state
        .user_mgmt_service
        .update_role(&workspace_id, &target_user_id, &req.role)
        .await?;

    info_!(actor = %user.user_id, target = %target_user_id, role = %req.role, workspace = %workspace_id, "member role updated");

    let response = UserActionResponse {
        success: true,
        message: format!("Role updated to {} for user {}", req.role, target_user_id),
    };

    Ok(Json(response))
}

/// PATCH /users/:id/status
///
/// Enable or disable a user in the workspace.
/// Requires: workspace admin or owner role.
async fn update_user_status(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Path(target_user_id): Path<String>,
    Json(req): Json<UpdateUserStatusRequest>,
) -> ConsoleResult<Json<UserActionResponse>> {
    state
        .user_mgmt_service
        .require_workspace_admin(&workspace_id, &user.user_id)
        .await?;

    state
        .user_mgmt_service
        .update_status(&workspace_id, &target_user_id, &req.status)
        .await?;

    info_!(actor = %user.user_id, target = %target_user_id, status = %req.status, workspace = %workspace_id, "member status updated");

    let response = UserActionResponse {
        success: true,
        message: format!(
            "Status updated to {} for user {}",
            req.status, target_user_id
        ),
    };

    Ok(Json(response))
}
