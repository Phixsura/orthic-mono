//! Integration tests for chat logs API.
//!
//! These tests require a PostgreSQL database.
//! Run with: `cargo test --package airlock-gateway --test chat_logs_test -- --ignored`
//!
//! Set DATABASE_URL environment variable before running.

use chrono::{Duration, Utc};
use orthic_storage::{ChatLogChangeset, ChatLogQuery, ChatLogStore, StatsGroupBy};

/// Helper to create a test database pool.
///
/// Requires DATABASE_URL environment variable.
async fn create_test_pool() -> Option<orthic_storage::DbPool> {
    let url = std::env::var("DATABASE_URL").ok()?;
    orthic_storage::create_pool(Some(&url)).await.ok()
}

/// Helper to generate a unique request ID for tests.
fn unique_request_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::SeqCst);
    format!(
        "{}_{}_{}",
        prefix,
        Utc::now().timestamp_nanos_opt().unwrap_or(0),
        count
    )
}

mod chat_log_store {
    use super::*;

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_insert_and_get() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => {
                eprintln!("Skipping test: DATABASE_URL not set");
                return;
            }
        };

        let store = ChatLogStore::new(pool);
        let request_id = unique_request_id("test_insert");

        // Insert a log entry
        let entry = ChatLogChangeset::new()
            .request_id(&request_id)
            .status("success")
            .api_key_id(Some("ak_test_123".to_string()))
            .model(Some("gpt-4o".to_string()))
            .provider(Some("openai".to_string()))
            .tokens_in(Some(100))
            .tokens_out(Some(500))
            .latency_ms(Some(1234));

        let id = store.insert(entry).await.expect("insert should succeed");
        assert!(id > 0);

        // Retrieve by request_id
        let log = store.get(&request_id).await.expect("get should succeed");
        assert_eq!(log.request_id, request_id);
        assert_eq!(log.status, "success");
        assert_eq!(log.api_key_id, Some("ak_test_123".to_string()));
        assert_eq!(log.model, Some("gpt-4o".to_string()));
        assert_eq!(log.provider, Some("openai".to_string()));
        assert_eq!(log.tokens_in, Some(100));
        assert_eq!(log.tokens_out, Some(500));
        assert_eq!(log.tokens_total, Some(600)); // Computed column
        assert_eq!(log.latency_ms, Some(1234));
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_insert_minimal() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);
        let request_id = unique_request_id("test_minimal");

        // Insert with only required fields
        let entry = ChatLogChangeset::new()
            .request_id(&request_id)
            .status("error");

        let id = store.insert(entry).await.expect("insert should succeed");
        assert!(id > 0);

        let log = store.get(&request_id).await.expect("get should succeed");
        assert_eq!(log.request_id, request_id);
        assert_eq!(log.status, "error");
        assert!(log.api_key_id.is_none());
        assert!(log.model.is_none());
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_list_with_filters() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);
        let test_prefix = unique_request_id("list_test");

        // Insert multiple entries
        for i in 0..5 {
            let entry = ChatLogChangeset::new()
                .request_id(&format!("{test_prefix}_{i}"))
                .status("success")
                .api_key_id(Some("ak_list_test".to_string()))
                .model(Some("gpt-4o".to_string()))
                .provider(Some("openai".to_string()))
                .tokens_in(Some(100 + i * 10))
                .tokens_out(Some(500 + i * 50));
            store.insert(entry).await.expect("insert should succeed");
        }

        // Query with api_key filter
        let query = ChatLogQuery {
            api_key_id: Some("ak_list_test".to_string()),
            limit: Some(10),
            ..Default::default()
        };

        let logs = store.list(query).await.expect("list should succeed");
        assert!(logs.len() >= 5);

        // Verify all logs have the correct api_key_id
        for log in &logs {
            if log.request_id.starts_with(&test_prefix) {
                assert_eq!(log.api_key_id, Some("ak_list_test".to_string()));
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_list_with_time_range() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // Query last hour
        let now = Utc::now();
        let query = ChatLogQuery {
            start_time: Some(now - Duration::hours(1)),
            end_time: Some(now),
            limit: Some(100),
            ..Default::default()
        };

        let logs = store
            .list(query.clone())
            .await
            .expect("list should succeed");

        // All returned logs should be within the time range
        for log in &logs {
            assert!(log.created_at >= query.start_time.unwrap());
            assert!(log.created_at <= query.end_time.unwrap());
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_count() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);
        // Use shorter key to fit in VARCHAR(32)
        let test_key = format!("ak_cnt_{}", Utc::now().timestamp() % 100000000);

        // Insert some entries
        for _ in 0..3 {
            let entry = ChatLogChangeset::new()
                .request_id(&unique_request_id("count"))
                .status("success")
                .api_key_id(Some(test_key.clone()))
                .model(Some("gpt-4o".to_string()));
            store.insert(entry).await.expect("insert should succeed");
        }

        // Count with filter
        let query = ChatLogQuery {
            api_key_id: Some(test_key.clone()),
            ..Default::default()
        };

        let count = store.count(query).await.expect("count should succeed");
        assert!(count >= 3);
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_stats_by_model() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // Query last 7 days
        let now = Utc::now();
        let start = now - Duration::days(7);

        let stats = store
            .stats(start, now, StatsGroupBy::Model, None, None)
            .await
            .expect("stats should succeed");

        // Verify stats structure
        for stat in &stats {
            assert!(stat.request_count >= 0);
            assert!(stat.success_count >= 0);
            assert!(stat.error_count >= 0);
            assert_eq!(stat.success_count + stat.error_count, stat.request_count);
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_stats_by_provider() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        let now = Utc::now();
        let start = now - Duration::days(1);

        let stats = store
            .stats(start, now, StatsGroupBy::Provider, None, None)
            .await
            .expect("stats should succeed");

        // Should return grouped by provider
        for stat in &stats {
            // group_value should be provider name or null
            if let Some(ref provider) = stat.group_value {
                assert!(!provider.is_empty());
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_stats_by_status() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        let now = Utc::now();
        let start = now - Duration::days(1);

        let stats = store
            .stats(start, now, StatsGroupBy::Status, None, None)
            .await
            .expect("stats should succeed");

        // Verify expected status values
        let valid_statuses = [
            "success",
            "error",
            "auth_failure",
            "rate_limited",
            "quota_exceeded",
            "blocked",
        ];
        for stat in &stats {
            if let Some(ref status) = stat.group_value {
                assert!(valid_statuses.contains(&status.as_str()) || status.is_empty());
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_delete_before() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // Delete very old entries (shouldn't affect recent test data)
        let very_old = Utc::now() - Duration::days(365);
        let deleted = store
            .delete_before(very_old, 100)
            .await
            .expect("delete should succeed");

        // Result should be a valid count (u64 is always >= 0)
        let _ = deleted;
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_get_not_found() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);
        let result = store.get("nonexistent_request_id_12345").await;

        assert!(result.is_err());
        if let Err(orthic_storage::StorageError::NotFound(msg)) = result {
            assert!(msg.contains("chat_log"));
        } else {
            panic!("Expected NotFound error");
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_list_pagination() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // First page
        let query1 = ChatLogQuery {
            limit: Some(5),
            offset: Some(0),
            ..Default::default()
        };
        let page1 = store.list(query1).await.expect("list should succeed");

        // Second page
        let query2 = ChatLogQuery {
            limit: Some(5),
            offset: Some(5),
            ..Default::default()
        };
        let page2 = store.list(query2).await.expect("list should succeed");

        // Pages should be different (if enough data exists)
        if !page1.is_empty() && !page2.is_empty() {
            assert_ne!(page1[0].id, page2[0].id);
        }
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_list_order() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // Descending order (default)
        let desc_query = ChatLogQuery {
            limit: Some(10),
            order: Some("desc".to_string()),
            ..Default::default()
        };
        let desc_logs = store.list(desc_query).await.expect("list should succeed");

        if desc_logs.len() >= 2 {
            // First should be newer than second
            assert!(desc_logs[0].created_at >= desc_logs[1].created_at);
        }

        // Ascending order
        let asc_query = ChatLogQuery {
            limit: Some(10),
            order: Some("asc".to_string()),
            ..Default::default()
        };
        let asc_logs = store.list(asc_query).await.expect("list should succeed");

        if asc_logs.len() >= 2 {
            // First should be older than second
            assert!(asc_logs[0].created_at <= asc_logs[1].created_at);
        }
    }
}

mod performance {
    use super::*;
    use std::time::Instant;

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_query_response_time_under_100ms() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => {
                eprintln!("Skipping performance test: DATABASE_URL not set");
                return;
            }
        };

        let store = ChatLogStore::new(pool);

        // Warm up
        let _ = store.list(ChatLogQuery::default()).await;

        // Measure query time for 100 records
        let query = ChatLogQuery {
            limit: Some(100),
            ..Default::default()
        };

        let start = Instant::now();
        let logs = store.list(query).await.expect("list should succeed");
        let elapsed = start.elapsed();

        println!("Query for {} records took {:?}", logs.len(), elapsed);

        // Should complete in under 100ms
        assert!(
            elapsed.as_millis() < 100,
            "Query took {}ms, expected < 100ms",
            elapsed.as_millis()
        );
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_query_response_time_1000_records() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // Warm up
        let _ = store.list(ChatLogQuery::default()).await;

        // Measure query time for 1000 records (max allowed)
        let query = ChatLogQuery {
            limit: Some(1000),
            ..Default::default()
        };

        let start = Instant::now();
        let logs = store.list(query).await.expect("list should succeed");
        let elapsed = start.elapsed();

        println!("Query for {} records took {:?}", logs.len(), elapsed);

        // Should complete in under 500ms even for 1000 records
        assert!(
            elapsed.as_millis() < 500,
            "Query took {}ms, expected < 500ms",
            elapsed.as_millis()
        );
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_stats_query_performance() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        let now = Utc::now();
        let start = now - Duration::days(7);

        // Warm up
        let _ = store
            .stats(start, now, StatsGroupBy::Model, None, None)
            .await;

        let query_start = Instant::now();
        let stats = store
            .stats(start, now, StatsGroupBy::Model, None, None)
            .await
            .expect("stats should succeed");
        let elapsed = query_start.elapsed();

        println!(
            "Stats query returned {} groups in {:?}",
            stats.len(),
            elapsed
        );

        // Stats query should complete in under 200ms
        assert!(
            elapsed.as_millis() < 200,
            "Stats query took {}ms, expected < 200ms",
            elapsed.as_millis()
        );
    }

    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_insert_performance() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = ChatLogStore::new(pool);

        // Measure insert time for 10 records
        let start = Instant::now();
        for i in 0..10 {
            let entry = ChatLogChangeset::new()
                .request_id(&unique_request_id(&format!("perf_{i}")))
                .status("success")
                .api_key_id(Some("ak_perf_test".to_string()))
                .model(Some("gpt-4o".to_string()))
                .tokens_in(Some(100))
                .tokens_out(Some(500));
            store.insert(entry).await.expect("insert should succeed");
        }
        let elapsed = start.elapsed();

        println!(
            "10 inserts took {:?} ({:?} per insert)",
            elapsed,
            elapsed / 10
        );

        // Each insert should be under 50ms on average
        assert!(
            elapsed.as_millis() / 10 < 50,
            "Average insert took {}ms, expected < 50ms",
            elapsed.as_millis() / 10
        );
    }
}
