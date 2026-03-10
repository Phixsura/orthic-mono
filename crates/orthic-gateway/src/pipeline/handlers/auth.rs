//! Authentication handler.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::smart::ProviderMetrics;
use crate::routing::{ParsedRouteConfig, ResolvedTarget, RoutingTarget};
use async_trait::async_trait;
use orthic_common::ErrorCode;
use orthic_storage::{
    hash_key, ApiKey, GatewayCache, Provider, ProviderKey, Route, RouteConfig, StorageError,
};
use orthic_telemetry::{debug_, metrics, warn_};
use std::sync::Arc;

/// Authentication context for route-based requests.
///
/// Contains all resolved entities needed for request processing.
/// Created by AuthHandler after successful authentication.
#[derive(Debug, Clone)]
pub struct RouteAuthContext {
    /// The validated API key.
    pub api_key: ApiKey,
    /// The resolved route (rate limiting bucket).
    pub route: Route,
    /// The active route config (routing logic).
    pub route_config: RouteConfig,
    /// Pre-parsed configuration for guardrails, prompt, transform, etc.
    pub parsed_config: ParsedRouteConfig,
    /// The resolved primary provider.
    pub provider: Provider,
    /// The resolved target (provider + model).
    pub target: ResolvedTarget,
    /// The selected provider key (if using multi-key rotation).
    /// When set, this key's encrypted_key should be used instead of provider.api_key_encrypted.
    pub selected_provider_key: Option<ProviderKey>,
}

/// Handler for API key authentication and route resolution.
pub struct AuthHandler {
    gateway_cache: Arc<GatewayCache>,
    provider_metrics: Arc<ProviderMetrics>,
}

impl AuthHandler {
    pub fn new(gateway_cache: Arc<GatewayCache>) -> Self {
        Self {
            gateway_cache,
            provider_metrics: Arc::new(ProviderMetrics::new()),
        }
    }

    /// Create with shared provider metrics for smart routing.
    pub fn with_metrics(
        gateway_cache: Arc<GatewayCache>,
        provider_metrics: Arc<ProviderMetrics>,
    ) -> Self {
        Self {
            gateway_cache,
            provider_metrics,
        }
    }

    /// Parse the model field into route name and optional tag.
    ///
    /// # Examples
    /// - `"finance-bot"` -> `("finance-bot", None)`
    /// - `"finance-bot:dev"` -> `("finance-bot", Some("dev"))`
    fn parse_model_field(model: &str) -> (&str, Option<&str>) {
        if let Some(colon_pos) = model.rfind(':') {
            let (name, tag_with_colon) = model.split_at(colon_pos);
            let tag = &tag_with_colon[1..]; // Skip the colon
            if !tag.is_empty() && !name.is_empty() {
                return (name, Some(tag));
            }
        }
        (model, None)
    }

    /// Authenticate API key and resolve route.
    async fn authenticate(
        &self,
        api_key: &str,
        model: &str,
    ) -> Result<RouteAuthContext, OrthicError> {
        // Parse model field
        let (route_name, tag) = Self::parse_model_field(model);

        // Hash the key for lookup
        let key_hash = hash_key(api_key);

        // Look up the API key (cached)
        let api_key_record = self
            .gateway_cache
            .get_api_key_by_hash(&key_hash)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    OrthicError::new(ErrorCode::UNAUTHORIZED, "invalid or expired API key")
                }
                _ => OrthicError::from(e),
            })?;

        // Resolve route by name and tag (cached)
        let (route, route_config) = self
            .gateway_cache
            .resolve_route(&api_key_record.workspace_id, route_name, tag)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => OrthicError::new(
                    ErrorCode::ROUTE_NOT_FOUND,
                    format!("route not found: {}", route_name),
                ),
                _ => OrthicError::from(e),
            })?;

        // Check if route is allowed for this key
        if let Some(ref allowed) = api_key_record.allowed_route_ids {
            if !allowed.contains(&route.id) {
                return Err(OrthicError::new(
                    ErrorCode::FORBIDDEN,
                    "route not allowed for this key",
                ));
            }
        }

        // Verify ownership: API key and route must belong to same workspace
        if api_key_record.workspace_id != route.workspace_id {
            return Err(OrthicError::new(
                ErrorCode::FORBIDDEN,
                "route not allowed for this key",
            ));
        }

        // Check if route is enabled
        if !route.enabled {
            return Err(OrthicError::new(
                ErrorCode::ROUTE_DISABLED,
                "route is disabled",
            ));
        }

        // Check if config is active
        if !route_config.is_active {
            return Err(OrthicError::new(
                ErrorCode::ROUTE_CONFIG_INACTIVE,
                format!("route config '{}' is inactive", route_config.tag),
            ));
        }

        // Parse complete route config from YAML
        let parsed_config =
            ParsedRouteConfig::from_yaml(&route_config.config_yaml).map_err(|e| {
                OrthicError::new(
                    ErrorCode::INVALID_CONFIG,
                    format!("invalid route config: {}", e),
                )
            })?;

        // Use routing section for target selection
        // Always pass route_id for per-route round-robin counter isolation
        let routing_config = parsed_config
            .routing
            .as_ref()
            .map(|r| {
                crate::routing::RoutingConfig::with_route_id(r.targets.clone(), route.id.clone())
            })
            .unwrap_or_else(|| {
                crate::routing::RoutingConfig::with_route_id(vec![], route.id.clone())
            });

        // Select target based on strategy
        let strategy = route_config.routing_strategy();
        let selected_target = if matches!(strategy, orthic_storage::RoutingStrategy::Smart) {
            let smart_config = parsed_config
                .routing
                .as_ref()
                .and_then(|r| r.smart.as_ref());
            routing_config
                .select_target_smart(smart_config, Some(&self.provider_metrics))
                .ok_or_else(|| {
                    OrthicError::new(ErrorCode::INVALID_CONFIG, "no targets configured")
                })?
        } else {
            routing_config.select_target(strategy).ok_or_else(|| {
                OrthicError::new(ErrorCode::INVALID_CONFIG, "no targets configured")
            })?
        };

        // Build resolved target with fallbacks if using fallback strategy
        let target = if matches!(strategy, orthic_storage::RoutingStrategy::Fallback) {
            let fallbacks: Vec<RoutingTarget> = routing_config
                .fallback_targets()
                .skip(1) // Skip primary target
                .cloned()
                .collect();
            ResolvedTarget::with_fallbacks(
                selected_target.provider_id.clone(),
                selected_target.model.clone(),
                fallbacks,
            )
        } else {
            ResolvedTarget::new(
                selected_target.provider_id.clone(),
                selected_target.model.clone(),
            )
        };

        // Get the primary provider (cached)
        let provider = self
            .gateway_cache
            .get_provider(&target.provider_id)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    OrthicError::new(ErrorCode::PROVIDER_NOT_FOUND, "provider not found")
                }
                _ => OrthicError::from(e),
            })?;

        // Update last used timestamp in background
        let gateway_cache = self.gateway_cache.clone();
        let key_id = api_key_record.id.clone();
        tokio::spawn(async move {
            if let Err(e) = gateway_cache.update_api_key_last_used(&key_id).await {
                tracing::warn!(
                    key_id = %key_id,
                    error = %e,
                    "Failed to update API key last_used timestamp"
                );
            }
        });

        Ok(RouteAuthContext {
            api_key: api_key_record,
            route,
            route_config,
            parsed_config,
            provider,
            target,
            selected_provider_key: None, // Will be set by ProviderKeyHandler if multi-key is enabled
        })
    }
}

#[async_trait]
impl Handler<PipelineContext> for AuthHandler {
    fn name(&self) -> &'static str {
        "auth"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let api_key = ctx.api_key().ok_or_else(|| {
            metrics::record_security_check(
                "unknown", "unknown", "unknown", "api_key", "failed", "none",
            );
            OrthicError::unauthorized("API key not provided")
        })?;

        // Get model field from request (format: "route_name" or "route_name:tag")
        let model = ctx
            .request()
            .map(|r| r.model.as_str())
            .ok_or_else(|| OrthicError::internal("request not set in context"))?;

        debug_!(
            logid = %ctx.logid,
            model = %model,
            "authenticating request"
        );

        // Authenticate and resolve route
        let auth_ctx = match self.authenticate(api_key, model).await {
            Ok(ctx) => {
                metrics::record_security_check(
                    &ctx.api_key.organization_id,
                    &ctx.api_key.workspace_id,
                    &ctx.route.id,
                    "api_key",
                    "passed",
                    "none",
                );

                // Record route match metrics
                let route_labels = metrics::RouteLabels {
                    org_id: &ctx.api_key.organization_id,
                    workspace_id: &ctx.api_key.workspace_id,
                    route_id: &ctx.route.id,
                };
                metrics::record_route_match(&route_labels);

                // Record routing decision metrics with actual strategy
                let strategy = ctx.route_config.routing_strategy();
                metrics::record_routing_decision(
                    &ctx.api_key.organization_id,
                    &ctx.api_key.workspace_id,
                    &ctx.route.id,
                    strategy.as_str(),
                    &ctx.provider.provider_type,
                    &ctx.target.model,
                    "primary", // selection_reason
                );

                ctx
            }
            Err(e) => {
                warn_!(
                    logid = %ctx.logid,
                    model = %model,
                    error_code = %e.code,
                    error = %e.message,
                    "authentication failed"
                );
                metrics::record_security_check(
                    "unknown", "unknown", "unknown", "api_key", "failed", "none",
                );
                return Err(e);
            }
        };

        debug_!(
            logid = %ctx.logid,
            api_key_id = %auth_ctx.api_key.id,
            route_id = %auth_ctx.route.id,
            route_config_id = %auth_ctx.route_config.id,
            provider_id = %auth_ctx.provider.id,
            target_model = %auth_ctx.target.model,
            "authentication successful"
        );

        ctx.set_auth(auth_ctx);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_model_field_simple_name() {
        let (name, tag) = AuthHandler::parse_model_field("finance-bot");
        assert_eq!(name, "finance-bot");
        assert!(tag.is_none());
    }

    #[test]
    fn test_parse_model_field_with_tag() {
        let (name, tag) = AuthHandler::parse_model_field("finance-bot:dev");
        assert_eq!(name, "finance-bot");
        assert_eq!(tag, Some("dev"));
    }

    #[test]
    fn test_parse_model_field_with_latest_tag() {
        let (name, tag) = AuthHandler::parse_model_field("my-route:latest");
        assert_eq!(name, "my-route");
        assert_eq!(tag, Some("latest"));
    }

    #[test]
    fn test_parse_model_field_with_canary_tag() {
        let (name, tag) = AuthHandler::parse_model_field("production-route:canary");
        assert_eq!(name, "production-route");
        assert_eq!(tag, Some("canary"));
    }

    #[test]
    fn test_parse_model_field_empty_tag() {
        // "route:" with empty tag should treat as no tag
        let (name, tag) = AuthHandler::parse_model_field("route:");
        assert_eq!(name, "route:");
        assert!(tag.is_none());
    }

    #[test]
    fn test_parse_model_field_empty_name() {
        // ":tag" with empty name should treat as full string
        let (name, tag) = AuthHandler::parse_model_field(":tag");
        assert_eq!(name, ":tag");
        assert!(tag.is_none());
    }

    #[test]
    fn test_parse_model_field_multiple_colons() {
        // "name:tag:extra" should split on LAST colon
        let (name, tag) = AuthHandler::parse_model_field("name:tag:extra");
        assert_eq!(name, "name:tag");
        assert_eq!(tag, Some("extra"));
    }

    #[test]
    fn test_parse_model_field_hyphenated_name() {
        let (name, tag) = AuthHandler::parse_model_field("my-complex-route-name");
        assert_eq!(name, "my-complex-route-name");
        assert!(tag.is_none());
    }

    #[test]
    fn test_parse_model_field_underscored_name() {
        let (name, tag) = AuthHandler::parse_model_field("chat_completion_v2:staging");
        assert_eq!(name, "chat_completion_v2");
        assert_eq!(tag, Some("staging"));
    }

    #[test]
    fn test_parse_model_field_numeric_tag() {
        let (name, tag) = AuthHandler::parse_model_field("route:v2");
        assert_eq!(name, "route");
        assert_eq!(tag, Some("v2"));
    }
}
