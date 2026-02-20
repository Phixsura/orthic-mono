//! Cache configuration types.
//!
//! This module defines types for exact match and semantic caching,
//! as well as cache exclusion rules.

use serde::{Deserialize, Serialize};

/// Top-level cache configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// Exact match cache configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<ExactCacheConfig>,

    /// Semantic cache configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic: Option<SemanticCacheConfig>,

    /// Cache exclusion rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude: Option<CacheExclude>,
}

/// Exact match cache configuration.
///
/// Supports Helicone-style cache control:
/// - `key_fields`: whitelist of fields to include in cache key
/// - `ignore_keys`: blacklist of fields to exclude from cache key
/// - `cache_seed`: allows multiple cache variants for same request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExactCacheConfig {
    /// Whether exact cache is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Time-to-live in seconds (default: 7 days, max: 365 days).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl_secs: Option<u32>,

    /// Maximum cache size in MB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size_mb: Option<i32>,

    /// Fields to include in cache key (whitelist).
    /// If specified, only these fields are used for cache key generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_fields: Option<Vec<String>>,

    /// Fields to exclude from cache key (blacklist, Helicone style).
    /// These fields are removed from request body before hashing.
    /// Common use: exclude `request_id`, `timestamp`, `trace_id`.
    ///
    /// Supports nested paths and wildcards:
    /// - `"request_id"` - top-level field
    /// - `"metadata.trace_id"` - nested field
    /// - `"messages.*.metadata"` - array wildcard (all elements)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore_keys: Option<Vec<String>>,

    /// Regex patterns for fields to exclude from cache key.
    /// All fields matching any pattern will be removed.
    ///
    /// Examples:
    /// - `"^x-.*"` - ignore all x- prefixed fields
    /// - `".*_at$"` - ignore all _at suffixed fields (timestamps)
    /// - `"trace_id|request_id"` - ignore specific fields by pattern
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ignore_patterns: Option<Vec<String>>,

    /// Default cache seed for this route (optional).
    /// Can be overridden per-request via X-Cache-Seed header.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_seed: Option<String>,

    /// Maximum bucket size for same-request multiple responses (Helicone style).
    /// When > 1, allows storing multiple responses for the same request.
    /// Default: 1 (single response per request).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bucket_max_size: Option<u32>,
}

/// Semantic cache configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticCacheConfig {
    /// Whether semantic cache is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Similarity threshold for cache hits (0.0-1.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_threshold: Option<f64>,

    /// Time-to-live in seconds (default: 7 days, max: 365 days).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl_secs: Option<u32>,

    /// Embedding model to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedding_model: Option<String>,

    /// Vector store backend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_store: Option<VectorStore>,

    /// Qdrant-specific configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qdrant: Option<QdrantConfig>,

    /// Pinecone-specific configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinecone: Option<PineconeConfig>,
}

/// Vector store backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VectorStore {
    Redis,
    Qdrant,
    Pinecone,
}

/// Qdrant configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QdrantConfig {
    /// Qdrant server URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,

    /// Collection name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
}

/// Pinecone configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PineconeConfig {
    /// Pinecone API key (supports ${ENV_VAR} syntax).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,

    /// Pinecone index name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<String>,
}

/// Cache exclusion rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheExclude {
    /// Content patterns that bypass cache (regex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patterns: Option<Vec<String>>,

    /// Conditional exclusion rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<CacheExcludeConditions>,

    /// Roles that trigger cache bypass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<String>>,
}

/// Conditional cache exclusion rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheExcludeConditions {
    /// Skip cache when temperature is greater than this value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_gt: Option<f64>,

    /// Skip cache for streaming requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    /// Skip cache when max_tokens is greater than this value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens_gt: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_config_parse() {
        let yaml = r#"
exact:
  enabled: true
  ttl_secs: 3600
  max_size_mb: 100
  key_fields:
    - model
    - messages
    - temperature
  ignore_keys:
    - request_id
    - timestamp
  cache_seed: "v1"
  bucket_max_size: 3
semantic:
  enabled: true
  similarity_threshold: 0.92
  ttl_secs: 86400
  embedding_model: text-embedding-3-small
  vector_store: redis
exclude:
  patterns:
    - "实时|最新|今天"
    - "current time"
  when:
    temperature_gt: 0.5
    stream: true
  roles:
    - system
"#;
        let config: CacheConfig = serde_yaml::from_str(yaml).unwrap();

        let exact = config.exact.unwrap();
        assert_eq!(exact.enabled, Some(true));
        assert_eq!(exact.ttl_secs, Some(3600));
        assert_eq!(exact.key_fields.as_ref().unwrap().len(), 3);
        assert_eq!(exact.ignore_keys.as_ref().unwrap().len(), 2);
        assert_eq!(exact.cache_seed, Some("v1".to_string()));
        assert_eq!(exact.bucket_max_size, Some(3));

        let semantic = config.semantic.unwrap();
        assert_eq!(semantic.similarity_threshold, Some(0.92));
        assert_eq!(semantic.vector_store, Some(VectorStore::Redis));

        let exclude = config.exclude.unwrap();
        assert_eq!(exclude.patterns.unwrap().len(), 2);
        assert_eq!(exclude.when.as_ref().unwrap().temperature_gt, Some(0.5));
        assert_eq!(exclude.when.as_ref().unwrap().stream, Some(true));
    }

    #[test]
    fn test_vector_store_serde() {
        let store = VectorStore::Qdrant;
        let json = serde_json::to_string(&store).unwrap();
        assert_eq!(json, "\"qdrant\"");
    }

    #[test]
    fn test_semantic_cache_with_qdrant() {
        let yaml = r#"
semantic:
  enabled: true
  vector_store: qdrant
  qdrant:
    url: "http://localhost:6333"
    collection: "route_cache"
"#;
        let config: CacheConfig = serde_yaml::from_str(yaml).unwrap();
        let semantic = config.semantic.unwrap();
        let qdrant = semantic.qdrant.unwrap();
        assert_eq!(qdrant.url, Some("http://localhost:6333".to_string()));
        assert_eq!(qdrant.collection, Some("route_cache".to_string()));
    }
}
