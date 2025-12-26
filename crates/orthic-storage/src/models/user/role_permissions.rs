//! RolePermission entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// RolePermission entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RolePermission {
    pub role_id: String,
    pub permission_id: String,
    pub created_at: DateTime<Utc>,
}

/// RolePermission changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RolePermissionChangeset {
    pub role_id: Option<String>,
    pub permission_id: Option<String>,
}

impl RolePermissionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn role_id(mut self, v: impl Into<String>) -> Self {
        self.role_id = Some(v.into());
        self
    }

    pub fn permission_id(mut self, v: impl Into<String>) -> Self {
        self.permission_id = Some(v.into());
        self
    }

}

