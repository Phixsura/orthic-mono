//! API key authentication using cached database storage.
//!
//! Uses `CachedStore` for high-performance lookups with immediate
//! cache invalidation via Redis Pub/Sub.

use orthic_common::{ErrorCode, OrthicError};
use orthic_storage::{hash_key, ApiKey, CachedStore, Endpoint, Provider, StorageError, Store};
use std::sync::Arc;

/// Resolved context from API key authentication.
#[derive(Debug, Clone)]
pub struct AuthContext {
    /// The API key record.
    pub api_key: ApiKey,
    /// The resolved endpoint.
    pub endpoint: Endpoint,
    /// The provider for this endpoint.
    pub provider: Provider,
}

/// API key authenticator using cached database store.
#[derive(Clone)]
pub struct ApiKeyAuth {
    cached_store: Arc<CachedStore>,
}

impl ApiKeyAuth {
    /// Create authenticator with cached store.
    pub fn new(cached_store: Arc<CachedStore>) -> Self {
        Self { cached_store }
    }

    /// Create authenticator from raw store (for backward compatibility).
    ///
    /// # Errors
    /// Always returns an error - use `new()` with `CachedStore` instead.
    #[deprecated(note = "Use new() with CachedStore instead")]
    pub fn from_store(_store: Store) -> Result<Self, OrthicError> {
        Err(OrthicError::new(
            ErrorCode::INTERNAL,
            "ApiKeyAuth requires CachedStore - use new() with CachedStore instead",
        ))
    }

    /// Validate an API key and resolve the endpoint.
    ///
    /// # Arguments
    /// * `key` - The raw API key (e.g., "sk-air-...")
    /// * `endpoint_id` - The endpoint ID from the model field
    ///
    /// # Returns
    /// * `Ok(AuthContext)` - Valid key with resolved endpoint and provider
    /// * `Err(OrthicError)` - Invalid key or unauthorized access
    pub async fn authenticate(
        &self,
        key: &str,
        endpoint_id: &str,
    ) -> Result<AuthContext, OrthicError> {
        // Hash the key for lookup
        let key_hash = hash_key(key);

        // Look up the API key (cached)
        let api_key = self
            .cached_store
            .get_api_key_by_hash(&key_hash)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    OrthicError::new(ErrorCode::UNAUTHORIZED, "invalid or expired API key")
                }
                _ => OrthicError::from(e),
            })?;

        // Check if endpoint is allowed for this key
        if let Some(ref allowed) = api_key.allowed_endpoint_ids {
            if !allowed.contains(&endpoint_id.to_string()) {
                return Err(OrthicError::new(
                    ErrorCode::FORBIDDEN,
                    "endpoint not allowed for this key",
                ));
            }
        }

        // Get the endpoint (cached)
        let endpoint = self
            .cached_store
            .get_endpoint(endpoint_id)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    OrthicError::new(ErrorCode::ENDPOINT_NOT_FOUND, "endpoint not found")
                }
                _ => OrthicError::from(e),
            })?;

        // Verify ownership: API key and endpoint must belong to same owner
        if api_key.owner_id != endpoint.owner_id {
            return Err(OrthicError::new(
                ErrorCode::FORBIDDEN,
                "endpoint not allowed for this key",
            ));
        }

        // Get the provider (cached)
        let provider = self
            .cached_store
            .get_provider(&endpoint.provider_id)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => {
                    OrthicError::new(ErrorCode::PROVIDER_NOT_FOUND, "provider not found")
                }
                _ => OrthicError::from(e),
            })?;

        // Update last used timestamp in background
        let cached_store = self.cached_store.clone();
        let key_id = api_key.id.clone();
        tokio::spawn(async move {
            if let Err(e) = cached_store.update_api_key_last_used(&key_id).await {
                tracing::warn!(
                    key_id = %key_id,
                    error = %e,
                    "Failed to update API key last_used timestamp"
                );
            }
        });

        Ok(AuthContext {
            api_key,
            endpoint,
            provider,
        })
    }

    /// Get underlying cached store reference.
    pub fn cached_store(&self) -> &CachedStore {
        &self.cached_store
    }

    /// Get underlying store reference (for operations that bypass cache).
    pub fn store(&self) -> &Store {
        self.cached_store.store()
    }
}
