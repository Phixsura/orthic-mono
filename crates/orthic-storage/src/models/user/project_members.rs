//! ProjectMember entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ProjectMember entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ProjectMember {
    pub id: String,
    pub project_id: String,
    pub user_id: String,
    pub role: String,
    pub invited_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// ProjectMember changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectMemberChangeset {
    pub project_id: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<String>,
    pub invited_by: Option<Option<String>>,
}

impl ProjectMemberChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn project_id(mut self, v: impl Into<String>) -> Self {
        self.project_id = Some(v.into());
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

    pub fn invited_by(mut self, v: Option<String>) -> Self {
        self.invited_by = Some(v);
        self
    }

}

