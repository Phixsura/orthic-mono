//! Dashboard DTOs for request/response.

use chrono::{DateTime, Utc};
use orthic_storage::{CustomDashboard, DashboardProject, DashboardVersion};
use serde::{Deserialize, Serialize};

// ============================================================
// Dashboard Project Request DTOs
// ============================================================

/// Request to create a new dashboard project.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateDashboardProjectRequest {
    /// Project name.
    pub name: String,
    /// Project description.
    #[serde(default)]
    pub description: Option<String>,
}

/// Request to update a dashboard project.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateDashboardProjectRequest {
    /// New project name.
    #[serde(default)]
    pub name: Option<String>,
    /// New description.
    #[serde(default)]
    pub description: Option<String>,
}

// ============================================================
// Dashboard Project Response DTOs
// ============================================================

/// Dashboard project response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardProjectResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub workspace_id: String,
    pub organization_id: String,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Number of dashboards in this project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashboard_count: Option<i64>,
}

impl From<DashboardProject> for DashboardProjectResponse {
    fn from(p: DashboardProject) -> Self {
        DashboardProjectResponse {
            id: p.id,
            name: p.name,
            description: p.description,
            workspace_id: p.workspace_id,
            organization_id: p.organization_id,
            creator_id: p.creator_id,
            created_at: p.created_at,
            updated_at: p.updated_at,
            dashboard_count: None,
        }
    }
}

impl DashboardProjectResponse {
    /// Add dashboard count to the response.
    pub fn with_dashboard_count(mut self, count: i64) -> Self {
        self.dashboard_count = Some(count);
        self
    }
}

/// List of dashboard projects response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardProjectListResponse {
    pub projects: Vec<DashboardProjectResponse>,
}

// ============================================================
// Dashboard Request DTOs
// ============================================================

/// Request to create a new dashboard.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateDashboardRequest {
    /// Project ID (optional - NULL for standalone dashboard).
    #[serde(default)]
    pub project_id: Option<String>,
    /// Dashboard title.
    pub title: String,
    /// Dashboard description.
    #[serde(default)]
    pub description: Option<String>,
    /// Tags for filtering and categorization.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Dashboard content (time settings, elements, variables).
    pub content: serde_json::Value,
}

/// Request to update a dashboard.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateDashboardRequest {
    /// New project ID (can move dashboard to different project).
    #[serde(default)]
    pub project_id: Option<String>,
    /// New title.
    #[serde(default)]
    pub title: Option<String>,
    /// New description.
    #[serde(default)]
    pub description: Option<String>,
    /// New tags.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// New content.
    #[serde(default)]
    pub content: Option<serde_json::Value>,
    /// Expected version for optimistic locking (optional).
    #[serde(default)]
    pub expected_version: Option<i32>,
}

/// Request to duplicate a dashboard.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DuplicateDashboardRequest {
    /// New title for the duplicated dashboard.
    pub new_title: String,
    /// Target project ID (optional - uses source project if not specified).
    #[serde(default)]
    pub project_id: Option<String>,
}

/// Request to import a Grafana dashboard.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ImportGrafanaDashboardRequest {
    /// Project ID to import into.
    #[serde(default)]
    pub project_id: Option<String>,
    /// Grafana dashboard JSON.
    pub grafana_json: serde_json::Value,
    /// Override title (optional - uses Grafana dashboard title if not specified).
    #[serde(default)]
    pub title: Option<String>,
}

/// Query parameters for listing dashboards.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListDashboardsParams {
    /// Filter by project ID.
    pub project_id: Option<String>,
    /// Filter by tag.
    pub tag: Option<String>,
    /// Search by title (partial match).
    pub title: Option<String>,
}

// ============================================================
// Dashboard Response DTOs
// ============================================================

/// Dashboard response (full content).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardResponse {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    /// Full dashboard content (time settings, elements, variables).
    pub content: serde_json::Value,
    /// Version for optimistic locking.
    pub version: i32,
    pub creator_id: String,
    pub updated_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CustomDashboard> for DashboardResponse {
    fn from(d: CustomDashboard) -> Self {
        DashboardResponse {
            id: d.id,
            workspace_id: d.workspace_id,
            organization_id: d.organization_id,
            project_id: d.project_id,
            title: d.title,
            description: d.description,
            tags: d.tags,
            content: d.content,
            version: d.version,
            creator_id: d.creator_id,
            updated_by: d.updated_by,
            created_at: d.created_at,
            updated_at: d.updated_at,
        }
    }
}

/// Dashboard summary response (for list view - without full content).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardSummaryResponse {
    pub id: String,
    pub workspace_id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    /// Number of panels in the dashboard.
    pub panel_count: i64,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CustomDashboard> for DashboardSummaryResponse {
    fn from(d: CustomDashboard) -> Self {
        // Count panels in elements array
        let panel_count = d
            .content
            .get("elements")
            .and_then(|e| e.as_array())
            .map(|arr| {
                arr.iter()
                    .filter(|el| el.get("type").and_then(|t| t.as_str()) == Some("panel"))
                    .count() as i64
            })
            .unwrap_or(0);

        DashboardSummaryResponse {
            id: d.id,
            workspace_id: d.workspace_id,
            project_id: d.project_id,
            title: d.title,
            description: d.description,
            tags: d.tags,
            panel_count,
            version: d.version,
            created_at: d.created_at,
            updated_at: d.updated_at,
        }
    }
}

/// List of dashboards response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardListResponse {
    pub dashboards: Vec<DashboardSummaryResponse>,
}

/// Export dashboard response (Grafana JSON format).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ExportDashboardResponse {
    /// Grafana-compatible dashboard JSON.
    pub grafana_json: serde_json::Value,
}

// ============================================================
// Dashboard Version DTOs
// ============================================================

/// Request to create a version snapshot.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateVersionRequest {
    /// Optional commit message describing changes.
    #[serde(default)]
    pub message: Option<String>,
}

/// Request to restore a version.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RestoreVersionRequest {
    /// Version number to restore.
    pub version: i32,
}

/// Query parameters for listing versions.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListVersionsParams {
    /// Maximum number of versions to return (default: 20).
    #[serde(default)]
    pub limit: Option<i32>,
}

/// Dashboard version response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardVersionResponse {
    pub id: String,
    pub dashboard_id: String,
    pub version: i32,
    /// Full content at this version.
    pub content: serde_json::Value,
    /// Commit message.
    pub message: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
}

impl From<DashboardVersion> for DashboardVersionResponse {
    fn from(v: DashboardVersion) -> Self {
        DashboardVersionResponse {
            id: v.id,
            dashboard_id: v.dashboard_id,
            version: v.version,
            content: v.content,
            message: v.message,
            created_by: v.created_by,
            created_at: v.created_at,
        }
    }
}

/// Dashboard version list item (without full content).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardVersionListItem {
    pub id: String,
    pub dashboard_id: String,
    pub version: i32,
    pub message: Option<String>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
}

impl From<DashboardVersion> for DashboardVersionListItem {
    fn from(v: DashboardVersion) -> Self {
        DashboardVersionListItem {
            id: v.id,
            dashboard_id: v.dashboard_id,
            version: v.version,
            message: v.message,
            created_by: v.created_by,
            created_at: v.created_at,
        }
    }
}

/// List of dashboard versions response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct DashboardVersionListResponse {
    pub versions: Vec<DashboardVersionListItem>,
}
