//! Prompt template DTOs.
//!
//! Request/response types for the prompt template CRUD API.

use chrono::{DateTime, Utc};
use orthic_storage::{PromptTemplate, PromptTemplateSummary};
use serde::{Deserialize, Serialize};

// ============================================================
// Request DTOs
// ============================================================

/// Create a new prompt template.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreatePromptTemplateRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub template: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default)]
    pub variables_schema: Option<serde_json::Value>,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_mode() -> String {
    "prepend".to_string()
}

/// Update an existing prompt template.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdatePromptTemplateRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub variables_schema: Option<serde_json::Value>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub is_published: Option<bool>,
}

/// Query parameters for listing prompt templates.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListPromptTemplatesParams {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub search: Option<String>,
    pub tag: Option<String>,
}

/// Request to render a template with test variables.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TestPromptTemplateRequest {
    pub variables: serde_json::Value,
}

// ============================================================
// Response DTOs
// ============================================================

/// Full prompt template response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct PromptTemplateResponse {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub description: Option<String>,
    pub template: String,
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variables_schema: Option<serde_json::Value>,
    pub tags: Vec<String>,
    pub is_published: bool,
    pub version: i32,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<PromptTemplate> for PromptTemplateResponse {
    fn from(t: PromptTemplate) -> Self {
        Self {
            id: t.id,
            workspace_id: t.workspace_id,
            name: t.name,
            description: t.description,
            template: t.template,
            mode: t.mode,
            variables_schema: t.variables_schema,
            tags: t.tags,
            is_published: t.is_published,
            version: t.version,
            creator_id: t.creator_id,
            created_at: t.created_at,
            updated_at: t.updated_at,
        }
    }
}

/// Summary for list endpoints.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct PromptTemplateSummaryResponse {
    pub id: String,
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

impl From<PromptTemplateSummary> for PromptTemplateSummaryResponse {
    fn from(t: PromptTemplateSummary) -> Self {
        Self {
            id: t.id,
            name: t.name,
            description: t.description,
            mode: t.mode,
            tags: t.tags,
            is_published: t.is_published,
            version: t.version,
            creator_id: t.creator_id,
            created_at: t.created_at,
            updated_at: t.updated_at,
        }
    }
}

/// Paginated list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct PromptTemplateListResponse {
    pub data: Vec<PromptTemplateSummaryResponse>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}

/// Version list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct PromptTemplateVersionListResponse {
    pub versions: Vec<PromptTemplateSummaryResponse>,
}

/// Tags available for filtering.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct PromptTemplateTagsResponse {
    pub tags: Vec<String>,
}

/// Rendered template result.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct TestPromptTemplateResponse {
    pub rendered: String,
}
