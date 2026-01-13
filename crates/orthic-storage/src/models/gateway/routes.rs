//! Route and RouteConfig entities and changesets.
//!
//! Routes are entry points for API requests (rate limiting buckets).
//! RouteConfigs define versioned routing logic via tags (latest, dev, canary, etc.).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

// Re-export shared types from orthic-route-protocol
pub use orthic_route_protocol::{
    RoutingTarget,
    RoutingConfig,
    RetryConfig,
    ParsedRouteConfig,
    LogLevel,
    LoggingConfig,
    RoutingStrategy,
};

/// Type alias for backwards compatibility
pub type RouteTarget = RoutingTarget;

// ============================================================
// Route Entity (Rate Limiting Bucket)
// ============================================================

/// Route entity - entry point for API requests.
///
/// Users reference routes by name in API calls: `model="finance-bot"` or `model="finance-bot:dev"`
/// Routes are metadata containers; all configuration (rate limits, pii_action, etc.) is in RouteConfig's config_yaml.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Route changeset for create/update operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RouteChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
    pub creator_id: Option<String>,
}

impl RouteChangeset {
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

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }
}

// ============================================================
// RouteConfig Entity (Versioned Routing Logic)
// ============================================================

/// RouteConfig entity - versioned routing configuration.
///
/// Each Route can have multiple RouteConfigs, identified by a tag.
/// The "latest" tag is the default when no tag is specified in the request.
/// Example tags: "latest", "dev", "canary", "v1.0", "experiment-a"
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RouteConfig {
    pub id: String,
    pub route_id: String,
    /// Version tag: latest, dev, canary, v1.0, etc.
    pub tag: String,
    /// Routing strategy: single, fallback, weighted, round_robin
    pub strategy: String,
    /// Full YAML configuration defining targets and routing behavior
    pub config_yaml: String,
    /// Denormalized cache of primary provider (parsed from config_yaml)
    pub primary_provider_id: Option<String>,
    /// Denormalized cache of primary model (parsed from config_yaml)
    pub primary_model: Option<String>,
    pub is_active: bool,
    pub metadata: Option<serde_json::Value>,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl RouteConfig {
    /// Get the routing strategy as enum.
    pub fn routing_strategy(&self) -> RoutingStrategy {
        RoutingStrategy::from_str(&self.strategy).unwrap_or_default()
    }
}

/// RouteConfig changeset for create/update operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RouteConfigChangeset {
    pub route_id: Option<String>,
    pub tag: Option<String>,
    pub strategy: Option<String>,
    pub config_yaml: Option<String>,
    pub primary_provider_id: Option<Option<String>>,
    pub primary_model: Option<Option<String>>,
    pub is_active: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
    pub creator_id: Option<String>,
}

impl RouteConfigChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn route_id(mut self, v: impl Into<String>) -> Self {
        self.route_id = Some(v.into());
        self
    }

    pub fn tag(mut self, v: impl Into<String>) -> Self {
        self.tag = Some(v.into());
        self
    }

    pub fn strategy(mut self, v: impl Into<String>) -> Self {
        self.strategy = Some(v.into());
        self
    }

    pub fn strategy_enum(mut self, v: RoutingStrategy) -> Self {
        self.strategy = Some(v.as_str().to_string());
        self
    }

    pub fn config_yaml(mut self, v: impl Into<String>) -> Self {
        self.config_yaml = Some(v.into());
        self
    }

    pub fn primary_provider_id(mut self, v: Option<String>) -> Self {
        self.primary_provider_id = Some(v);
        self
    }

    pub fn primary_model(mut self, v: Option<String>) -> Self {
        self.primary_model = Some(v);
        self
    }

    pub fn is_active(mut self, v: bool) -> Self {
        self.is_active = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }
}

// ============================================================
// YAML Config Types (for parsing config_yaml)
// Uses shared types from orthic-route-protocol
// ============================================================

/// Type alias for the shared RouteYamlConfig.
/// Uses ParsedRouteConfig from orthic-route-protocol.
pub type RouteYamlConfig = ParsedRouteConfig;

// ============================================================
// Route with Default Config (View)
// ============================================================

/// Route with its default (latest) config joined.
/// Maps to the `routes_with_default_config` view.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct RouteWithDefaultConfig {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    // Config fields (may be null if no latest config)
    pub config_id: Option<String>,
    pub strategy: Option<String>,
    pub config_yaml: Option<String>,
    pub primary_provider_id: Option<String>,
    pub primary_model: Option<String>,
}

impl RouteWithDefaultConfig {
    /// Check if the route has a default config.
    pub fn has_config(&self) -> bool {
        self.config_id.is_some()
    }

    /// Get the routing strategy if config exists.
    pub fn routing_strategy(&self) -> Option<RoutingStrategy> {
        self.strategy.as_ref().and_then(|s| match s.as_str() {
            "single" => Some(RoutingStrategy::Single),
            "fallback" => Some(RoutingStrategy::Fallback),
            "weighted" => Some(RoutingStrategy::Weighted),
            "round_robin" => Some(RoutingStrategy::RoundRobin),
            "semantic" => Some(RoutingStrategy::Semantic),
            "smart" => Some(RoutingStrategy::Smart),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_route_yaml_config_parse() {
        let yaml = r#"
routing:
  targets:
    - provider_id: prov_deepseek
      model: deepseek-chat
    - provider_id: prov_openai
      model: gpt-4o
      weight: 30
  retry:
    max_attempts: 2
    retry_on: [429, 500]
  timeout_secs: 30
logging:
  enabled: true
  level: full
"#;
        let config = RouteYamlConfig::from_yaml(yaml).unwrap();
        let routing = config.routing.unwrap();
        assert_eq!(routing.targets.len(), 2);
        assert_eq!(routing.targets[0].provider_id, "prov_deepseek");
        assert_eq!(routing.targets[0].model, "deepseek-chat");
        assert_eq!(routing.targets[1].weight, Some(30));
        assert_eq!(routing.retry.as_ref().unwrap().max_attempts, 2);
        assert_eq!(routing.timeout_secs, Some(30));
        let logging = config.logging.unwrap();
        assert_eq!(logging.enabled, Some(true));
    }

    #[test]
    fn test_route_yaml_config_minimal() {
        let yaml = r#"
routing:
  targets:
    - provider_id: prov_1
      model: model_1
"#;
        let config = RouteYamlConfig::from_yaml(yaml).unwrap();
        let routing = config.routing.unwrap();
        assert_eq!(routing.targets.len(), 1);
        assert!(routing.retry.is_none());
        assert!(routing.timeout_secs.is_none());
    }

    #[test]
    fn test_route_changeset_builder() {
        let changeset = RouteChangeset::new()
            .workspace_id("ws_123")
            .organization_id("org_456")
            .name("finance-bot")
            .enabled(true);

        assert_eq!(changeset.workspace_id, Some("ws_123".to_string()));
        assert_eq!(changeset.organization_id, Some("org_456".to_string()));
        assert_eq!(changeset.name, Some("finance-bot".to_string()));
        assert_eq!(changeset.enabled, Some(true));
    }

    #[test]
    fn test_route_config_changeset_builder() {
        let changeset = RouteConfigChangeset::new()
            .route_id("rt_123")
            .tag("dev")
            .strategy("fallback")
            .config_yaml("routing:\n  targets:\n    - provider_id: p1\n      model: m1")
            .is_active(true);

        assert_eq!(changeset.route_id, Some("rt_123".to_string()));
        assert_eq!(changeset.tag, Some("dev".to_string()));
        assert_eq!(changeset.strategy, Some("fallback".to_string()));
        assert_eq!(changeset.is_active, Some(true));
    }
}
