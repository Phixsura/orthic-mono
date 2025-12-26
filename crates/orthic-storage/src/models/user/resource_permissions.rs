//! ResourcePermission entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ResourcePermission entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ResourcePermission {
    pub id: String,
    pub user_id: String,
    pub resource_type: String,
    pub resource_id: String,
    pub action: String,
    pub granted_by: Option<String>,
    pub valid_until: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// ResourcePermission changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResourcePermissionChangeset {
    pub user_id: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<String>,
    pub action: Option<String>,
    pub granted_by: Option<Option<String>>,
    pub valid_until: Option<Option<DateTime<Utc>>>,
}

impl ResourcePermissionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn resource_type(mut self, v: impl Into<String>) -> Self {
        self.resource_type = Some(v.into());
        self
    }

    pub fn resource_id(mut self, v: impl Into<String>) -> Self {
        self.resource_id = Some(v.into());
        self
    }

    pub fn action(mut self, v: impl Into<String>) -> Self {
        self.action = Some(v.into());
        self
    }

    pub fn granted_by(mut self, v: Option<String>) -> Self {
        self.granted_by = Some(v);
        self
    }

    pub fn valid_until(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.valid_until = Some(v);
        self
    }

}

