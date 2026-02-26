//! User management service.

use chrono::{Duration, Utc};
use orthic_storage::Store;
use uuid::Uuid;

use crate::error::{ConsoleError, ConsoleResult};

/// Default invitation expiry period in days.
const INVITATION_EXPIRY_DAYS: i64 = 7;

/// User management service for workspace members and invitations.
#[derive(Clone)]
pub struct UserMgmtService {
    store: Store,
}

/// Role name to role_id mapping. Returns error for unknown roles.
fn role_name_to_id(role: &str) -> ConsoleResult<&'static str> {
    match role {
        "admin" => Ok("ws_admin"),
        "editor" => Ok("ws_member"),
        "viewer" => Ok("ws_viewer"),
        _ => Err(ConsoleError::validation_error(format!(
            "invalid role '{}': must be admin, editor, or viewer",
            role
        ))),
    }
}

/// Role ID to display name mapping.
fn role_id_to_name(role_id: &str) -> &str {
    match role_id {
        "ws_admin" | "ws_owner" => "admin",
        "ws_member" => "editor",
        "ws_viewer" => "viewer",
        _ => "viewer",
    }
}

/// Validate user status value.
fn validate_status(status: &str) -> ConsoleResult<()> {
    match status {
        "active" | "inactive" => Ok(()),
        _ => Err(ConsoleError::validation_error(format!(
            "invalid status '{}': must be 'active' or 'inactive'",
            status
        ))),
    }
}

/// Validate email format (basic RFC-5321 check).
fn validate_email(email: &str) -> ConsoleResult<()> {
    let parts: Vec<&str> = email.split('@').collect();
    if parts.len() != 2
        || parts[0].is_empty()
        || parts[1].is_empty()
        || !parts[1].contains('.')
        || parts[1].starts_with('.')
        || parts[1].ends_with('.')
    {
        return Err(ConsoleError::validation_error(format!(
            "invalid email address: {}",
            email
        )));
    }
    Ok(())
}

impl UserMgmtService {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Verify the calling user is an admin or owner in the workspace.
    /// Queries the database rather than relying on JWT claims.
    pub async fn require_workspace_admin(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> ConsoleResult<()> {
        let member = self
            .store
            .get_workspace_member(workspace_id, user_id)
            .await
            .map_err(super::map_storage_error)?;

        match member {
            Some(m) if m.role_id == "ws_admin" || m.role_id == "ws_owner" => Ok(()),
            Some(_) => Err(ConsoleError::forbidden(
                "admin or owner role required for this operation",
            )),
            None => Err(ConsoleError::forbidden("not a member of this workspace")),
        }
    }

    /// Verify the calling user is a member of the workspace (any role).
    pub async fn require_workspace_member(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> ConsoleResult<()> {
        let member = self
            .store
            .get_workspace_member(workspace_id, user_id)
            .await
            .map_err(super::map_storage_error)?;

        match member {
            Some(_) => Ok(()),
            None => Err(ConsoleError::forbidden("not a member of this workspace")),
        }
    }

    /// List workspace members with pagination and search.
    pub async fn list_members(
        &self,
        workspace_id: &str,
        search: Option<&str>,
        role_filter: Option<&str>,
        status_filter: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> ConsoleResult<(Vec<MemberInfo>, i64)> {
        // Convert display role name to role_id for DB filter
        let role_id_filter = match role_filter {
            Some(r) => Some(role_name_to_id(r)?),
            None => None,
        };

        let (members, total) = self
            .store
            .list_workspace_members(
                workspace_id,
                search,
                role_id_filter,
                status_filter,
                page,
                per_page,
            )
            .await
            .map_err(super::map_storage_error)?;

        let infos = members
            .into_iter()
            .map(|m| MemberInfo {
                id: m.user_id.clone(),
                email: m.email,
                name: m.display_name,
                role: role_id_to_name(&m.role_id).to_string(),
                status: m.status,
                avatar_url: m.avatar_url,
                last_login_at: m.last_login_at,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect();

        Ok((infos, total))
    }

    /// Invite a user to the workspace.
    pub async fn invite_user(
        &self,
        workspace_id: &str,
        inviter_id: &str,
        email: &str,
        role: &str,
    ) -> ConsoleResult<InviteInfo> {
        validate_email(email)?;
        let role_id = role_name_to_id(role)?;
        let token = Uuid::new_v4().to_string();
        let expires_at = Utc::now() + Duration::days(INVITATION_EXPIRY_DAYS);

        let invitation = self
            .store
            .create_workspace_invitation(
                workspace_id,
                inviter_id,
                email,
                role_id,
                &token,
                expires_at,
            )
            .await
            .map_err(super::map_storage_error)?;

        Ok(InviteInfo {
            id: invitation.id,
            email: invitation.invitee_email,
        })
    }

    /// Update a user's role in the workspace.
    pub async fn update_role(
        &self,
        workspace_id: &str,
        user_id: &str,
        role: &str,
    ) -> ConsoleResult<()> {
        let role_id = role_name_to_id(role)?;
        self.store
            .update_workspace_member_role(workspace_id, user_id, role_id)
            .await
            .map_err(super::map_storage_error)?;
        Ok(())
    }

    /// Update a user's status within a workspace context.
    pub async fn update_status(
        &self,
        workspace_id: &str,
        user_id: &str,
        status: &str,
    ) -> ConsoleResult<()> {
        validate_status(status)?;

        // Verify target user is a member of this workspace
        let member = self
            .store
            .get_workspace_member(workspace_id, user_id)
            .await
            .map_err(super::map_storage_error)?;

        if member.is_none() {
            return Err(ConsoleError::not_found("workspace member"));
        }

        self.store
            .update_workspace_member_status(user_id, status)
            .await
            .map_err(super::map_storage_error)?;
        Ok(())
    }
}

/// Member information for API responses.
#[derive(Debug, Clone)]
pub struct MemberInfo {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub role: String,
    pub status: String,
    pub avatar_url: Option<String>,
    pub last_login_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// Invitation information for API responses.
#[derive(Debug, Clone)]
pub struct InviteInfo {
    pub id: String,
    pub email: String,
}
