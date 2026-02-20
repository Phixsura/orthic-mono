//! Workspace storage operations.

use crate::id::{gen_id, IdPrefix};
use crate::models::{Workspace, WorkspaceChangeset, WorkspaceMember, WorkspaceMemberChangeset};
use crate::{DbPool, StorageError};

/// Storage operations for workspaces and workspace members.
#[derive(Clone)]
pub struct WorkspaceStore {
    pool: DbPool,
}

impl WorkspaceStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Get a reference to the database pool.
    pub fn pool(&self) -> &DbPool {
        &self.pool
    }

    // ========================================================
    // Workspace operations
    // ========================================================

    /// List workspaces for an organization.
    pub async fn list_workspaces(&self, org_id: &str) -> Result<Vec<Workspace>, StorageError> {
        sqlx::query_as::<_, Workspace>(
            r#"
            SELECT id, organization_id, name, slug, description, workspace_type, environment,
                   is_default, settings, max_routes, max_api_keys, max_providers,
                   creator_id, created_at, updated_at, deleted_at
            FROM workspaces
            WHERE organization_id = $1 AND deleted_at IS NULL
            ORDER BY is_default DESC, name
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get a workspace by ID.
    pub async fn get_workspace(&self, id: &str) -> Result<Workspace, StorageError> {
        sqlx::query_as::<_, Workspace>(
            r#"
            SELECT id, organization_id, name, slug, description, workspace_type, environment,
                   is_default, settings, max_routes, max_api_keys, max_providers,
                   creator_id, created_at, updated_at, deleted_at
            FROM workspaces
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("workspace: {id}")))
    }

    /// Get a workspace by slug within an organization.
    pub async fn get_workspace_by_slug(
        &self,
        org_id: &str,
        slug: &str,
    ) -> Result<Workspace, StorageError> {
        sqlx::query_as::<_, Workspace>(
            r#"
            SELECT id, organization_id, name, slug, description, workspace_type, environment,
                   is_default, settings, max_routes, max_api_keys, max_providers,
                   creator_id, created_at, updated_at, deleted_at
            FROM workspaces
            WHERE organization_id = $1 AND slug = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(org_id)
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("workspace slug: {slug}")))
    }

    /// Create a new workspace.
    pub async fn create_workspace(&self, w: WorkspaceChangeset) -> Result<Workspace, StorageError> {
        let id = gen_id(IdPrefix::Workspace);
        sqlx::query_as::<_, Workspace>(
            r#"
            INSERT INTO workspaces
                (id, organization_id, name, slug, description, workspace_type, environment,
                 is_default, settings, max_routes, max_api_keys, max_providers, creator_id)
            VALUES ($1, $2, $3, $4, $5, COALESCE($6, 'team'), COALESCE($7, 'development'),
                    COALESCE($8, false), $9, $10, $11, $12, $13)
            RETURNING id, organization_id, name, slug, description, workspace_type, environment,
                      is_default, settings, max_routes, max_api_keys, max_providers,
                      creator_id, created_at, updated_at, deleted_at
            "#,
        )
        .bind(&id)
        .bind(&w.organization_id)
        .bind(&w.name)
        .bind(&w.slug)
        .bind(&w.description)
        .bind(&w.workspace_type)
        .bind(&w.environment)
        .bind(w.is_default)
        .bind(&w.settings)
        .bind(w.max_routes)
        .bind(w.max_api_keys)
        .bind(w.max_providers)
        .bind(&w.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a workspace.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_workspace(
        &self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        environment: Option<&str>,
        settings: Option<serde_json::Value>,
        max_routes: Option<i32>,
        max_api_keys: Option<i32>,
        max_providers: Option<i32>,
    ) -> Result<Workspace, StorageError> {
        sqlx::query_as::<_, Workspace>(
            r#"
            UPDATE workspaces
            SET name = COALESCE($2, name),
                description = COALESCE($3, description),
                environment = COALESCE($4, environment),
                settings = COALESCE($5, settings),
                max_routes = COALESCE($6, max_routes),
                max_api_keys = COALESCE($7, max_api_keys),
                max_providers = COALESCE($8, max_providers),
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            RETURNING id, organization_id, name, slug, description, workspace_type, environment,
                      is_default, settings, max_routes, max_api_keys, max_providers,
                      creator_id, created_at, updated_at, deleted_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(description)
        .bind(environment)
        .bind(settings)
        .bind(max_routes)
        .bind(max_api_keys)
        .bind(max_providers)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("workspace: {id}")))
    }

    /// Soft delete a workspace.
    pub async fn delete_workspace(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query(
            r#"
            UPDATE workspaces
            SET deleted_at = NOW(), updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("workspace: {id}")));
        }
        Ok(())
    }

    /// Get the default workspace for an organization.
    pub async fn get_default_workspace(
        &self,
        org_id: &str,
        creator_id: &str,
    ) -> Result<Option<Workspace>, StorageError> {
        sqlx::query_as::<_, Workspace>(
            r#"
            SELECT id, organization_id, name, slug, description, workspace_type, environment,
                   is_default, settings, max_routes, max_api_keys, max_providers,
                   creator_id, created_at, updated_at, deleted_at
            FROM workspaces
            WHERE organization_id = $1 AND creator_id = $2 AND is_default = true AND deleted_at IS NULL
            "#,
        )
        .bind(org_id)
            .bind(creator_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    // ========================================================
    // Workspace Member operations
    // ========================================================

    /// List members of a workspace.
    pub async fn list_workspace_members(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<WorkspaceMember>, StorageError> {
        sqlx::query_as::<_, WorkspaceMember>(
            r#"
            SELECT id, workspace_id, user_id, role_id, team_id, invited_by,
                   created_at, updated_at
            FROM workspace_members
            WHERE workspace_id = $1
            ORDER BY created_at
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get a workspace member.
    pub async fn get_workspace_member(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<WorkspaceMember, StorageError> {
        sqlx::query_as::<_, WorkspaceMember>(
            r#"
            SELECT id, workspace_id, user_id, role_id, team_id, invited_by,
                   created_at, updated_at
            FROM workspace_members
            WHERE workspace_id = $1 AND user_id = $2
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!("member: {user_id} in workspace: {workspace_id}"))
        })
    }

    /// Add a member to a workspace.
    pub async fn add_workspace_member(
        &self,
        m: WorkspaceMemberChangeset,
    ) -> Result<WorkspaceMember, StorageError> {
        let id = gen_id(IdPrefix::WorkspaceMember);
        sqlx::query_as::<_, WorkspaceMember>(
            r#"
            INSERT INTO workspace_members (id, workspace_id, user_id, role_id, team_id, invited_by)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, workspace_id, user_id, role_id, team_id, invited_by,
                      created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&m.workspace_id)
        .bind(&m.user_id)
        .bind(&m.role_id)
        .bind(&m.team_id)
        .bind(&m.invited_by)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a workspace member's role.
    pub async fn update_workspace_member_role(
        &self,
        workspace_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<WorkspaceMember, StorageError> {
        sqlx::query_as::<_, WorkspaceMember>(
            r#"
            UPDATE workspace_members
            SET role_id = $3, updated_at = NOW()
            WHERE workspace_id = $1 AND user_id = $2
            RETURNING id, workspace_id, user_id, role_id, team_id, invited_by,
                      created_at, updated_at
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .bind(role_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!("member: {user_id} in workspace: {workspace_id}"))
        })
    }

    /// Remove a member from a workspace.
    pub async fn remove_workspace_member(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<(), StorageError> {
        let result =
            sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
                .bind(workspace_id)
                .bind(user_id)
                .execute(&self.pool)
                .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!(
                "member: {user_id} in workspace: {workspace_id}"
            )));
        }
        Ok(())
    }

    /// Get all workspaces a user is a member of in an organization.
    pub async fn get_user_workspaces(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Vec<Workspace>, StorageError> {
        sqlx::query_as::<_, Workspace>(
            r#"
            SELECT w.id, w.organization_id, w.name, w.slug, w.description, w.workspace_type, w.environment,
                   w.is_default, w.settings, w.max_routes, w.max_api_keys, w.max_providers,
                   w.creator_id, w.created_at, w.updated_at, w.deleted_at
            FROM workspaces w
            INNER JOIN workspace_members wm ON w.id = wm.workspace_id
            WHERE w.organization_id = $1 AND wm.user_id = $2 AND w.deleted_at IS NULL
            ORDER BY w.is_default DESC, w.name
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Check if a user has access to a workspace.
    pub async fn has_access(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<bool, StorageError> {
        let row: Option<(i32,)> = sqlx::query_as(
            r#"
            SELECT 1 as has_access
            FROM workspace_members
            WHERE workspace_id = $1 AND user_id = $2
            LIMIT 1
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    /// Get user's role_id in a workspace.
    pub async fn get_user_role(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, StorageError> {
        let member = self.get_workspace_member(workspace_id, user_id).await;
        match member {
            Ok(m) => Ok(Some(m.role_id)),
            Err(StorageError::NotFound(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    // ========================================================
    // Workspace Invitation operations
    // ========================================================

    /// Create a workspace invitation.
    pub async fn create_invitation(
        &self,
        workspace_id: &str,
        inviter_id: &str,
        invitee_email: &str,
        role_id: &str,
        message: Option<&str>,
        expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::models::WorkspaceInvitation, StorageError> {
        use crate::id::{gen_id, IdPrefix};

        let id = gen_id(IdPrefix::WorkspaceInvitation);
        let token = nanoid::nanoid!(64);

        sqlx::query_as::<_, crate::models::WorkspaceInvitation>(
            r#"
            INSERT INTO workspace_invitations
                (id, workspace_id, inviter_id, invitee_email, role_id, message, token, expires_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, workspace_id, inviter_id, invitee_email, invitee_user_id, role_id,
                      status, message, token, expires_at, responded_at, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .bind(inviter_id)
        .bind(invitee_email)
        .bind(role_id)
        .bind(message)
        .bind(&token)
        .bind(expires_at)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get an invitation by ID.
    pub async fn get_invitation(
        &self,
        id: &str,
    ) -> Result<crate::models::WorkspaceInvitation, StorageError> {
        sqlx::query_as::<_, crate::models::WorkspaceInvitation>(
            r#"
            SELECT id, workspace_id, inviter_id, invitee_email, invitee_user_id, role_id,
                   status, message, token, expires_at, responded_at, created_at, updated_at
            FROM workspace_invitations
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("invitation: {id}")))
    }

    /// Get an invitation by token.
    pub async fn get_invitation_by_token(
        &self,
        token: &str,
    ) -> Result<crate::models::WorkspaceInvitation, StorageError> {
        sqlx::query_as::<_, crate::models::WorkspaceInvitation>(
            r#"
            SELECT id, workspace_id, inviter_id, invitee_email, invitee_user_id, role_id,
                   status, message, token, expires_at, responded_at, created_at, updated_at
            FROM workspace_invitations
            WHERE token = $1
            "#,
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound("invitation not found".to_string()))
    }

    /// List invitations for a workspace.
    pub async fn list_workspace_invitations(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<crate::models::WorkspaceInvitation>, StorageError> {
        sqlx::query_as::<_, crate::models::WorkspaceInvitation>(
            r#"
            SELECT id, workspace_id, inviter_id, invitee_email, invitee_user_id, role_id,
                   status, message, token, expires_at, responded_at, created_at, updated_at
            FROM workspace_invitations
            WHERE workspace_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List pending invitations for a user by email.
    pub async fn list_pending_invitations_for_email(
        &self,
        email: &str,
    ) -> Result<Vec<crate::models::WorkspaceInvitation>, StorageError> {
        sqlx::query_as::<_, crate::models::WorkspaceInvitation>(
            r#"
            SELECT id, workspace_id, inviter_id, invitee_email, invitee_user_id, role_id,
                   status, message, token, expires_at, responded_at, created_at, updated_at
            FROM workspace_invitations
            WHERE invitee_email = $1 AND status = 'pending' AND expires_at > NOW()
            ORDER BY created_at DESC
            "#,
        )
        .bind(email)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update invitation status.
    pub async fn update_invitation_status(
        &self,
        id: &str,
        status: &str,
        invitee_user_id: Option<&str>,
    ) -> Result<crate::models::WorkspaceInvitation, StorageError> {
        sqlx::query_as::<_, crate::models::WorkspaceInvitation>(
            r#"
            UPDATE workspace_invitations
            SET status = $2,
                invitee_user_id = COALESCE($3, invitee_user_id),
                responded_at = CASE WHEN $2 IN ('accepted', 'rejected') THEN NOW() ELSE responded_at END,
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, workspace_id, inviter_id, invitee_email, invitee_user_id, role_id,
                      status, message, token, expires_at, responded_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(status)
        .bind(invitee_user_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("invitation: {id}")))
    }

    /// Cancel (revoke) an invitation.
    pub async fn cancel_invitation(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query(
            r#"
            UPDATE workspace_invitations
            SET status = 'cancelled', updated_at = NOW()
            WHERE id = $1 AND status = 'pending'
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("invitation: {id}")));
        }
        Ok(())
    }

    /// Accept an invitation and add user to workspace.
    pub async fn accept_invitation(
        &self,
        invitation_id: &str,
        user_id: &str,
    ) -> Result<WorkspaceMember, StorageError> {
        // Get the invitation first
        let invitation = self.get_invitation(invitation_id).await?;

        // Verify it's still pending and not expired
        if invitation.status != "pending" {
            return Err(StorageError::InvalidOperation(format!(
                "invitation is not pending, current status: {}",
                invitation.status
            )));
        }
        if invitation.expires_at < chrono::Utc::now() {
            // Mark as expired
            let _ = self
                .update_invitation_status(invitation_id, "expired", None)
                .await;
            return Err(StorageError::InvalidOperation(
                "invitation has expired".to_string(),
            ));
        }

        // Update invitation status to accepted
        self.update_invitation_status(invitation_id, "accepted", Some(user_id))
            .await?;

        // Add user to workspace
        let member = self
            .add_workspace_member(WorkspaceMemberChangeset {
                workspace_id: Some(invitation.workspace_id),
                user_id: Some(user_id.to_string()),
                role_id: Some(invitation.role_id),
                team_id: None,
                invited_by: Some(Some(invitation.inviter_id)),
            })
            .await?;

        Ok(member)
    }
}
