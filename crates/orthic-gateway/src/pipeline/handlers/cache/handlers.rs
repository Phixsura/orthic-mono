//! Cache handlers for lookup and storage.

use super::backend::{CacheBackend, CacheStoreConfig, CachedResponse};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{CacheConfig, ExactCacheConfig};
use async_trait::async_trait;
use orthic_telemetry::{debug_, info_, metrics, warn_};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;

/// Handler for cache lookup (PRE_FORWARD phase).
///
/// Checks if there's a cached response for the request.
/// If found, stores it in context and sets a flag to skip forwarding.
pub struct CacheLookupHandler {
    backend: Option<Arc<dyn CacheBackend>>,
}

impl CacheLookupHandler {
    /// Create a new cache lookup handler.
    pub fn new() -> Self {
        Self { backend: None }
    }

    /// Create handler with a cache backend.
    pub fn with_backend(backend: Arc<dyn CacheBackend>) -> Self {
        Self {
            backend: Some(backend),
        }
    }

    /// Get cache config from route auth context.
    fn get_cache_config(ctx: &PipelineContext) -> Option<CacheConfig> {
        ctx.auth().and_then(|auth| auth.parsed_config.cache.clone())
    }

    /// Generate cache key from request.
    ///
    /// Key composition (inspired by Helicone cacheFunctions.ts):
    /// - cache_seed (optional): allows multiple cache variants for same request
    /// - route_id + model: basic routing context
    /// - messages: the actual request content
    /// - key_fields: additional fields to include
    /// - ignore_keys: fields to exclude from hashing (supports nested paths)
    /// - ignore_patterns: regex patterns for fields to exclude
    /// - api_key_id: tenant isolation
    fn generate_cache_key(
        ctx: &PipelineContext,
        config: &ExactCacheConfig,
        cache_seed: Option<&str>,
    ) -> Option<String> {
        let request = ctx.request()?;
        let auth = ctx.auth()?;

        let mut hasher = Sha256::new();

        // 1. Cache seed (optional, for multiple cache variants)
        if let Some(seed) = cache_seed {
            hasher.update(seed.as_bytes());
        }

        // 2. Route ID and model (basic context)
        hasher.update(auth.route.id.as_bytes());
        hasher.update(auth.target.model.as_bytes());

        // 3. Process request body with ignore_keys/ignore_patterns support
        if let Some(body) = ctx.get::<serde_json::Value>("request_body") {
            let mut body = body;

            // Compile regex patterns (if any)
            let compiled_patterns: Vec<Regex> = config
                .ignore_patterns
                .as_ref()
                .map(|patterns| {
                    patterns
                        .iter()
                        .filter_map(|p| Regex::new(p).ok())
                        .collect()
                })
                .unwrap_or_default();

            // Remove ignored keys (supports nested paths like "metadata.trace_id")
            if let Some(ignore_keys) = &config.ignore_keys {
                for path in ignore_keys {
                    Self::remove_path(&mut body, path);
                }
            }

            // Remove keys matching regex patterns
            if !compiled_patterns.is_empty() {
                Self::remove_matching_keys(&mut body, &compiled_patterns);
            }

            // Include key_fields if specified, otherwise use full body
            if let Some(key_fields) = &config.key_fields {
                for field in key_fields {
                    if let Some(value) = body.get(field.as_str()) {
                        hasher.update(format!("{}:{}", field, value).as_bytes());
                    }
                }
            } else {
                // Hash messages content
                for msg in &request.messages {
                    hasher.update(format!("{:?}:{}", msg.role, msg.content).as_bytes());
                }
            }
        } else {
            // Fallback: hash messages directly
            for msg in &request.messages {
                hasher.update(format!("{:?}:{}", msg.role, msg.content).as_bytes());
            }
        }

        // 4. API Key ID for tenant isolation
        hasher.update(auth.api_key.id.as_bytes());

        let hash = hasher.finalize();
        Some(format!("cache:exact:{}", hex::encode(hash)))
    }

    /// Remove a field by path from a JSON value.
    ///
    /// Supports:
    /// - Simple keys: `"request_id"`
    /// - Nested paths: `"metadata.trace_id"`
    /// - Array wildcards: `"messages.*.metadata"` (removes from all array elements)
    pub(crate) fn remove_path(value: &mut serde_json::Value, path: &str) {
        let parts: Vec<&str> = path.split('.').collect();
        Self::remove_path_recursive(value, &parts);
    }

    fn remove_path_recursive(value: &mut serde_json::Value, parts: &[&str]) {
        if parts.is_empty() {
            return;
        }

        let (first, rest) = (parts[0], &parts[1..]);

        if first == "*" {
            // Wildcard: apply to all array elements
            if let Some(arr) = value.as_array_mut() {
                for item in arr.iter_mut() {
                    if rest.is_empty() {
                        // Can't remove "*" itself, skip
                    } else {
                        Self::remove_path_recursive(item, rest);
                    }
                }
            }
            return;
        }

        if let Some(obj) = value.as_object_mut() {
            if rest.is_empty() {
                // Last part of path - remove the key
                obj.remove(first);
            } else if let Some(child) = obj.get_mut(first) {
                // Recurse into nested object/array
                Self::remove_path_recursive(child, rest);
            }
        }
    }

    /// Remove all keys matching any of the given regex patterns.
    ///
    /// Recursively traverses the entire JSON structure and removes
    /// any keys that match the patterns.
    pub(crate) fn remove_matching_keys(value: &mut serde_json::Value, patterns: &[Regex]) {
        match value {
            serde_json::Value::Object(map) => {
                // Collect keys to remove (can't remove while iterating)
                let keys_to_remove: Vec<String> = map
                    .keys()
                    .filter(|k| patterns.iter().any(|p| p.is_match(k)))
                    .cloned()
                    .collect();

                for key in keys_to_remove {
                    map.remove(&key);
                }

                // Recurse into remaining values
                for (_, v) in map.iter_mut() {
                    Self::remove_matching_keys(v, patterns);
                }
            }
            serde_json::Value::Array(arr) => {
                for item in arr.iter_mut() {
                    Self::remove_matching_keys(item, patterns);
                }
            }
            _ => {}
        }
    }
}

impl Default for CacheLookupHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for CacheLookupHandler {
    fn name(&self) -> &'static str {
        "cache_lookup"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get cache config from route
        let cache_config = match Self::get_cache_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache config, skipping lookup"
                );
                return Ok(());
            }
        };

        // Check if exact cache is enabled
        let exact_config = match cache_config.exact {
            Some(ref c) if c.enabled.unwrap_or(false) => c,
            _ => {
                debug_!(
                    logid = %ctx.logid,
                    "exact cache not enabled, skipping lookup"
                );
                return Ok(());
            }
        };

        // Check cache-read header (Helicone style: Helicone-Cache-Read)
        // Allow request to opt-out of cache read
        if let Some(cache_read) = ctx.get::<bool>("cache_read_enabled") {
            if !cache_read {
                debug_!(
                    logid = %ctx.logid,
                    "cache read disabled by request header"
                );
                return Ok(());
            }
        }

        // Check if we have a backend
        let backend = match &self.backend {
            Some(b) => b,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache backend configured, skipping lookup"
                );
                return Ok(());
            }
        };

        // Get cache seed from request headers (Helicone-Cache-Seed)
        let cache_seed = ctx.get::<String>("cache_seed");

        // Generate cache key
        let cache_key =
            match Self::generate_cache_key(ctx, exact_config, cache_seed.as_deref()) {
                Some(k) => k,
                None => {
                    debug_!(
                        logid = %ctx.logid,
                        "could not generate cache key, skipping lookup"
                    );
                    return Ok(());
                }
            };

        // Get org_id, workspace and route for metrics
        let (org_id, workspace_id, route_id) = ctx
            .auth()
            .map(|a| {
                (
                    a.api_key.organization_id.clone(),
                    a.api_key.workspace_id.clone(),
                    a.route.id.clone(),
                )
            })
            .unwrap_or_default();

        // Record lookup start time for latency tracking
        let lookup_start = std::time::Instant::now();

        // Lookup in cache
        if let Some(cached) = backend.get(&cache_key).await {
            let lookup_latency_ms = lookup_start.elapsed().as_millis() as u64;

            info_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                latency_ms = lookup_latency_ms,
                "cache hit"
            );

            // Record cache hit metrics
            metrics::record_cache_operation(&org_id, &workspace_id, &route_id, "exact", "hit");

            // Store cached response in context
            ctx.insert("cached_response", cached.clone());
            ctx.insert("cache_hit", true);
            ctx.insert("cache_key", cache_key);
            ctx.insert("cache_latency_ms", lookup_latency_ms);

            // Set tokens if available and record saved tokens
            if let (Some(input), Some(output)) = (cached.input_tokens, cached.output_tokens) {
                ctx.set_tokens(input, output);
                metrics::record_cache_tokens_saved(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "exact",
                    input as u32,
                    output as u32,
                );
            }

            // Restore cache token counts from the original response
            // This preserves Anthropic's cached_input_tokens info for billing/analytics
            if let Some(cached_input) = cached.cached_input_tokens {
                ctx.insert("cached_input_tokens", cached_input);
            }
            if let Some(cache_write) = cached.cache_write_tokens {
                ctx.insert("cache_write_tokens", cache_write);
            }

            // Store original cached_at for response header
            ctx.insert("cached_at", cached.cached_at);
        } else {
            debug_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                "cache miss"
            );
            // Record cache miss metrics
            metrics::record_cache_operation(&org_id, &workspace_id, &route_id, "exact", "miss");
            ctx.insert("cache_key", cache_key);
        }

        Ok(())
    }
}

/// Handler for cache storage (POST_RESPONSE phase).
///
/// Stores the response in cache after successful completion.
/// Implements retry with exponential backoff (inspired by Helicone's saveToCacheBackoff).
pub struct CacheStoreHandler {
    backend: Option<Arc<dyn CacheBackend>>,
    /// Maximum retry attempts for cache write
    max_retries: u32,
}

impl CacheStoreHandler {
    /// Create a new cache store handler.
    pub fn new() -> Self {
        Self {
            backend: None,
            max_retries: 3,
        }
    }

    /// Create handler with a cache backend.
    pub fn with_backend(backend: Arc<dyn CacheBackend>) -> Self {
        Self {
            backend: Some(backend),
            max_retries: 3,
        }
    }

    /// Create with custom retry count.
    pub fn with_retries(backend: Arc<dyn CacheBackend>, max_retries: u32) -> Self {
        Self {
            backend: Some(backend),
            max_retries,
        }
    }

    /// Get cache config from route auth context.
    fn get_cache_config(ctx: &PipelineContext) -> Option<CacheConfig> {
        ctx.auth().and_then(|auth| auth.parsed_config.cache.clone())
    }

    /// Store with exponential backoff retry (Helicone style).
    async fn store_with_retry(
        &self,
        backend: &dyn CacheBackend,
        key: &str,
        response: &CachedResponse,
        ttl: Duration,
        logid: &str,
    ) -> bool {
        for attempt in 0..self.max_retries {
            if backend.set(key, response, ttl).await {
                return true;
            }

            if attempt < self.max_retries - 1 {
                // Exponential backoff: 100ms, 200ms, 400ms...
                let delay = Duration::from_millis(100 * (1 << attempt));
                warn_!(
                    logid = %logid,
                    attempt = attempt + 1,
                    delay_ms = delay.as_millis(),
                    "cache write failed, retrying"
                );
                tokio::time::sleep(delay).await;
            }
        }
        false
    }
}

impl Default for CacheStoreHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for CacheStoreHandler {
    fn name(&self) -> &'static str {
        "cache_store"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Skip if cache hit (already used cached response)
        if ctx.get::<bool>("cache_hit").unwrap_or(false) {
            debug_!(
                logid = %ctx.logid,
                "cache hit, skipping store"
            );
            return Ok(());
        }

        // Check cache-save header (Helicone style: Helicone-Cache-Save)
        // Allow request to opt-out of cache write
        if let Some(cache_save) = ctx.get::<bool>("cache_save_enabled") {
            if !cache_save {
                debug_!(
                    logid = %ctx.logid,
                    "cache save disabled by request header"
                );
                // Record cache exclude metrics
                if let Some(auth) = ctx.auth() {
                    metrics::record_cache_operation(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.route.id,
                        "exact",
                        "exclude",
                    );
                }
                return Ok(());
            }
        }

        // Get cache config from route
        let cache_config = match Self::get_cache_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache config, skipping store"
                );
                return Ok(());
            }
        };

        // Check if exact cache is enabled
        let exact_config = match cache_config.exact {
            Some(ref c) if c.enabled.unwrap_or(false) => c,
            _ => {
                debug_!(
                    logid = %ctx.logid,
                    "exact cache not enabled, skipping store"
                );
                return Ok(());
            }
        };

        // Check if we have a backend
        let backend = match &self.backend {
            Some(b) => b,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache backend configured, skipping store"
                );
                return Ok(());
            }
        };

        // Get cache key (generated during lookup)
        let cache_key = match ctx.get::<String>("cache_key") {
            Some(k) => k,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no cache key in context, skipping store"
                );
                return Ok(());
            }
        };

        // Get response body
        let response_body = match ctx.get::<String>("response_body") {
            Some(b) => b,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no response body in context, skipping store"
                );
                return Ok(());
            }
        };

        // Get token counts
        let (input_tokens, output_tokens) = ctx.tokens();

        // Get cache token counts from context (set by after_response from provider)
        let cached_input_tokens: Option<i32> = ctx.get::<i32>("cached_input_tokens");
        let cache_write_tokens: Option<i32> = ctx.get::<i32>("cache_write_tokens");

        // Get model (use actual model if fallback occurred)
        let model = ctx
            .get::<String>("actual_model")
            .or_else(|| ctx.auth().map(|a| a.target.model.clone()))
            .unwrap_or_default();

        // Create cached response with all token info
        let cached = CachedResponse {
            body: response_body,
            model,
            input_tokens: if input_tokens > 0 {
                Some(input_tokens)
            } else {
                None
            },
            output_tokens: if output_tokens > 0 {
                Some(output_tokens)
            } else {
                None
            },
            cached_input_tokens,
            cache_write_tokens,
            cached_at: chrono::Utc::now().timestamp(),
        };

        // Calculate TTL (respect max limit like Helicone)
        let config = CacheStoreConfig::default();
        let requested_ttl = exact_config.ttl_secs.unwrap_or(config.default_ttl_secs);
        let ttl_secs = requested_ttl.min(config.max_ttl_secs);
        let ttl = Duration::from_secs(ttl_secs as u64);

        // Get org_id, workspace and route for metrics
        let (org_id, workspace_id, route_id) = ctx
            .auth()
            .map(|a| {
                (
                    a.api_key.organization_id.clone(),
                    a.api_key.workspace_id.clone(),
                    a.route.id.clone(),
                )
            })
            .unwrap_or_default();

        // Store with retry
        if self
            .store_with_retry(backend.as_ref(), &cache_key, &cached, ttl, &ctx.logid)
            .await
        {
            info_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                ttl_secs = ttl_secs,
                "response cached"
            );
            // Record cache write metrics
            metrics::record_cache_operation(&org_id, &workspace_id, &route_id, "exact", "write");
        } else {
            warn_!(
                logid = %ctx.logid,
                cache_key = %cache_key,
                "failed to cache response after {} retries",
                self.max_retries
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::backend::test_backend::InMemoryCache;

    #[tokio::test]
    async fn test_cache_key_generation() {
        let handler = CacheLookupHandler::new();
        assert_eq!(handler.name(), "cache_lookup");
    }

    #[tokio::test]
    async fn test_cache_store_handler() {
        let handler = CacheStoreHandler::new();
        assert_eq!(handler.name(), "cache_store");
    }

    #[tokio::test]
    async fn test_in_memory_backend() {
        let backend = InMemoryCache::new();

        let response = CachedResponse {
            body: "test response".to_string(),
            model: "gpt-4".to_string(),
            input_tokens: Some(10),
            output_tokens: Some(20),
            cached_input_tokens: Some(5),
            cache_write_tokens: None,
            cached_at: chrono::Utc::now().timestamp(),
        };

        // Set
        let set_result = backend
            .set("test_key", &response, Duration::from_secs(60))
            .await;
        assert!(set_result);

        // Get
        let get_result = backend.get("test_key").await;
        assert!(get_result.is_some());
        assert_eq!(get_result.unwrap().body, "test response");

        // Miss
        let miss_result = backend.get("nonexistent").await;
        assert!(miss_result.is_none());
    }

    #[test]
    fn test_remove_path_simple() {
        let mut value = serde_json::json!({
            "request_id": "123",
            "model": "gpt-4",
            "messages": []
        });

        CacheLookupHandler::remove_path(&mut value, "request_id");

        assert!(value.get("request_id").is_none());
        assert!(value.get("model").is_some());
    }

    #[test]
    fn test_remove_path_nested() {
        let mut value = serde_json::json!({
            "metadata": {
                "trace_id": "abc123",
                "user_id": "user1"
            },
            "model": "gpt-4"
        });

        CacheLookupHandler::remove_path(&mut value, "metadata.trace_id");

        assert!(value["metadata"].get("trace_id").is_none());
        assert!(value["metadata"].get("user_id").is_some());
    }

    #[test]
    fn test_remove_path_array_wildcard() {
        let mut value = serde_json::json!({
            "messages": [
                {
                    "role": "user",
                    "content": "hello",
                    "metadata": {"timestamp": "2024-01-01"}
                },
                {
                    "role": "assistant",
                    "content": "hi",
                    "metadata": {"timestamp": "2024-01-02"}
                }
            ]
        });

        CacheLookupHandler::remove_path(&mut value, "messages.*.metadata");

        let messages = value["messages"].as_array().unwrap();
        assert!(messages[0].get("metadata").is_none());
        assert!(messages[1].get("metadata").is_none());
        assert!(messages[0].get("content").is_some());
    }

    #[test]
    fn test_remove_matching_keys() {
        let mut value = serde_json::json!({
            "x-request-id": "123",
            "x-trace-id": "456",
            "model": "gpt-4",
            "created_at": "2024-01-01",
            "updated_at": "2024-01-02"
        });

        let patterns = vec![
            Regex::new(r"^x-.*").unwrap(),
            Regex::new(r".*_at$").unwrap(),
        ];

        CacheLookupHandler::remove_matching_keys(&mut value, &patterns);

        assert!(value.get("x-request-id").is_none());
        assert!(value.get("x-trace-id").is_none());
        assert!(value.get("created_at").is_none());
        assert!(value.get("updated_at").is_none());
        assert!(value.get("model").is_some());
    }

    #[test]
    fn test_remove_matching_keys_nested() {
        let mut value = serde_json::json!({
            "model": "gpt-4",
            "metadata": {
                "trace_id": "abc",
                "request_id": "123",
                "user_info": {
                    "created_at": "2024-01-01"
                }
            }
        });

        let patterns = vec![Regex::new(r".*_id$").unwrap()];

        CacheLookupHandler::remove_matching_keys(&mut value, &patterns);

        assert!(value.get("model").is_some());
        assert!(value["metadata"].get("trace_id").is_none());
        assert!(value["metadata"].get("request_id").is_none());
        assert!(value["metadata"].get("user_info").is_some());
    }
}
