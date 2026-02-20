//! Route management service.
//!
//! Provides business logic for LLM route operations:
//! - Create routes with versioned configs
//! - List routes with pagination and filtering
//! - Update route metadata (name, description, enabled)
//! - Manage route configs (create, update, copy, delete)
//! - YAML config validation

use orthic_storage::{
    Route, RouteChangeset, RouteConfig, RouteConfigChangeset, RouteWithDefaultConfig,
    RouteYamlConfig, Store,
};
use orthic_telemetry::{debug_, info_, warn_};

use super::cache_invalidator::CacheInvalidator;
use crate::dto::normalize_pagination;
use crate::error::{ConsoleError, ConsoleResult, ValidationError};
use crate::pagination::Paginated;

/// Query parameters for listing routes.
#[derive(Debug, Clone, Default)]
pub struct ListRoutesQuery {
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Filter by name (partial match).
    pub name_contains: Option<String>,
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

/// Paginated response for route listing.
pub type PaginatedRoutes = Paginated<RouteWithDefaultConfig>;

/// Parameters for creating a route.
#[derive(Debug, Clone)]
pub struct CreateRouteParams {
    /// Display name (used in API calls: model="finance-bot").
    pub name: String,
    /// Human-readable description.
    pub description: Option<String>,
    /// Workspace ID the route belongs to.
    pub workspace_id: String,
    /// Organization ID.
    pub organization_id: String,
    /// User who created this route.
    pub creator_id: String,
    /// Custom metadata.
    pub metadata: Option<serde_json::Value>,
    /// Initial config (optional - creates 'latest' tag).
    pub initial_config: Option<CreateRouteConfigParams>,
}

/// Parameters for updating a route.
#[derive(Debug, Clone, Default)]
pub struct UpdateRouteParams {
    /// New display name.
    pub name: Option<String>,
    /// New description.
    pub description: Option<String>,
    /// Enable or disable the route.
    pub enabled: Option<bool>,
    /// New metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Parameters for creating a route config.
#[derive(Debug, Clone)]
pub struct CreateRouteConfigParams {
    /// Version tag (default: "latest").
    pub tag: Option<String>,
    /// Routing strategy: single, fallback, weighted, round_robin.
    pub strategy: String,
    /// YAML configuration defining targets.
    pub config_yaml: String,
    /// User who created this config.
    pub creator_id: String,
    /// Custom metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Parameters for updating a route config.
#[derive(Debug, Clone, Default)]
pub struct UpdateRouteConfigParams {
    /// New tag.
    pub tag: Option<String>,
    /// New strategy.
    pub strategy: Option<String>,
    /// New YAML configuration.
    pub config_yaml: Option<String>,
    /// Activate or deactivate the config.
    pub is_active: Option<bool>,
    /// New metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Full route info with all its configs.
#[derive(Debug, Clone)]
pub struct RouteWithConfigs {
    /// The route.
    pub route: Route,
    /// All configs for this route.
    pub configs: Vec<RouteConfig>,
}

/// Route management service.
#[derive(Clone)]
pub struct RouteService {
    store: Store,
    cache: CacheInvalidator,
}

impl RouteService {
    /// Create a new Route service.
    pub fn new(store: Store, cache: CacheInvalidator) -> Self {
        Self { store, cache }
    }

    // ========================================================
    // Route operations
    // ========================================================

    /// Create a new route.
    ///
    /// Optionally creates an initial config with the 'latest' tag.
    /// If config creation fails, the route is rolled back (deleted).
    pub async fn create(&self, params: CreateRouteParams) -> ConsoleResult<RouteWithConfigs> {
        debug_!(workspace_id = %params.workspace_id, name = %params.name, "Creating route");

        // Pre-validate initial config before creating route
        // This catches YAML parsing errors early, before we create the route
        if let Some(ref config_params) = params.initial_config {
            Self::validate_strategy(&config_params.strategy)?;
            Self::parse_yaml_config(&config_params.config_yaml)?;
        }

        let changeset = RouteChangeset::new()
            .name(&params.name)
            .description(params.description.clone())
            .workspace_id(&params.workspace_id)
            .organization_id(&params.organization_id)
            .creator_id(&params.creator_id)
            .metadata(params.metadata);

        let route = self
            .store
            .create_route(changeset)
            .await
            .map_err(ConsoleError::from)?;

        // Create initial config if provided
        let configs = if let Some(config_params) = params.initial_config {
            match self
                .create_config_internal(&route.id, &params.creator_id, config_params)
                .await
            {
                Ok(config) => vec![config],
                Err(e) => {
                    // Rollback: delete the route if config creation fails
                    warn_!(route_id = %route.id, error = %e, "Config creation failed, rolling back route");
                    if let Err(delete_err) = self.store.delete_route(&route.id).await {
                        warn_!(route_id = %route.id, error = %delete_err, "Failed to rollback route after config error");
                    }
                    return Err(e);
                }
            }
        } else {
            vec![]
        };

        // Invalidate cache (even though it's a new route, ensure clean state)
        self.cache
            .invalidate_route(&route.workspace_id, &route.name)
            .await;

        info_!(route_id = %route.id, name = %route.name, "Route created successfully");
        Ok(RouteWithConfigs { route, configs })
    }

    /// List routes for a workspace with optional filtering and pagination.
    pub async fn list(
        &self,
        workspace_id: &str,
        query: ListRoutesQuery,
    ) -> ConsoleResult<PaginatedRoutes> {
        debug_!(workspace_id = %workspace_id, enabled = ?query.enabled, "Listing routes");

        let (page, per_page) = normalize_pagination(query.page, query.per_page);

        let (items, total) = self
            .store
            .list_routes_with_config_filtered(
                workspace_id,
                query.enabled,
                query.name_contains.as_deref(),
                page,
                per_page,
            )
            .await
            .map_err(ConsoleError::from)?;

        debug_!(workspace_id = %workspace_id, count = items.len(), total = total, "Routes listed");
        Ok(Paginated::new(items, total, page, per_page))
    }

    /// Get a single route by ID with all its configs.
    pub async fn get(&self, workspace_id: &str, route_id: &str) -> ConsoleResult<RouteWithConfigs> {
        debug_!(workspace_id = %workspace_id, route_id = %route_id, "Getting route");

        let route = self
            .store
            .get_route(route_id)
            .await
            .map_err(|_| {
                warn_!(route_id = %route_id, "Route not found");
                ConsoleError::not_found("route")
            })?;

        // Verify workspace membership
        if route.workspace_id != workspace_id {
            warn_!(workspace_id = %workspace_id, route_id = %route_id, "Route access denied - workspace mismatch");
            return Err(ConsoleError::not_found("route"));
        }

        let configs = self
            .store
            .list_route_configs(route_id)
            .await
            .map_err(ConsoleError::from)?;

        Ok(RouteWithConfigs { route, configs })
    }

    /// Get a route by name.
    pub async fn get_by_name(
        &self,
        workspace_id: &str,
        name: &str,
    ) -> ConsoleResult<RouteWithConfigs> {
        debug_!(workspace_id = %workspace_id, name = %name, "Getting route by name");

        let route = self
            .store
            .get_route_by_name(workspace_id, name)
            .await
            .map_err(|_| {
                warn_!(workspace_id = %workspace_id, name = %name, "Route not found by name");
                ConsoleError::not_found("route")
            })?;

        let configs = self
            .store
            .list_route_configs(&route.id)
            .await
            .map_err(ConsoleError::from)?;

        Ok(RouteWithConfigs { route, configs })
    }

    /// Update a route.
    pub async fn update(
        &self,
        workspace_id: &str,
        route_id: &str,
        params: UpdateRouteParams,
    ) -> ConsoleResult<Route> {
        debug_!(workspace_id = %workspace_id, route_id = %route_id, "Updating route");

        // Verify workspace membership first
        let existing = self.get(workspace_id, route_id).await?;

        let changeset = RouteChangeset {
            name: params.name,
            description: params.description.map(Some),
            enabled: params.enabled,
            metadata: params.metadata.map(Some),
            ..Default::default()
        };

        let updated = self.store
            .update_route(&existing.route.id, changeset)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache
            .invalidate_route(&updated.workspace_id, &updated.name)
            .await;

        info_!(route_id = %route_id, "Route updated successfully");
        Ok(updated)
    }

    /// Delete a route and all its configs.
    ///
    /// Verifies workspace membership before deleting.
    pub async fn delete(&self, workspace_id: &str, route_id: &str) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, route_id = %route_id, "Deleting route");

        // Verify workspace membership first and get route name for cache invalidation
        let route_info = self.get(workspace_id, route_id).await?;
        let route_name = route_info.route.name.clone();

        // Note: CASCADE will delete all configs
        self.store
            .delete_route(route_id)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_route(workspace_id, &route_name).await;

        info_!(route_id = %route_id, "Route deleted successfully");
        Ok(())
    }

    // ========================================================
    // RouteConfig operations
    // ========================================================

    /// Create a new config for a route.
    pub async fn create_config(
        &self,
        workspace_id: &str,
        route_id: &str,
        params: CreateRouteConfigParams,
    ) -> ConsoleResult<RouteConfig> {
        debug_!(workspace_id = %workspace_id, route_id = %route_id, tag = ?params.tag, "Creating route config");

        // Verify route exists and belongs to workspace
        let route_info = self.get(workspace_id, route_id).await?;

        let creator_id = params.creator_id.clone();
        let config = self.create_config_internal(route_id, &creator_id, params)
            .await?;

        // Invalidate cache
        self.cache
            .invalidate_route(workspace_id, &route_info.route.name)
            .await;

        info_!(route_id = %route_id, config_id = %config.id, tag = %config.tag, "Route config created successfully");
        Ok(config)
    }

    /// Internal config creation (doesn't verify workspace).
    async fn create_config_internal(
        &self,
        route_id: &str,
        creator_id: &str,
        params: CreateRouteConfigParams,
    ) -> ConsoleResult<RouteConfig> {
        // Validate strategy
        Self::validate_strategy(&params.strategy)?;

        // Parse and validate YAML config
        let parsed = Self::parse_yaml_config(&params.config_yaml)?;

        // Extract primary target info from routing.targets
        let primary = parsed.primary_target();
        let primary_provider_id = primary.map(|t| t.provider_id.clone());
        let primary_model = primary.map(|t| t.model.clone());

        let tag = params.tag.unwrap_or_else(|| "latest".to_string());

        let changeset = RouteConfigChangeset::new()
            .route_id(route_id)
            .tag(&tag)
            .strategy(&params.strategy)
            .config_yaml(&params.config_yaml)
            .primary_provider_id(primary_provider_id)
            .primary_model(primary_model)
            .creator_id(creator_id);

        self.store
            .create_route_config(changeset)
            .await
            .map_err(ConsoleError::from)
    }

    /// Get a specific config.
    pub async fn get_config(
        &self,
        workspace_id: &str,
        config_id: &str,
    ) -> ConsoleResult<RouteConfig> {
        debug_!(workspace_id = %workspace_id, config_id = %config_id, "Getting route config");

        let config = self
            .store
            .get_route_config(config_id)
            .await
            .map_err(|_| {
                warn_!(config_id = %config_id, "Route config not found");
                ConsoleError::not_found("route_config")
            })?;

        // Verify the route belongs to the workspace
        let route = self
            .store
            .get_route(&config.route_id)
            .await
            .map_err(|_| ConsoleError::not_found("route"))?;

        if route.workspace_id != workspace_id {
            warn_!(workspace_id = %workspace_id, config_id = %config_id, "Route config access denied - workspace mismatch");
            return Err(ConsoleError::not_found("route_config"));
        }

        Ok(config)
    }

    /// Get a config by route and tag.
    pub async fn get_config_by_tag(
        &self,
        workspace_id: &str,
        route_id: &str,
        tag: &str,
    ) -> ConsoleResult<RouteConfig> {
        debug_!(workspace_id = %workspace_id, route_id = %route_id, tag = %tag, "Getting route config by tag");

        // Verify route exists and belongs to workspace
        self.get(workspace_id, route_id).await?;

        self.store
            .get_route_config_by_tag(route_id, tag)
            .await
            .map_err(|_| {
                warn_!(route_id = %route_id, tag = %tag, "Route config not found by tag");
                ConsoleError::not_found("route_config")
            })
    }

    /// Update a config.
    pub async fn update_config(
        &self,
        workspace_id: &str,
        config_id: &str,
        params: UpdateRouteConfigParams,
    ) -> ConsoleResult<RouteConfig> {
        debug_!(workspace_id = %workspace_id, config_id = %config_id, "Updating route config");

        // Verify config exists and belongs to workspace
        let existing = self.get_config(workspace_id, config_id).await?;

        // Get route name for cache invalidation
        let route = self
            .store
            .get_route(&existing.route_id)
            .await
            .map_err(|_| ConsoleError::not_found("route"))?;

        // Validate strategy if provided
        if let Some(ref strategy) = params.strategy {
            Self::validate_strategy(strategy)?;
        }

        // Parse and validate YAML config if provided
        let (primary_provider_id, primary_model) = if let Some(ref yaml) = params.config_yaml {
            let parsed = Self::parse_yaml_config(yaml)?;
            let primary = parsed.primary_target();
            (
                Some(primary.map(|t| t.provider_id.clone())),
                Some(primary.map(|t| t.model.clone())),
            )
        } else {
            (None, None)
        };

        let changeset = RouteConfigChangeset {
            tag: params.tag,
            strategy: params.strategy,
            config_yaml: params.config_yaml,
            primary_provider_id,
            primary_model,
            is_active: params.is_active,
            metadata: params.metadata.map(Some),
            ..Default::default()
        };

        let updated = self.store
            .update_route_config(&existing.id, changeset)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_route(workspace_id, &route.name).await;

        info_!(config_id = %config_id, "Route config updated successfully");
        Ok(updated)
    }

    /// Delete a config.
    pub async fn delete_config(&self, workspace_id: &str, config_id: &str) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, config_id = %config_id, "Deleting route config");

        // Verify config exists and belongs to workspace
        let config = self.get_config(workspace_id, config_id).await?;

        // Get route name for cache invalidation
        let route = self
            .store
            .get_route(&config.route_id)
            .await
            .map_err(|_| ConsoleError::not_found("route"))?;

        self.store
            .delete_route_config(config_id)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_route(workspace_id, &route.name).await;

        info_!(config_id = %config_id, "Route config deleted successfully");
        Ok(())
    }

    /// Copy a config with a new tag.
    pub async fn copy_config(
        &self,
        workspace_id: &str,
        source_config_id: &str,
        new_tag: &str,
        creator_id: &str,
    ) -> ConsoleResult<RouteConfig> {
        debug_!(workspace_id = %workspace_id, source_config_id = %source_config_id, new_tag = %new_tag, "Copying route config");

        // Verify source config exists and belongs to workspace
        let source_config = self.get_config(workspace_id, source_config_id).await?;

        // Get route name for cache invalidation
        let route = self
            .store
            .get_route(&source_config.route_id)
            .await
            .map_err(|_| ConsoleError::not_found("route"))?;

        let new_config = self.store
            .copy_route_config(source_config_id, new_tag, creator_id)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_route(workspace_id, &route.name).await;

        info_!(source_config_id = %source_config_id, new_config_id = %new_config.id, new_tag = %new_tag, "Route config copied successfully");
        Ok(new_config)
    }

    /// Promote a config to 'latest' tag.
    /// This deactivates the current 'latest' and activates the promoted config.
    pub async fn promote_config(
        &self,
        workspace_id: &str,
        config_id: &str,
        creator_id: &str,
    ) -> ConsoleResult<RouteConfig> {
        debug_!(workspace_id = %workspace_id, config_id = %config_id, "Promoting route config to latest");

        // Get the config to promote
        let config = self.get_config(workspace_id, config_id).await?;

        // Get route name for cache invalidation
        let route = self
            .store
            .get_route(&config.route_id)
            .await
            .map_err(|_| ConsoleError::not_found("route"))?;

        if config.tag == "latest" {
            // Already latest, nothing to do
            debug_!(config_id = %config_id, "Config already has 'latest' tag, skipping promotion");
            return Ok(config);
        }

        // Copy to a new 'latest' config
        let promoted = self.store
            .copy_route_config(config_id, "latest", creator_id)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_route(workspace_id, &route.name).await;

        info_!(config_id = %config_id, promoted_config_id = %promoted.id, "Route config promoted to latest successfully");
        Ok(promoted)
    }

    // ========================================================
    // Validation helpers
    // ========================================================

    /// Validate routing strategy.
    fn validate_strategy(strategy: &str) -> ConsoleResult<()> {
        match strategy {
            "single" | "fallback" | "weighted" | "round_robin" | "semantic" | "smart" => Ok(()),
            _ => Err(ConsoleError::validation(
                "Invalid routing strategy",
                vec![ValidationError {
                    field: "strategy".to_string(),
                    message: "Must be 'single', 'fallback', 'weighted', 'round_robin', 'semantic', or 'smart'"
                        .to_string(),
                }],
            )),
        }
    }

    /// Parse and validate YAML config.
    fn parse_yaml_config(yaml: &str) -> ConsoleResult<RouteYamlConfig> {
        RouteYamlConfig::from_yaml(yaml).map_err(|e| {
            ConsoleError::validation(
                format!("Invalid YAML configuration: {}", e),
                vec![ValidationError {
                    field: "config_yaml".to_string(),
                    message: e.to_string(),
                }],
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_query_defaults() {
        let query = ListRoutesQuery::default();
        assert!(query.enabled.is_none());
        assert!(query.name_contains.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_update_params_defaults() {
        let params = UpdateRouteParams::default();
        assert!(params.name.is_none());
        assert!(params.description.is_none());
        assert!(params.enabled.is_none());
        assert!(params.metadata.is_none());
    }

    #[test]
    fn test_validate_strategy() {
        assert!(RouteService::validate_strategy("single").is_ok());
        assert!(RouteService::validate_strategy("fallback").is_ok());
        assert!(RouteService::validate_strategy("weighted").is_ok());
        assert!(RouteService::validate_strategy("round_robin").is_ok());
        assert!(RouteService::validate_strategy("semantic").is_ok());
        assert!(RouteService::validate_strategy("smart").is_ok());
        assert!(RouteService::validate_strategy("invalid").is_err());
    }

    #[test]
    fn test_parse_yaml_config() {
        let valid_yaml = r#"
routing:
  targets:
    - provider_id: prov_123
      model: gpt-4
"#;
        assert!(RouteService::parse_yaml_config(valid_yaml).is_ok());

        let invalid_yaml = "not: valid: yaml: config";
        assert!(RouteService::parse_yaml_config(invalid_yaml).is_err());
    }
}
