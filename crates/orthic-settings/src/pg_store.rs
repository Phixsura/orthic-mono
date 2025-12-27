//! PostgreSQL implementation of SettingsStore.
//!
//! This module provides a production-ready settings store backed by PostgreSQL.

use crate::error::{Result, SettingsError};
use crate::store::{AuditLogEntry, ListOptions, SetOptions, SettingsStore};
use crate::types::{
    ChangeAction, InheritanceEntry, Scope, SettingChangedEvent, SettingDefinition, SettingRecord,
    SettingValue, SettingWithSource, ValueType,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use orthic_telemetry::{debug_, info_};
use sqlx::postgres::PgPool;
use sqlx::Row;
use std::collections::HashMap;

/// PostgreSQL-backed settings store.
///
/// This implementation provides:
/// - Full CRUD for settings definitions and values
/// - 2-layer scope inheritance (Tenant → Global)
/// - Audit logging for all changes
/// - Efficient batch operations
///
/// # Example
///
/// ```rust,ignore
/// use orthic_settings::{PgSettingsStore, Scope, SettingValue, SetOptions};
/// use sqlx::PgPool;
///
/// let pool = PgPool::connect("postgres://localhost/mydb").await?;
/// let store = PgSettingsStore::new(pool);
///
/// // Get a setting with inheritance
/// let value = store.get_merged("pii.action", &Scope::Tenant("acme".into())).await?;
///
/// // Set a tenant-specific value
/// store.set(
///     "pii.action",
///     &Scope::Tenant("acme".into()),
///     SettingValue::String("mask".into()),
///     SetOptions::with_actor("admin"),
/// ).await?;
/// ```
#[derive(Clone)]
pub struct PgSettingsStore {
    pool: PgPool,
}

impl PgSettingsStore {
    /// Creates a new PostgreSQL settings store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Returns a reference to the connection pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

#[async_trait]
impl SettingsStore for PgSettingsStore {
    // ========================================================================
    // Definition operations
    // ========================================================================

    async fn get_definition(&self, key: &str) -> Result<Option<SettingDefinition>> {
        let row = sqlx::query(
            r#"
            SELECT
                id, key, display_name, description, category,
                value_type, default_value, validation, enum_values,
                allowed_scopes, is_sensitive, is_readonly, is_enabled,
                created_at, updated_at
            FROM settings_definitions
            WHERE key = $1
            "#,
        )
        .bind(key)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(row) => {
                let def = parse_definition_row(&row)?;
                Ok(Some(def))
            }
            None => Ok(None),
        }
    }

    async fn list_definitions(&self, options: ListOptions) -> Result<Vec<SettingDefinition>> {
        let mut query = String::from(
            r#"
            SELECT
                id, key, display_name, description, category,
                value_type, default_value, validation, enum_values,
                allowed_scopes, is_sensitive, is_readonly, is_enabled,
                created_at, updated_at
            FROM settings_definitions
            WHERE 1=1
            "#,
        );

        if !options.include_disabled {
            query.push_str(" AND is_enabled = TRUE");
        }

        if options.category.is_some() {
            query.push_str(" AND category = $1");
        }

        query.push_str(" ORDER BY category, key");

        if let Some(limit) = options.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }
        if let Some(offset) = options.offset {
            query.push_str(&format!(" OFFSET {}", offset));
        }

        let rows = if let Some(category) = &options.category {
            sqlx::query(&query)
                .bind(category)
                .fetch_all(&self.pool)
                .await?
        } else {
            sqlx::query(&query).fetch_all(&self.pool).await?
        };

        let mut definitions = Vec::with_capacity(rows.len());
        for row in rows {
            definitions.push(parse_definition_row(&row)?);
        }

        Ok(definitions)
    }

    async fn upsert_definition(&self, definition: &SettingDefinition) -> Result<()> {
        let default_json = definition.default_value.as_json();
        let enum_values: Option<Vec<String>> = definition.enum_values.clone();

        sqlx::query(
            r#"
            INSERT INTO settings_definitions (
                key, display_name, description, category,
                value_type, default_value, validation, enum_values,
                allowed_scopes, is_sensitive, is_readonly, is_enabled
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            ON CONFLICT (key) DO UPDATE SET
                display_name = EXCLUDED.display_name,
                description = EXCLUDED.description,
                category = EXCLUDED.category,
                value_type = EXCLUDED.value_type,
                default_value = EXCLUDED.default_value,
                validation = EXCLUDED.validation,
                enum_values = EXCLUDED.enum_values,
                allowed_scopes = EXCLUDED.allowed_scopes,
                is_sensitive = EXCLUDED.is_sensitive,
                is_readonly = EXCLUDED.is_readonly,
                is_enabled = EXCLUDED.is_enabled,
                updated_at = NOW()
            "#,
        )
        .bind(&definition.key)
        .bind(&definition.display_name)
        .bind(&definition.description)
        .bind(&definition.category)
        .bind(definition.value_type.as_str())
        .bind(&default_json)
        .bind(&definition.validation)
        .bind(&enum_values)
        .bind(&definition.allowed_scopes)
        .bind(definition.is_sensitive)
        .bind(definition.is_readonly)
        .bind(definition.is_enabled)
        .execute(&self.pool)
        .await?;

        debug_!(key = %definition.key, "Upserted setting definition");
        Ok(())
    }

    // ========================================================================
    // Value operations (raw)
    // ========================================================================

    async fn get_raw(&self, key: &str, scope: &Scope) -> Result<Option<SettingValue>> {
        let record = self.get_raw_record(key, scope).await?;
        Ok(record.map(|r| r.to_setting_value()))
    }

    async fn get_raw_record(&self, key: &str, scope: &Scope) -> Result<Option<SettingRecord>> {
        let query = match scope {
            Scope::Global => sqlx::query(
                r#"
                    SELECT id, setting_key, scope, scope_id, value, version,
                           created_by, updated_by, created_at, updated_at
                    FROM settings_values
                    WHERE setting_key = $1 AND scope = 'global'
                    "#,
            )
            .bind(key),
            Scope::Tenant(id) => sqlx::query(
                r#"
                    SELECT id, setting_key, scope, scope_id, value, version,
                           created_by, updated_by, created_at, updated_at
                    FROM settings_values
                    WHERE setting_key = $1 AND scope = 'tenant' AND scope_id = $2
                    "#,
            )
            .bind(key)
            .bind(id),
        };

        let row = query.fetch_optional(&self.pool).await?;

        match row {
            Some(row) => Ok(Some(parse_record_row(&row)?)),
            None => Ok(None),
        }
    }

    async fn list_raw_values(&self, key: &str) -> Result<Vec<SettingRecord>> {
        let rows = sqlx::query(
            r#"
            SELECT id, setting_key, scope, scope_id, value, version,
                   created_by, updated_by, created_at, updated_at
            FROM settings_values
            WHERE setting_key = $1
            ORDER BY scope, scope_id
            "#,
        )
        .bind(key)
        .fetch_all(&self.pool)
        .await?;

        let mut records = Vec::with_capacity(rows.len());
        for row in rows {
            records.push(parse_record_row(&row)?);
        }
        Ok(records)
    }

    // ========================================================================
    // Value operations (with inheritance)
    // ========================================================================

    async fn get_merged(&self, key: &str, scope: &Scope) -> Result<SettingValue> {
        // First, check that the key exists
        let definition = self
            .get_definition(key)
            .await?
            .ok_or_else(|| SettingsError::UnknownKey(key.to_string()))?;

        // Walk the scope chain
        for s in scope.chain() {
            if let Some(value) = self.get_raw(key, &s).await? {
                return Ok(value);
            }
        }

        // Return default value
        Ok(definition.default_value)
    }

    async fn get_with_source(&self, key: &str, scope: &Scope) -> Result<SettingWithSource> {
        let definition = self
            .get_definition(key)
            .await?
            .ok_or_else(|| SettingsError::UnknownKey(key.to_string()))?;

        let mut inheritance_chain = Vec::new();
        let mut effective_value: Option<SettingValue> = None;
        let mut effective_scope: Option<Scope> = None;

        // Walk the scope chain
        for s in scope.chain() {
            let value = self.get_raw(key, &s).await?;
            let is_source = effective_value.is_none() && value.is_some();

            if is_source {
                effective_value = value.clone();
                effective_scope = Some(s.clone());
            }

            inheritance_chain.push(InheritanceEntry {
                scope: s,
                value,
                is_source,
            });
        }

        // Add default as final entry
        let default_is_source = effective_value.is_none();
        if default_is_source {
            effective_value = Some(definition.default_value.clone());
            effective_scope = Some(Scope::Global);
        }

        inheritance_chain.push(InheritanceEntry {
            scope: Scope::Global,
            value: Some(definition.default_value),
            is_source: default_is_source,
        });

        Ok(SettingWithSource {
            key: key.to_string(),
            value: effective_value.unwrap(),
            effective_scope: effective_scope.unwrap(),
            inheritance_chain,
        })
    }

    // ========================================================================
    // Batch operations
    // ========================================================================

    async fn get_batch(
        &self,
        keys: &[&str],
        scope: &Scope,
    ) -> Result<HashMap<String, SettingValue>> {
        let mut result = HashMap::new();

        // Get all definitions for validation
        let definitions = self.list_definitions(ListOptions::default()).await?;
        let def_map: HashMap<_, _> = definitions.iter().map(|d| (d.key.as_str(), d)).collect();

        // Get all values for these keys in a single query
        let scope_chain = scope.chain();
        let _scope_types: Vec<&str> = scope_chain.iter().map(|s| s.scope_type()).collect();
        let _scope_ids: Vec<Option<&str>> = scope_chain.iter().map(|s| s.scope_id()).collect();

        // Build query for all keys and scopes
        let key_list: Vec<&str> = keys.to_vec();

        let rows = sqlx::query(
            r#"
            SELECT setting_key, scope, scope_id, value
            FROM settings_values
            WHERE setting_key = ANY($1)
            ORDER BY setting_key,
                     CASE scope
                         WHEN 'tenant' THEN 1
                         WHEN 'global' THEN 2
                     END
            "#,
        )
        .bind(&key_list)
        .fetch_all(&self.pool)
        .await?;

        // Group values by key
        let mut values_by_key: HashMap<String, Vec<(Scope, SettingValue)>> = HashMap::new();
        for row in rows {
            let key: String = row.get("setting_key");
            let scope_type: String = row.get("scope");
            let scope_id: Option<String> = row.get("scope_id");
            let value: serde_json::Value = row.get("value");

            let s = Scope::from_db(&scope_type, scope_id.as_deref());
            values_by_key
                .entry(key)
                .or_default()
                .push((s, SettingValue::Json(value)));
        }

        // Resolve each key
        for key in keys {
            // Find the first matching value in scope chain
            let value = if let Some(values) = values_by_key.get(*key) {
                let mut found = None;
                for s in &scope_chain {
                    for (vs, v) in values {
                        if vs == s {
                            found = Some(v.clone());
                            break;
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
                found
            } else {
                None
            };

            // Fall back to default
            let final_value = match value {
                Some(v) => v,
                None => {
                    if let Some(def) = def_map.get(key) {
                        def.default_value.clone()
                    } else {
                        continue; // Skip unknown keys
                    }
                }
            };

            result.insert(key.to_string(), final_value);
        }

        Ok(result)
    }

    async fn get_all_for_scope(&self, scope: &Scope) -> Result<HashMap<String, SettingValue>> {
        let definitions = self.list_definitions(ListOptions::default()).await?;
        let keys: Vec<&str> = definitions.iter().map(|d| d.key.as_str()).collect();
        self.get_batch(&keys, scope).await
    }

    // ========================================================================
    // Write operations
    // ========================================================================

    async fn set(
        &self,
        key: &str,
        scope: &Scope,
        value: SettingValue,
        options: SetOptions,
    ) -> Result<()> {
        // Validate unless skipped
        if !options.skip_validation {
            let definition = self
                .get_definition(key)
                .await?
                .ok_or_else(|| SettingsError::UnknownKey(key.to_string()))?;

            // Check scope is allowed
            if !definition.is_scope_allowed(scope) {
                return Err(SettingsError::scope_not_allowed(
                    key,
                    scope.clone(),
                    definition.allowed_scopes.clone(),
                ));
            }

            // Check readonly
            if definition.is_readonly {
                return Err(SettingsError::ReadOnly(key.to_string()));
            }

            // Validate value
            definition.validate_value(key, &value)?;
        }

        // Get old value for audit
        let old_record = self.get_raw_record(key, scope).await?;
        let old_value = old_record.as_ref().map(|r| r.value.clone());
        let new_version = old_record.as_ref().map(|r| r.version + 1).unwrap_or(1);

        let value_json = value.as_json();

        // Upsert value
        match scope {
            Scope::Global => {
                sqlx::query(
                    r#"
                    INSERT INTO settings_values (setting_key, scope, value, version, created_by, updated_by)
                    VALUES ($1, 'global', $2, $3, $4, $4)
                    ON CONFLICT (setting_key, scope, scope_id) DO UPDATE SET
                        value = EXCLUDED.value,
                        version = EXCLUDED.version,
                        updated_by = EXCLUDED.updated_by,
                        updated_at = NOW()
                    "#,
                )
                .bind(key)
                .bind(&value_json)
                .bind(new_version)
                .bind(&options.actor)
                .execute(&self.pool)
                .await?;
            }
            Scope::Tenant(id) => {
                sqlx::query(
                    r#"
                    INSERT INTO settings_values (setting_key, scope, scope_id, value, version, created_by, updated_by)
                    VALUES ($1, 'tenant', $2, $3, $4, $5, $5)
                    ON CONFLICT (setting_key, scope, scope_id) DO UPDATE SET
                        value = EXCLUDED.value,
                        version = EXCLUDED.version,
                        updated_by = EXCLUDED.updated_by,
                        updated_at = NOW()
                    "#,
                )
                .bind(key)
                .bind(id)
                .bind(&value_json)
                .bind(new_version)
                .bind(&options.actor)
                .execute(&self.pool)
                .await?;
            }
        }

        // Write audit log
        let action = if old_record.is_some() {
            ChangeAction::Updated
        } else {
            ChangeAction::Created
        };

        self.write_audit_log(
            key,
            scope,
            action,
            old_value,
            Some(value_json),
            &options.actor,
        )
        .await?;

        info_!(
            key = %key,
            scope = %scope,
            action = %action,
            actor = ?options.actor,
            "Setting updated"
        );

        Ok(())
    }

    async fn delete(&self, key: &str, scope: &Scope, actor: Option<&str>) -> Result<bool> {
        // Get old value for audit
        let old_record = self.get_raw_record(key, scope).await?;
        if old_record.is_none() {
            return Ok(false);
        }

        let old_value = old_record.as_ref().map(|r| r.value.clone());

        // Delete value
        let result = match scope {
            Scope::Global => {
                sqlx::query(
                    "DELETE FROM settings_values WHERE setting_key = $1 AND scope = 'global'",
                )
                .bind(key)
                .execute(&self.pool)
                .await?
            }
            Scope::Tenant(id) => {
                sqlx::query(
                    "DELETE FROM settings_values WHERE setting_key = $1 AND scope = 'tenant' AND scope_id = $2",
                )
                .bind(key)
                .bind(id)
                .execute(&self.pool)
                .await?
            }
        };

        if result.rows_affected() > 0 {
            // Write audit log
            self.write_audit_log(
                key,
                scope,
                ChangeAction::Deleted,
                old_value,
                None,
                &actor.map(|s| s.to_string()),
            )
            .await?;

            info_!(
                key = %key,
                scope = %scope,
                actor = ?actor,
                "Setting deleted"
            );

            Ok(true)
        } else {
            Ok(false)
        }
    }

    // ========================================================================
    // Change tracking
    // ========================================================================

    async fn get_changed_since(&self, since: DateTime<Utc>) -> Result<Vec<SettingChangedEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT setting_key, scope, scope_id, action, old_value, new_value, actor_id, created_at
            FROM settings_audit_log
            WHERE created_at > $1
            ORDER BY created_at
            "#,
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await?;

        let mut events = Vec::with_capacity(rows.len());
        for row in rows {
            let key: String = row.get("setting_key");
            let scope_type: String = row.get("scope");
            let scope_id: Option<String> = row.get("scope_id");
            let action_str: String = row.get("action");
            let old_value: Option<serde_json::Value> = row.get("old_value");
            let new_value: Option<serde_json::Value> = row.get("new_value");
            let actor: Option<String> = row.get("actor_id");
            let timestamp: DateTime<Utc> = row.get("created_at");

            events.push(SettingChangedEvent {
                key,
                scope: Scope::from_db(&scope_type, scope_id.as_deref()),
                action: ChangeAction::from_db(&action_str),
                old_value: old_value.map(SettingValue::Json),
                new_value: new_value.map(SettingValue::Json),
                timestamp,
                actor,
            });
        }

        Ok(events)
    }

    async fn get_latest_updated_at(&self) -> Result<DateTime<Utc>> {
        let row = sqlx::query(
            "SELECT COALESCE(MAX(updated_at), NOW()) as max_updated FROM settings_values",
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(row.get("max_updated"))
    }

    // ========================================================================
    // Audit
    // ========================================================================

    async fn get_audit_log(
        &self,
        key: Option<&str>,
        scope: Option<&Scope>,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: i64,
    ) -> Result<Vec<AuditLogEntry>> {
        let mut query = String::from(
            r#"
            SELECT id, setting_key, scope, scope_id, action, old_value, new_value,
                   actor_id, actor_type, source_ip, created_at
            FROM settings_audit_log
            WHERE 1=1
            "#,
        );

        let mut bind_idx = 1;

        if key.is_some() {
            query.push_str(&format!(" AND setting_key = ${}", bind_idx));
            bind_idx += 1;
        }

        if scope.is_some() {
            query.push_str(&format!(" AND scope = ${}", bind_idx));
            bind_idx += 1;
            if matches!(scope, Some(Scope::Tenant(_))) {
                query.push_str(&format!(" AND scope_id = ${}", bind_idx));
                bind_idx += 1;
            }
        }

        if from.is_some() {
            query.push_str(&format!(" AND created_at >= ${}", bind_idx));
            bind_idx += 1;
        }

        if to.is_some() {
            query.push_str(&format!(" AND created_at <= ${}", bind_idx));
            bind_idx += 1;
        }

        query.push_str(&format!(" ORDER BY created_at DESC LIMIT ${}", bind_idx));

        // Build and execute query dynamically
        let mut q = sqlx::query(&query);

        if let Some(k) = key {
            q = q.bind(k);
        }
        if let Some(s) = scope {
            q = q.bind(s.scope_type());
            if let Scope::Tenant(id) = s {
                q = q.bind(id);
            }
        }
        if let Some(f) = from {
            q = q.bind(f);
        }
        if let Some(t) = to {
            q = q.bind(t);
        }
        q = q.bind(limit);

        let rows = q.fetch_all(&self.pool).await?;

        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            entries.push(AuditLogEntry {
                id: row.get("id"),
                setting_key: row.get("setting_key"),
                scope: row.get("scope"),
                scope_id: row.get("scope_id"),
                action: ChangeAction::from_db(row.get::<&str, _>("action")),
                old_value: row.get("old_value"),
                new_value: row.get("new_value"),
                actor_id: row.get("actor_id"),
                actor_type: row.get("actor_type"),
                source_ip: row.get::<Option<String>, _>("source_ip"),
                created_at: row.get("created_at"),
            });
        }

        Ok(entries)
    }
}

impl PgSettingsStore {
    /// Writes an entry to the audit log.
    async fn write_audit_log(
        &self,
        key: &str,
        scope: &Scope,
        action: ChangeAction,
        old_value: Option<serde_json::Value>,
        new_value: Option<serde_json::Value>,
        actor: &Option<String>,
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO settings_audit_log (setting_key, scope, scope_id, action, old_value, new_value, actor_id, actor_type)
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'user')
            "#,
        )
        .bind(key)
        .bind(scope.scope_type())
        .bind(scope.scope_id())
        .bind(action.as_str())
        .bind(&old_value)
        .bind(&new_value)
        .bind(actor)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

// ============================================================================
// Helper functions
// ============================================================================

fn parse_definition_row(row: &sqlx::postgres::PgRow) -> Result<SettingDefinition> {
    let id: i32 = row.get("id");
    let key: String = row.get("key");
    let display_name: String = row.get("display_name");
    let description: Option<String> = row.get("description");
    let category: String = row.get("category");
    let value_type_str: String = row.get("value_type");
    let default_value: serde_json::Value = row.get("default_value");
    let validation: Option<serde_json::Value> = row.get("validation");
    let enum_values: Option<Vec<String>> = row.get("enum_values");
    let allowed_scopes: Vec<String> = row.get("allowed_scopes");
    let is_sensitive: bool = row.get("is_sensitive");
    let is_readonly: bool = row.get("is_readonly");
    let is_enabled: bool = row.get("is_enabled");
    let created_at: DateTime<Utc> = row.get("created_at");
    let updated_at: DateTime<Utc> = row.get("updated_at");

    Ok(SettingDefinition {
        id,
        key,
        display_name,
        description,
        category,
        value_type: ValueType::from_db(&value_type_str),
        default_value: SettingValue::Json(default_value),
        validation,
        enum_values,
        allowed_scopes,
        is_sensitive,
        is_readonly,
        is_enabled,
        created_at,
        updated_at,
    })
}

fn parse_record_row(row: &sqlx::postgres::PgRow) -> Result<SettingRecord> {
    Ok(SettingRecord {
        id: row.get("id"),
        setting_key: row.get("setting_key"),
        scope: row.get("scope"),
        scope_id: row.get("scope_id"),
        value: row.get("value"),
        version: row.get("version"),
        created_by: row.get("created_by"),
        updated_by: row.get("updated_by"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Integration tests would require a real database connection
    // These are unit tests for helper functions

    #[test]
    fn test_scope_chain() {
        let global = Scope::Global;
        assert_eq!(global.chain().len(), 1);
        assert_eq!(global.scope_type(), "global");
        assert!(global.scope_id().is_none());

        let tenant = Scope::Tenant("acme".into());
        assert_eq!(tenant.chain().len(), 2);
        assert_eq!(tenant.scope_type(), "tenant");
        assert_eq!(tenant.scope_id(), Some("acme"));
    }

    #[test]
    fn test_change_action() {
        assert_eq!(ChangeAction::Created.as_str(), "created");
        assert_eq!(ChangeAction::Updated.as_str(), "updated");
        assert_eq!(ChangeAction::Deleted.as_str(), "deleted");

        assert!(matches!(
            ChangeAction::from_db("created"),
            ChangeAction::Created
        ));
        assert!(matches!(
            ChangeAction::from_db("updated"),
            ChangeAction::Updated
        ));
        assert!(matches!(
            ChangeAction::from_db("deleted"),
            ChangeAction::Deleted
        ));
        assert!(matches!(
            ChangeAction::from_db("unknown"),
            ChangeAction::Updated
        ));
    }
}
