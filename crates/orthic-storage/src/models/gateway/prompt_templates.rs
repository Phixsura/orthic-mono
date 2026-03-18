//! Prompt template entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Full prompt template entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PromptTemplate {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub template: String,
    pub mode: String,
    pub variables_schema: Option<serde_json::Value>,
    pub tags: Vec<String>,
    pub is_published: bool,
    pub version: i32,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Summary for list endpoints (same fields, kept separate for future trimming).
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PromptTemplateSummary {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub description: Option<String>,
    pub mode: String,
    pub tags: Vec<String>,
    pub is_published: bool,
    pub version: i32,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Builder for creating/updating prompt templates.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PromptTemplateChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub template: Option<String>,
    pub mode: Option<String>,
    pub variables_schema: Option<Option<serde_json::Value>>,
    pub tags: Option<Vec<String>>,
    pub is_published: Option<bool>,
    pub version: Option<i32>,
    pub creator_id: Option<String>,
}

impl PromptTemplateChangeset {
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

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn template(mut self, v: impl Into<String>) -> Self {
        self.template = Some(v.into());
        self
    }

    pub fn mode(mut self, v: impl Into<String>) -> Self {
        self.mode = Some(v.into());
        self
    }

    pub fn variables_schema(mut self, v: Option<serde_json::Value>) -> Self {
        self.variables_schema = Some(v);
        self
    }

    pub fn tags(mut self, v: Vec<String>) -> Self {
        self.tags = Some(v);
        self
    }

    pub fn is_published(mut self, v: bool) -> Self {
        self.is_published = Some(v);
        self
    }

    pub fn version(mut self, v: i32) -> Self {
        self.version = Some(v);
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }
}
