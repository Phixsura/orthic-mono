//! Integration tests for Settings API.
//!
//! These tests require a PostgreSQL database with settings tables.
//! Run with: `cargo test --package airlock-gateway --test settings_test -- --ignored`
//!
//! Set DATABASE_URL environment variable before running.
//!
//! ## User Stories Covered:
//!
//! - US1: As an admin, I can list all setting definitions
//! - US2: As an admin, I can get a specific setting definition by key
//! - US3: As a tenant admin, I can set a tenant-level setting
//! - US4: As a tenant admin, I can get the effective setting value (with inheritance)
//! - US5: As an admin, I can view the setting inheritance chain
//! - US6: As a tenant admin, I can delete a tenant-level setting override
//! - US7: As an admin, I can batch get multiple settings
//! - US8: As an auditor, I can query the settings audit log

use orthic_settings::{
    CacheConfig, CachedSettingsStore, ChangeAction, ListOptions, PgSettingsStore, Scope,
    SetOptions, SettingValue, SettingsStore,
};
use orthic_storage::DbPool;

/// Helper to create a test database pool.
async fn create_test_pool() -> Option<DbPool> {
    let url = std::env::var("DATABASE_URL").ok()?;
    orthic_storage::create_pool(Some(&url)).await.ok()
}

/// Helper to create a cached settings store for testing.
fn create_cached_store(pool: DbPool) -> CachedSettingsStore<PgSettingsStore> {
    let pg_store = PgSettingsStore::new(pool);
    let cache_config = CacheConfig {
        default_ttl_seconds: 1, // Short TTL for tests
        max_entries: 100,
        cache_definitions: true,
    };
    CachedSettingsStore::new(pg_store, cache_config)
}

/// Generate a unique tenant ID for test isolation.
fn unique_tenant_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::SeqCst);
    format!("{}_{}", prefix, count)
}

// ============================================================
// US1: List Setting Definitions
// ============================================================

mod us1_list_definitions {
    use super::*;

    /// US1.1: Admin can list all setting definitions
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_list_all_definitions() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => {
                eprintln!("Skipping test: DATABASE_URL not set");
                return;
            }
        };

        let store = create_cached_store(pool);
        let definitions = store
            .list_definitions(ListOptions::default())
            .await
            .expect("list definitions should succeed");

        // Should have built-in definitions from migration
        assert!(!definitions.is_empty(), "should have built-in definitions");

        // Verify expected categories exist
        let categories: Vec<&str> = definitions.iter().map(|d| d.category.as_str()).collect();
        assert!(
            categories.contains(&"security"),
            "should have security category"
        );
        assert!(categories.contains(&"quota"), "should have quota category");
        assert!(
            categories.contains(&"billing"),
            "should have billing category"
        );
        assert!(categories.contains(&"audit"), "should have audit category");
    }

    /// US1.2: Admin can filter definitions by category
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_list_definitions_by_category() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let options = ListOptions {
            category: Some("security".to_string()),
            ..Default::default()
        };

        let definitions = store
            .list_definitions(options)
            .await
            .expect("list definitions should succeed");

        assert!(!definitions.is_empty(), "should have security definitions");

        // All returned should be security category
        for def in &definitions {
            assert_eq!(def.category, "security", "all should be security category");
        }

        // Should include PII settings
        let keys: Vec<&str> = definitions.iter().map(|d| d.key.as_str()).collect();
        assert!(keys.contains(&"pii.action"), "should have pii.action");
    }
}

// ============================================================
// US2: Get Setting Definition
// ============================================================

mod us2_get_definition {
    use super::*;

    /// US2.1: Admin can get a specific setting definition by key
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_get_definition_by_key() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let definition = store
            .get_definition("pii.action")
            .await
            .expect("get definition should succeed")
            .expect("pii.action should exist");

        assert_eq!(definition.key, "pii.action");
        assert_eq!(definition.category, "security");
        assert_eq!(definition.value_type.to_string(), "enum");
        assert!(!definition.is_sensitive);
        assert!(!definition.is_readonly);
        assert!(definition.is_enabled);

        // Should have enum values
        assert!(
            definition.enum_values.is_some(),
            "enum type should have values"
        );
        let enum_values = definition.enum_values.unwrap();
        assert!(enum_values.contains(&"disabled".to_string()));
        assert!(enum_values.contains(&"log_only".to_string()));
        assert!(enum_values.contains(&"block".to_string()));
        assert!(enum_values.contains(&"mask".to_string()));
    }

    /// US2.2: Get non-existent definition returns None
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_get_definition_not_found() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let result = store
            .get_definition("non.existent.key")
            .await
            .expect("get definition should not error");

        assert!(result.is_none(), "non-existent key should return None");
    }
}

// ============================================================
// US3: Set Tenant-Level Setting
// ============================================================

mod us3_set_setting {
    use super::*;

    /// US3.1: Tenant admin can set a tenant-level setting
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_set_tenant_setting() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_set");
        let scope = Scope::Tenant(tenant_id.clone());

        // Set pii.action to "block" for this tenant
        store
            .set(
                "pii.action",
                &scope,
                SettingValue::String("block".to_string()),
                SetOptions::with_actor("test_admin"),
            )
            .await
            .expect("set should succeed");

        // Verify the value was set via get_merged
        let value = store
            .get_merged("pii.action", &scope)
            .await
            .expect("get should succeed");

        // Values are stored as JSON
        assert_eq!(value, SettingValue::Json(serde_json::json!("block")));

        // Cleanup
        let _ = store.delete("pii.action", &scope, Some("test_admin")).await;
    }

    /// US3.2: Setting invalid enum value should fail validation
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_set_invalid_enum_value() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_invalid");
        let scope = Scope::Tenant(tenant_id);

        // Try to set an invalid enum value
        let result = store
            .set(
                "pii.action",
                &scope,
                SettingValue::String("invalid_action".to_string()),
                SetOptions::with_actor("test_admin"),
            )
            .await;

        assert!(result.is_err(), "invalid enum value should fail");
    }

    /// US3.3: Setting value at disallowed scope should fail
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_set_at_disallowed_scope() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_scope");
        let scope = Scope::Tenant(tenant_id);

        // quota.algorithm only allows global scope
        let result = store
            .set(
                "quota.algorithm",
                &scope,
                SettingValue::String("sliding_window".to_string()),
                SetOptions::with_actor("test_admin"),
            )
            .await;

        assert!(result.is_err(), "setting at disallowed scope should fail");
    }
}

// ============================================================
// US4: Get Effective Setting Value (Inheritance)
// ============================================================

mod us4_get_with_inheritance {
    use super::*;

    /// US4.1: Get setting with no override returns global/default
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_get_merged_uses_default() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_default");
        let scope = Scope::Tenant(tenant_id);

        // Get pii.action - should return default "log_only"
        let value = store
            .get_merged("pii.action", &scope)
            .await
            .expect("get_merged should succeed");

        assert_eq!(value, SettingValue::Json(serde_json::json!("log_only")));
    }

    /// US4.2: Tenant override takes precedence over global
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_tenant_override_precedence() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_override");
        let tenant_scope = Scope::Tenant(tenant_id.clone());

        // Set global value
        store
            .set(
                "pii.action",
                &Scope::Global,
                SettingValue::String("log_only".to_string()),
                SetOptions::with_actor("admin"),
            )
            .await
            .expect("set global should succeed");

        // Set tenant override
        store
            .set(
                "pii.action",
                &tenant_scope,
                SettingValue::String("block".to_string()),
                SetOptions::with_actor("tenant_admin"),
            )
            .await
            .expect("set tenant should succeed");

        // Get merged - should return tenant value
        let value = store
            .get_merged("pii.action", &tenant_scope)
            .await
            .expect("get_merged should succeed");

        assert_eq!(
            value,
            SettingValue::Json(serde_json::json!("block")),
            "tenant override should take precedence"
        );

        // Cleanup
        let _ = store
            .delete("pii.action", &tenant_scope, Some("cleanup"))
            .await;
        let _ = store
            .delete("pii.action", &Scope::Global, Some("cleanup"))
            .await;
    }
}

// ============================================================
// US5: View Setting Inheritance Chain
// ============================================================

mod us5_inheritance_chain {
    use super::*;

    /// US5.1: Get setting with full inheritance chain
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_get_with_source() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_chain");
        let tenant_scope = Scope::Tenant(tenant_id.clone());

        // Set tenant value
        store
            .set(
                "pii.action",
                &tenant_scope,
                SettingValue::String("mask".to_string()),
                SetOptions::with_actor("tenant_admin"),
            )
            .await
            .expect("set should succeed");

        // Get with source
        let with_source = store
            .get_with_source("pii.action", &tenant_scope)
            .await
            .expect("get_with_source should succeed");

        // Effective value should be "mask"
        assert_eq!(with_source.value, SettingValue::Json(serde_json::json!("mask")));

        // Inheritance chain should show tenant as source
        assert!(!with_source.inheritance_chain.is_empty());

        // Find the source entry
        let source_entry = with_source
            .inheritance_chain
            .iter()
            .find(|e| e.is_source)
            .expect("should have a source entry");

        assert!(
            matches!(&source_entry.scope, Scope::Tenant(id) if id == &tenant_id),
            "source should be tenant scope"
        );

        // Cleanup
        let _ = store
            .delete("pii.action", &tenant_scope, Some("cleanup"))
            .await;
    }
}

// ============================================================
// US6: Delete Tenant Setting Override
// ============================================================

mod us6_delete_setting {
    use super::*;

    /// US6.1: Tenant admin can delete a tenant-level override
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_delete_tenant_override() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_delete");
        let tenant_scope = Scope::Tenant(tenant_id.clone());

        // Set a tenant value
        store
            .set(
                "pii.action",
                &tenant_scope,
                SettingValue::String("block".to_string()),
                SetOptions::with_actor("tenant_admin"),
            )
            .await
            .expect("set should succeed");

        // Verify it was set
        let value = store
            .get_merged("pii.action", &tenant_scope)
            .await
            .expect("get should succeed");
        assert_eq!(
            value,
            SettingValue::Json(serde_json::json!("block")),
            "value should exist before delete"
        );

        // Delete the override
        let deleted = store
            .delete("pii.action", &tenant_scope, Some("tenant_admin"))
            .await
            .expect("delete should succeed");

        assert!(deleted, "delete should return true for existing value");

        // Get merged should now return default
        let merged = store
            .get_merged("pii.action", &tenant_scope)
            .await
            .expect("get_merged should succeed");
        assert_eq!(merged, SettingValue::Json(serde_json::json!("log_only")));
    }

    /// US6.2: Delete non-existent value returns false
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_delete_non_existent() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_delete_none");
        let tenant_scope = Scope::Tenant(tenant_id);

        let deleted = store
            .delete("pii.action", &tenant_scope, Some("admin"))
            .await
            .expect("delete should succeed");

        assert!(
            !deleted,
            "delete should return false for non-existent value"
        );
    }
}

// ============================================================
// US7: Batch Get Settings
// ============================================================

mod us7_batch_get {
    use super::*;

    /// US7.1: Admin can batch get multiple settings
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_batch_get_settings() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_batch");
        let tenant_scope = Scope::Tenant(tenant_id.clone());

        // Set a custom value for one setting
        store
            .set(
                "quota.rpm_default",
                &tenant_scope,
                SettingValue::Int(120),
                SetOptions::with_actor("admin"),
            )
            .await
            .expect("set should succeed");

        // Batch get multiple settings
        let keys = vec!["pii.action", "quota.rpm_default", "billing.enabled"];
        let results = store
            .get_batch(&keys, &tenant_scope)
            .await
            .expect("batch get should succeed");

        // quota.rpm_default should be our custom value
        assert_eq!(
            results.get("quota.rpm_default"),
            Some(&SettingValue::Json(serde_json::json!(120))),
            "quota.rpm_default should be custom value"
        );

        // Cleanup
        let _ = store
            .delete("quota.rpm_default", &tenant_scope, Some("cleanup"))
            .await;
    }
}

// ============================================================
// US8: Query Audit Log
// ============================================================

mod us8_audit_log {
    use super::*;

    /// US8.1: Auditor can query settings audit log
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_audit_log_records_changes() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_audit");
        let tenant_scope = Scope::Tenant(tenant_id.clone());
        let actor = format!("audit_test_{}", tenant_id);

        // Create a setting (generates audit entry)
        store
            .set(
                "pii.action",
                &tenant_scope,
                SettingValue::String("block".to_string()),
                SetOptions::with_actor(&actor),
            )
            .await
            .expect("set should succeed");

        // Update the setting (generates another audit entry)
        store
            .set(
                "pii.action",
                &tenant_scope,
                SettingValue::String("mask".to_string()),
                SetOptions::with_actor(&actor),
            )
            .await
            .expect("update should succeed");

        // Query audit log for this key
        let entries = store
            .get_audit_log(Some("pii.action"), None, None, None, 100)
            .await
            .expect("audit log query should succeed");

        // Should have entries for our changes
        let our_entries: Vec<_> = entries
            .iter()
            .filter(|e| e.actor_id.as_deref() == Some(actor.as_str()))
            .collect();

        assert!(
            our_entries.len() >= 2,
            "should have at least 2 audit entries (create + update)"
        );

        // Verify create entry
        let create_entry = our_entries
            .iter()
            .find(|e| e.action == ChangeAction::Created)
            .expect("should have create entry");
        assert_eq!(create_entry.setting_key, "pii.action");
        assert!(create_entry.old_value.is_none());
        assert_eq!(
            create_entry.new_value,
            Some(serde_json::json!("block"))
        );

        // Verify update entry
        let update_entry = our_entries
            .iter()
            .find(|e| e.action == ChangeAction::Updated)
            .expect("should have update entry");
        assert_eq!(update_entry.old_value, Some(serde_json::json!("block")));
        assert_eq!(update_entry.new_value, Some(serde_json::json!("mask")));

        // Cleanup
        let _ = store
            .delete("pii.action", &tenant_scope, Some(&actor))
            .await;
    }

    /// US8.2: Audit log records deletions
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_audit_log_records_delete() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let store = create_cached_store(pool);
        let tenant_id = unique_tenant_id("test_audit_del");
        let tenant_scope = Scope::Tenant(tenant_id.clone());
        let actor = format!("audit_del_{}", tenant_id);

        // Create and then delete
        store
            .set(
                "pii.action",
                &tenant_scope,
                SettingValue::String("block".to_string()),
                SetOptions::with_actor(&actor),
            )
            .await
            .expect("set should succeed");

        store
            .delete("pii.action", &tenant_scope, Some(&actor))
            .await
            .expect("delete should succeed");

        // Query audit log
        let entries = store
            .get_audit_log(Some("pii.action"), None, None, None, 100)
            .await
            .expect("audit log query should succeed");

        // Find delete entry
        let delete_entry = entries
            .iter()
            .find(|e| {
                e.actor_id.as_deref() == Some(actor.as_str()) && e.action == ChangeAction::Deleted
            })
            .expect("should have delete audit entry");

        assert_eq!(delete_entry.old_value, Some(serde_json::json!("block")));
        assert!(delete_entry.new_value.is_none());
    }
}

// ============================================================
// Performance Tests
// ============================================================

mod performance {
    use super::*;

    /// Test that cached store is faster than direct store
    #[tokio::test]
    #[ignore = "requires database"]
    async fn test_cache_performance() {
        let pool = match create_test_pool().await {
            Some(p) => p,
            None => return,
        };

        let cached_store = create_cached_store(pool);
        let tenant_scope = Scope::Tenant("perf_test".to_string());

        // Warm up the cache
        let _ = cached_store
            .get_merged("pii.action", &tenant_scope)
            .await;

        // Measure cached access
        let start = std::time::Instant::now();
        for _ in 0..100 {
            let _ = cached_store
                .get_merged("pii.action", &tenant_scope)
                .await;
        }
        let cached_duration = start.elapsed();

        // Cache should handle 100 reads in under 100ms
        assert!(
            cached_duration.as_millis() < 100,
            "100 cached reads should be fast, took {:?}",
            cached_duration
        );
    }
}
