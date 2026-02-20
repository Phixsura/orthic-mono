//! Workspace entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Workspace entity - resource isolation unit within an organization.
///
/// workspace_type:
/// - "personal": Private workspace, no other members allowed
/// - "team": Collaborative workspace, can invite members
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub workspace_type: String,
    pub environment: String,
    pub is_default: bool,
    pub settings: Option<serde_json::Value>,
    pub max_routes: Option<i32>,
    pub max_api_keys: Option<i32>,
    pub max_providers: Option<i32>,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Workspace changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceChangeset {
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<Option<String>>,
    pub workspace_type: Option<String>,
    pub environment: Option<String>,
    pub is_default: Option<bool>,
    pub settings: Option<Option<serde_json::Value>>,
    pub max_routes: Option<Option<i32>>,
    pub max_api_keys: Option<Option<i32>>,
    pub max_providers: Option<Option<i32>>,
    pub creator_id: Option<String>,
    pub deleted_at: Option<Option<DateTime<Utc>>>,
}

impl WorkspaceChangeset {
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

    pub fn slug(mut self, v: impl Into<String>) -> Self {
        self.slug = Some(v.into());
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn workspace_type(mut self, v: impl Into<String>) -> Self {
        self.workspace_type = Some(v.into());
        self
    }

    pub fn environment(mut self, v: impl Into<String>) -> Self {
        self.environment = Some(v.into());
        self
    }

    pub fn is_default(mut self, v: bool) -> Self {
        self.is_default = Some(v);
        self
    }

    pub fn settings(mut self, v: Option<serde_json::Value>) -> Self {
        self.settings = Some(v);
        self
    }

    pub fn max_routes(mut self, v: Option<i32>) -> Self {
        self.max_routes = Some(v);
        self
    }

    pub fn max_api_keys(mut self, v: Option<i32>) -> Self {
        self.max_api_keys = Some(v);
        self
    }

    pub fn max_providers(mut self, v: Option<i32>) -> Self {
        self.max_providers = Some(v);
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }

    pub fn deleted_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.deleted_at = Some(v);
        self
    }
}
