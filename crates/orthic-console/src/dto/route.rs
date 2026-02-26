//! Route DTOs for request/response.

use chrono::{DateTime, Utc};
use orthic_storage::{Route, RouteConfig, RouteWithDefaultConfig};
use serde::{Deserialize, Serialize};

use crate::service::{
    CreateRouteConfigParams, CreateRouteParams, ListRoutesQuery, PaginatedRoutes, RouteWithConfigs,
    UpdateRouteConfigParams, UpdateRouteParams,
};

// ============================================================
// Route Features (parsed from config YAML)
// ============================================================

/// Features parsed from the active route config YAML.
/// Used to show feature badges in the UI without sending full YAML.
#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteFeatures {
    /// Guardrails section exists (PII, injection, content filter)
    pub has_guardrails: bool,
    /// Cache enabled (exact or semantic)
    pub has_cache: bool,
    /// Quota section exists (rpm, tpm, budget)
    pub has_quota: bool,
    /// Prompt section exists (system prompt template)
    pub has_prompt: bool,
    /// Transform section exists
    pub has_transform: bool,
    /// Logging is enabled
    pub has_logging: bool,
    /// Retry config exists
    pub has_retry: bool,
}

impl RouteFeatures {
    /// Parse features from config YAML string.
    pub fn from_yaml(yaml: &str) -> Self {
        let config: serde_yaml::Value = match serde_yaml::from_str(yaml) {
            Ok(v) => v,
            Err(_) => return Self::default(),
        };

        Self {
            has_guardrails: config.get("guardrails").is_some(),
            has_cache: Self::check_cache_enabled(&config),
            has_quota: config.get("quota").is_some(),
            has_prompt: config.get("prompt").is_some(),
            has_transform: config.get("transform").is_some(),
            has_logging: Self::check_logging_enabled(&config),
            has_retry: Self::check_retry_exists(&config),
        }
    }

    fn check_cache_enabled(config: &serde_yaml::Value) -> bool {
        if let Some(cache) = config.get("cache") {
            // Check exact cache
            if let Some(exact) = cache.get("exact") {
                if exact
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    return true;
                }
            }
            // Check semantic cache
            if let Some(semantic) = cache.get("semantic") {
                if semantic
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    return true;
                }
            }
        }
        false
    }

    fn check_logging_enabled(config: &serde_yaml::Value) -> bool {
        config
            .get("logging")
            .and_then(|l| l.get("enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    fn check_retry_exists(config: &serde_yaml::Value) -> bool {
        // Check routing.retry
        if let Some(routing) = config.get("routing") {
            if routing.get("retry").is_some() {
                return true;
            }
        }
        false
    }
}

// ============================================================
// Route Request DTOs
// ============================================================

/// Request to create a new route.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateRouteRequest {
    /// Display name (used in API calls: model="finance-bot").
    pub name: String,
    /// Human-readable description.
    #[serde(default)]
    pub description: Option<String>,
    /// Tags for categorization (e.g., ["production", "internal"]).
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
    /// Initial config (optional - creates 'latest' tag).
    #[serde(default)]
    pub initial_config: Option<CreateRouteConfigRequest>,
}

impl CreateRouteRequest {
    /// Convert to service params with workspace info.
    pub fn into_params(
        self,
        workspace_id: String,
        organization_id: String,
        creator_id: String,
    ) -> CreateRouteParams {
        // Merge tags into metadata
        let metadata = Self::merge_tags_into_metadata(self.metadata, self.tags);

        CreateRouteParams {
            name: self.name,
            description: self.description,
            workspace_id,
            organization_id,
            creator_id: creator_id.clone(),
            metadata,
            initial_config: self.initial_config.map(|c| c.into_params(creator_id)),
        }
    }

    /// Merge tags array into metadata.tags field.
    fn merge_tags_into_metadata(
        metadata: Option<serde_json::Value>,
        tags: Option<Vec<String>>,
    ) -> Option<serde_json::Value> {
        match (metadata, tags) {
            (Some(mut m), Some(t)) if !t.is_empty() => {
                if let Some(obj) = m.as_object_mut() {
                    obj.insert("tags".to_string(), serde_json::json!(t));
                }
                Some(m)
            }
            (None, Some(t)) if !t.is_empty() => Some(serde_json::json!({ "tags": t })),
            (m, _) => m,
        }
    }
}

/// Request to update a route.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateRouteRequest {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New description.
    #[serde(default)]
    pub description: Option<String>,
    /// Tags for categorization (e.g., ["production", "internal"]).
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// Enable or disable the route.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// New metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

impl UpdateRouteRequest {
    /// Convert to service params, merging tags into metadata.
    pub fn into_params(self) -> UpdateRouteParams {
        // Merge tags into metadata
        let metadata = match (self.metadata, self.tags) {
            (Some(mut m), Some(t)) if !t.is_empty() => {
                if let Some(obj) = m.as_object_mut() {
                    obj.insert("tags".to_string(), serde_json::json!(t));
                }
                Some(m)
            }
            (None, Some(t)) if !t.is_empty() => Some(serde_json::json!({ "tags": t })),
            (m, _) => m,
        };

        UpdateRouteParams {
            name: self.name,
            description: self.description,
            enabled: self.enabled,
            metadata,
        }
    }
}

/// Query parameters for listing routes.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListRoutesParams {
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Filter by name (partial match).
    pub name: Option<String>,
    /// Page number (1-based).
    pub page: Option<i64>,
    /// Items per page.
    pub per_page: Option<i64>,
}

impl From<ListRoutesParams> for ListRoutesQuery {
    fn from(params: ListRoutesParams) -> Self {
        ListRoutesQuery {
            enabled: params.enabled,
            name_contains: params.name,
            page: params.page,
            per_page: params.per_page,
        }
    }
}

// ============================================================
// RouteConfig Request DTOs
// ============================================================

/// Request to create a route config.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateRouteConfigRequest {
    /// Version tag (default: "latest").
    #[serde(default)]
    pub tag: Option<String>,
    /// Routing strategy: single, fallback, weighted, round_robin.
    pub strategy: String,
    /// YAML configuration defining targets.
    pub config_yaml: String,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

impl CreateRouteConfigRequest {
    /// Convert to service params with creator ID.
    pub fn into_params(self, creator_id: String) -> CreateRouteConfigParams {
        CreateRouteConfigParams {
            tag: self.tag,
            strategy: self.strategy,
            config_yaml: self.config_yaml,
            creator_id,
            metadata: self.metadata,
        }
    }
}

/// Request to update a route config.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateRouteConfigRequest {
    /// New tag.
    #[serde(default)]
    pub tag: Option<String>,
    /// New strategy.
    #[serde(default)]
    pub strategy: Option<String>,
    /// New YAML configuration.
    #[serde(default)]
    pub config_yaml: Option<String>,
    /// Activate or deactivate the config.
    #[serde(default)]
    pub is_active: Option<bool>,
    /// New metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

impl From<UpdateRouteConfigRequest> for UpdateRouteConfigParams {
    fn from(req: UpdateRouteConfigRequest) -> Self {
        UpdateRouteConfigParams {
            tag: req.tag,
            strategy: req.strategy,
            config_yaml: req.config_yaml,
            is_active: req.is_active,
            metadata: req.metadata,
        }
    }
}

/// Request to copy a config with a new tag.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CopyRouteConfigRequest {
    /// New tag for the copied config.
    pub new_tag: String,
}

// ============================================================
// Route Response DTOs
// ============================================================

/// Route response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub workspace_id: String,
    pub organization_id: String,
    pub creator_id: String,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Route> for RouteResponse {
    fn from(r: Route) -> Self {
        RouteResponse {
            id: r.id,
            name: r.name,
            description: r.description,
            workspace_id: r.workspace_id,
            organization_id: r.organization_id,
            creator_id: r.creator_id,
            enabled: r.enabled,
            metadata: r.metadata,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

/// RouteConfig response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteConfigResponse {
    pub id: String,
    pub route_id: String,
    pub tag: String,
    pub strategy: String,
    pub config_yaml: String,
    pub primary_provider_id: Option<String>,
    pub primary_model: Option<String>,
    pub is_active: bool,
    pub creator_id: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<RouteConfig> for RouteConfigResponse {
    fn from(c: RouteConfig) -> Self {
        RouteConfigResponse {
            id: c.id,
            route_id: c.route_id,
            tag: c.tag,
            strategy: c.strategy,
            config_yaml: c.config_yaml,
            primary_provider_id: c.primary_provider_id,
            primary_model: c.primary_model,
            is_active: c.is_active,
            creator_id: c.creator_id,
            metadata: c.metadata,
            created_at: c.created_at,
            updated_at: c.updated_at,
        }
    }
}

/// Route with all its configs response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteWithConfigsResponse {
    pub route: RouteResponse,
    pub configs: Vec<RouteConfigResponse>,
}

impl From<RouteWithConfigs> for RouteWithConfigsResponse {
    fn from(rwc: RouteWithConfigs) -> Self {
        RouteWithConfigsResponse {
            route: RouteResponse::from(rwc.route),
            configs: rwc
                .configs
                .into_iter()
                .map(RouteConfigResponse::from)
                .collect(),
        }
    }
}

/// Route summary with default config (for list view).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteSummaryResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Tags for categorization (stored in metadata.tags).
    pub tags: Option<Vec<String>>,
    pub enabled: bool,
    /// Primary provider ID from default config.
    pub primary_provider_id: Option<String>,
    /// Primary model from default config.
    pub primary_model: Option<String>,
    /// Default config ID (null if no config).
    pub config_id: Option<String>,
    /// Default config strategy (null if no config).
    pub strategy: Option<String>,
    /// Features parsed from active config YAML.
    pub features: Option<RouteFeatures>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<RouteWithDefaultConfig> for RouteSummaryResponse {
    fn from(r: RouteWithDefaultConfig) -> Self {
        // Parse features from config YAML if available
        let features = r
            .config_yaml
            .as_ref()
            .map(|yaml| RouteFeatures::from_yaml(yaml));

        // Extract tags from metadata.tags if present
        let tags = r.metadata.as_ref().and_then(|m| {
            m.get("tags").and_then(|t| {
                t.as_array().map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
            })
        });

        RouteSummaryResponse {
            id: r.id,
            name: r.name,
            description: r.description,
            tags,
            enabled: r.enabled,
            primary_provider_id: r.primary_provider_id,
            primary_model: r.primary_model,
            config_id: r.config_id,
            strategy: r.strategy,
            features,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

/// Paginated routes response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RouteListResponse {
    pub routes: Vec<RouteSummaryResponse>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
}

impl From<PaginatedRoutes> for RouteListResponse {
    fn from(paginated: PaginatedRoutes) -> Self {
        RouteListResponse {
            routes: paginated
                .items
                .into_iter()
                .map(RouteSummaryResponse::from)
                .collect(),
            total: paginated.total,
            page: paginated.page,
            per_page: paginated.per_page,
            total_pages: paginated.total_pages,
        }
    }
}
