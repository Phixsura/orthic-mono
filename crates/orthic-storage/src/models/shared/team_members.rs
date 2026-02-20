//! TeamMember entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// TeamMember entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct TeamMember {
    pub id: String,
    pub team_id: String,
    pub user_id: String,
    /// Team role: team_admin, member
    pub role: String,
    pub created_at: DateTime<Utc>,
}

/// TeamMember changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeamMemberChangeset {
    pub team_id: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<String>,
}

impl TeamMemberChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn team_id(mut self, v: impl Into<String>) -> Self {
        self.team_id = Some(v.into());
        self
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn role(mut self, v: impl Into<String>) -> Self {
        self.role = Some(v.into());
        self
    }
}
