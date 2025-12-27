//! In-memory cache for settings.
//!
//! Provides a thread-safe cache layer on top of the settings store
//! to reduce database queries and improve read performance.

use crate::error::Result;
use crate::store::{AuditLogEntry, ListOptions, SetOptions, SettingsStore};
use crate::types::{
    Scope, SettingChangedEvent, SettingDefinition, SettingRecord, SettingValue, SettingWithSource,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use orthic_telemetry::{debug_, info_};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

/// Cache key combining setting key and scope.
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct CacheKey {
    key: String,
    scope: Scope,
}

impl CacheKey {
    fn new(key: impl Into<String>, scope: Scope) -> Self {
        Self {
            key: key.into(),
            scope,
        }
    }
}

/// A cached value with expiration.
///
/// Uses monotonic time (`Instant`) for expiration checks to be immune to
/// system clock adjustments (NTP sync, manual changes, DST, etc.).
#[derive(Debug, Clone)]
struct CacheEntry {
    value: SettingValue,
    /// When this entry was cached (monotonic time).
    cached_at: Instant,
    /// Time-to-live duration.
    ttl: Duration,
}

impl CacheEntry {
    fn new(value: SettingValue, ttl_seconds: u64) -> Self {
        Self {
            value,
            cached_at: Instant::now(),
            ttl: Duration::from_secs(ttl_seconds),
        }
    }

    /// Checks if this entry has expired using monotonic time.
    ///
    /// This is immune to system clock adjustments, ensuring consistent
    /// cache behavior regardless of NTP sync or manual time changes.
    fn is_expired(&self) -> bool {
        if self.ttl.is_zero() {
            return true; // TTL=0 means immediately expired
        }
        self.cached_at.elapsed() >= self.ttl
    }
}

/// Cache statistics for observability.
#[derive(Debug, Default)]
pub struct CacheStats {
    /// Number of cache hits
    pub hits: AtomicU64,
    /// Number of cache misses
    pub misses: AtomicU64,
    /// Number of items currently in cache
    pub size: AtomicU64,
    /// Number of evictions due to TTL
    pub evictions: AtomicU64,
    /// Number of explicit invalidations
    pub invalidations: AtomicU64,
}

impl CacheStats {
    /// Returns the hit rate as a percentage.
    pub fn hit_rate(&self) -> f64 {
        let hits = self.hits.load(Ordering::Relaxed);
        let misses = self.misses.load(Ordering::Relaxed);
        let total = hits + misses;
        if total == 0 {
            0.0
        } else {
            (hits as f64 / total as f64) * 100.0
        }
    }

    /// Resets all statistics.
    pub fn reset(&self) {
        self.hits.store(0, Ordering::Relaxed);
        self.misses.store(0, Ordering::Relaxed);
        self.evictions.store(0, Ordering::Relaxed);
        self.invalidations.store(0, Ordering::Relaxed);
    }

    /// Returns a snapshot of current stats.
    pub fn snapshot(&self) -> CacheStatsSnapshot {
        CacheStatsSnapshot {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            size: self.size.load(Ordering::Relaxed),
            evictions: self.evictions.load(Ordering::Relaxed),
            invalidations: self.invalidations.load(Ordering::Relaxed),
            hit_rate: self.hit_rate(),
        }
    }
}

/// Snapshot of cache statistics.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CacheStatsSnapshot {
    pub hits: u64,
    pub misses: u64,
    pub size: u64,
    pub evictions: u64,
    pub invalidations: u64,
    pub hit_rate: f64,
}

/// Configuration for the settings cache.
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Default TTL in seconds
    pub default_ttl_seconds: u64,
    /// Maximum number of entries (0 = unlimited)
    pub max_entries: usize,
    /// Whether to cache definitions
    pub cache_definitions: bool,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            default_ttl_seconds: 300, // 5 minutes
            max_entries: 10000,
            cache_definitions: true,
        }
    }
}

impl CacheConfig {
    /// Creates a new config with the specified TTL.
    pub fn with_ttl(seconds: u64) -> Self {
        Self {
            default_ttl_seconds: seconds,
            ..Default::default()
        }
    }
}

/// In-memory cache wrapper for a SettingsStore.
///
/// This provides a caching layer that:
/// - Caches setting values with configurable TTL
/// - Supports explicit invalidation
/// - Provides cache statistics for monitoring
/// - Thread-safe using RwLock
///
/// # Example
///
/// ```rust,ignore
/// use orthic_settings::{CachedSettingsStore, PgSettingsStore, CacheConfig, Scope};
///
/// let pg_store = PgSettingsStore::new(pool);
/// let cached = CachedSettingsStore::new(pg_store, CacheConfig::default());
///
/// // First call hits database
/// let value = cached.get_merged("pii.action", &Scope::Global).await?;
///
/// // Second call hits cache
/// let value = cached.get_merged("pii.action", &Scope::Global).await?;
///
/// // Check stats
/// let stats = cached.stats();
/// println!("Hit rate: {:.2}%", stats.hit_rate());
/// ```
pub struct CachedSettingsStore<S: SettingsStore> {
    inner: S,
    config: CacheConfig,
    value_cache: RwLock<HashMap<CacheKey, CacheEntry>>,
    definition_cache: RwLock<HashMap<String, (SettingDefinition, DateTime<Utc>)>>,
    stats: Arc<CacheStats>,
}

impl<S: SettingsStore> CachedSettingsStore<S> {
    /// Creates a new cached store with default configuration.
    pub fn new(inner: S, config: CacheConfig) -> Self {
        Self {
            inner,
            config,
            value_cache: RwLock::new(HashMap::new()),
            definition_cache: RwLock::new(HashMap::new()),
            stats: Arc::new(CacheStats::default()),
        }
    }

    /// Returns the cache statistics.
    pub fn stats(&self) -> &CacheStats {
        &self.stats
    }

    /// Returns a reference to the inner store.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    /// Invalidates a specific cache entry.
    pub async fn invalidate(&self, key: &str, scope: &Scope) {
        let cache_key = CacheKey::new(key, scope.clone());
        let mut cache = self.value_cache.write().await;
        if cache.remove(&cache_key).is_some() {
            self.stats.invalidations.fetch_add(1, Ordering::Relaxed);
            self.stats.size.fetch_sub(1, Ordering::Relaxed);
            debug_!(key = %key, scope = %scope, "Cache entry invalidated");
        }
    }

    /// Invalidates all entries for a key (across all scopes).
    pub async fn invalidate_key(&self, key: &str) {
        let mut cache = self.value_cache.write().await;
        let mut removed = 0;
        cache.retain(|k, _| {
            if k.key == key {
                removed += 1;
                false
            } else {
                true
            }
        });
        if removed > 0 {
            self.stats
                .invalidations
                .fetch_add(removed, Ordering::Relaxed);
            self.stats.size.fetch_sub(removed, Ordering::Relaxed);
            debug_!(key = %key, count = removed, "Cache entries invalidated for key");
        }
    }

    /// Invalidates all entries for a scope.
    pub async fn invalidate_scope(&self, scope: &Scope) {
        let mut cache = self.value_cache.write().await;
        let mut removed = 0;
        cache.retain(|k, _| {
            if &k.scope == scope {
                removed += 1;
                false
            } else {
                true
            }
        });
        if removed > 0 {
            self.stats
                .invalidations
                .fetch_add(removed, Ordering::Relaxed);
            self.stats.size.fetch_sub(removed, Ordering::Relaxed);
            debug_!(scope = %scope, count = removed, "Cache entries invalidated for scope");
        }
    }

    /// Invalidates all cached entries.
    pub async fn invalidate_all(&self) {
        let mut cache = self.value_cache.write().await;
        let size = cache.len() as u64;
        cache.clear();
        self.stats.invalidations.fetch_add(size, Ordering::Relaxed);
        self.stats.size.store(0, Ordering::Relaxed);
        info_!(count = size, "All cache entries invalidated");
    }

    /// Cleans up expired entries.
    pub async fn cleanup_expired(&self) {
        let mut cache = self.value_cache.write().await;
        let mut evicted = 0;
        cache.retain(|_, entry| {
            if entry.is_expired() {
                evicted += 1;
                false
            } else {
                true
            }
        });
        if evicted > 0 {
            self.stats.evictions.fetch_add(evicted, Ordering::Relaxed);
            self.stats.size.fetch_sub(evicted, Ordering::Relaxed);
            debug_!(count = evicted, "Expired cache entries cleaned up");
        }
    }

    /// Gets from cache or fetches from store.
    async fn get_or_fetch(&self, key: &str, scope: &Scope) -> Result<SettingValue> {
        let cache_key = CacheKey::new(key, scope.clone());

        // Check cache first
        {
            let cache = self.value_cache.read().await;
            if let Some(entry) = cache.get(&cache_key) {
                if !entry.is_expired() {
                    self.stats.hits.fetch_add(1, Ordering::Relaxed);
                    return Ok(entry.value.clone());
                }
            }
        }

        self.stats.misses.fetch_add(1, Ordering::Relaxed);

        // Fetch from store
        let value = self.inner.get_merged(key, scope).await?;

        // Cache the result
        {
            let mut cache = self.value_cache.write().await;

            // Enforce max entries
            if self.config.max_entries > 0 && cache.len() >= self.config.max_entries {
                // Simple eviction: remove oldest entry
                if let Some(oldest_key) = cache
                    .iter()
                    .min_by_key(|(_, e)| e.cached_at)
                    .map(|(k, _)| k.clone())
                {
                    cache.remove(&oldest_key);
                    self.stats.evictions.fetch_add(1, Ordering::Relaxed);
                }
            }

            cache.insert(
                cache_key,
                CacheEntry::new(value.clone(), self.config.default_ttl_seconds),
            );
            self.stats.size.store(cache.len() as u64, Ordering::Relaxed);
        }

        Ok(value)
    }
}

#[async_trait]
impl<S: SettingsStore> SettingsStore for CachedSettingsStore<S> {
    // Definition operations (optionally cached)

    async fn get_definition(&self, key: &str) -> Result<Option<SettingDefinition>> {
        if self.config.cache_definitions {
            let cache = self.definition_cache.read().await;
            if let Some((def, cached_at)) = cache.get(key) {
                let age = Utc::now().signed_duration_since(*cached_at);
                if age.num_seconds() < self.config.default_ttl_seconds as i64 {
                    return Ok(Some(def.clone()));
                }
            }
        }

        let result = self.inner.get_definition(key).await?;

        if self.config.cache_definitions {
            if let Some(def) = &result {
                let mut cache = self.definition_cache.write().await;
                cache.insert(key.to_string(), (def.clone(), Utc::now()));
            }
        }

        Ok(result)
    }

    async fn list_definitions(&self, options: ListOptions) -> Result<Vec<SettingDefinition>> {
        // Don't cache list operations
        self.inner.list_definitions(options).await
    }

    async fn upsert_definition(&self, definition: &SettingDefinition) -> Result<()> {
        // Invalidate cache
        if self.config.cache_definitions {
            let mut cache = self.definition_cache.write().await;
            cache.remove(&definition.key);
        }
        self.inner.upsert_definition(definition).await
    }

    // Value operations (cached for reads)

    async fn get_raw(&self, key: &str, scope: &Scope) -> Result<Option<SettingValue>> {
        // Raw access bypasses cache for accuracy
        self.inner.get_raw(key, scope).await
    }

    async fn get_raw_record(&self, key: &str, scope: &Scope) -> Result<Option<SettingRecord>> {
        self.inner.get_raw_record(key, scope).await
    }

    async fn list_raw_values(&self, key: &str) -> Result<Vec<SettingRecord>> {
        self.inner.list_raw_values(key).await
    }

    async fn get_merged(&self, key: &str, scope: &Scope) -> Result<SettingValue> {
        self.get_or_fetch(key, scope).await
    }

    async fn get_with_source(&self, key: &str, scope: &Scope) -> Result<SettingWithSource> {
        // Don't cache source info as it's for debugging
        self.inner.get_with_source(key, scope).await
    }

    async fn get_batch(
        &self,
        keys: &[&str],
        scope: &Scope,
    ) -> Result<HashMap<String, SettingValue>> {
        let mut result = HashMap::new();
        let mut missing_keys = Vec::new();

        // Check cache for each key
        {
            let cache = self.value_cache.read().await;
            for key in keys {
                let cache_key = CacheKey::new(*key, scope.clone());
                if let Some(entry) = cache.get(&cache_key) {
                    if !entry.is_expired() {
                        self.stats.hits.fetch_add(1, Ordering::Relaxed);
                        result.insert(key.to_string(), entry.value.clone());
                        continue;
                    }
                }
                missing_keys.push(*key);
            }
        }

        // Fetch missing from store
        if !missing_keys.is_empty() {
            self.stats
                .misses
                .fetch_add(missing_keys.len() as u64, Ordering::Relaxed);
            let fetched = self.inner.get_batch(&missing_keys, scope).await?;

            // Cache fetched values
            {
                let mut cache = self.value_cache.write().await;
                for (key, value) in &fetched {
                    let cache_key = CacheKey::new(key, scope.clone());
                    cache.insert(
                        cache_key,
                        CacheEntry::new(value.clone(), self.config.default_ttl_seconds),
                    );
                }
                self.stats.size.store(cache.len() as u64, Ordering::Relaxed);
            }

            result.extend(fetched);
        }

        Ok(result)
    }

    async fn get_all_for_scope(&self, scope: &Scope) -> Result<HashMap<String, SettingValue>> {
        // Don't cache "all" operations
        self.inner.get_all_for_scope(scope).await
    }

    // Write operations (invalidate cache)

    async fn set(
        &self,
        key: &str,
        scope: &Scope,
        value: SettingValue,
        options: SetOptions,
    ) -> Result<()> {
        // Write to store first
        self.inner.set(key, scope, value.clone(), options).await?;

        // Invalidate cache (for this key across all scopes that might inherit)
        self.invalidate_key(key).await;

        Ok(())
    }

    async fn delete(&self, key: &str, scope: &Scope, actor: Option<&str>) -> Result<bool> {
        let result = self.inner.delete(key, scope, actor).await?;

        if result {
            // Invalidate cache
            self.invalidate_key(key).await;
        }

        Ok(result)
    }

    // Change tracking (not cached)

    async fn get_changed_since(&self, since: DateTime<Utc>) -> Result<Vec<SettingChangedEvent>> {
        self.inner.get_changed_since(since).await
    }

    async fn get_latest_updated_at(&self) -> Result<DateTime<Utc>> {
        self.inner.get_latest_updated_at().await
    }

    // Audit (not cached)

    async fn get_audit_log(
        &self,
        key: Option<&str>,
        scope: Option<&Scope>,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: i64,
    ) -> Result<Vec<AuditLogEntry>> {
        self.inner.get_audit_log(key, scope, from, to, limit).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_key() {
        let key1 = CacheKey::new("pii.action", Scope::Global);
        let key2 = CacheKey::new("pii.action", Scope::Tenant("acme".into()));
        let key3 = CacheKey::new("pii.action", Scope::Global);

        assert_ne!(key1, key2);
        assert_eq!(key1, key3);
        assert_eq!(key1.key, "pii.action");
    }

    #[test]
    fn test_cache_entry_expiration() {
        // TTL=0 means immediately expired
        let entry = CacheEntry::new(SettingValue::String("test".into()), 0);
        assert!(entry.is_expired());

        // TTL=3600 (1 hour) should not be expired immediately
        let entry = CacheEntry::new(SettingValue::String("test".into()), 3600);
        assert!(!entry.is_expired());
    }

    #[test]
    fn test_cache_stats() {
        let stats = CacheStats::default();

        stats.hits.fetch_add(80, Ordering::Relaxed);
        stats.misses.fetch_add(20, Ordering::Relaxed);

        assert_eq!(stats.hit_rate(), 80.0);

        let snapshot = stats.snapshot();
        assert_eq!(snapshot.hits, 80);
        assert_eq!(snapshot.misses, 20);
        assert_eq!(snapshot.hit_rate, 80.0);
    }

    #[test]
    fn test_cache_config() {
        let config = CacheConfig::default();
        assert_eq!(config.default_ttl_seconds, 300);

        let config = CacheConfig::with_ttl(60);
        assert_eq!(config.default_ttl_seconds, 60);
    }
}
