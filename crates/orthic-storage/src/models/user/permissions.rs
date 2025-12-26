//! Permission entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Permission entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Permission {
    pub id: String,
    pub resource_type: String,
    pub action: String,
    pub name: String,
    pub display_name: Option<String>,
    pub category: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Permission changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PermissionChangeset {
    pub resource_type: Option<String>,
    pub action: Option<String>,
    pub name: Option<String>,
    pub display_name: Option<Option<String>>,
    pub category: Option<Option<String>>,
}

impl PermissionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn resource_type(mut self, v: impl Into<String>) -> Self {
        self.resource_type = Some(v.into());
        self
    }

    pub fn action(mut self, v: impl Into<String>) -> Self {
        self.action = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn display_name(mut self, v: Option<String>) -> Self {
        self.display_name = Some(v);
        self
    }

    pub fn category(mut self, v: Option<String>) -> Self {
        self.category = Some(v);
        self
    }

}

