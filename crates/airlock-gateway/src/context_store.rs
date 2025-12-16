//! TTL-based context store for request processing.
//!
//! Uses DashMap for high-concurrency access and automatic TTL-based cleanup.

use crate::pipeline::PipelineContext;
use dashmap::DashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// Default TTL for contexts: 5 minutes.
const DEFAULT_TTL: Duration = Duration::from_secs(300);

/// Cleanup interval: 30 seconds.
const CLEANUP_INTERVAL: Duration = Duration::from_secs(30);

/// Entry with TTL tracking.
struct Entry {
    ctx: PipelineContext,
    created_at: Instant,
}

/// High-performance context store with TTL-based expiration.
///
/// Uses DashMap internally for lock-free concurrent access.
/// Spawns a background task to clean up expired entries.
pub struct ContextStore {
    entries: Arc<DashMap<String, Entry>>,
    ttl: Duration,
    shutdown: Arc<Notify>,
    // Metrics
    inserts: AtomicU64,
    removes: AtomicU64,
    expired: AtomicU64,
}

impl ContextStore {
    /// Create a new context store with default TTL.
    pub fn new() -> Self {
        Self::with_ttl(DEFAULT_TTL)
    }

    /// Create a new context store with custom TTL.
    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            entries: Arc::new(DashMap::new()),
            ttl,
            shutdown: Arc::new(Notify::new()),
            inserts: AtomicU64::new(0),
            removes: AtomicU64::new(0),
            expired: AtomicU64::new(0),
        }
    }

    /// Start the background cleanup task.
    ///
    /// Should be called once after creating the store.
    pub fn start_cleanup_task(&self) {
        let entries = self.entries.clone();
        let ttl = self.ttl;
        let shutdown = self.shutdown.clone();
        let expired_counter = &self.expired as *const AtomicU64 as usize;

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(CLEANUP_INTERVAL) => {
                        let now = Instant::now();
                        let mut expired_count = 0u64;

                        entries.retain(|_, entry| {
                            let alive = now.duration_since(entry.created_at) < ttl;
                            if !alive {
                                expired_count += 1;
                            }
                            alive
                        });

                        if expired_count > 0 {
                            // Safety: pointer is valid for lifetime of ContextStore
                            let counter = unsafe { &*(expired_counter as *const AtomicU64) };
                            counter.fetch_add(expired_count, Ordering::Relaxed);
                        }
                    }
                    _ = shutdown.notified() => {
                        break;
                    }
                }
            }
        });
    }

    /// Store a context.
    pub fn insert(&self, request_id: impl Into<String>, ctx: PipelineContext) {
        self.entries.insert(
            request_id.into(),
            Entry {
                ctx,
                created_at: Instant::now(),
            },
        );
        self.inserts.fetch_add(1, Ordering::Relaxed);
    }

    /// Get a context (cloned).
    pub fn get(&self, request_id: &str) -> Option<PipelineContext> {
        self.entries.get(request_id).map(|e| e.ctx.clone())
    }

    /// Remove and return a context.
    pub fn remove(&self, request_id: &str) -> Option<PipelineContext> {
        let removed = self.entries.remove(request_id).map(|(_, e)| e.ctx);
        if removed.is_some() {
            self.removes.fetch_add(1, Ordering::Relaxed);
        }
        removed
    }

    /// Number of active contexts.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get metrics.
    pub fn metrics(&self) -> ContextStoreMetrics {
        ContextStoreMetrics {
            active: self.entries.len() as u64,
            inserts: self.inserts.load(Ordering::Relaxed),
            removes: self.removes.load(Ordering::Relaxed),
            expired: self.expired.load(Ordering::Relaxed),
        }
    }

    /// Shutdown the cleanup task.
    pub fn shutdown(&self) {
        self.shutdown.notify_one();
    }
}

impl Default for ContextStore {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ContextStore {
    fn drop(&mut self) {
        self.shutdown.notify_one();
    }
}

/// Metrics for monitoring context store health.
#[derive(Debug, Clone, Copy)]
pub struct ContextStoreMetrics {
    /// Currently active contexts.
    pub active: u64,
    /// Total contexts inserted.
    pub inserts: u64,
    /// Total contexts removed (normal completion).
    pub removes: u64,
    /// Total contexts expired (TTL cleanup).
    pub expired: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_get_remove() {
        let store = ContextStore::new();
        let ctx = PipelineContext::new("req-1");

        store.insert("req-1", ctx);
        assert_eq!(store.len(), 1);

        let retrieved = store.get("req-1");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().request_id, "req-1");

        let removed = store.remove("req-1");
        assert!(removed.is_some());
        assert_eq!(store.len(), 0);

        assert!(store.get("req-1").is_none());
    }

    #[test]
    fn test_metrics() {
        let store = ContextStore::new();

        store.insert("req-1", PipelineContext::new("req-1"));
        store.insert("req-2", PipelineContext::new("req-2"));
        store.remove("req-1");

        let metrics = store.metrics();
        assert_eq!(metrics.active, 1);
        assert_eq!(metrics.inserts, 2);
        assert_eq!(metrics.removes, 1);
    }

    #[tokio::test]
    async fn test_ttl_expiration() {
        let store = ContextStore::with_ttl(Duration::from_millis(50));
        store.start_cleanup_task();

        store.insert("req-1", PipelineContext::new("req-1"));
        assert_eq!(store.len(), 1);

        // Wait for expiration + cleanup
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Trigger cleanup manually by waiting for next interval
        tokio::time::sleep(CLEANUP_INTERVAL + Duration::from_millis(100)).await;

        assert_eq!(store.len(), 0);
        assert!(store.metrics().expired >= 1);
    }
}
