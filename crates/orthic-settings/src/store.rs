//! Settings store abstraction.
//!
//! This module defines the [`SettingsStore`] trait which provides the interface
//! for storing and retrieving settings from a backend (e.g., PostgreSQL).

use crate::error::Result;
use crate::types::{
    ChangeAction, Scope, SettingChangedEvent, SettingDefinition, SettingRecord, SettingValue,
    SettingWithSource,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;

/// Configuration for setting operations.
#[derive(Debug, Clone, Default)]
pub struct SetOptions {
    /// Who is making this change (for audit logging)
    pub actor: Option<String>,
    /// Optional comment explaining the change
    pub comment: Option<String>,
    /// Whether to skip validation
    pub skip_validation: bool,
}

impl SetOptions {
    /// Creates a new SetOptions with an actor.
    pub fn with_actor(actor: impl Into<String>) -> Self {
        Self {
            actor: Some(actor.into()),
            ..Default::default()
        }
    }

    /// Adds a comment to the options.
    pub fn comment(mut self, comment: impl Into<String>) -> Self {
        self.comment = Some(comment.into());
        self
    }
}

/// Options for listing settings.
#[derive(Debug, Clone, Default)]
pub struct ListOptions {
    /// Filter by category
    pub category: Option<String>,
    /// Include disabled settings
    pub include_disabled: bool,
    /// Limit number of results
    pub limit: Option<i64>,
    /// Offset for pagination
    pub offset: Option<i64>,
}

impl ListOptions {
    /// Creates options filtered by category.
    pub fn by_category(category: impl Into<String>) -> Self {
        Self {
            category: Some(category.into()),
            ..Default::default()
        }
    }

    /// Includes disabled settings.
    pub fn include_disabled(mut self) -> Self {
        self.include_disabled = true;
        self
    }

    /// Sets pagination.
    pub fn paginate(mut self, limit: i64, offset: i64) -> Self {
        self.limit = Some(limit);
        self.offset = Some(offset);
        self
    }
}

/// Abstract interface for settings storage.
///
/// This trait defines all operations for managing settings definitions and values.
/// Implementations must handle:
/// - CRUD operations for definitions and values
/// - Scope-based inheritance (Tenant → Global → Default)
/// - Audit logging
/// - Change notifications
///
/// # Example
///
/// ```rust,ignore
/// use orthic_settings::{SettingsStore, Scope, SettingValue};
///
/// async fn example(store: &impl SettingsStore) -> Result<(), Box<dyn std::error::Error>> {
///     // Get merged value (with inheritance)
///     let value = store.get_merged("pii.action", &Scope::Tenant("acme".into())).await?;
///     println!("PII action: {}", value);
///
///     // Set a tenant-specific override
///     store.set(
///         "pii.action",
///         &Scope::Tenant("acme".into()),
///         SettingValue::String("mask".into()),
///         SetOptions::with_actor("admin@acme.com"),
///     ).await?;
///
///     Ok(())
/// }
/// ```
#[async_trait]
pub trait SettingsStore: Send + Sync {
    // ========================================================================
    // Definition operations
    // ========================================================================

    /// Gets a setting definition by key.
    ///
    /// Returns `None` if the definition doesn't exist.
    async fn get_definition(&self, key: &str) -> Result<Option<SettingDefinition>>;

    /// Lists all setting definitions.
    ///
    /// Use `options` to filter by category or include disabled definitions.
    async fn list_definitions(&self, options: ListOptions) -> Result<Vec<SettingDefinition>>;

    /// Creates or updates a setting definition.
    ///
    /// This is typically used during initialization to register settings.
    async fn upsert_definition(&self, definition: &SettingDefinition) -> Result<()>;

    // ========================================================================
    // Value operations (raw - no inheritance)
    // ========================================================================

    /// Gets the raw value at a specific scope (no inheritance).
    ///
    /// Returns `None` if no value is set at this exact scope.
    async fn get_raw(&self, key: &str, scope: &Scope) -> Result<Option<SettingValue>>;

    /// Gets the raw record at a specific scope (includes metadata).
    async fn get_raw_record(&self, key: &str, scope: &Scope) -> Result<Option<SettingRecord>>;

    /// Lists all raw values for a key across all scopes.
    async fn list_raw_values(&self, key: &str) -> Result<Vec<SettingRecord>>;

    // ========================================================================
    // Value operations (with inheritance)
    // ========================================================================

    /// Gets the effective value with scope inheritance.
    ///
    /// Searches the scope chain (e.g., Tenant → Global) and returns the
    /// first value found. Falls back to the definition's default if no
    /// value is set at any scope.
    ///
    /// # Errors
    ///
    /// Returns `SettingsError::UnknownKey` if the key doesn't exist in definitions.
    async fn get_merged(&self, key: &str, scope: &Scope) -> Result<SettingValue>;

    /// Gets the effective value with source information.
    ///
    /// Like `get_merged`, but also returns which scope provided the value
    /// and the full inheritance chain.
    async fn get_with_source(&self, key: &str, scope: &Scope) -> Result<SettingWithSource>;

    // ========================================================================
    // Batch operations
    // ========================================================================

    /// Gets multiple values at once.
    ///
    /// More efficient than calling `get_merged` multiple times.
    async fn get_batch(
        &self,
        keys: &[&str],
        scope: &Scope,
    ) -> Result<HashMap<String, SettingValue>>;

    /// Gets all settings for a scope.
    ///
    /// Returns all defined settings with their effective values for the given scope.
    async fn get_all_for_scope(&self, scope: &Scope) -> Result<HashMap<String, SettingValue>>;

    // ========================================================================
    // Write operations
    // ========================================================================

    /// Sets a value at a specific scope.
    ///
    /// # Validation
    ///
    /// Unless `options.skip_validation` is true, this will:
    /// 1. Check that the key exists in definitions
    /// 2. Check that the scope is allowed for this key
    /// 3. Validate the value against the definition's type and constraints
    ///
    /// # Audit
    ///
    /// The change is recorded in the audit log with the actor from `options`.
    async fn set(
        &self,
        key: &str,
        scope: &Scope,
        value: SettingValue,
        options: SetOptions,
    ) -> Result<()>;

    /// Deletes a value at a specific scope.
    ///
    /// After deletion, queries will fall back to the parent scope or default.
    ///
    /// Returns `true` if a value was deleted, `false` if no value existed.
    async fn delete(&self, key: &str, scope: &Scope, actor: Option<&str>) -> Result<bool>;

    // ========================================================================
    // Change tracking
    // ========================================================================

    /// Gets settings that changed since a given time.
    ///
    /// Used for polling-based hot-reload.
    async fn get_changed_since(&self, since: DateTime<Utc>) -> Result<Vec<SettingChangedEvent>>;

    /// Gets the most recent update timestamp.
    ///
    /// Used to efficiently check if a reload is needed.
    async fn get_latest_updated_at(&self) -> Result<DateTime<Utc>>;

    // ========================================================================
    // Audit
    // ========================================================================

    /// Queries the audit log.
    async fn get_audit_log(
        &self,
        key: Option<&str>,
        scope: Option<&Scope>,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: i64,
    ) -> Result<Vec<AuditLogEntry>>;
}

/// An entry in the settings audit log.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuditLogEntry {
    /// Unique identifier
    pub id: i64,
    /// Setting key
    pub setting_key: String,
    /// Scope type
    pub scope: String,
    /// Scope ID
    pub scope_id: Option<String>,
    /// Type of change
    pub action: ChangeAction,
    /// Value before the change
    pub old_value: Option<serde_json::Value>,
    /// Value after the change
    pub new_value: Option<serde_json::Value>,
    /// Who made the change
    pub actor_id: Option<String>,
    /// Type of actor (user, system, api)
    pub actor_type: Option<String>,
    /// Source IP address
    pub source_ip: Option<String>,
    /// When the change was made
    pub created_at: DateTime<Utc>,
}

/// Extension trait for convenient typed access.
#[async_trait]
pub trait SettingsStoreExt: SettingsStore {
    /// Gets a value and deserializes it to the specified type.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let action: String = store.get("pii.action", &scope).await?;
    /// let rpm: i64 = store.get("quota.rpm_default", &scope).await?;
    /// ```
    async fn get<T: serde::de::DeserializeOwned + Default>(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<T> {
        let value = self.get_merged(key, scope).await?;
        value.try_into_type().map_err(|e| {
            crate::error::SettingsError::Serialization(e)
        })
    }

    /// Gets a value with a fallback default.
    async fn get_or<T: serde::de::DeserializeOwned + Send>(
        &self,
        key: &str,
        scope: &Scope,
        default: T,
    ) -> T {
        match self.get_merged(key, scope).await {
            Ok(value) => value.try_into_type().unwrap_or(default),
            Err(_) => default,
        }
    }

    /// Gets a value as an Option.
    async fn get_opt<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<Option<T>> {
        match self.get_raw(key, scope).await? {
            Some(value) => {
                let typed = value.try_into_type().map_err(|e| {
                    crate::error::SettingsError::Serialization(e)
                })?;
                Ok(Some(typed))
            }
            None => Ok(None),
        }
    }

    /// Sets a value from any serializable type.
    async fn set_value<T: serde::Serialize + Send>(
        &self,
        key: &str,
        scope: &Scope,
        value: T,
        options: SetOptions,
    ) -> Result<()> {
        let setting_value = SettingValue::from_value(value)?;
        self.set(key, scope, setting_value, options).await
    }
}

// Blanket implementation for all SettingsStore implementations
impl<S: SettingsStore> SettingsStoreExt for S {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_options() {
        let opts = SetOptions::with_actor("admin")
            .comment("Initial setup");

        assert_eq!(opts.actor, Some("admin".to_string()));
        assert_eq!(opts.comment, Some("Initial setup".to_string()));
    }

    #[test]
    fn test_list_options() {
        let opts = ListOptions::by_category("security")
            .include_disabled()
            .paginate(10, 20);

        assert_eq!(opts.category, Some("security".to_string()));
        assert!(opts.include_disabled);
        assert_eq!(opts.limit, Some(10));
        assert_eq!(opts.offset, Some(20));
    }
}
