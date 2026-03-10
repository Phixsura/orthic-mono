//! Permission caching for RBAC.
//!
//! Uses Moka for in-process caching with optional Redis pub/sub for cache invalidation.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moka::future::Cache;
#[cfg(feature = "redis")]
use orthic_telemetry::warn_;

use super::{PermissionChecker, PermissionContext, PermissionResult, RbacService, RoleStore};
use crate::error::RbacError;
use crate::types::Role;

// ============================================================
// Cache Configuration
// ============================================================

/// Configuration for the permission cache.
#[derive(Debug, Clone)]
pub struct PermissionCacheConfig {
    /// Maximum number of entries in the cache.
    pub max_capacity: u64,

    /// Time-to-live for cache entries.
    pub ttl: Duration,

    /// Time-to-idle for cache entries (evict if not accessed).
    pub tti: Option<Duration>,
}

impl Default for PermissionCacheConfig {
    fn default() -> Self {
        Self {
            max_capacity: 10_000,
            ttl: Duration::from_secs(300),      // 5 minutes
            tti: Some(Duration::from_secs(60)), // 1 minute idle
        }
    }
}

// ============================================================
// Cache Keys
// ============================================================

fn permissions_cache_key(user_id: &str, org_id: Option<&str>) -> String {
    match org_id {
        Some(oid) => format!("perms:{}:{}", user_id, oid),
        None => format!("perms:{}:_", user_id),
    }
}

fn roles_cache_key(user_id: &str, org_id: Option<&str>) -> String {
    match org_id {
        Some(oid) => format!("roles:{}:{}", user_id, oid),
        None => format!("roles:{}:_", user_id),
    }
}

// ============================================================
// Cached RBAC Service
// ============================================================

/// RBAC service with caching layer.
///
/// Wraps `RbacService` and caches permission lookups using Moka.
pub struct CachedRbacService<S: RoleStore> {
    inner: Arc<RbacService<S>>,
    permissions_cache: Cache<String, HashSet<String>>,
    roles_cache: Cache<String, Vec<Role>>,
}

impl<S: RoleStore> Clone for CachedRbacService<S> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            permissions_cache: self.permissions_cache.clone(),
            roles_cache: self.roles_cache.clone(),
        }
    }
}

impl<S: RoleStore + 'static> CachedRbacService<S> {
    /// Create a new cached RBAC service with default configuration.
    pub fn new(inner: Arc<RbacService<S>>) -> Self {
        Self::with_config(inner, PermissionCacheConfig::default())
    }

    /// Create a new cached RBAC service with custom configuration.
    pub fn with_config(inner: Arc<RbacService<S>>, config: PermissionCacheConfig) -> Self {
        let mut permissions_builder = Cache::builder()
            .max_capacity(config.max_capacity)
            .time_to_live(config.ttl);

        let mut roles_builder = Cache::builder()
            .max_capacity(config.max_capacity)
            .time_to_live(config.ttl);

        if let Some(tti) = config.tti {
            permissions_builder = permissions_builder.time_to_idle(tti);
            roles_builder = roles_builder.time_to_idle(tti);
        }

        Self {
            inner,
            permissions_cache: permissions_builder.build(),
            roles_cache: roles_builder.build(),
        }
    }

    /// Get the inner RBAC service.
    pub fn inner(&self) -> &RbacService<S> {
        &self.inner
    }

    /// Invalidate cache for a specific user.
    pub async fn invalidate_user(&self, user_id: &str) {
        // Invalidate all entries for this user by removing known keys
        // Since we can't iterate Moka efficiently, we invalidate specific keys
        self.permissions_cache
            .invalidate(&permissions_cache_key(user_id, None))
            .await;
        self.roles_cache
            .invalidate(&roles_cache_key(user_id, None))
            .await;
    }

    /// Invalidate cache for a specific user in an organization.
    pub async fn invalidate_user_org(&self, user_id: &str, org_id: &str) {
        self.permissions_cache
            .invalidate(&permissions_cache_key(user_id, Some(org_id)))
            .await;
        self.roles_cache
            .invalidate(&roles_cache_key(user_id, Some(org_id)))
            .await;
        // Also invalidate the "no org" entries
        self.permissions_cache
            .invalidate(&permissions_cache_key(user_id, None))
            .await;
        self.roles_cache
            .invalidate(&roles_cache_key(user_id, None))
            .await;
    }

    /// Invalidate all cache entries.
    pub fn invalidate_all(&self) {
        self.permissions_cache.invalidate_all();
        self.roles_cache.invalidate_all();
    }

    /// Get cache statistics.
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            permissions_entry_count: self.permissions_cache.entry_count(),
            roles_entry_count: self.roles_cache.entry_count(),
        }
    }

    // ========================================================
    // Delegated Methods (with cache invalidation)
    // ========================================================

    /// Assign a role (invalidates cache).
    pub async fn assign_role(
        &self,
        user_id: &str,
        role_id: &str,
        scope_type: &str,
        scope_id: Option<&str>,
        assigned_by: Option<&str>,
    ) -> Result<crate::types::RoleAssignment, RbacError> {
        let result = self
            .inner
            .assign_role(user_id, role_id, scope_type, scope_id, assigned_by)
            .await?;

        // Invalidate cache for this user
        self.invalidate_user_org(user_id, scope_id.unwrap_or("_"))
            .await;

        Ok(result)
    }

    /// Revoke a role (invalidates cache).
    pub async fn revoke_role(&self, assignment_id: &str) -> Result<(), RbacError> {
        // We don't know the user_id from assignment_id, so invalidate all
        // In production, you might want to look up the assignment first
        self.inner.revoke_role(assignment_id).await?;
        self.invalidate_all();
        Ok(())
    }
}

// ============================================================
// PermissionChecker Implementation (Cached)
// ============================================================

#[async_trait]
impl<S: RoleStore + 'static> PermissionChecker for CachedRbacService<S> {
    async fn check(
        &self,
        ctx: &PermissionContext,
        permission: &str,
    ) -> Result<PermissionResult, RbacError> {
        // Get permissions from cache or fetch
        let permissions = self.get_permissions(ctx).await?;

        if permissions.contains(permission) {
            Ok(PermissionResult::allowed("cached"))
        } else {
            Ok(PermissionResult::denied(format!(
                "permission '{}' not granted",
                permission
            )))
        }
    }

    async fn get_permissions(&self, ctx: &PermissionContext) -> Result<HashSet<String>, RbacError> {
        let cache_key = permissions_cache_key(&ctx.user_id, ctx.organization_id.as_deref());

        // Try cache first
        if let Some(cached) = self.permissions_cache.get(&cache_key).await {
            return Ok(cached);
        }

        // Fetch from inner service
        let permissions = self.inner.get_permissions(ctx).await?;

        // Store in cache
        self.permissions_cache
            .insert(cache_key, permissions.clone())
            .await;

        Ok(permissions)
    }

    async fn get_roles(&self, ctx: &PermissionContext) -> Result<Vec<Role>, RbacError> {
        let cache_key = roles_cache_key(&ctx.user_id, ctx.organization_id.as_deref());

        // Try cache first
        if let Some(cached) = self.roles_cache.get(&cache_key).await {
            return Ok(cached);
        }

        // Fetch from inner service
        let roles = self.inner.get_roles(ctx).await?;

        // Store in cache
        self.roles_cache.insert(cache_key, roles.clone()).await;

        Ok(roles)
    }
}

// ============================================================
// Cache Statistics
// ============================================================

/// Cache statistics.
#[derive(Debug, Clone)]
pub struct CacheStats {
    /// Number of entries in permissions cache.
    pub permissions_entry_count: u64,

    /// Number of entries in roles cache.
    pub roles_entry_count: u64,
}

// ============================================================
// Redis Cache Invalidation (Optional)
// ============================================================

#[cfg(feature = "redis")]
pub mod redis_invalidation {
    use super::*;
    use redis::aio::MultiplexedConnection;
    use tokio::sync::broadcast;
    use tokio_stream::StreamExt;

    /// Channel name for cache invalidation messages.
    pub const INVALIDATION_CHANNEL: &str = "rbac:cache:invalidate";

    /// Cache invalidation message.
    #[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
    pub enum InvalidationMessage {
        /// Invalidate all entries for a user.
        User { user_id: String },

        /// Invalidate entries for a user in an organization.
        UserOrg { user_id: String, org_id: String },

        /// Invalidate all entries.
        All,
    }

    /// Redis-backed cache invalidator.
    ///
    /// Publishes invalidation messages to Redis pub/sub.
    pub struct RedisCacheInvalidator {
        conn: MultiplexedConnection,
    }

    impl RedisCacheInvalidator {
        /// Create a new Redis cache invalidator.
        pub fn new(conn: MultiplexedConnection) -> Self {
            Self { conn }
        }

        /// Publish an invalidation message.
        pub async fn publish(&mut self, msg: InvalidationMessage) -> Result<(), RbacError> {
            let payload = serde_json::to_string(&msg)
                .map_err(|e| RbacError::Internal(format!("serialize error: {}", e)))?;

            redis::cmd("PUBLISH")
                .arg(INVALIDATION_CHANNEL)
                .arg(&payload)
                .query_async::<()>(&mut self.conn)
                .await
                .map_err(|e| RbacError::Internal(format!("redis publish error: {}", e)))?;

            Ok(())
        }
    }

    /// Start a Redis subscription listener for cache invalidation.
    ///
    /// Returns a broadcast sender that emits invalidation messages.
    /// The channel has a capacity of 1000 messages; if exceeded, older messages
    /// may be dropped and a warning will be logged.
    ///
    /// Includes reconnection logic with exponential backoff (1s to 30s)
    /// following the pattern in `orthic-storage::cached::start_invalidation_subscriber`.
    pub async fn start_invalidation_listener(
        client: redis::Client,
    ) -> Result<broadcast::Sender<InvalidationMessage>, RbacError> {
        // Increased from 100 to 1000 to handle high invalidation frequency
        let (tx, _) = broadcast::channel(1000);
        let tx_clone = tx.clone();

        tokio::spawn(async move {
            let mut backoff = std::time::Duration::from_secs(1);
            let max_backoff = std::time::Duration::from_secs(30);

            loop {
                // Attempt to connect and subscribe
                let pubsub_result = async {
                    let mut pubsub = client
                        .get_async_pubsub()
                        .await
                        .map_err(|e| format!("failed to get pubsub connection: {}", e))?;
                    pubsub
                        .subscribe(INVALIDATION_CHANNEL)
                        .await
                        .map_err(|e| format!("failed to subscribe: {}", e))?;
                    Ok::<_, String>(pubsub)
                }
                .await;

                match pubsub_result {
                    Ok(pubsub) => {
                        backoff = std::time::Duration::from_secs(1);
                        orthic_telemetry::info_!("RBAC cache invalidation subscriber started");

                        let mut stream = pubsub.into_on_message();
                        loop {
                            match stream.next().await {
                                Some(msg) => {
                                    let payload: String = match msg.get_payload() {
                                        Ok(p) => p,
                                        Err(_) => continue,
                                    };

                                    match serde_json::from_str::<InvalidationMessage>(&payload) {
                                        Ok(inv_msg) => {
                                            if let Err(e) = tx_clone.send(inv_msg) {
                                                warn_!(
                                                    "RBAC cache invalidation broadcast failed (no receivers or channel full): {}",
                                                    e
                                                );
                                            }
                                        }
                                        Err(e) => {
                                            warn_!("Invalid invalidation message: {}", e);
                                        }
                                    }
                                }
                                None => {
                                    warn_!(
                                        backoff_secs = backoff.as_secs(),
                                        "RBAC pubsub stream ended, reconnecting"
                                    );
                                    break; // Break inner loop to reconnect
                                }
                            }
                        }
                    }
                    Err(e) => {
                        warn_!(
                            error = %e,
                            backoff_secs = backoff.as_secs(),
                            "RBAC pubsub connection failed, retrying"
                        );
                    }
                }

                // Wait before reconnecting
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(max_backoff);
            }
        });

        Ok(tx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rbac::RoleStore;
    use crate::rbac::{CreateRoleInput, UpdateRoleInput};
    use crate::types::{Permission, RoleAssignment};
    use chrono::Utc;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Clone)]
    struct MockRoleStore {
        permissions: Arc<Mutex<HashMap<String, HashSet<String>>>>,
        call_count: Arc<Mutex<u32>>,
    }

    impl MockRoleStore {
        fn new() -> Self {
            Self {
                permissions: Arc::new(Mutex::new(HashMap::new())),
                call_count: Arc::new(Mutex::new(0)),
            }
        }

        #[allow(dead_code)]
        fn set_user_permissions(&self, user_id: &str, perms: HashSet<String>) {
            self.permissions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(user_id.to_string(), perms);
        }

        fn get_call_count(&self) -> u32 {
            *self.call_count.lock().unwrap_or_else(|e| e.into_inner())
        }
    }

    #[async_trait]
    impl RoleStore for MockRoleStore {
        async fn get_role_by_id(&self, _id: &str) -> Result<Option<Role>, RbacError> {
            Ok(None)
        }

        async fn get_role_by_name(
            &self,
            _org_id: Option<&str>,
            _name: &str,
        ) -> Result<Option<Role>, RbacError> {
            Ok(None)
        }

        async fn list_roles(&self, _org_id: Option<&str>) -> Result<Vec<Role>, RbacError> {
            Ok(vec![])
        }

        async fn get_role_permissions(&self, _role_id: &str) -> Result<Vec<Permission>, RbacError> {
            Ok(vec![])
        }

        async fn get_user_roles(
            &self,
            _user_id: &str,
            _org_id: Option<&str>,
        ) -> Result<Vec<RoleAssignment>, RbacError> {
            *self.call_count.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            Ok(vec![])
        }

        async fn assign_role(
            &self,
            user_id: &str,
            role_id: &str,
            scope_type: &str,
            scope_id: Option<&str>,
            assigned_by: Option<&str>,
        ) -> Result<RoleAssignment, RbacError> {
            let now = Utc::now();
            Ok(RoleAssignment {
                id: format!("ra_{}", uuid::Uuid::new_v4()),
                user_id: user_id.to_string(),
                role_id: role_id.to_string(),
                scope_type: scope_type.to_string(),
                scope_id: scope_id.map(|s| s.to_string()),
                assigned_by: assigned_by.map(|s| s.to_string()),
                valid_from: now,
                valid_until: None,
                is_active: true,
                created_at: now,
            })
        }

        async fn revoke_role(&self, _assignment_id: &str) -> Result<(), RbacError> {
            Ok(())
        }

        async fn has_permission(
            &self,
            user_id: &str,
            _org_id: Option<&str>,
            permission: &str,
        ) -> Result<bool, RbacError> {
            let perms = self.permissions.lock().unwrap_or_else(|e| e.into_inner());
            Ok(perms
                .get(user_id)
                .map(|p| p.contains(permission))
                .unwrap_or(false))
        }

        // P2 stub implementations for tests
        async fn create_role(&self, _input: CreateRoleInput) -> Result<Role, RbacError> {
            unimplemented!("not needed for cache tests")
        }

        async fn update_role(
            &self,
            _role_id: &str,
            _input: UpdateRoleInput,
        ) -> Result<Role, RbacError> {
            unimplemented!("not needed for cache tests")
        }

        async fn delete_role(&self, _role_id: &str) -> Result<(), RbacError> {
            unimplemented!("not needed for cache tests")
        }

        async fn add_permission_to_role(
            &self,
            _role_id: &str,
            _permission_id: &str,
        ) -> Result<(), RbacError> {
            unimplemented!("not needed for cache tests")
        }

        async fn remove_permission_from_role(
            &self,
            _role_id: &str,
            _permission_id: &str,
        ) -> Result<(), RbacError> {
            unimplemented!("not needed for cache tests")
        }

        async fn get_permission_by_name(
            &self,
            _name: &str,
        ) -> Result<Option<Permission>, RbacError> {
            Ok(None)
        }

        async fn has_permission_with_inheritance(
            &self,
            user_id: &str,
            _org_id: Option<&str>,
            _project_id: Option<&str>,
            permission: &str,
        ) -> Result<bool, RbacError> {
            let perms = self.permissions.lock().unwrap_or_else(|e| e.into_inner());
            Ok(perms
                .get(user_id)
                .map(|p| p.contains(permission))
                .unwrap_or(false))
        }
    }

    #[tokio::test]
    async fn test_cache_hit() {
        let store = MockRoleStore::new();
        let inner = Arc::new(RbacService::new(Arc::new(store.clone())));
        let cached = CachedRbacService::new(inner);

        let ctx = PermissionContext::new("usr_1");

        // First call - cache miss
        let _ = cached.get_permissions(&ctx).await.unwrap();
        assert_eq!(store.get_call_count(), 1);

        // Second call - cache hit
        let _ = cached.get_permissions(&ctx).await.unwrap();
        assert_eq!(store.get_call_count(), 1); // Still 1, not 2
    }

    #[tokio::test]
    async fn test_cache_invalidation() {
        let store = MockRoleStore::new();
        let inner = Arc::new(RbacService::new(Arc::new(store.clone())));
        let cached = CachedRbacService::new(inner);

        let ctx = PermissionContext::new("usr_1");

        // First call
        let _ = cached.get_permissions(&ctx).await.unwrap();
        assert_eq!(store.get_call_count(), 1);

        // Invalidate
        cached.invalidate_user("usr_1").await;

        // Should fetch again
        let _ = cached.get_permissions(&ctx).await.unwrap();
        assert_eq!(store.get_call_count(), 2);
    }

    #[tokio::test]
    async fn test_cache_stats() {
        let store = MockRoleStore::new();
        let inner = Arc::new(RbacService::new(Arc::new(store)));
        let cached = CachedRbacService::new(inner);

        let stats = cached.stats();
        assert_eq!(stats.permissions_entry_count, 0);
        assert_eq!(stats.roles_entry_count, 0);

        // Add entry
        let ctx = PermissionContext::new("usr_1");
        let _ = cached.get_permissions(&ctx).await.unwrap();

        // Moka uses async insertion, run_pending_tasks ensures all pending ops complete
        cached.permissions_cache.run_pending_tasks().await;

        let stats = cached.stats();
        assert_eq!(stats.permissions_entry_count, 1);
    }

    #[tokio::test]
    async fn test_different_org_different_cache() {
        let store = MockRoleStore::new();
        let inner = Arc::new(RbacService::new(Arc::new(store.clone())));
        let cached = CachedRbacService::new(inner);

        let ctx1 = PermissionContext::new("usr_1").with_org("org_1");
        let ctx2 = PermissionContext::new("usr_1").with_org("org_2");

        let _ = cached.get_permissions(&ctx1).await.unwrap();
        assert_eq!(store.get_call_count(), 1);

        let _ = cached.get_permissions(&ctx2).await.unwrap();
        assert_eq!(store.get_call_count(), 2); // Different org, different cache entry

        // But same ctx should hit cache
        let _ = cached.get_permissions(&ctx1).await.unwrap();
        assert_eq!(store.get_call_count(), 2); // Still 2
    }
}
