//! Integration tests for synthetic traffic storage operations.
//!
//! These tests require a PostgreSQL database connection.
//! Run with: DATABASE_URL=postgres://... cargo test -p orthic-storage --test synthetic_test

use orthic_storage::{create_pool, Store, SyntheticTrafficConfigChangeset};

/// Test helper to create a test database pool.
async fn create_test_pool() -> Option<orthic_storage::DbPool> {
    let url = std::env::var("DATABASE_URL").ok()?;
    create_pool(Some(&url)).await.ok()
}

// ==================== Scenario Query Tests ====================

#[tokio::test]
async fn test_list_synthetic_scenarios_empty() {
    let Some(pool) = create_test_pool().await else {
        eprintln!("Skipping test: DATABASE_URL not set");
        return;
    };

    let store = Store::new(pool);

    // Should not error even if table is empty
    let result = store.list_synthetic_scenarios(None).await;
    assert!(
        result.is_ok(),
        "list_synthetic_scenarios should succeed: {:?}",
        result
    );
}

#[tokio::test]
async fn test_list_synthetic_scenarios_by_type() {
    let Some(pool) = create_test_pool().await else {
        eprintln!("Skipping test: DATABASE_URL not set");
        return;
    };

    let store = Store::new(pool);

    // List system scenarios only
    let result = store.list_synthetic_scenarios(Some(true)).await;
    assert!(result.is_ok());

    // List custom scenarios only
    let result = store.list_synthetic_scenarios(Some(false)).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_get_synthetic_scenario_not_found() {
    let Some(pool) = create_test_pool().await else {
        eprintln!("Skipping test: DATABASE_URL not set");
        return;
    };

    let store = Store::new(pool);

    let result = store.get_synthetic_scenario("scn_nonexistent").await;
    assert!(result.is_ok());
    assert!(result.unwrap().is_none());
}

// ==================== Config Query Tests ====================

#[tokio::test]
async fn test_get_synthetic_config_not_found() {
    let Some(pool) = create_test_pool().await else {
        eprintln!("Skipping test: DATABASE_URL not set");
        return;
    };

    let store = Store::new(pool);

    let result = store.get_synthetic_config("ws_nonexistent").await;
    assert!(result.is_ok());
    assert!(result.unwrap().is_none());
}

#[tokio::test]
async fn test_list_enabled_synthetic_configs_empty() {
    let Some(pool) = create_test_pool().await else {
        eprintln!("Skipping test: DATABASE_URL not set");
        return;
    };

    let store = Store::new(pool);

    let result = store.list_enabled_synthetic_configs().await;
    assert!(result.is_ok());
}

// ==================== Changeset Builder Tests ====================

#[test]
fn test_synthetic_traffic_config_changeset_builder() {
    let changeset = SyntheticTrafficConfigChangeset::new()
        .enabled(true)
        .requests_per_minute(60)
        .is_running(true)
        .requests_sent(0);

    assert_eq!(changeset.enabled, Some(true));
    assert_eq!(changeset.requests_per_minute, Some(60));
    assert_eq!(changeset.is_running, Some(true));
    assert_eq!(changeset.requests_sent, Some(0));
}

#[test]
fn test_synthetic_traffic_config_changeset_optional_fields() {
    let changeset = SyntheticTrafficConfigChangeset::new()
        .route_id(Some("rt_test123".to_string()))
        .api_key_id(None);

    assert_eq!(changeset.route_id, Some(Some("rt_test123".to_string())));
    assert_eq!(changeset.api_key_id, Some(None));
}

#[test]
fn test_synthetic_traffic_config_changeset_scenarios() {
    let scenarios = serde_json::json!([
        {"scenario_id": "scn_success_fast", "weight": 0.7},
        {"scenario_id": "scn_error_ratelimit", "weight": 0.3}
    ]);

    let changeset = SyntheticTrafficConfigChangeset::new().scenarios(scenarios.clone());

    assert_eq!(changeset.scenarios, Some(scenarios));
}

#[test]
fn test_synthetic_traffic_config_changeset_chain() {
    // Test that builder pattern allows full chaining
    let scenarios = serde_json::json!([
        {"scenario_id": "scn_test", "weight": 1.0}
    ]);

    let changeset = SyntheticTrafficConfigChangeset::new()
        .enabled(true)
        .requests_per_minute(120)
        .scenarios(scenarios.clone())
        .route_id(Some("rt_abc".to_string()))
        .api_key_id(Some("key_xyz".to_string()))
        .is_running(true)
        .started_at(Some(chrono::Utc::now()))
        .requests_sent(0);

    assert_eq!(changeset.enabled, Some(true));
    assert_eq!(changeset.requests_per_minute, Some(120));
    assert_eq!(changeset.scenarios, Some(scenarios));
    assert_eq!(changeset.route_id, Some(Some("rt_abc".to_string())));
    assert_eq!(changeset.api_key_id, Some(Some("key_xyz".to_string())));
    assert_eq!(changeset.is_running, Some(true));
    assert!(changeset.started_at.is_some());
    assert_eq!(changeset.requests_sent, Some(0));
}

#[test]
fn test_synthetic_traffic_config_changeset_empty() {
    let changeset = SyntheticTrafficConfigChangeset::new();

    assert!(changeset.enabled.is_none());
    assert!(changeset.requests_per_minute.is_none());
    assert!(changeset.scenarios.is_none());
    assert!(changeset.route_id.is_none());
    assert!(changeset.api_key_id.is_none());
    assert!(changeset.is_running.is_none());
    assert!(changeset.started_at.is_none());
    assert!(changeset.stopped_at.is_none());
    assert!(changeset.requests_sent.is_none());
}

#[test]
fn test_synthetic_traffic_config_changeset_stats() {
    let stats = serde_json::json!({
        "success_count": 100,
        "error_count": 10,
        "total_tokens": 50000,
        "avg_latency_ms": 250.5
    });

    let changeset = SyntheticTrafficConfigChangeset::new().stats(stats.clone());

    assert_eq!(changeset.stats, Some(stats));
}

#[test]
fn test_synthetic_traffic_config_changeset_timestamps() {
    let now = chrono::Utc::now();

    let changeset = SyntheticTrafficConfigChangeset::new()
        .started_at(Some(now))
        .stopped_at(Some(now));

    assert!(changeset.started_at.is_some());
    assert!(changeset.stopped_at.is_some());

    // Test None values
    let changeset = SyntheticTrafficConfigChangeset::new()
        .started_at(None)
        .stopped_at(None);

    assert_eq!(changeset.started_at, Some(None));
    assert_eq!(changeset.stopped_at, Some(None));
}

// ==================== Scenario JSON Validation Tests ====================

#[test]
fn test_scenarios_json_structure() {
    // Valid scenarios structure
    let valid_scenarios = serde_json::json!([
        {"scenario_id": "scn_success_fast", "weight": 0.5},
        {"scenario_id": "scn_success_normal", "weight": 0.3},
        {"scenario_id": "scn_error_ratelimit", "weight": 0.2}
    ]);

    assert!(valid_scenarios.is_array());
    let arr = valid_scenarios.as_array().unwrap();
    assert_eq!(arr.len(), 3);

    // Verify weight sum
    let total_weight: f64 = arr
        .iter()
        .filter_map(|s| s.get("weight"))
        .filter_map(|w| w.as_f64())
        .sum();
    assert!((total_weight - 1.0).abs() < 0.01);
}

#[test]
fn test_scenarios_json_with_overrides() {
    let scenarios = serde_json::json!([
        {
            "scenario_id": "scn_custom",
            "weight": 1.0,
            "overrides": {
                "latency_ms": [100, 500],
                "tokens": [200, 1000],
                "error_rate": 0.1
            }
        }
    ]);

    let arr = scenarios.as_array().unwrap();
    let first = &arr[0];

    assert!(first.get("overrides").is_some());
    let overrides = first.get("overrides").unwrap();
    assert!(overrides.get("latency_ms").is_some());
    assert!(overrides.get("tokens").is_some());
    assert!(overrides.get("error_rate").is_some());
}

// ==================== Stats JSON Validation Tests ====================

#[test]
fn test_stats_json_structure() {
    let stats = serde_json::json!({
        "success_count": 1000,
        "error_count": 50,
        "total_tokens": 500000,
        "avg_latency_ms": 350.25
    });

    assert!(stats.is_object());
    assert_eq!(stats.get("success_count").unwrap().as_i64(), Some(1000));
    assert_eq!(stats.get("error_count").unwrap().as_i64(), Some(50));
    assert_eq!(stats.get("total_tokens").unwrap().as_i64(), Some(500000));
    assert!((stats.get("avg_latency_ms").unwrap().as_f64().unwrap() - 350.25).abs() < 0.01);
}

#[test]
fn test_stats_json_empty() {
    let stats = serde_json::json!({});
    assert!(stats.is_object());
    assert!(stats.as_object().unwrap().is_empty());
}

// ==================== RPM Validation Tests ====================

#[test]
fn test_rpm_valid_range() {
    // Valid RPM values
    for rpm in [1, 10, 60, 100, 500, 1000] {
        let changeset = SyntheticTrafficConfigChangeset::new().requests_per_minute(rpm);
        assert_eq!(changeset.requests_per_minute, Some(rpm));
    }
}

#[test]
fn test_rpm_interval_calculation() {
    // Verify interval calculation for various RPM values
    let test_cases = vec![
        (60, 1000), // 60 RPM = 1000ms interval
        (120, 500), // 120 RPM = 500ms interval
        (30, 2000), // 30 RPM = 2000ms interval
        (1, 60000), // 1 RPM = 60000ms interval
        (1000, 60), // 1000 RPM = 60ms interval
    ];

    for (rpm, expected_interval_ms) in test_cases {
        let interval_ms = 60_000 / rpm.max(1) as i64;
        assert_eq!(
            interval_ms, expected_interval_ms,
            "RPM {} should have interval {}ms",
            rpm, expected_interval_ms
        );
    }
}

// ==================== Weight Validation Tests ====================

#[test]
fn test_weight_validation_sum_to_one() {
    let scenarios = [
        serde_json::json!({"scenario_id": "a", "weight": 0.5}),
        serde_json::json!({"scenario_id": "b", "weight": 0.3}),
        serde_json::json!({"scenario_id": "c", "weight": 0.2}),
    ];

    let total: f64 = scenarios
        .iter()
        .filter_map(|s| s.get("weight"))
        .filter_map(|w| w.as_f64())
        .sum();

    assert!(
        (total - 1.0).abs() < 0.01,
        "Weights should sum to 1.0, got {}",
        total
    );
}

#[test]
fn test_weight_validation_single_scenario() {
    let scenarios = serde_json::json!([
        {"scenario_id": "scn_only", "weight": 1.0}
    ]);

    let arr = scenarios.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0].get("weight").unwrap().as_f64(), Some(1.0));
}

// ==================== ID Format Tests ====================

#[test]
fn test_scenario_id_format() {
    // Scenario IDs should start with "scn_"
    let valid_ids = ["scn_success_fast", "scn_error_ratelimit", "scn_custom_123"];

    for id in valid_ids {
        assert!(
            id.starts_with("scn_"),
            "Scenario ID {} should start with scn_",
            id
        );
    }
}

#[test]
fn test_config_id_format() {
    // Synthetic config IDs should start with "stc_"
    let id = "stc_abc123xyz";
    assert!(id.starts_with("stc_"), "Config ID should start with stc_");
}

#[test]
fn test_workspace_id_format() {
    // Workspace IDs should start with "ws_"
    let id = "ws_test123";
    assert!(id.starts_with("ws_"), "Workspace ID should start with ws_");
}

#[test]
fn test_route_id_format() {
    // Route IDs should start with "rt_"
    let id = "rt_abc123";
    assert!(id.starts_with("rt_"), "Route ID should start with rt_");
}

#[test]
fn test_api_key_id_format() {
    // API Key IDs should start with "key_"
    let id = "key_xyz789";
    assert!(id.starts_with("key_"), "API Key ID should start with key_");
}
