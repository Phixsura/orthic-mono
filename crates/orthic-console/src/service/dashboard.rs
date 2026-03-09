//! Dashboard management service.
//!
//! Provides business logic for custom dashboard operations:
//! - Create/update/delete dashboard projects (folders)
//! - Create/update/delete custom dashboards
//! - Import/export Grafana JSON format
//! - Duplicate dashboards

use orthic_storage::{
    CustomDashboard, CustomDashboardChangeset, DashboardProject, DashboardProjectChangeset,
    DashboardVersion, Store,
};
use orthic_telemetry::{debug_, info_, warn_};

use crate::error::{ConsoleError, ConsoleResult};

// ============================================================
// Service Params
// ============================================================

/// Parameters for creating a dashboard project.
#[derive(Debug, Clone)]
pub struct CreateDashboardProjectParams {
    /// Project name.
    pub name: String,
    /// Project description.
    pub description: Option<String>,
    /// Workspace ID.
    pub workspace_id: String,
    /// Organization ID.
    pub organization_id: String,
    /// Creator user ID.
    pub creator_id: String,
}

/// Parameters for updating a dashboard project.
#[derive(Debug, Clone, Default)]
pub struct UpdateDashboardProjectParams {
    /// New project name.
    pub name: Option<String>,
    /// New description.
    pub description: Option<String>,
}

/// Parameters for creating a dashboard.
#[derive(Debug, Clone)]
pub struct CreateDashboardParams {
    /// Project ID (optional - NULL for standalone dashboard).
    pub project_id: Option<String>,
    /// Dashboard title.
    pub title: String,
    /// Dashboard description.
    pub description: Option<String>,
    /// Tags for filtering and categorization.
    pub tags: Option<Vec<String>>,
    /// Dashboard content (time settings, panels, rows, variables).
    pub content: serde_json::Value,
    /// Workspace ID.
    pub workspace_id: String,
    /// Organization ID.
    pub organization_id: String,
    /// Creator user ID.
    pub creator_id: String,
}

/// Parameters for updating a dashboard.
#[derive(Debug, Clone, Default)]
pub struct UpdateDashboardParams {
    /// New project ID (can move dashboard to different project).
    pub project_id: Option<String>,
    /// New title.
    pub title: Option<String>,
    /// New description.
    pub description: Option<String>,
    /// New tags.
    pub tags: Option<Vec<String>>,
    /// New content.
    pub content: Option<serde_json::Value>,
    /// User performing the update.
    pub updated_by: Option<String>,
    /// Expected version for optimistic locking.
    pub expected_version: Option<i32>,
}

/// Query parameters for listing dashboards.
#[derive(Debug, Clone, Default)]
pub struct ListDashboardsQuery {
    /// Filter by project ID.
    pub project_id: Option<String>,
    /// Filter by tag.
    pub tag: Option<String>,
    /// Search by title (partial match).
    pub title: Option<String>,
}

// ============================================================
// Dashboard Service
// ============================================================

/// Dashboard management service.
#[derive(Clone)]
pub struct DashboardService {
    store: Store,
}

impl DashboardService {
    /// Create a new Dashboard service.
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    // ========================================================
    // Dashboard Project operations
    // ========================================================

    /// List all dashboard projects for a workspace.
    pub async fn list_projects(&self, workspace_id: &str) -> ConsoleResult<Vec<DashboardProject>> {
        debug_!(workspace_id = %workspace_id, "Listing dashboard projects");

        self.store
            .list_dashboard_projects(workspace_id)
            .await
            .map_err(ConsoleError::from)
    }

    /// List dashboard projects with dashboard counts.
    pub async fn list_projects_with_counts(
        &self,
        workspace_id: &str,
    ) -> ConsoleResult<Vec<(DashboardProject, i64)>> {
        self.store
            .list_dashboard_projects_with_counts(workspace_id)
            .await
            .map_err(ConsoleError::from)
    }

    /// Get a dashboard project by ID, scoped to workspace.
    pub async fn get_project(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> ConsoleResult<DashboardProject> {
        self.store
            .get_dashboard_project(workspace_id, id)
            .await
            .map_err(ConsoleError::from)
    }

    /// Create a new dashboard project.
    pub async fn create_project(
        &self,
        params: CreateDashboardProjectParams,
    ) -> ConsoleResult<DashboardProject> {
        debug_!(
            workspace_id = %params.workspace_id,
            name = %params.name,
            "Creating dashboard project"
        );

        let changeset = DashboardProjectChangeset::new()
            .workspace_id(&params.workspace_id)
            .organization_id(&params.organization_id)
            .name(&params.name)
            .description(params.description)
            .creator_id(&params.creator_id);

        let project = self
            .store
            .create_dashboard_project(changeset)
            .await
            .map_err(ConsoleError::from)?;

        info_!(project_id = %project.id, name = %project.name, "Dashboard project created");
        Ok(project)
    }

    /// Update a dashboard project, scoped to workspace.
    pub async fn update_project(
        &self,
        workspace_id: &str,
        id: &str,
        params: UpdateDashboardProjectParams,
    ) -> ConsoleResult<DashboardProject> {
        debug_!(project_id = %id, "Updating dashboard project");

        let changeset = DashboardProjectChangeset::new()
            .name(params.name.unwrap_or_default())
            .description(params.description);

        self.store
            .update_dashboard_project(workspace_id, id, changeset)
            .await
            .map_err(ConsoleError::from)
    }

    /// Delete a dashboard project (and all its dashboards), scoped to workspace.
    pub async fn delete_project(&self, workspace_id: &str, id: &str) -> ConsoleResult<()> {
        debug_!(project_id = %id, "Deleting dashboard project");

        self.store
            .delete_dashboard_project(workspace_id, id)
            .await
            .map_err(ConsoleError::from)?;

        info_!(project_id = %id, "Dashboard project deleted");
        Ok(())
    }

    // ========================================================
    // Dashboard operations
    // ========================================================

    /// List dashboards for a workspace.
    pub async fn list_dashboards(
        &self,
        workspace_id: &str,
        query: ListDashboardsQuery,
    ) -> ConsoleResult<Vec<CustomDashboard>> {
        debug_!(workspace_id = %workspace_id, "Listing dashboards");

        let dashboards = self
            .store
            .list_dashboards(workspace_id, query.project_id.as_deref())
            .await
            .map_err(ConsoleError::from)?;

        // Apply filters if needed
        let filtered = dashboards
            .into_iter()
            .filter(|d| {
                // Filter by tag
                if let Some(ref tag) = query.tag {
                    if let Some(ref tags) = d.tags {
                        if !tags.contains(tag) {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }
                // Filter by title
                if let Some(ref title) = query.title {
                    if !d.title.to_lowercase().contains(&title.to_lowercase()) {
                        return false;
                    }
                }
                true
            })
            .collect();

        Ok(filtered)
    }

    /// Get a dashboard by ID.
    pub async fn get_dashboard(&self, id: &str) -> ConsoleResult<CustomDashboard> {
        self.store
            .get_dashboard(id)
            .await
            .map_err(ConsoleError::from)
    }

    /// Create a new dashboard.
    pub async fn create_dashboard(
        &self,
        params: CreateDashboardParams,
    ) -> ConsoleResult<CustomDashboard> {
        debug_!(
            workspace_id = %params.workspace_id,
            title = %params.title,
            project_id = ?params.project_id,
            "Creating dashboard"
        );

        // Validate project exists in same workspace
        if let Some(ref project_id) = params.project_id {
            self.store
                .get_dashboard_project(&params.workspace_id, project_id)
                .await?;
        }

        let changeset = CustomDashboardChangeset::new()
            .workspace_id(&params.workspace_id)
            .organization_id(&params.organization_id)
            .project_id(params.project_id)
            .title(&params.title)
            .description(params.description)
            .tags(params.tags)
            .content(params.content)
            .creator_id(&params.creator_id);

        let dashboard = self
            .store
            .create_dashboard(changeset)
            .await
            .map_err(ConsoleError::from)?;

        info_!(dashboard_id = %dashboard.id, title = %dashboard.title, "Dashboard created");
        Ok(dashboard)
    }

    /// Update a dashboard.
    pub async fn update_dashboard(
        &self,
        id: &str,
        params: UpdateDashboardParams,
    ) -> ConsoleResult<CustomDashboard> {
        debug_!(dashboard_id = %id, "Updating dashboard");

        // Validate project exists in same workspace if changing project
        if let Some(ref project_id) = params.project_id {
            let dashboard = self.store.get_dashboard(id).await?;
            self.store
                .get_dashboard_project(&dashboard.workspace_id, project_id)
                .await?;
        }

        let mut changeset = CustomDashboardChangeset::new();

        if params.project_id.is_some() {
            changeset = changeset.project_id(params.project_id);
        }
        if let Some(title) = params.title {
            changeset = changeset.title(title);
        }
        if params.description.is_some() {
            changeset = changeset.description(params.description);
        }
        if params.tags.is_some() {
            changeset = changeset.tags(params.tags);
        }
        if let Some(content) = params.content {
            changeset = changeset.content(content);
        }
        if params.updated_by.is_some() {
            changeset = changeset.updated_by(params.updated_by);
        }

        // Use optimistic locking if version is provided
        let dashboard = if let Some(expected_version) = params.expected_version {
            self.store
                .update_dashboard_with_version(id, expected_version, changeset)
                .await
                .map_err(ConsoleError::from)?
        } else {
            self.store
                .update_dashboard(id, changeset)
                .await
                .map_err(ConsoleError::from)?
        };

        info_!(dashboard_id = %id, "Dashboard updated");
        Ok(dashboard)
    }

    /// Delete a dashboard.
    pub async fn delete_dashboard(&self, id: &str) -> ConsoleResult<()> {
        debug_!(dashboard_id = %id, "Deleting dashboard");

        self.store
            .delete_dashboard(id)
            .await
            .map_err(ConsoleError::from)?;

        info_!(dashboard_id = %id, "Dashboard deleted");
        Ok(())
    }

    /// Duplicate a dashboard.
    pub async fn duplicate_dashboard(
        &self,
        id: &str,
        new_title: &str,
        creator_id: &str,
        target_project_id: Option<String>,
    ) -> ConsoleResult<CustomDashboard> {
        debug_!(source_id = %id, new_title = %new_title, "Duplicating dashboard");

        let source = self.store.get_dashboard(id).await?;

        // Validate target project exists in same workspace
        if let Some(ref project_id) = target_project_id {
            self.store
                .get_dashboard_project(&source.workspace_id, project_id)
                .await?;
        }

        let project_id = target_project_id.or(source.project_id);

        let changeset = CustomDashboardChangeset::new()
            .workspace_id(&source.workspace_id)
            .organization_id(&source.organization_id)
            .project_id(project_id)
            .title(new_title)
            .description(source.description)
            .tags(source.tags)
            .content(source.content)
            .creator_id(creator_id);

        let dashboard = self.store.create_dashboard(changeset).await?;

        info_!(
            source_id = %id,
            new_id = %dashboard.id,
            "Dashboard duplicated"
        );
        Ok(dashboard)
    }

    // ========================================================
    // Import/Export operations
    // ========================================================

    /// Import a Grafana dashboard.
    ///
    /// Converts Grafana JSON format to our internal format.
    pub async fn import_grafana(
        &self,
        workspace_id: &str,
        organization_id: &str,
        creator_id: &str,
        project_id: Option<String>,
        grafana_json: serde_json::Value,
        override_title: Option<String>,
    ) -> ConsoleResult<CustomDashboard> {
        debug_!(workspace_id = %workspace_id, "Importing Grafana dashboard");

        // Extract title from Grafana JSON
        let title = override_title.unwrap_or_else(|| {
            grafana_json
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("Imported Dashboard")
                .to_string()
        });

        // Extract description
        let description = grafana_json
            .get("description")
            .and_then(|d| d.as_str())
            .map(|s| s.to_string());

        // Extract tags
        let tags = grafana_json.get("tags").and_then(|t| {
            t.as_array().map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
        });

        // Convert Grafana panels to our format
        // For now, store the Grafana JSON as-is in the content
        // Frontend will handle the conversion
        let content = serde_json::json!({
            "time": Self::extract_time_settings(&grafana_json),
            "panels": grafana_json.get("panels").cloned().unwrap_or(serde_json::json!([])),
            "rows": [],
            "variables": grafana_json.get("templating")
                .and_then(|t| t.get("list"))
                .cloned()
                .unwrap_or(serde_json::json!([])),
            "_grafana_source": true,
            "_grafana_schema_version": grafana_json.get("schemaVersion").cloned(),
        });

        let params = CreateDashboardParams {
            project_id,
            title,
            description,
            tags,
            content,
            workspace_id: workspace_id.to_string(),
            organization_id: organization_id.to_string(),
            creator_id: creator_id.to_string(),
        };

        self.create_dashboard(params).await
    }

    /// Export a dashboard to Grafana JSON format.
    pub async fn export_grafana(&self, id: &str) -> ConsoleResult<serde_json::Value> {
        let dashboard = self.store.get_dashboard(id).await?;

        // Convert to Grafana format
        let grafana_json = serde_json::json!({
            "uid": dashboard.id,
            "title": dashboard.title,
            "description": dashboard.description,
            "tags": dashboard.tags.unwrap_or_default(),
            "timezone": "browser",
            "schemaVersion": 39,
            "version": dashboard.version,
            "time": Self::convert_time_to_grafana(&dashboard.content),
            "panels": dashboard.content.get("panels").cloned().unwrap_or(serde_json::json!([])),
            "templating": {
                "list": dashboard.content.get("variables").cloned().unwrap_or(serde_json::json!([]))
            },
            "editable": true,
        });

        Ok(grafana_json)
    }

    // ========================================================
    // Helper methods
    // ========================================================

    /// Extract time settings from Grafana JSON.
    fn extract_time_settings(grafana: &serde_json::Value) -> serde_json::Value {
        let time = grafana.get("time");
        let refresh = grafana.get("refresh");

        let preset = time
            .and_then(|t| t.get("from"))
            .and_then(|f| f.as_str())
            .map(Self::grafana_time_to_preset)
            .unwrap_or_else(|| "1h".to_string());

        let refresh_interval = refresh
            .and_then(|r| r.as_str())
            .map(Self::grafana_refresh_to_seconds)
            .unwrap_or(30);

        serde_json::json!({
            "preset": preset,
            "from": time.and_then(|t| t.get("from")).cloned(),
            "to": time.and_then(|t| t.get("to")).cloned(),
            "refreshInterval": refresh_interval
        })
    }

    /// Convert Grafana time range to preset.
    fn grafana_time_to_preset(grafana_from: &str) -> String {
        match grafana_from {
            "now-15m" => "15m".to_string(),
            "now-1h" => "1h".to_string(),
            "now-6h" => "6h".to_string(),
            "now-24h" | "now-1d" => "24h".to_string(),
            "now-7d" => "7d".to_string(),
            "now-30d" => "30d".to_string(),
            _ => "custom".to_string(),
        }
    }

    /// Convert Grafana refresh interval to seconds.
    fn grafana_refresh_to_seconds(grafana_refresh: &str) -> i32 {
        match grafana_refresh {
            "5s" => 5,
            "10s" => 10,
            "30s" => 30,
            "1m" => 60,
            "5m" => 300,
            "15m" => 900,
            "30m" => 1800,
            "1h" => 3600,
            _ => 30,
        }
    }

    /// Convert our time settings to Grafana format.
    fn convert_time_to_grafana(content: &serde_json::Value) -> serde_json::Value {
        let time = content.get("time");

        let preset = time
            .and_then(|t| t.get("preset"))
            .and_then(|p| p.as_str())
            .unwrap_or("1h");

        let from = match preset {
            "15m" => "now-15m",
            "1h" => "now-1h",
            "6h" => "now-6h",
            "24h" => "now-24h",
            "7d" => "now-7d",
            "30d" => "now-30d",
            _ => time
                .and_then(|t| t.get("from"))
                .and_then(|f| f.as_str())
                .unwrap_or("now-1h"),
        };

        serde_json::json!({
            "from": from,
            "to": "now"
        })
    }

    // ========================================================
    // Version management operations
    // ========================================================

    /// Maximum number of versions to keep per dashboard.
    const MAX_VERSIONS: i32 = 50;

    /// Create a version snapshot of the current dashboard state.
    pub async fn create_version(
        &self,
        dashboard_id: &str,
        message: Option<String>,
        created_by: &str,
    ) -> ConsoleResult<DashboardVersion> {
        let dashboard = self.store.get_dashboard(dashboard_id).await?;

        debug_!(
            dashboard_id = %dashboard_id,
            version = dashboard.version,
            "Creating dashboard version"
        );

        // Create version snapshot
        let version = self
            .store
            .create_dashboard_version(
                dashboard_id,
                dashboard.version,
                dashboard.content,
                message,
                created_by,
            )
            .await
            .map_err(ConsoleError::from)?;

        // Prune old versions to keep only the most recent ones
        let pruned = self
            .store
            .prune_dashboard_versions(dashboard_id, Self::MAX_VERSIONS)
            .await
            .unwrap_or(0);

        if pruned > 0 {
            debug_!(dashboard_id = %dashboard_id, pruned = pruned, "Pruned old versions");
        }

        info_!(
            dashboard_id = %dashboard_id,
            version_id = %version.id,
            version = version.version,
            "Dashboard version created"
        );

        Ok(version)
    }

    /// List version history for a dashboard (most recent first).
    pub async fn list_versions(
        &self,
        dashboard_id: &str,
        limit: Option<i32>,
    ) -> ConsoleResult<Vec<DashboardVersion>> {
        let limit = limit.unwrap_or(20).min(Self::MAX_VERSIONS);

        self.store
            .list_dashboard_versions(dashboard_id, limit)
            .await
            .map_err(ConsoleError::from)
    }

    /// Get a specific version of a dashboard.
    pub async fn get_version(
        &self,
        dashboard_id: &str,
        version: i32,
    ) -> ConsoleResult<DashboardVersion> {
        self.store
            .get_dashboard_version(dashboard_id, version)
            .await
            .map_err(ConsoleError::from)
    }

    /// Restore a dashboard to a previous version.
    ///
    /// Creates a new version (current + 1) with the content from the specified version.
    pub async fn restore_version(
        &self,
        dashboard_id: &str,
        version: i32,
        restored_by: &str,
    ) -> ConsoleResult<CustomDashboard> {
        debug_!(
            dashboard_id = %dashboard_id,
            version = version,
            "Restoring dashboard to version"
        );

        // Get the version to restore
        let version_to_restore = self
            .store
            .get_dashboard_version(dashboard_id, version)
            .await?;

        // Get current dashboard to check version
        let current = self.store.get_dashboard(dashboard_id).await?;

        // Update the dashboard with the old content
        let changeset = CustomDashboardChangeset::new()
            .content(version_to_restore.content.clone())
            .updated_by(Some(restored_by.to_string()));

        let restored = self
            .store
            .update_dashboard_with_version(dashboard_id, current.version, changeset)
            .await
            .map_err(ConsoleError::from)?;

        // Create a version snapshot for this restore operation
        if let Err(e) = self
            .store
            .create_dashboard_version(
                dashboard_id,
                restored.version,
                restored.content.clone(),
                Some(format!("Restored from version {}", version)),
                restored_by,
            )
            .await
        {
            warn_!(
                dashboard_id = %dashboard_id,
                version = version,
                error = %e,
                "failed to create dashboard version snapshot on restore"
            );
        }

        info_!(
            dashboard_id = %dashboard_id,
            restored_from = version,
            new_version = restored.version,
            "Dashboard restored to previous version"
        );

        Ok(restored)
    }

    /// Update a dashboard and automatically create a version.
    pub async fn update_dashboard_with_version(
        &self,
        id: &str,
        params: UpdateDashboardParams,
        commit_message: Option<String>,
    ) -> ConsoleResult<CustomDashboard> {
        let updated_by = params.updated_by.clone();

        // First update the dashboard
        let dashboard = self.update_dashboard(id, params).await?;

        // Then create a version snapshot
        if let Some(user_id) = updated_by {
            if let Err(e) = self
                .store
                .create_dashboard_version(
                    id,
                    dashboard.version,
                    dashboard.content.clone(),
                    commit_message,
                    &user_id,
                )
                .await
            {
                warn_!(
                    dashboard_id = %id,
                    version = dashboard.version,
                    error = %e,
                    "failed to create dashboard version snapshot on update"
                );
            }
        }

        Ok(dashboard)
    }
}
