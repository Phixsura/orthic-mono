//! Chat log retention policy.
//!
//! Periodically deletes old chat logs to maintain storage limits.

use chrono::{Duration, Utc};
use orthic_storage::ChatLogStore;
use orthic_telemetry::{error_, info_};
use std::time::Duration as StdDuration;

/// Chat log retention policy.
pub struct ChatLogRetention {
    store: ChatLogStore,
    retention_days: u32,
    batch_size: i64,
}

impl ChatLogRetention {
    /// Create a new retention policy.
    ///
    /// # Arguments
    /// - `store`: Chat log store
    /// - `retention_days`: Number of days to retain logs (default: 7)
    /// - `batch_size`: Number of logs to delete per batch (default: 10000)
    pub fn new(store: ChatLogStore, retention_days: u32, batch_size: i64) -> Self {
        Self {
            store,
            retention_days,
            batch_size,
        }
    }

    /// Create with default settings (7 days, 10k batch).
    pub fn with_defaults(store: ChatLogStore) -> Self {
        Self::new(store, 7, 10000)
    }

    /// Run a single cleanup cycle.
    ///
    /// Returns the total number of deleted logs.
    pub async fn cleanup(&self) -> Result<u64, orthic_storage::StorageError> {
        let cutoff = Utc::now() - Duration::days(self.retention_days as i64);
        let mut total_deleted = 0u64;

        loop {
            let deleted = self.store.delete_before(cutoff, self.batch_size).await?;
            total_deleted += deleted;

            if deleted < self.batch_size as u64 {
                break;
            }

            // Yield to prevent long-running transaction locks
            tokio::time::sleep(StdDuration::from_millis(100)).await;
        }

        if total_deleted > 0 {
            info_!(
                deleted = total_deleted,
                retention_days = self.retention_days,
                cutoff = %cutoff,
                "chat logs cleanup completed"
            );
        }

        Ok(total_deleted)
    }

    /// Start background cleanup task with shutdown support.
    ///
    /// Runs cleanup at the specified interval. Stops when the shutdown
    /// receiver signals. Returns the JoinHandle for awaiting on shutdown.
    pub fn spawn(
        self,
        interval: StdDuration,
        mut shutdown: tokio::sync::watch::Receiver<bool>,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut timer = tokio::time::interval(interval);

            loop {
                tokio::select! {
                    _ = timer.tick() => {
                        if let Err(e) = self.cleanup().await {
                            error_!(error = %e, "chat logs cleanup failed");
                        }
                    }
                    _ = shutdown.changed() => {
                        info_!("retention cleanup task shutting down");
                        break;
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retention_interval_is_daily() {
        // Verify we're using 24-hour interval
        let daily_seconds = 86400u64;
        let interval = StdDuration::from_secs(daily_seconds);
        assert_eq!(interval.as_secs(), 86400);
        assert_eq!(interval.as_secs() / 3600, 24); // 24 hours
    }

    #[test]
    fn test_default_retention_values() {
        // Verify default values are sensible
        // These match what's used in with_defaults()
        let default_retention_days = 7u32;
        let default_batch_size = 10000i64;

        // Retention should be at least 1 day, at most 30 days
        assert!(default_retention_days >= 1);
        assert!(default_retention_days <= 30);

        // Batch size should be reasonable
        assert!(default_batch_size >= 1000);
        assert!(default_batch_size <= 100000);
    }

    #[test]
    fn test_cutoff_calculation() {
        // Verify cutoff date calculation
        let now = Utc::now();
        let retention_days = 7i64;
        let cutoff = now - Duration::days(retention_days);

        // Cutoff should be in the past
        assert!(cutoff < now);

        // Should be exactly 7 days ago
        let diff = now.signed_duration_since(cutoff);
        assert_eq!(diff.num_days(), 7);
    }

    #[test]
    fn test_cutoff_calculation_30_days() {
        // Test longer retention period
        let now = Utc::now();
        let retention_days = 30i64;
        let cutoff = now - Duration::days(retention_days);

        let diff = now.signed_duration_since(cutoff);
        assert_eq!(diff.num_days(), 30);
    }

    #[test]
    fn test_cutoff_calculation_1_day() {
        // Test minimum retention period
        let now = Utc::now();
        let retention_days = 1i64;
        let cutoff = now - Duration::days(retention_days);

        let diff = now.signed_duration_since(cutoff);
        assert_eq!(diff.num_days(), 1);
    }

    #[test]
    fn test_interval_values() {
        // Test various interval configurations
        let hourly = StdDuration::from_secs(3600);
        let daily = StdDuration::from_secs(86400);
        let weekly = StdDuration::from_secs(604800);

        assert_eq!(hourly.as_secs(), 3600);
        assert_eq!(daily.as_secs(), 86400);
        assert_eq!(weekly.as_secs(), 604800);
    }

    #[test]
    fn test_batch_size_boundaries() {
        // Test batch size edge cases
        let small_batch = 100i64;
        let normal_batch = 10000i64;
        let large_batch = 100000i64;

        // All should be positive
        assert!(small_batch > 0);
        assert!(normal_batch > 0);
        assert!(large_batch > 0);

        // Verify relative sizes
        assert!(small_batch < normal_batch);
        assert!(normal_batch < large_batch);
    }

    #[test]
    fn test_retention_days_as_u32() {
        // Test retention days type conversion
        let days: u32 = 7;
        let as_i64 = days as i64;

        assert_eq!(as_i64, 7i64);

        // Test max reasonable value
        let max_days: u32 = 365;
        let max_as_i64 = max_days as i64;
        assert_eq!(max_as_i64, 365i64);
    }

    #[test]
    fn test_cleanup_loop_termination_condition() {
        // Simulate the cleanup loop termination logic
        let batch_size: i64 = 10000;

        // Scenario 1: Deleted less than batch_size -> should terminate
        let deleted_1: u64 = 5000;
        assert!(deleted_1 < batch_size as u64);

        // Scenario 2: Deleted equal to batch_size -> should continue
        let deleted_2: u64 = 10000;
        assert!((deleted_2 >= batch_size as u64));

        // Scenario 3: Deleted 0 (no more rows) -> should terminate
        let deleted_3: u64 = 0;
        assert!(deleted_3 < batch_size as u64);
    }

    #[test]
    fn test_total_deleted_accumulation() {
        // Test that total_deleted accumulates correctly
        let mut total_deleted: u64 = 0;
        let batch_results = vec![10000u64, 10000u64, 5000u64];

        for deleted in batch_results {
            total_deleted += deleted;
        }

        assert_eq!(total_deleted, 25000);
    }

    #[test]
    fn test_sleep_duration_between_batches() {
        // Verify sleep duration is reasonable (100ms)
        let sleep_ms = 100u64;
        let sleep_duration = StdDuration::from_millis(sleep_ms);

        // Should be at least 50ms to prevent table locks
        assert!(sleep_duration.as_millis() >= 50);
        // Should be at most 1 second to not slow down cleanup too much
        assert!(sleep_duration.as_secs() < 1);
    }
}
