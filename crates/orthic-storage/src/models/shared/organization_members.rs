//! OrganizationMember entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// OrganizationMember entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct OrganizationMember {
    pub id: String,
    pub organization_id: String,
    pub user_id: String,
    pub role_id: String,
    pub invited_by: Option<String>,
    pub joined_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// OrganizationMember changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrganizationMemberChangeset {
    pub organization_id: Option<String>,
    pub user_id: Option<String>,
    pub role_id: Option<String>,
    pub invited_by: Option<Option<String>>,
    pub joined_at: Option<DateTime<Utc>>,
}

impl OrganizationMemberChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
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

    pub fn invited_by(mut self, v: Option<String>) -> Self {
        self.invited_by = Some(v);
        self
    }

    pub fn joined_at(mut self, v: DateTime<Utc>) -> Self {
        self.joined_at = Some(v);
        self
    }
}
