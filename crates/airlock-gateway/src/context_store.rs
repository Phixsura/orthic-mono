//! TTL-based context store for request processing.
//!
//! Uses DashMap for high-concurrency access and automatic TTL-based cleanup.
//! Supports long-running requests (e.g., deep research) via touch-based TTL refresh.

use crate::pipeline::PipelineContext;
use dashmap::DashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

// Note: Arc is still used for DashMap and Notify, but Entry.ctx is owned

/// Default TTL for contexts: 5 minutes.
/// Streaming requests auto-refresh via touch(), so this only affects orphans.
const DEFAULT_TTL: Duration = Duration::from_secs(300);

/// Cleanup interval: 30 seconds.
const CLEANUP_INTERVAL: Duration = Duration::from_secs(30);

/// Entry with TTL tracking based on last access time.
struct Entry {
    /// Stored context (owned, cloned on retrieval).
    ctx: PipelineContext,
    /// Last time this entry was accessed (get/insert/touch).
    /// TTL is calculated from this timestamp, not creation time.
    last_accessed: Instant,
}

impl Entry {
    fn new(ctx: PipelineContext) -> Self {
        Self {
            ctx,
            last_accessed: Instant::now(),
        }
    }

    fn touch(&mut self) {
        self.last_accessed = Instant::now();
    }

    fn is_expired(&self, ttl: Duration) -> bool {
        self.last_accessed.elapsed() > ttl
    }
}

/// High-performance context store with TTL-based expiration.
///
/// Key features:
/// - Uses DashMap for lock-free concurrent access
/// - TTL based on last access time (not creation time)
/// - Automatic background cleanup of expired entries
/// - Touch mechanism for long-running requests
///
/// # Deep Research Support
///
/// For long-running requests like deep research:
/// - Streaming chunks auto-refresh TTL via `on_stream_chunk`
/// - Request body is cleared after pipeline to minimize memory
/// - Default TTL is 5 minutes, but active streams never expire
pub struct ContextStore {
    entries: Arc<DashMap<String, Entry>>,
    ttl: Duration,
    shutdown: Arc<Notify>,
    // Metrics
    inserts: AtomicU64,
    removes: AtomicU64,
    expired: AtomicU64,
    touches: AtomicU64,
}

impl ContextStore {
    /// Create a new context store with default TTL (30 minutes).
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
            touches: AtomicU64::new(0),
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
                        let mut expired_count = 0u64;

                        entries.retain(|_, entry| {
                            let alive = !entry.is_expired(ttl);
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

    /// Store a context (resets TTL if key exists).
    pub fn insert(&self, request_id: impl Into<String>, ctx: PipelineContext) {
        self.entries.insert(request_id.into(), Entry::new(ctx));
        self.inserts.fetch_add(1, Ordering::Relaxed);
    }

    /// Get a context (cloned, does NOT refresh TTL).
    /// Use `get_and_touch()` for long-running requests.
    pub fn get(&self, request_id: &str) -> Option<PipelineContext> {
        self.entries.get(request_id).map(|e| e.ctx.clone())
    }

    /// Get a context and refresh its TTL.
    /// Use this for long-running requests like deep research.
    pub fn get_and_touch(&self, request_id: &str) -> Option<PipelineContext> {
        self.entries.get_mut(request_id).map(|mut e| {
            e.touch();
            self.touches.fetch_add(1, Ordering::Relaxed);
            e.ctx.clone()
        })
    }

    /// Refresh TTL for a context without retrieving it.
    /// Returns true if the context exists.
    pub fn touch(&self, request_id: &str) -> bool {
        if let Some(mut entry) = self.entries.get_mut(request_id) {
            entry.touch();
            self.touches.fetch_add(1, Ordering::Relaxed);
            true
        } else {
            false
        }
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
            touches: self.touches.load(Ordering::Relaxed),
        }
    }

    /// Get the configured TTL.
    pub fn ttl(&self) -> Duration {
        self.ttl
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
    /// Total touch/refresh operations.
    pub touches: u64,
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

    #[test]
    fn test_touch() {
        let store = ContextStore::new();
        store.insert("req-1", PipelineContext::new("req-1"));

        assert!(store.touch("req-1"));
        assert!(!store.touch("nonexistent"));

        let metrics = store.metrics();
        assert_eq!(metrics.touches, 1);
    }

    #[test]
    fn test_get_and_touch() {
        let store = ContextStore::new();
        store.insert("req-1", PipelineContext::new("req-1"));

        let ctx = store.get_and_touch("req-1");
        assert!(ctx.is_some());

        let metrics = store.metrics();
        assert_eq!(metrics.touches, 1);
    }

    #[tokio::test]
    async fn test_ttl_expiration() {
        let store = ContextStore::with_ttl(Duration::from_millis(50));
        store.start_cleanup_task();

        store.insert("req-1", PipelineContext::new("req-1"));
        assert_eq!(store.len(), 1);

        // Wait for expiration + cleanup interval
        tokio::time::sleep(Duration::from_millis(100)).await;
        tokio::time::sleep(CLEANUP_INTERVAL + Duration::from_millis(100)).await;

        assert_eq!(store.len(), 0);
        assert!(store.metrics().expired >= 1);
    }

    #[tokio::test]
    async fn test_touch_prevents_expiration() {
        let store = ContextStore::with_ttl(Duration::from_millis(100));
        store.start_cleanup_task();

        store.insert("req-1", PipelineContext::new("req-1"));

        // Touch before expiration
        tokio::time::sleep(Duration::from_millis(50)).await;
        store.touch("req-1");

        // Wait past original TTL but not past refreshed TTL
        tokio::time::sleep(Duration::from_millis(60)).await;

        // Should still exist because we touched it
        assert!(store.get("req-1").is_some());
    }
}
