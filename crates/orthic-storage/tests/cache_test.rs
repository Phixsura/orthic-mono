//! Integration tests for GatewayCache operations.
//!
//! These tests require both PostgreSQL and Redis connections.
//! Run with:
//!   DATABASE_URL=postgres://... REDIS_URL=redis://... cargo test -p orthic-storage --test cache_test

use orthic_storage::{create_pool, GatewayCache, Store};

/// Test helper to create a GatewayCache connected to test infrastructure.
async fn create_test_cache() -> Option<GatewayCache> {
    let db_url = std::env::var("DATABASE_URL").ok()?;
    let redis_url = std::env::var("REDIS_URL").ok()?;
    let pool = create_pool(Some(&db_url)).await.ok()?;
    let store = Store::new(pool);
    GatewayCache::new(store, &redis_url).await.ok()
}

// ==================== Provider Cache Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_get_provider_caches_result() {
    // First call should be a cache miss, second should be a hit
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Insert a test provider, call get_provider twice, assert metrics show 1 miss + 1 hit");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_get_provider_not_found() {
    // Looking up a non-existent provider should return NotFound
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Call get_provider with a non-existent ID, assert StorageError::NotFound");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_get_providers_batch() {
    // Batch lookup should return providers and cache them individually
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Insert two providers, call get_providers_batch, verify both returned and cached");
}

// ==================== API Key Cache Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_get_api_key_by_hash_caches_result() {
    // First lookup by hash should be a miss, second should be a hit
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Insert a test API key, call get_api_key_by_hash twice, check metrics");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_get_api_key_by_hash_not_found() {
    // Looking up a non-existent key hash should return NotFound
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Call get_api_key_by_hash with a non-existent hash, assert StorageError::NotFound");
}

// ==================== Route Cache Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_resolve_route_caches_result() {
    // Route resolution should be cached by workspace_id:name:tag
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Insert route + config, call resolve_route twice, check metrics for 1 miss + 1 hit");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_resolve_route_not_found() {
    // Looking up a non-existent route should return NotFound
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Call resolve_route with a non-existent name, assert StorageError::NotFound");
}

// ==================== Invalidation Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_invalidate_route_clears_cache() {
    // After invalidation, next lookup should be a cache miss
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Populate route cache, call invalidate_route, verify next lookup is a miss");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_invalidate_all_clears_all_caches() {
    // invalidate_all should clear providers, keys, and routes
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Populate all three caches, call invalidate_all, verify all entries evicted");
}

// ==================== Cross-Instance Invalidation Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_redis_pubsub_invalidation_received() {
    // When one cache publishes invalidation, another should receive it
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Create two GatewayCache instances, invalidate on one, verify other receives it");
}

// ==================== Metrics Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_cache_metrics_initial_state() {
    // Fresh cache should have zero metrics
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Call metrics(), assert all counters are 0");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_cache_metrics_after_operations() {
    // Metrics should accurately reflect cache operations
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Perform known number of lookups, assert hits/misses match expected counts");
}

// ==================== Health Check Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_health_check_reports_connectivity() {
    // health_check should report database and redis connectivity
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Call health_check(), assert both db and redis are healthy");
}

// ==================== Write-Through Tests ====================

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_update_provider_invalidates_cache() {
    // Updating a provider should invalidate its cache entry
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Cache a provider, update it, verify next read returns updated data");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_delete_provider_invalidates_cache() {
    // Deleting a provider should invalidate its cache entry
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Cache a provider, delete it, verify next read returns NotFound");
}

#[tokio::test]
#[ignore = "requires database and redis"]
async fn test_revoke_api_key_invalidates_cache() {
    // Revoking an API key should invalidate its cache entry
    let _cache = create_test_cache().await.expect("test infra required");
    todo!("Cache an API key, revoke it, verify next read returns NotFound or disabled");
}
