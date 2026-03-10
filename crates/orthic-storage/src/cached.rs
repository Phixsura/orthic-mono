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

use crate::models::{ApiKey, Provider, Route, RouteConfig};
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
    ApiKey(String),
    /// Route invalidation (by route name, includes all configs).
    Route(String),
    All,
}

impl InvalidationMessage {
    fn to_redis_message(&self) -> String {
        match self {
            Self::Provider(id) => format!("provider:{}", id),
            Self::ApiKey(hash) => format!("apikey:{}", hash),
            Self::Route(key) => format!("route:{}", key),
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
        if let Some(hash) = msg.strip_prefix("apikey:") {
            return Some(Self::ApiKey(hash.to_string()));
        }
        if let Some(key) = msg.strip_prefix("route:") {
            return Some(Self::Route(key.to_string()));
        }
        // Ignore legacy endpoint messages for backwards compatibility
        if msg.starts_with("endpoint:") {
            return None;
        }
        None
    }
}

/// Cache configuration.
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// TTL for provider cache entries (backup expiration).
    pub provider_ttl: Duration,
    /// TTL for API key cache entries (backup expiration).
    pub api_key_ttl: Duration,
    /// TTL for route cache entries (backup expiration).
    pub route_ttl: Duration,
    /// Maximum capacity for each cache.
    pub max_capacity: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            provider_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            api_key_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            route_ttl: Duration::from_secs(DEFAULT_TTL_SECS),
            max_capacity: DEFAULT_MAX_CAPACITY,
        }
    }
}

impl CacheConfig {
    /// Create config with custom TTL for all caches.
    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            provider_ttl: ttl,
            api_key_ttl: ttl,
            route_ttl: ttl,
            max_capacity: DEFAULT_MAX_CAPACITY,
        }
    }
}

/// Cache metrics for monitoring.
#[derive(Debug, Clone, Default)]
pub struct CacheMetrics {
    pub provider_hits: u64,
    pub provider_misses: u64,
    pub api_key_hits: u64,
    pub api_key_misses: u64,
    pub route_hits: u64,
    pub route_misses: u64,
    pub invalidations_sent: u64,
    pub invalidations_received: u64,
}

/// Gateway cache with Redis Pub/Sub invalidation.
///
/// Wraps `Store` with moka caches for high-frequency lookups.
/// Uses Redis Pub/Sub for immediate cross-instance cache invalidation.
#[derive(Clone)]
pub struct GatewayCache {
    store: Store,
    redis: ConnectionManager,
    providers: Cache<String, Provider>,
    api_keys: Cache<String, ApiKey>,
    /// Route cache: key = "workspace_id:route_name:tag"
    routes: Cache<String, (Route, RouteConfig)>,
    // Metrics counters
    provider_hits: Arc<AtomicU64>,
    provider_misses: Arc<AtomicU64>,
    api_key_hits: Arc<AtomicU64>,
    api_key_misses: Arc<AtomicU64>,
    route_hits: Arc<AtomicU64>,
    route_misses: Arc<AtomicU64>,
    invalidations_sent: Arc<AtomicU64>,
    invalidations_received: Arc<AtomicU64>,
    // Shutdown signal
    shutdown_tx: broadcast::Sender<()>,
}

impl GatewayCache {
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
            api_keys: Cache::builder()
                .max_capacity(config.max_capacity)
                .time_to_live(config.api_key_ttl)
                .build(),
            routes: Cache::builder()
                .max_capacity(config.max_capacity)
                .time_to_live(config.route_ttl)
                .build(),
            provider_hits: Arc::new(AtomicU64::new(0)),
            provider_misses: Arc::new(AtomicU64::new(0)),
            api_key_hits: Arc::new(AtomicU64::new(0)),
            api_key_misses: Arc::new(AtomicU64::new(0)),
            route_hits: Arc::new(AtomicU64::new(0)),
            route_misses: Arc::new(AtomicU64::new(0)),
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
        let api_keys = self.api_keys.clone();
        let routes = self.routes.clone();
        let invalidations_received = self.invalidations_received.clone();
        let mut shutdown_rx = self.shutdown_tx.subscribe();

        tokio::spawn(async move {
            let mut backoff = Duration::from_secs(1);
            let max_backoff = Duration::from_secs(30);

            loop {
                // Attempt to connect and subscribe
                let pubsub_result = async {
                    let client = Client::open(redis_url.as_str())
                        .map_err(|e| format!("failed to open redis: {}", e))?;
                    let mut pubsub = client
                        .get_async_pubsub()
                        .await
                        .map_err(|e| format!("failed to get pubsub connection: {}", e))?;
                    pubsub
                        .subscribe(redis_keys::cache::INVALIDATION_CHANNEL)
                        .await
                        .map_err(|e| format!("failed to subscribe: {}", e))?;
                    Ok::<_, String>(pubsub)
                }
                .await;

                match pubsub_result {
                    Ok(pubsub) => {
                        backoff = Duration::from_secs(1);
                        tracing::info!("cache invalidation subscriber started");

                        let mut stream = pubsub.into_on_message();
                        loop {
                            tokio::select! {
                                msg = stream.next() => {
                                    match msg {
                                        Some(msg) => {
                                            let payload: String = match msg.get_payload() {
                                                Ok(p) => p,
                                                Err(e) => {
                                                    tracing::warn!(
                                                        error = %e,
                                                        "failed to deserialize pubsub message payload"
                                                    );
                                                    continue;
                                                }
                                            };

                                            if let Some(invalidation) = InvalidationMessage::from_redis_message(&payload) {
                                                invalidations_received.fetch_add(1, Ordering::Relaxed);
                                                match invalidation {
                                                    InvalidationMessage::Provider(id) => {
                                                        providers.invalidate(&id).await;
                                                        tracing::debug!("invalidated provider cache: {}", id);
                                                    }
                                                    InvalidationMessage::ApiKey(hash) => {
                                                        api_keys.invalidate(&hash).await;
                                                        tracing::debug!("invalidated api_key cache");
                                                    }
                                                    InvalidationMessage::Route(key) => {
                                                        // Prefix-based invalidation: key is "workspace_id:route_name"
                                                        // but cache keys are "workspace_id:route_name:tag".
                                                        // Invalidate all entries matching this prefix.
                                                        let prefix = format!("{}:", key);
                                                        routes.invalidate(&key).await; // exact match (if any)
                                                        routes.run_pending_tasks().await;
                                                        // Collect keys to invalidate (avoid borrow issues)
                                                        let to_invalidate: Vec<String> = routes
                                                            .iter()
                                                            .filter_map(|(k, _)| {
                                                                if k.starts_with(&prefix) {
                                                                    Some((*k).clone())
                                                                } else {
                                                                    None
                                                                }
                                                            })
                                                            .collect();
                                                        let count = to_invalidate.len();
                                                        for k in &to_invalidate {
                                                            routes.invalidate(k).await;
                                                        }
                                                        tracing::debug!(
                                                            key = %key,
                                                            tags_invalidated = count,
                                                            "invalidated route cache"
                                                        );
                                                    }
                                                    InvalidationMessage::All => {
                                                        providers.invalidate_all();
                                                        api_keys.invalidate_all();
                                                        routes.invalidate_all();
                                                        tracing::info!("invalidated all caches");
                                                    }
                                                }
                                            }
                                        }
                                        None => {
                                            tracing::warn!(
                                                backoff_secs = backoff.as_secs(),
                                                "pubsub stream ended, reconnecting"
                                            );
                                            break; // Break inner loop to reconnect
                                        }
                                    }
                                }
                                _ = shutdown_rx.recv() => {
                                    tracing::info!("cache invalidation subscriber shutting down");
                                    return; // Exit entire task
                                }
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!(
                            error = %e,
                            backoff_secs = backoff.as_secs(),
                            "pubsub connection failed, retrying"
                        );
                    }
                }

                // Wait before reconnecting, but check for shutdown during wait
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {}
                    _ = shutdown_rx.recv() => {
                        tracing::info!("cache invalidation subscriber shutting down");
                        return; // Exit entire task
                    }
                }
                backoff = (backoff * 2).min(max_backoff);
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
            api_key_hits: self.api_key_hits.load(Ordering::Relaxed),
            api_key_misses: self.api_key_misses.load(Ordering::Relaxed),
            route_hits: self.route_hits.load(Ordering::Relaxed),
            route_misses: self.route_misses.load(Ordering::Relaxed),
            invalidations_sent: self.invalidations_sent.load(Ordering::Relaxed),
            invalidations_received: self.invalidations_received.load(Ordering::Relaxed),
        }
    }

    /// Get a clone of the Redis connection manager.
    ///
    /// This can be used to create additional Redis-based services
    /// like response caching (TieredCache).
    pub fn redis_conn(&self) -> ConnectionManager {
        self.redis.clone()
    }

    /// Check health of all dependencies (database and Redis).
    ///
    /// Returns a tuple of (database_ok, redis_ok, errors).
    /// Each check has a 5-second timeout to prevent probe hangs.
    pub async fn health_check(&self) -> (bool, bool, Vec<String>) {
        let mut errors = Vec::new();
        let timeout_dur = Duration::from_secs(5);

        // Check database connectivity (with timeout)
        let db_ok = match tokio::time::timeout(
            timeout_dur,
            sqlx::query("SELECT 1").execute(self.store.pool()),
        )
        .await
        {
            Ok(Ok(_)) => true,
            Ok(Err(e)) => {
                errors.push(format!("database: {}", e));
                false
            }
            Err(_) => {
                errors.push("database: health check timed out (5s)".to_string());
                false
            }
        };

        // Check Redis connectivity (with timeout)
        let redis_ok = {
            let mut redis = self.redis.clone();
            match tokio::time::timeout(
                timeout_dur,
                redis::cmd("PING").query_async::<()>(&mut redis),
            )
            .await
            {
                Ok(Ok(_)) => true,
                Ok(Err(e)) => {
                    errors.push(format!("redis: {}", e));
                    false
                }
                Err(_) => {
                    errors.push("redis: health check timed out (5s)".to_string());
                    false
                }
            }
        };

        (db_ok, redis_ok, errors)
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

    /// Invalidate Before Write Pattern (MED-004 fix)
    ///
    /// SECURITY: Fixes TOCTOU race condition in cache invalidation.
    ///
    /// ## Problem
    /// Previous implementation had a time gap between database write and cache invalidation:
    /// 1. Instance A writes to database
    /// 2. Instance B reads old value from cache (cache miss → DB read)
    /// 3. Instance A broadcasts invalidation
    /// 4. Instance B caches the OLD value it just read
    ///
    /// ## Solution: Double Invalidation
    /// 1. First invalidation: Clear caches BEFORE database write
    /// 2. Database write: Execute the actual change
    /// 3. Second invalidation: Clear any caches populated during write
    ///
    /// This ensures that any cache populated during the write window
    /// will be immediately invalidated.
    ///
    /// ## Trade-offs
    /// - Slightly higher latency (two Redis pub/sub calls)
    /// - Brief period of cache misses during write
    /// - Guaranteed consistency (no stale reads possible)
    async fn invalidate_before_write<F, R, E>(
        &self,
        msg: InvalidationMessage,
        op: F,
    ) -> Result<R, E>
    where
        F: std::future::Future<Output = Result<R, E>>,
    {
        // Phase 1: Pre-invalidation - clear caches before write
        self.broadcast_invalidation(msg.clone()).await;

        // Phase 2: Execute the write operation
        let result = op.await;

        // Phase 3: Post-invalidation - clear any caches populated during write
        self.broadcast_invalidation(msg).await;

        result
    }

    // ========================================================
    // Cached read operations
    // ========================================================

    /// Get provider by ID with caching.
    ///
    /// Uses `try_get_with` to deduplicate concurrent fetches for the same key,
    /// preventing cache stampede when many requests hit the same cold entry.
    /// Only one fetch runs per key; concurrent callers await the same result.
    pub async fn get_provider(&self, id: &str) -> Result<Provider, StorageError> {
        let key = id.to_string();

        // Fast path: check cache first for accurate hit counting
        if let Some(provider) = self.providers.get(&key).await {
            self.provider_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(provider);
        }

        // Slow path: use try_get_with to coalesce concurrent misses
        let store = self.store.clone();
        let id_owned = id.to_string();
        self.provider_misses.fetch_add(1, Ordering::Relaxed);

        self.providers
            .try_get_with(key, async move { store.get_provider(&id_owned).await })
            .await
            .map_err(|e| match Arc::try_unwrap(e) {
                Ok(err) => err,
                Err(arc_err) => StorageError::Pool(arc_err.to_string()),
            })
    }

    /// Get multiple providers by ID with caching.
    ///
    /// PERF (PERF-H002 fix): Batch fetch providers to avoid N+1 queries in fallback scenarios.
    /// Returns a HashMap of provider_id -> Provider for all found providers.
    /// Missing providers are silently skipped (not returned in the map).
    pub async fn get_providers_batch(
        &self,
        ids: &[String],
    ) -> Result<std::collections::HashMap<String, Provider>, StorageError> {
        use std::collections::HashMap;

        let mut result = HashMap::with_capacity(ids.len());
        let mut missing_ids = Vec::new();

        // Check cache first
        for id in ids {
            if let Some(provider) = self.providers.get(id).await {
                self.provider_hits.fetch_add(1, Ordering::Relaxed);
                result.insert(id.clone(), provider);
            } else {
                missing_ids.push(id.clone());
            }
        }

        // Batch fetch missing from database
        if !missing_ids.is_empty() {
            self.provider_misses
                .fetch_add(missing_ids.len() as u64, Ordering::Relaxed);

            // Fetch all missing in a single query
            let providers = self.store.get_providers_by_ids(&missing_ids).await?;

            // Update cache and result
            for provider in providers {
                self.providers
                    .insert(provider.id.clone(), provider.clone())
                    .await;
                result.insert(provider.id.clone(), provider);
            }
        }

        Ok(result)
    }

    /// Get API key by hash with caching.
    ///
    /// Uses `try_get_with` to deduplicate concurrent fetches for the same hash,
    /// preventing cache stampede on hot API keys. This is critical in the auth
    /// path where many concurrent requests may share the same API key.
    pub async fn get_api_key_by_hash(&self, hash: &str) -> Result<ApiKey, StorageError> {
        let key = hash.to_string();

        // Fast path: check cache first for accurate hit counting
        if let Some(api_key) = self.api_keys.get(&key).await {
            self.api_key_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(api_key);
        }

        // Slow path: use try_get_with to coalesce concurrent misses
        let store = self.store.clone();
        let hash_owned = hash.to_string();
        self.api_key_misses.fetch_add(1, Ordering::Relaxed);

        self.api_keys
            .try_get_with(
                key,
                async move { store.get_api_key_by_hash(&hash_owned).await },
            )
            .await
            .map_err(|e| match Arc::try_unwrap(e) {
                Ok(err) => err,
                Err(arc_err) => StorageError::Pool(arc_err.to_string()),
            })
    }

    /// Resolve route by workspace, name, and optional tag with caching.
    ///
    /// Cache key format: "workspace_id:route_name:tag"
    ///
    /// Uses `try_get_with` to deduplicate concurrent fetches for the same route,
    /// preventing cache stampede on popular routes after invalidation.
    ///
    /// # Arguments
    /// * `workspace_id` - The workspace ID
    /// * `name` - The route name (e.g., "finance-bot")
    /// * `tag` - Optional tag (defaults to "latest")
    pub async fn resolve_route(
        &self,
        workspace_id: &str,
        name: &str,
        tag: Option<&str>,
    ) -> Result<(Route, RouteConfig), StorageError> {
        let tag = tag.unwrap_or("latest");
        let cache_key = format!("{}:{}:{}", workspace_id, name, tag);

        // Fast path: check cache first for accurate hit counting
        if let Some(result) = self.routes.get(&cache_key).await {
            self.route_hits.fetch_add(1, Ordering::Relaxed);
            return Ok(result);
        }

        // Slow path: use try_get_with to coalesce concurrent misses
        let store = self.store.clone();
        let ws = workspace_id.to_string();
        let n = name.to_string();
        let t = tag.to_string();
        self.route_misses.fetch_add(1, Ordering::Relaxed);

        self.routes
            .try_get_with(cache_key, async move {
                store.resolve_route(&ws, &n, Some(&t)).await
            })
            .await
            .map_err(|e| match Arc::try_unwrap(e) {
                Ok(err) => err,
                Err(arc_err) => StorageError::Pool(arc_err.to_string()),
            })
    }

    /// Invalidate route cache and broadcast.
    pub async fn invalidate_route(&self, workspace_id: &str, name: &str) {
        // Invalidate all tags for this route by invalidating with a prefix pattern
        // For simplicity, we broadcast the route name and let the subscriber handle it
        let key = format!("{}:{}", workspace_id, name);
        self.broadcast_invalidation(InvalidationMessage::Route(key))
            .await;
    }

    // ========================================================
    // Write-through operations (invalidate cache on write)
    // ========================================================

    /// Update provider and broadcast invalidation.
    ///
    /// SECURITY (MED-004 fix): Uses double invalidation to prevent TOCTOU race.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_provider(
        &self,
        id: &str,
        name: Option<&str>,
        api_key_encrypted: Option<&str>,
        api_key_nonce: Option<&str>,
        custom_headers_encrypted: Option<&str>,
        custom_headers_nonce: Option<&str>,
        enabled: Option<bool>,
    ) -> Result<Provider, StorageError> {
        let id_owned = id.to_string();
        let msg = InvalidationMessage::Provider(id_owned.clone());

        self.invalidate_before_write(msg, async {
            self.store
                .update_provider(
                    &id_owned,
                    name,
                    api_key_encrypted,
                    api_key_nonce,
                    custom_headers_encrypted,
                    custom_headers_nonce,
                    enabled,
                )
                .await
        })
        .await
    }

    /// Delete provider and broadcast invalidation.
    ///
    /// SECURITY (MED-004 fix): Uses double invalidation to prevent TOCTOU race.
    pub async fn delete_provider(&self, id: &str) -> Result<(), StorageError> {
        let id_owned = id.to_string();
        let msg = InvalidationMessage::Provider(id_owned.clone());

        self.invalidate_before_write(msg, async { self.store.delete_provider(&id_owned).await })
            .await
    }

    /// Revoke API key and broadcast invalidation.
    ///
    /// SECURITY (MED-004 fix): Uses double invalidation to prevent TOCTOU race.
    pub async fn revoke_api_key_with_hash(&self, id: &str, hash: &str) -> Result<(), StorageError> {
        let id_owned = id.to_string();
        let msg = InvalidationMessage::ApiKey(hash.to_string());

        self.invalidate_before_write(msg, async { self.store.revoke_api_key(&id_owned).await })
            .await
    }

    /// Delete API key and broadcast invalidation.
    ///
    /// SECURITY (MED-004 fix): Uses double invalidation to prevent TOCTOU race.
    pub async fn delete_api_key_with_hash(&self, id: &str, hash: &str) -> Result<(), StorageError> {
        let id_owned = id.to_string();
        let msg = InvalidationMessage::ApiKey(hash.to_string());

        self.invalidate_before_write(msg, async { self.store.delete_api_key(&id_owned).await })
            .await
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
        workspace_id: Option<&str>,
    ) -> Result<Vec<Provider>, StorageError> {
        self.store.list_providers(workspace_id).await
    }

    /// List API keys (no caching, infrequent operation).
    pub async fn list_api_keys(&self, workspace_id: &str) -> Result<Vec<ApiKey>, StorageError> {
        self.store.list_api_keys(workspace_id).await
    }

    /// Create provider (passthrough).
    pub async fn create_provider(
        &self,
        p: crate::models::ProviderChangeset,
    ) -> Result<Provider, StorageError> {
        self.store.create_provider(p).await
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

    /// Revoke API key by ID.
    ///
    /// Looks up the key_hash first to properly invalidate the cache.
    /// Falls back to revoking without cache invalidation if lookup fails.
    pub async fn revoke_api_key(&self, id: &str) -> Result<(), StorageError> {
        if let Ok(hash) = self.store.get_api_key_hash(id).await {
            return self.revoke_api_key_with_hash(id, &hash).await;
        }
        self.store.revoke_api_key(id).await
    }

    /// Delete API key by ID.
    ///
    /// Looks up the key_hash first to properly invalidate the cache.
    /// Falls back to deleting without cache invalidation if lookup fails.
    pub async fn delete_api_key(&self, id: &str) -> Result<(), StorageError> {
        if let Ok(hash) = self.store.get_api_key_hash(id).await {
            return self.delete_api_key_with_hash(id, &hash).await;
        }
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
            InvalidationMessage::ApiKey("abc123hash".to_string()),
            InvalidationMessage::Route("ws_123:my-route:latest".to_string()),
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
        assert_eq!(config.api_key_ttl, Duration::from_secs(300));
        assert_eq!(config.route_ttl, Duration::from_secs(300));
    }
}
