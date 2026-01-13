//! Workspace invitation entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Workspace invitation entity.
///
/// Tracks pending invitations to workspaces.
/// Requires explicit confirmation from invitee.
///
/// status:
/// - "pending": Invitation sent, waiting for response
/// - "accepted": Invitee accepted the invitation
/// - "rejected": Invitee rejected the invitation
/// - "expired": Invitation expired without response
/// - "cancelled": Inviter cancelled the invitation
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WorkspaceInvitation {
    pub id: String,
    pub workspace_id: String,
    pub inviter_id: String,
    pub invitee_email: String,
    pub invitee_user_id: Option<String>,
    pub role_id: String,
    pub status: String,
    pub message: Option<String>,
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub responded_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Workspace invitation changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceInvitationChangeset {
    pub workspace_id: Option<String>,
    pub inviter_id: Option<String>,
    pub invitee_email: Option<String>,
    pub invitee_user_id: Option<Option<String>>,
    pub role_id: Option<String>,
    pub status: Option<String>,
    pub message: Option<Option<String>>,
    pub token: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub responded_at: Option<Option<DateTime<Utc>>>,
}

impl WorkspaceInvitationChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn inviter_id(mut self, v: impl Into<String>) -> Self {
        self.inviter_id = Some(v.into());
        self
    }

    pub fn invitee_email(mut self, v: impl Into<String>) -> Self {
        self.invitee_email = Some(v.into());
        self
    }

    pub fn invitee_user_id(mut self, v: Option<String>) -> Self {
        self.invitee_user_id = Some(v);
        self
    }

    pub fn role_id(mut self, v: impl Into<String>) -> Self {
        self.role_id = Some(v.into());
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn message(mut self, v: Option<String>) -> Self {
        self.message = Some(v);
        self
    }

    pub fn token(mut self, v: impl Into<String>) -> Self {
        self.token = Some(v.into());
        self
    }

    pub fn expires_at(mut self, v: DateTime<Utc>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn responded_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.responded_at = Some(v);
        self
    }
}
