//! PlaygroundSession entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Playground session entity — user's playground conversation session.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PlaygroundSession {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub route_name: Option<String>,
    pub messages: serde_json::Value,
    pub settings: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Summary view for list endpoints (excludes messages for performance).
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PlaygroundSessionSummary {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub route_name: Option<String>,
    pub message_count: i64,
    pub settings: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaygroundSessionChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub route_name: Option<Option<String>>,
    pub messages: Option<serde_json::Value>,
    pub settings: Option<Option<serde_json::Value>>,
}

impl PlaygroundSessionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn route_name(mut self, v: Option<String>) -> Self {
        self.route_name = Some(v);
        self
    }

    pub fn messages(mut self, v: serde_json::Value) -> Self {
        self.messages = Some(v);
        self
    }

    pub fn settings(mut self, v: Option<serde_json::Value>) -> Self {
        self.settings = Some(v);
        self
    }
}
