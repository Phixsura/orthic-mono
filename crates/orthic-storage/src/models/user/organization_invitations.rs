//! OrganizationInvitation entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// OrganizationInvitation entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct OrganizationInvitation {
    pub id: String,
    pub organization_id: String,
    pub code: String,
    pub role: String,
    pub email: Option<String>,
    pub max_uses: Option<i32>,
    pub use_count: i32,
    pub created_by: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// OrganizationInvitation changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrganizationInvitationChangeset {
    pub organization_id: Option<String>,
    pub code: Option<String>,
    pub role: Option<String>,
    pub email: Option<Option<String>>,
    pub max_uses: Option<Option<i32>>,
    pub use_count: Option<i32>,
    pub created_by: Option<String>,
    pub expires_at: Option<Option<DateTime<Utc>>>,
}

impl OrganizationInvitationChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn code(mut self, v: impl Into<String>) -> Self {
        self.code = Some(v.into());
        self
    }

    pub fn role(mut self, v: impl Into<String>) -> Self {
        self.role = Some(v.into());
        self
    }

    pub fn email(mut self, v: Option<String>) -> Self {
        self.email = Some(v);
        self
    }

    pub fn max_uses(mut self, v: Option<i32>) -> Self {
        self.max_uses = Some(v);
        self
    }

    pub fn use_count(mut self, v: i32) -> Self {
        self.use_count = Some(v);
        self
    }

    pub fn created_by(mut self, v: impl Into<String>) -> Self {
        self.created_by = Some(v.into());
        self
    }

    pub fn expires_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.expires_at = Some(v);
        self
    }

}

