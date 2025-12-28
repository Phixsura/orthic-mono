//! Settings service for orthic-console.
//!
//! Provides business logic for managing configuration settings including:
//! - Definition listing and retrieval
//! - Scoped value get/set/delete
//! - Batch operations
//! - Audit log queries

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use orthic_settings::{
    AuditLogEntry, CachedSettingsStore, ListOptions, PgSettingsStore, Scope, SetOptions,
    SettingDefinition, SettingValue, SettingWithSource, SettingsStore,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;

/// Settings service.
pub struct SettingsService {
    store: Arc<CachedSettingsStore<PgSettingsStore>>,
}

/// Query parameters for listing definitions.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDefinitionsQuery {
    pub category: Option<String>,
    pub include_disabled: Option<bool>,
}

/// Query parameters for getting a setting value.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetValueQuery {
    pub key: String,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
}

/// Parameters for setting a value.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetValueParams {
    pub key: String,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
    pub value: serde_json::Value,
    pub comment: Option<String>,
}

/// Parameters for batch get.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchGetParams {
    pub keys: Vec<String>,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
}

/// Query parameters for audit log.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogQuery {
    pub key: Option<String>,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
}

/// Setting definition info for API responses.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingDefinitionInfo {
    pub id: i32,
    pub key: String,
    pub display_name: String,
    pub description: Option<String>,
    pub category: String,
    pub value_type: String,
    pub default_value: serde_json::Value,
    pub validation: Option<serde_json::Value>,
    pub enum_values: Option<Vec<String>>,
    pub allowed_scopes: Vec<String>,
    pub is_sensitive: bool,
    pub is_readonly: bool,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Setting value with source info for API responses.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingValueWithSource {
    pub key: String,
    pub value: serde_json::Value,
    pub effective_scope: String,
    pub effective_scope_id: Option<String>,
    pub inheritance_chain: Vec<InheritanceEntryInfo>,
}

/// Inheritance entry info.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InheritanceEntryInfo {
    pub scope: String,
    pub scope_id: Option<String>,
    pub value: Option<serde_json::Value>,
    pub is_source: bool,
}

/// Audit log entry info.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntryInfo {
    pub id: i64,
    pub setting_key: String,
    pub scope: String,
    pub scope_id: Option<String>,
    pub action: String,
    pub old_value: Option<serde_json::Value>,
    pub new_value: Option<serde_json::Value>,
    pub actor_id: Option<String>,
    pub actor_type: Option<String>,
    pub source_ip: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl SettingsService {
    /// Create a new settings service from a database pool.
    pub fn new(pool: PgPool) -> Self {
        let pg_store = PgSettingsStore::new(pool);
        let cached_store = CachedSettingsStore::new(pg_store, Default::default());
        Self {
            store: Arc::new(cached_store),
        }
    }

    /// Create from an existing cached store.
    pub fn from_cached_store(store: Arc<CachedSettingsStore<PgSettingsStore>>) -> Self {
        Self { store }
    }

    /// List setting definitions.
    pub async fn list_definitions(
        &self,
        query: ListDefinitionsQuery,
    ) -> ConsoleResult<Vec<SettingDefinitionInfo>> {
        let options = ListOptions {
            category: query.category,
            include_disabled: query.include_disabled.unwrap_or(false),
            limit: None,
            offset: None,
        };

        let definitions = self
            .store
            .list_definitions(options)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(definitions
            .into_iter()
            .map(SettingDefinitionInfo::from)
            .collect())
    }

    /// Get a single setting definition.
    pub async fn get_definition(&self, key: &str) -> ConsoleResult<SettingDefinitionInfo> {
        let definition = self
            .store
            .get_definition(key)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?
            .ok_or_else(|| ConsoleError::not_found(&format!("setting definition: {}", key)))?;

        Ok(SettingDefinitionInfo::from(definition))
    }

    /// Get a setting value (with inheritance).
    pub async fn get_value(&self, query: GetValueQuery) -> ConsoleResult<serde_json::Value> {
        let scope = parse_scope(query.scope.as_deref(), query.scope_id.as_deref());

        let value = self
            .store
            .get_merged(&query.key, &scope)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(value.as_json())
    }

    /// Get a setting value with source information.
    pub async fn get_value_with_source(
        &self,
        query: GetValueQuery,
    ) -> ConsoleResult<SettingValueWithSource> {
        let scope = parse_scope(query.scope.as_deref(), query.scope_id.as_deref());

        let with_source = self
            .store
            .get_with_source(&query.key, &scope)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(SettingValueWithSource::from(with_source))
    }

    /// Set a setting value.
    pub async fn set_value(&self, actor: &str, params: SetValueParams) -> ConsoleResult<()> {
        let scope = parse_scope(params.scope.as_deref(), params.scope_id.as_deref());

        let value = SettingValue::Json(params.value);

        let mut options = SetOptions::with_actor(actor);
        if let Some(comment) = params.comment {
            options = options.comment(comment);
        }

        self.store
            .set(&params.key, &scope, value, options)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(())
    }

    /// Delete a setting value.
    pub async fn delete_value(
        &self,
        actor: &str,
        key: &str,
        scope: Option<&str>,
        scope_id: Option<&str>,
    ) -> ConsoleResult<bool> {
        let scope = parse_scope(scope, scope_id);

        let deleted = self
            .store
            .delete(key, &scope, Some(actor))
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(deleted)
    }

    /// Batch get multiple settings.
    pub async fn batch_get(
        &self,
        params: BatchGetParams,
    ) -> ConsoleResult<HashMap<String, serde_json::Value>> {
        let scope = parse_scope(params.scope.as_deref(), params.scope_id.as_deref());

        let keys: Vec<&str> = params.keys.iter().map(|s| s.as_str()).collect();

        let values = self
            .store
            .get_batch(&keys, &scope)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(values
            .into_iter()
            .map(|(k, v)| (k, v.as_json()))
            .collect())
    }

    /// Get audit log.
    pub async fn get_audit_log(
        &self,
        query: AuditLogQuery,
    ) -> ConsoleResult<Vec<AuditLogEntryInfo>> {
        let scope = query
            .scope
            .as_ref()
            .map(|s| parse_scope(Some(s), query.scope_id.as_deref()));

        let entries = self
            .store
            .get_audit_log(
                query.key.as_deref(),
                scope.as_ref(),
                query.from,
                query.to,
                query.limit.unwrap_or(100),
            )
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(entries
            .into_iter()
            .map(AuditLogEntryInfo::from)
            .collect())
    }
}

/// Parse scope from string parameters.
fn parse_scope(scope: Option<&str>, scope_id: Option<&str>) -> Scope {
    match (scope, scope_id) {
        (Some("tenant"), Some(id)) => Scope::Tenant(id.to_string()),
        _ => Scope::Global,
    }
}

impl From<SettingDefinition> for SettingDefinitionInfo {
    fn from(def: SettingDefinition) -> Self {
        Self {
            id: def.id,
            key: def.key,
            display_name: def.display_name,
            description: def.description,
            category: def.category,
            value_type: def.value_type.to_string(),
            default_value: def.default_value.as_json(),
            validation: def.validation,
            enum_values: def.enum_values,
            allowed_scopes: def.allowed_scopes,
            is_sensitive: def.is_sensitive,
            is_readonly: def.is_readonly,
            is_enabled: def.is_enabled,
            created_at: def.created_at,
            updated_at: def.updated_at,
        }
    }
}

impl From<SettingWithSource> for SettingValueWithSource {
    fn from(sws: SettingWithSource) -> Self {
        let (effective_scope, effective_scope_id) = match &sws.effective_scope {
            Scope::Global => ("global".to_string(), None),
            Scope::Tenant(id) => ("tenant".to_string(), Some(id.clone())),
        };

        let inheritance_chain = sws
            .inheritance_chain
            .into_iter()
            .map(|entry| {
                let (scope, scope_id) = match &entry.scope {
                    Scope::Global => ("global".to_string(), None),
                    Scope::Tenant(id) => ("tenant".to_string(), Some(id.clone())),
                };
                InheritanceEntryInfo {
                    scope,
                    scope_id,
                    value: entry.value.map(|v| v.as_json()),
                    is_source: entry.is_source,
                }
            })
            .collect();

        Self {
            key: sws.key,
            value: sws.value.as_json(),
            effective_scope,
            effective_scope_id,
            inheritance_chain,
        }
    }
}

impl From<AuditLogEntry> for AuditLogEntryInfo {
    fn from(entry: AuditLogEntry) -> Self {
        Self {
            id: entry.id,
            setting_key: entry.setting_key,
            scope: entry.scope,
            scope_id: entry.scope_id,
            action: entry.action.to_string(),
            old_value: entry.old_value,
            new_value: entry.new_value,
            actor_id: entry.actor_id,
            actor_type: entry.actor_type,
            source_ip: entry.source_ip,
            created_at: entry.created_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_scope_global() {
        let scope = parse_scope(None, None);
        assert_eq!(scope, Scope::Global);
    }

    #[test]
    fn test_parse_scope_tenant() {
        let scope = parse_scope(Some("tenant"), Some("acme"));
        assert_eq!(scope, Scope::Tenant("acme".to_string()));
    }

    #[test]
    fn test_list_definitions_query_defaults() {
        let query = ListDefinitionsQuery::default();
        assert!(query.category.is_none());
        assert!(query.include_disabled.is_none());
    }
}
