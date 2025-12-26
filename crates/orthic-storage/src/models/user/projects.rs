//! Project entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Project entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub owner_user_id: Option<String>,
    pub is_default: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Project changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectChangeset {
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub owner_user_id: Option<Option<String>>,
    pub is_default: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
    pub deleted_at: Option<Option<DateTime<Utc>>>,
}

impl ProjectChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn owner_user_id(mut self, v: Option<String>) -> Self {
        self.owner_user_id = Some(v);
        self
    }

    pub fn is_default(mut self, v: bool) -> Self {
        self.is_default = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    pub fn deleted_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.deleted_at = Some(v);
        self
    }

}

