//! WorkspaceMember entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// WorkspaceMember entity - user membership in a workspace with role assignment.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WorkspaceMember {
    pub id: String,
    pub workspace_id: String,
    pub user_id: String,
    pub role_id: String,
    pub team_id: Option<String>,
    pub invited_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// WorkspaceMember changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceMemberChangeset {
    pub workspace_id: Option<String>,
    pub user_id: Option<String>,
    pub role_id: Option<String>,
    pub team_id: Option<Option<String>>,
    pub invited_by: Option<Option<String>>,
}

impl WorkspaceMemberChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn role_id(mut self, v: impl Into<String>) -> Self {
        self.role_id = Some(v.into());
        self
    }

    pub fn team_id(mut self, v: Option<String>) -> Self {
        self.team_id = Some(v);
        self
    }

    pub fn invited_by(mut self, v: Option<String>) -> Self {
        self.invited_by = Some(v);
        self
    }
}

/// Workspace member with joined user info for list queries.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WorkspaceMemberWithUser {
    pub id: String,
    pub workspace_id: String,
    pub user_id: String,
    pub role_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Joined from users table
    pub email: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status: String,
    pub last_login_at: Option<DateTime<Utc>>,
}
