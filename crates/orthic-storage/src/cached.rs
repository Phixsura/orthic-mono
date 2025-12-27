//! Cached storage layer with Redis Pub/Sub-based invalidation.
//!
//! Provides hot configuration reload support with immediate effect.
//! Configuration changes are broadcast via Redis Pub/Sub to all gateway instances.
//!
//! # Architecture
//!
//! ```text
//! Gateway Instance A                    Gateway Instance B
//! ┌─────────────────┐                   ┌─────────────────┐
//! │  CachedStore    │                   │  CachedStore    │
//! │  ┌───────────┐  │                   │  ┌───────────┐  │
//! │  │Moka Cache │  │  Redis Pub/Sub    │  │Moka Cache │  │
//! │  └─────┬─────┘  │◄─────────────────►│  └─────┬─────┘  │
//! └────────┼────────┘                   └────────┼────────┘
//!          │                                     │
//!          └──────────────┬──────────────────────┘
//!                         ▼
//!                    PostgreSQL
//! ```

use crate::models::{ApiKey, Endpoint, Provider};
use crate::{StorageError, Store};
use moka::future::Cache;
use orthic_common::redis_keys;
use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Client};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

/// Default TTL for configuration cache entries (as backup).
const DEFAULT_TTL_SECS: u64 = 300;

/// Default maximum cache entries.
const DEFAULT_MAX_CAPACITY: u64 = 10_000;

/// Cache invalidation message types.
#[derive(Debug, Clone)]
pub enum InvalidationMessage {
    Provider(String),
    Endpoint(String),
    ApiKey(String),
    All,
}

impl InvalidationMessage {
    fn to_redis_message(&self) -> String {
        match self {
            Self::Provider(id) => format!("provider:{}", id),
            Self::Endpoint(id) => format!("endpoint:{}", id),
            Self::ApiKey(hash) => format!("apikey:{}", hash),
            Self::All => "all".to_string(),
        }
    }

    fn from_redis_message(msg: &str) -> Option<Self> {
        if msg == "all" {
            return Some(Self::All);
        }
        if let Some(id) = msg.strip_prefix("provider:") {
            return Some(Self::Provider(id.to_string()));
        }
        if let Some(id) = msg.strip_prefix("endpoint:") {
            return Some(Self::Endpoint(id.to_string()));
        }
        if let Some(hash) = msg.strip_prefix("apikey:") {
            return Some(Self::ApiKey(hash.to_string()));
        }
        None
    }
}

/// Cache configuration.
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// TTL for provider cache entries (backup expiration).
    pub provider_ttl: Duration,
    /// TTL for endpoint cache entries (backup expiration).
    pub endpoint_ttl: Duration,
    /// TTL for API key cache entries (backup expiration).
    pub api_key_ttl: Duration,
    /// Maximum capacity for each cache.
    pub max_capacity: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            provider_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            endpoint_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            api_key_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            max_capacity: DEFAULT_MAX_CAPACITY,
        }
    }
}

impl CacheConfig {
    /// Create config with custom TTL for all caches.
    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            provider_ttl: ttl,
            endpoint_ttl: ttl,
            api_key_ttl: ttl,
            max_capacity: DEFAULT_MAX_CAPACITY,
        }
    }
}

/// Cache metrics for monitoring.
#[derive(Debug, Clone, Default)]
pub struct CacheMetrics {
    pub provider_hits: u64,
    pub provider_misses: u64,
    pub endpoint_hits: u64,
    pub endpoint_misses: u64,
    pub api_key_hits: u64,
    pub api_key_misses: u64,
    pub invalidations_sent: u64,
    pub invalidations_received: u64,
}

/// Cached storage wrapper with Redis Pub/Sub invalidation.
///
/// Wraps `Store` with moka caches for high-frequency lookups.
/// Uses Redis Pub/Sub for immediate cross-instance cache invalidation.
#[derive(Clone)]
pub struct CachedStore {
    store: Store,
    redis: ConnectionManager,
    providers: Cache<String, Provider>,
    endpoints: Cache<String, Endpoint>,
    api_keys: Cache<String, ApiKey>,
    // Metrics counters
    provider_hits: Arc<AtomicU64>,
    provider_misses: Arc<AtomicU64>,
    endpoint_hits: Arc<AtomicU64>,
    endpoint_misses: Arc<AtomicU64>,
    api_key_hits: Arc<AtomicU64>,
    api_key_misses: Arc<AtomicU64>,
    invalidations_sent: Arc<AtomicU64>,
    invalidations_received: Arc<AtomicU64>,
    // Shutdown signal
    shutdown_tx: broadcast::Sender<()>,
}

impl CachedStore {
    /// Create a new cached store.
    pub async fn new(store: Store, redis_url: &str) -> Result<Self, StorageError> {
        Self::with_config(store, redis_url, CacheConfig::default()).await
    }

    /// Create a new cached store with custom configuration.
    pub async fn with_config(
        store: Store,
        redis_url: &str,
        config: CacheConfig,
    ) -> Result<Self, StorageError> {
        let client = Client::open(redis_url)
            .map_err(|e| StorageError::Redis(format!("failed to open redis: {}", e)))?;
        let redis = ConnectionManager::new(client)
            .await
            .map_err(|e| StorageError::Redis(format!("failed to connect redis: {}", e)))?;

        let (shutdown_tx, _) = broadcast::channel(1);

        let cached = Self {
            store,
            redis,
            providers: Cache::builder()
                .max_capacity(config.max_capacity)
                .time_to_live(config.provider_ttl)
                .build(),
            endpoints: Cache::builder()
                .max_capacity(config.max_capacity)
                .time_to_live(config.endpoint_ttl)
                .build(),
            api_keys: Cache::builder()
                .max_capacity(config.max_capacity)
                .time_to_live(config.api_key_ttl)
                .build(),
            provider_hits: Arc::new(AtomicU64::new(0)),
            provider_misses: Arc::new(AtomicU64::new(0)),
            endpoint_hits: Arc::new(AtomicU64::new(0)),
            endpoint_misses: Arc::new(AtomicU64::new(0)),
            api_key_hits: Arc::new(AtomicU64::new(0)),
            api_key_misses: Arc::new(AtomicU64::new(0)),
            invalidations_sent: Arc::new(AtomicU64::new(0)),
            invalidations_received: Arc::new(AtomicU64::new(0)),
            shutdown_tx,
        };

        Ok(cached)
    }

    /// Start the invalidation subscriber.
    /// This should be called once after creating the CachedStore.
    pub fn start_invalidation_subscriber(&self, redis_url: &str) {
        let redis_url = redis_url.to_string();
        let providers = self.providers.clone();
        let endpoints = self.endpoints.clone();
        let api_keys = self.api_keys.clone();
        let invalidations_received = self.invalidations_received.clone();
        let mut shutdown_rx = self.shutdown_tx.subscribe();

        tokio::spawn(async move {
            let client = match Client::open(redis_url.as_str()) {
                Ok(c) => c,
                Err(e) => {
                    tracing::error!("failed to open redis for subscriber: {}", e);
                    return;
                }
            };

            let mut pubsub = match client.get_async_pubsub().await {
                Ok(p) => p,
                Err(e) => {
                    tracing::error!("failed to get pubsub connection: {}", e);
                    return;
                }
            };

            if let Err(e) = pubsub
                .subscribe(redis_keys::cache::INVALIDATION_CHANNEL)
                .await
            {
                tracing::error!("failed to subscribe to invalidation channel: {}", e);
                return;
            }

            tracing::info!("cache invalidation subscriber started");

            let mut stream = pubsub.into_on_message();
            loop {
                tokio::select! {
                    msg = stream.next() => {
                        match msg {
                            Some(msg) => {
                                let payload: String = match msg.get_payload() {
                                    Ok(p) => p,
                                    Err(_) => continue,
                                };

                                if let Some(invalidation) = InvalidationMessage::from_redis_message(&payload) {
                                    invalidations_received.fetch_add(1, Ordering::Relaxed);
                                    match invalidation {
                                        InvalidationMessage::Provider(id) => {
                                            providers.invalidate(&id).await;
                                            tracing::debug!("invalidated provider cache: {}", id);
                                        }
                                        InvalidationMessage::Endpoint(id) => {
                                            endpoints.invalidate(&id).await;
                                            tracing::debug!("invalidated endpoint cache: {}", id);
                                        }
                                        InvalidationMessage::ApiKey(hash) => {
                                            api_keys.invalidate(&hash).await;
                                            tracing::debug!("invalidated api_key cache");
                                        }
                                        InvalidationMessage::All => {
                                            providers.invalidate_all();
                                            endpoints.invalidate_all();
                                            api_keys.invalidate_all();
                                            tracing::info!("invalidated all caches");
                                        }
                                    }
                                }
                            }
                            None => {
                                tracing::warn!("pubsub stream ended");
                                break;
                            }
                        }
                    }
                    _ = shutdown_rx.recv() => {
                        tracing::info!("cache invalidation subscriber shutting down");
                        break;
                    }
                }
            }
        });
    }

    /// Get the underlying store for operations that bypass cache.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Get cache metrics.
    pub fn metrics(&self) -> CacheMetrics {
        CacheMetrics {
            provider_hits: self.provider_hits.load(Ordering::Relaxed),
            provider_misses: self.provider_misses.load(Ordering::Relaxed),
            endpoint_hits: self.endpoint_hits.load(Ordering::Relaxed),
            endpoint_misses: self.endpoint_misses.load(Ordering::Relaxed),
            api_key_hits: self.api_key_hits.load(Ordering::Relaxed),
            api_key_misses: self.api_key_misses.load(Ordering::Relaxed),
            invalidations_sent: self.invalidations_sent.load(Ordering::Relaxed),
            invalidations_received: self.invalidations_received.load(Ordering::Relaxed),
        }
    }

    /// Broadcast cache invalidation to all instances.
    async fn broadcast_invalidation(&self, msg: InvalidationMessage) {
        let mut redis = self.redis.clone();
        let payload = msg.to_redis_message();
        if let Err(e) = redis
            .publish::<_, _, ()>(redis_keys::cache::INVALIDATION_CHANNEL, &payload)
            .await
        {
            tracing::warn!("failed to broadcast cache invalidation: {}", e);
        } else {
            self.invalidations_sent.fetch_add(1, Ordering::Relaxed);
        }
    }

    // ========================================================
    // Cached read operations
    // ========================================================

    /// Get provider by ID with caching.
    pub async fn get_provider(&self, id: &str) -> Result<Provider, StorageError> {
        let key = id.to_string();

        if let Some(provider) = self.providers.get(&key).await {
            self.provider_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(provider);
        }

        self.provider_misses.fetch_add(1, Ordering::Relaxed);
        let provider = self.store.get_provider(id).await?;
        self.providers.insert(key, provider.clone()).await;
        Ok(provider)
    }

    /// Get endpoint by ID with caching.
    pub async fn get_endpoint(&self, id: &str) -> Result<Endpoint, StorageError> {
        let key = id.to_string();

        if let Some(endpoint) = self.endpoints.get(&key).await {
            self.endpoint_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(endpoint);
        }

        self.endpoint_misses.fetch_add(1, Ordering::Relaxed);
        let endpoint = self.store.get_endpoint(id).await?;
        self.endpoints.insert(key, endpoint.clone()).await;
        Ok(endpoint)
    }

    /// Get API key by hash with caching.
    pub async fn get_api_key_by_hash(&self, hash: &str) -> Result<ApiKey, StorageError> {
        let key = hash.to_string();

        if let Some(api_key) = self.api_keys.get(&key).await {
            self.api_key_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(api_key);
        }

        self.api_key_misses.fetch_add(1, Ordering::Relaxed);
        let api_key = self.store.get_api_key_by_hash(hash).await?;
        self.api_keys.insert(key, api_key.clone()).await;
        Ok(api_key)
    }

    // ========================================================
    // Write-through operations (invalidate cache on write)
    // ========================================================

    /// Update provider and broadcast invalidation.
    pub async fn update_provider(
        &self,
        id: &str,
        name: Option<&str>,
        api_key: Option<&str>,
        enabled: Option<bool>,
    ) -> Result<Provider, StorageError> {
        let provider = self
            .store
            .update_provider(id, name, api_key, enabled)
            .await?;
        self.broadcast_invalidation(InvalidationMessage::Provider(id.to_string()))
            .await;
        Ok(provider)
    }

    /// Delete provider and broadcast invalidation.
    pub async fn delete_provider(&self, id: &str) -> Result<(), StorageError> {
        self.store.delete_provider(id).await?;
        self.broadcast_invalidation(InvalidationMessage::Provider(id.to_string()))
            .await;
        Ok(())
    }

    /// Update endpoint and broadcast invalidation.
    pub async fn update_endpoint(
        &self,
        id: &str,
        rpm_limit: Option<i32>,
        tpm_limit: Option<i32>,
        enabled: Option<bool>,
    ) -> Result<Endpoint, StorageError> {
        let endpoint = self
            .store
            .update_endpoint(id, rpm_limit, tpm_limit, enabled)
            .await?;
        self.broadcast_invalidation(InvalidationMessage::Endpoint(id.to_string()))
            .await;
        Ok(endpoint)
    }

    /// Delete endpoint and broadcast invalidation.
    pub async fn delete_endpoint(&self, id: &str) -> Result<(), StorageError> {
        self.store.delete_endpoint(id).await?;
        self.broadcast_invalidation(InvalidationMessage::Endpoint(id.to_string()))
            .await;
        Ok(())
    }

    /// Revoke API key and broadcast invalidation.
    pub async fn revoke_api_key_with_hash(&self, id: &str, hash: &str) -> Result<(), StorageError> {
        self.store.revoke_api_key(id).await?;
        self.broadcast_invalidation(InvalidationMessage::ApiKey(hash.to_string()))
            .await;
        Ok(())
    }

    /// Delete API key and broadcast invalidation.
    pub async fn delete_api_key_with_hash(&self, id: &str, hash: &str) -> Result<(), StorageError> {
        self.store.delete_api_key(id).await?;
        self.broadcast_invalidation(InvalidationMessage::ApiKey(hash.to_string()))
            .await;
        Ok(())
    }

    /// Invalidate all caches across all instances.
    pub async fn invalidate_all(&self) {
        self.broadcast_invalidation(InvalidationMessage::All).await;
    }

    // ========================================================
    // Passthrough operations (no caching needed)
    // ========================================================

    /// List providers (no caching, infrequent operation).
    pub async fn list_providers(
        &self,
        owner_id: Option<&str>,
    ) -> Result<Vec<Provider>, StorageError> {
        self.store.list_providers(owner_id).await
    }

    /// List endpoints (no caching, infrequent operation).
    pub async fn list_endpoints(&self, owner_id: &str) -> Result<Vec<Endpoint>, StorageError> {
        self.store.list_endpoints(owner_id).await
    }

    /// List API keys (no caching, infrequent operation).
    pub async fn list_api_keys(&self, owner_id: &str) -> Result<Vec<ApiKey>, StorageError> {
        self.store.list_api_keys(owner_id).await
    }

    /// Create provider (passthrough).
    pub async fn create_provider(
        &self,
        p: crate::models::ProviderChangeset,
    ) -> Result<Provider, StorageError> {
        self.store.create_provider(p).await
    }

    /// Create endpoint (passthrough).
    pub async fn create_endpoint(
        &self,
        e: crate::models::EndpointChangeset,
    ) -> Result<Endpoint, StorageError> {
        self.store.create_endpoint(e).await
    }

    /// Create API key (passthrough).
    pub async fn create_api_key(
        &self,
        k: crate::models::ApiKeyChangeset,
    ) -> Result<crate::models::ApiKeyWithSecret, StorageError> {
        self.store.create_api_key(k).await
    }

    /// Update API key last used (fire-and-forget, no cache invalidation needed).
    pub async fn update_api_key_last_used(&self, id: &str) -> Result<(), StorageError> {
        self.store.update_api_key_last_used(id).await
    }

    /// Record usage (no caching needed).
    pub async fn record_usage(
        &self,
        u: crate::models::UsageRecordChangeset,
    ) -> Result<i64, StorageError> {
        self.store.record_usage(u).await
    }

    /// Revoke API key (without hash - TTL will handle invalidation).
    pub async fn revoke_api_key(&self, id: &str) -> Result<(), StorageError> {
        self.store.revoke_api_key(id).await
    }

    /// Delete API key (without hash - TTL will handle invalidation).
    pub async fn delete_api_key(&self, id: &str) -> Result<(), StorageError> {
        self.store.delete_api_key(id).await
    }
}

use futures::StreamExt;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalidation_message_roundtrip() {
        let cases = vec![
            InvalidationMessage::Provider("prov_123".to_string()),
            InvalidationMessage::Endpoint("ep_456".to_string()),
            InvalidationMessage::ApiKey("abc123hash".to_string()),
            InvalidationMessage::All,
        ];

        for msg in cases {
            let serialized = msg.to_redis_message();
            let deserialized = InvalidationMessage::from_redis_message(&serialized);
            assert!(deserialized.is_some());
        }
    }

    #[test]
    fn test_cache_config_default() {
        let config = CacheConfig::default();
        assert_eq!(config.provider_ttl, Duration::from_secs(300));
        assert_eq!(config.endpoint_ttl, Duration::from_secs(300));
        assert_eq!(config.api_key_ttl, Duration::from_secs(300));
    }
}
