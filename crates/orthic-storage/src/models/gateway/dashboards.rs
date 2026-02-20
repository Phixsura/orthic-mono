//! Dashboard Projects and Custom Dashboards entities and changesets.
//!
//! Dashboard projects are folders for organizing custom dashboards.
//! Custom dashboards store the full dashboard content as JSONB for flexibility
//! and Grafana JSON compatibility.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

// ============================================================
// Dashboard Project Entity (Folders)
// ============================================================

/// Dashboard project entity - folder for organizing dashboards.
///
/// Projects are top-level folders that contain dashboards.
/// Single-level hierarchy: Project -> Dashboards (no nested folders)
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct DashboardProject {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Dashboard project changeset for create/update operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DashboardProjectChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub creator_id: Option<String>,
}

impl DashboardProjectChangeset {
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

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }
}

// ============================================================
// Custom Dashboard Entity
// ============================================================

/// Custom dashboard entity - stores dashboard content as JSONB.
///
/// The content field contains the full dashboard configuration:
/// - time: Time range settings (preset, from, to, refreshInterval)
/// - elements: Unified array of dashboard elements (rows and panels)
/// - variables: Array of template variables
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CustomDashboard {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    /// Optional project folder (NULL = standalone dashboard)
    pub project_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    /// Tags for filtering and categorization
    pub tags: Option<Vec<String>>,
    /// Full dashboard content as JSONB
    pub content: serde_json::Value,
    /// Version number for optimistic locking
    pub version: i32,
    pub creator_id: String,
    pub updated_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Custom dashboard changeset for create/update operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomDashboardChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub project_id: Option<Option<String>>,
    pub title: Option<String>,
    pub description: Option<Option<String>>,
    pub tags: Option<Option<Vec<String>>>,
    pub content: Option<serde_json::Value>,
    pub version: Option<i32>,
    pub creator_id: Option<String>,
    pub updated_by: Option<Option<String>>,
}

impl CustomDashboardChangeset {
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

    pub fn project_id(mut self, v: Option<String>) -> Self {
        self.project_id = Some(v);
        self
    }

    pub fn title(mut self, v: impl Into<String>) -> Self {
        self.title = Some(v.into());
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn tags(mut self, v: Option<Vec<String>>) -> Self {
        self.tags = Some(v);
        self
    }

    pub fn content(mut self, v: serde_json::Value) -> Self {
        self.content = Some(v);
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

    pub fn updated_by(mut self, v: Option<String>) -> Self {
        self.updated_by = Some(v);
        self
    }
}

// ============================================================
// Dashboard Content Types
// ============================================================

/// Dashboard content structure stored in JSONB.
///
/// This mirrors the frontend TypeScript types for compatibility.
/// Uses Grafana-style unified elements array.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DashboardContent {
    /// Time range settings
    #[serde(default)]
    pub time: DashboardTimeSettings,
    /// Unified array of dashboard elements (rows and panels)
    #[serde(default)]
    pub elements: Vec<serde_json::Value>,
    /// Array of template variables
    #[serde(default)]
    pub variables: Vec<serde_json::Value>,
}


impl DashboardContent {
    /// Convert to serde_json::Value for storage.
    pub fn to_value(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// Parse from serde_json::Value.
    pub fn from_value(value: &serde_json::Value) -> Result<Self, serde_json::Error> {
        serde_json::from_value(value.clone())
    }
}

/// Dashboard time range settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardTimeSettings {
    /// Preset time range: "15m", "1h", "6h", "24h", "7d", "30d", "custom"
    #[serde(default = "default_preset")]
    pub preset: String,
    /// Custom start time (ISO 8601)
    pub from: Option<String>,
    /// Custom end time (ISO 8601)
    pub to: Option<String>,
    /// Auto-refresh interval in seconds (0 = off)
    #[serde(default = "default_refresh_interval")]
    pub refresh_interval: i32,
}

fn default_preset() -> String {
    "1h".to_string()
}

fn default_refresh_interval() -> i32 {
    30
}

impl Default for DashboardTimeSettings {
    fn default() -> Self {
        Self {
            preset: default_preset(),
            from: None,
            to: None,
            refresh_interval: default_refresh_interval(),
        }
    }
}

// ============================================================
// Dashboard Version History
// ============================================================

/// Dashboard version entity for version history and rollback.
///
/// Each time a dashboard is saved, a version record is created to enable
/// rollback and audit trail capabilities.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct DashboardVersion {
    pub id: String,
    pub dashboard_id: String,
    /// Version number (matches the dashboard version at save time)
    pub version: i32,
    /// Full dashboard content snapshot at this version
    pub content: serde_json::Value,
    /// Optional commit message describing changes
    pub message: Option<String>,
    /// User who created this version
    pub created_by: String,
    pub created_at: DateTime<Utc>,
}

/// Dashboard version changeset for create operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DashboardVersionChangeset {
    pub dashboard_id: Option<String>,
    pub version: Option<i32>,
    pub content: Option<serde_json::Value>,
    pub message: Option<Option<String>>,
    pub created_by: Option<String>,
}

impl DashboardVersionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dashboard_id(mut self, v: impl Into<String>) -> Self {
        self.dashboard_id = Some(v.into());
        self
    }

    pub fn version(mut self, v: i32) -> Self {
        self.version = Some(v);
        self
    }

    pub fn content(mut self, v: serde_json::Value) -> Self {
        self.content = Some(v);
        self
    }

    pub fn message(mut self, v: Option<String>) -> Self {
        self.message = Some(v);
        self
    }

    pub fn created_by(mut self, v: impl Into<String>) -> Self {
        self.created_by = Some(v.into());
        self
    }
}

/// Version list item for API responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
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
        Self {
            id: v.id,
            dashboard_id: v.dashboard_id,
            version: v.version,
            message: v.message,
            created_by: v.created_by,
            created_at: v.created_at,
        }
    }
}

// ============================================================
// Dashboard List Item (for listing endpoints)
// ============================================================

/// Lightweight dashboard item for list responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardListItem {
    pub id: String,
    pub workspace_id: String,
    pub project_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CustomDashboard> for DashboardListItem {
    fn from(d: CustomDashboard) -> Self {
        Self {
            id: d.id,
            workspace_id: d.workspace_id,
            project_id: d.project_id,
            title: d.title,
            description: d.description,
            tags: d.tags,
            version: d.version,
            created_at: d.created_at,
            updated_at: d.updated_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dashboard_project_changeset_builder() {
        let changeset = DashboardProjectChangeset::new()
            .workspace_id("ws_123")
            .organization_id("org_456")
            .name("Production Monitoring")
            .description(Some("Dashboards for production services".to_string()));

        assert_eq!(changeset.workspace_id, Some("ws_123".to_string()));
        assert_eq!(changeset.organization_id, Some("org_456".to_string()));
        assert_eq!(changeset.name, Some("Production Monitoring".to_string()));
        assert!(changeset.description.is_some());
    }

    #[test]
    fn test_custom_dashboard_changeset_builder() {
        let content = serde_json::json!({
            "time": { "preset": "1h", "refresh_interval": 30 },
            "elements": [],
            "variables": []
        });

        let changeset = CustomDashboardChangeset::new()
            .workspace_id("ws_123")
            .organization_id("org_456")
            .project_id(Some("dp_789".to_string()))
            .title("API Overview")
            .tags(Some(vec!["api".to_string(), "production".to_string()]))
            .content(content.clone())
            .version(1);

        assert_eq!(changeset.workspace_id, Some("ws_123".to_string()));
        assert_eq!(changeset.project_id, Some(Some("dp_789".to_string())));
        assert_eq!(changeset.title, Some("API Overview".to_string()));
        assert_eq!(changeset.version, Some(1));
    }

    #[test]
    fn test_dashboard_content_default() {
        let content = DashboardContent::default();
        assert_eq!(content.time.preset, "1h");
        assert_eq!(content.time.refresh_interval, 30);
        assert!(content.elements.is_empty());
        assert!(content.variables.is_empty());
    }

    #[test]
    fn test_dashboard_content_serialization() {
        let content = DashboardContent {
            time: DashboardTimeSettings {
                preset: "24h".to_string(),
                from: None,
                to: None,
                refresh_interval: 60,
            },
            elements: vec![serde_json::json!({
                "type": "panel",
                "id": "panel-1",
                "data": {
                    "id": "panel-1",
                    "title": "Request Rate",
                    "type": "timeseries"
                }
            })],
            variables: Vec::new(),
        };

        let value = content.to_value();
        let parsed = DashboardContent::from_value(&value).unwrap();

        assert_eq!(parsed.time.preset, "24h");
        assert_eq!(parsed.time.refresh_interval, 60);
        assert_eq!(parsed.elements.len(), 1);
    }
}
