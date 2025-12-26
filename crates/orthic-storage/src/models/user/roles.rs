//! Role entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Role entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Role {
    pub id: String,
    pub organization_id: Option<String>,
    pub name: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub role_type: String,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Role changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoleChangeset {
    pub organization_id: Option<Option<String>>,
    pub name: Option<String>,
    pub display_name: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub role_type: Option<String>,
    pub is_enabled: Option<bool>,
}

impl RoleChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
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

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn role_type(mut self, v: impl Into<String>) -> Self {
        self.role_type = Some(v.into());
        self
    }

    pub fn is_enabled(mut self, v: bool) -> Self {
        self.is_enabled = Some(v);
        self
    }

}

