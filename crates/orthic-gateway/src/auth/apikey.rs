//! API key authentication using cached database storage.
//!
//! Uses `GatewayCache` for high-performance lookups with immediate
//! cache invalidation via Redis Pub/Sub.

use orthic_common::{ErrorCode, OrthicError};
use orthic_storage::{
    hash_key, ApiKey, GatewayCache, Provider, Route, RouteConfig, StorageError, Store,
};
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

/// Resolved context from API key authentication.
#[derive(Debug, Clone)]
pub struct AuthContext {
    /// The API key record.
    pub api_key: ApiKey,
    /// The resolved route.
    pub route: Route,
    /// The resolved route config.
    pub route_config: RouteConfig,
    /// The provider for this route.
    pub provider: Provider,
}

/// API key authenticator using cached database store.
#[derive(Clone)]
pub struct ApiKeyAuth {
    gateway_cache: Arc<GatewayCache>,
}

impl ApiKeyAuth {
    /// Create authenticator with cached store.
    pub fn new(gateway_cache: Arc<GatewayCache>) -> Self {
        Self { gateway_cache }
    }

    /// Create authenticator from raw store (for backward compatibility).
    ///
    /// # Errors
    /// Always returns an error - use `new()` with `GatewayCache` instead.
    #[deprecated(note = "Use new() with GatewayCache instead")]
    pub fn from_store(_store: Store) -> Result<Self, OrthicError> {
        Err(OrthicError::new(
            ErrorCode::INTERNAL,
            "ApiKeyAuth requires GatewayCache - use new() with GatewayCache instead",
        ))
    }

    /// Validate an API key and resolve the route.
    ///
    /// # Arguments
    /// * `key` - The raw API key (e.g., "sk-air-...")
    /// * `route_name` - The route name from the model field
    /// * `tag` - Optional tag (defaults to "latest")
    ///
    /// # Returns
    /// * `Ok(AuthContext)` - Valid key with resolved route and provider
    /// * `Err(OrthicError)` - Invalid key or unauthorized access
    pub async fn authenticate(
        &self,
        key: &str,
        route_name: &str,
        tag: Option<&str>,
    ) -> Result<AuthContext, OrthicError> {
        debug_!(route_name = %route_name, tag = ?tag, "Authenticating API key");
        // Hash the key for lookup
        let key_hash = hash_key(key);

        // Look up the API key (cached)
        let api_key = self
            .gateway_cache
            .get_api_key_by_hash(&key_hash)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    warn_!(route_name = %route_name, "API key not found or expired");
                    OrthicError::new(ErrorCode::UNAUTHORIZED, "invalid or expired API key")
                }
                _ => OrthicError::from(e),
            })?;

        // Validate key is enabled and not expired (defense-in-depth against stale cache)
        if !api_key.enabled {
            warn_!(key_id = %api_key.id, "API key is disabled");
            return Err(OrthicError::new(
                ErrorCode::UNAUTHORIZED,
                "API key is disabled",
            ));
        }
        if let Some(ref expires_at) = api_key.expires_at {
            if *expires_at < chrono::Utc::now() {
                warn_!(key_id = %api_key.id, "API key has expired");
                return Err(OrthicError::new(
                    ErrorCode::KEY_EXPIRED,
                    "API key has expired",
                ));
            }
        }

        // Resolve the route (cached)
        let (route, route_config) = self
            .gateway_cache
            .resolve_route(&api_key.workspace_id, route_name, tag)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    warn_!(route_name = %route_name, "Route not found");
                    OrthicError::new(ErrorCode::ROUTE_NOT_FOUND, "route not found")
                }
                _ => OrthicError::from(e),
            })?;

        // Check if route is allowed for this key
        if let Some(ref allowed) = api_key.allowed_route_ids {
            if !allowed.contains(&route.id) {
                warn_!(key_id = %api_key.id, route_id = %route.id, "Route not in allowed list");
                return Err(OrthicError::new(
                    ErrorCode::FORBIDDEN,
                    "route not allowed for this key",
                ));
            }
        }

        // Get the provider (cached)
        let provider_id = route_config.primary_provider_id.as_ref().ok_or_else(|| {
            warn_!(route_id = %route.id, "Route config has no primary provider");
            OrthicError::new(
                ErrorCode::PROVIDER_NOT_FOUND,
                "route has no provider configured",
            )
        })?;

        let provider = self
            .gateway_cache
            .get_provider(provider_id)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    warn_!(provider_id = %provider_id, "Provider not found");
                    OrthicError::new(ErrorCode::PROVIDER_NOT_FOUND, "provider not found")
                }
                _ => OrthicError::from(e),
            })?;

        // Update last used timestamp in background
        let gateway_cache = self.gateway_cache.clone();
        let key_id = api_key.id.clone();
        tokio::spawn(async move {
            if let Err(e) = gateway_cache.update_api_key_last_used(&key_id).await {
                warn_!(
                    key_id = %key_id,
                    error = %e,
                    "Failed to update API key last_used timestamp"
                );
            }
        });

        debug_!(key_id = %api_key.id, route_id = %route.id, provider_id = %provider.id, "API key authenticated");
        Ok(AuthContext {
            api_key,
            route,
            route_config,
            provider,
        })
    }

    /// Get underlying cached store reference.
    pub fn gateway_cache(&self) -> &GatewayCache {
        &self.gateway_cache
    }

    /// Get underlying store reference (for operations that bypass cache).
    pub fn store(&self) -> &Store {
        self.gateway_cache.store()
    }
}
