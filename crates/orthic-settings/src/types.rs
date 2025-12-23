//! Core types for orthic-settings.
//!
//! This module defines the fundamental types used throughout the settings system:
//! - [`Scope`] - Configuration scope hierarchy (Global → Tenant)
//! - [`SettingValue`] - Type-safe configuration values
//! - [`SettingDefinition`] - Configuration item metadata
//! - [`ValueType`] - Supported value types

use crate::error::SettingsError;
use chrono::{DateTime, Utc};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fmt;
use std::hash::Hash;

// ============================================================================
// Scope - Configuration scope hierarchy
// ============================================================================

/// Configuration scope representing the 2-layer hierarchy.
///
/// The scope determines which configuration value takes precedence:
/// - `Tenant` overrides `Global`
/// - `Global` is the platform default
///
/// # Example
///
/// ```rust
/// use orthic_settings::Scope;
///
/// // Global scope (platform default)
/// let global = Scope::Global;
///
/// // Tenant scope (enterprise override)
/// let tenant = Scope::Tenant("acme_corp".into());
///
/// // Get the inheritance chain
/// assert_eq!(tenant.chain().len(), 2); // [Tenant, Global]
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(tag = "type", content = "id")]
pub enum Scope {
    /// Global scope - platform-wide default configuration.
    #[default]
    Global,
    /// Tenant scope - organization/enterprise-specific override.
    Tenant(String),
}

impl Scope {
    /// Returns the parent scope, if any.
    ///
    /// - `Tenant` → `Some(Global)`
    /// - `Global` → `None`
    pub fn parent(&self) -> Option<Scope> {
        match self {
            Scope::Tenant(_) => Some(Scope::Global),
            Scope::Global => None,
        }
    }

    /// Builds the scope inheritance chain from highest to lowest priority.
    ///
    /// Returns a vector starting with the current scope and ending with Global.
    ///
    /// # Example
    ///
    /// ```rust
    /// use orthic_settings::Scope;
    ///
    /// let tenant = Scope::Tenant("acme".into());
    /// let chain = tenant.chain();
    /// // chain = [Tenant("acme"), Global]
    /// ```
    pub fn chain(&self) -> Vec<Scope> {
        match self {
            Scope::Global => vec![Scope::Global],
            Scope::Tenant(id) => vec![Scope::Tenant(id.clone()), Scope::Global],
        }
    }

    /// Returns the scope type as a string for database storage.
    pub fn scope_type(&self) -> &'static str {
        match self {
            Scope::Global => "global",
            Scope::Tenant(_) => "tenant",
        }
    }

    /// Returns the scope ID, if applicable.
    pub fn scope_id(&self) -> Option<&str> {
        match self {
            Scope::Global => None,
            Scope::Tenant(id) => Some(id),
        }
    }

    /// Parses a scope from database fields.
    ///
    /// # Arguments
    ///
    /// * `scope_type` - The scope type string ("global" or "tenant")
    /// * `scope_id` - The optional scope identifier
    pub fn from_db(scope_type: &str, scope_id: Option<&str>) -> Self {
        match (scope_type, scope_id) {
            ("tenant", Some(id)) => Scope::Tenant(id.to_string()),
            _ => Scope::Global,
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Scope::Global => write!(f, "global"),
            Scope::Tenant(id) => write!(f, "tenant:{}", id),
        }
    }
}

// ============================================================================
// ValueType - Supported value types
// ============================================================================

/// Enumeration of supported setting value types.
///
/// Used in [`SettingDefinition`] to declare the expected type of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueType {
    /// String value
    String,
    /// 64-bit signed integer
    Int,
    /// 64-bit floating point
    Float,
    /// Boolean value
    Bool,
    /// JSON object or array
    Json,
    /// Enumerated string value (one of predefined options)
    Enum,
}

impl ValueType {
    /// Parses a ValueType from a database string.
    pub fn from_db(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "string" => ValueType::String,
            "int" | "integer" => ValueType::Int,
            "float" | "double" => ValueType::Float,
            "bool" | "boolean" => ValueType::Bool,
            "json" | "object" => ValueType::Json,
            "enum" => ValueType::Enum,
            _ => ValueType::String,
        }
    }

    /// Returns the database string representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            ValueType::String => "string",
            ValueType::Int => "int",
            ValueType::Float => "float",
            ValueType::Bool => "bool",
            ValueType::Json => "json",
            ValueType::Enum => "enum",
        }
    }
}

impl fmt::Display for ValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================================
// SettingValue - Type-safe configuration value
// ============================================================================

/// A type-safe setting value that can hold different types.
///
/// All values are stored as JSON in the database but can be converted
/// to/from strongly-typed Rust values.
///
/// # Example
///
/// ```rust
/// use orthic_settings::SettingValue;
///
/// let value = SettingValue::String("mask".to_string());
/// assert_eq!(value.as_str(), Some("mask"));
///
/// let int_value = SettingValue::Int(100);
/// assert_eq!(int_value.as_i64(), Some(100));
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    /// String value
    String(String),
    /// Integer value (i64)
    Int(i64),
    /// Floating point value (f64)
    Float(f64),
    /// Boolean value
    Bool(bool),
    /// JSON value (object, array, or any JSON type)
    Json(serde_json::Value),
}

impl SettingValue {
    /// Returns the value as a string reference, if applicable.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            SettingValue::String(s) => Some(s),
            SettingValue::Json(serde_json::Value::String(s)) => Some(s),
            _ => None,
        }
    }

    /// Returns the value as an i64, if applicable.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            SettingValue::Int(n) => Some(*n),
            SettingValue::Json(serde_json::Value::Number(n)) => n.as_i64(),
            _ => None,
        }
    }

    /// Returns the value as an f64, if applicable.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            SettingValue::Float(n) => Some(*n),
            SettingValue::Int(n) => Some(*n as f64),
            SettingValue::Json(serde_json::Value::Number(n)) => n.as_f64(),
            _ => None,
        }
    }

    /// Returns the value as a boolean, if applicable.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            SettingValue::Bool(b) => Some(*b),
            SettingValue::Json(serde_json::Value::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    /// Returns the value as a JSON reference.
    pub fn as_json(&self) -> serde_json::Value {
        match self {
            SettingValue::String(s) => serde_json::Value::String(s.clone()),
            SettingValue::Int(n) => serde_json::json!(*n),
            SettingValue::Float(n) => serde_json::json!(*n),
            SettingValue::Bool(b) => serde_json::Value::Bool(*b),
            SettingValue::Json(v) => v.clone(),
        }
    }

    /// Attempts to deserialize the value into a concrete type.
    ///
    /// # Example
    ///
    /// ```rust
    /// use orthic_settings::SettingValue;
    ///
    /// let value = SettingValue::Int(42);
    /// let num: i64 = value.try_into_type().unwrap();
    /// assert_eq!(num, 42);
    /// ```
    pub fn try_into_type<T: DeserializeOwned>(self) -> Result<T, serde_json::Error> {
        let json = self.as_json();
        serde_json::from_value(json)
    }

    /// Creates a SettingValue from a serializable type.
    pub fn from_value<T: Serialize>(value: T) -> Result<Self, serde_json::Error> {
        let json = serde_json::to_value(value)?;
        Ok(SettingValue::Json(json))
    }

    /// Checks if the value matches the expected type.
    pub fn matches_type(&self, expected: &ValueType) -> bool {
        match (self, expected) {
            (SettingValue::String(_), ValueType::String) => true,
            (SettingValue::String(_), ValueType::Enum) => true,
            (SettingValue::Int(_), ValueType::Int) => true,
            (SettingValue::Float(_), ValueType::Float) => true,
            (SettingValue::Bool(_), ValueType::Bool) => true,
            (SettingValue::Json(_), ValueType::Json) => true,
            // JSON can hold any type
            (SettingValue::Json(v), ValueType::String) => v.is_string(),
            (SettingValue::Json(v), ValueType::Int) => v.is_i64(),
            (SettingValue::Json(v), ValueType::Float) => v.is_f64(),
            (SettingValue::Json(v), ValueType::Bool) => v.is_boolean(),
            (SettingValue::Json(v), ValueType::Enum) => v.is_string(),
            _ => false,
        }
    }

    /// Returns the type name as a string for error messages.
    pub fn type_name(&self) -> &'static str {
        match self {
            SettingValue::String(_) => "string",
            SettingValue::Int(_) => "int",
            SettingValue::Float(_) => "float",
            SettingValue::Bool(_) => "bool",
            SettingValue::Json(_) => "json",
        }
    }
}

impl fmt::Display for SettingValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingValue::String(s) => write!(f, "{}", s),
            SettingValue::Int(n) => write!(f, "{}", n),
            SettingValue::Float(n) => write!(f, "{}", n),
            SettingValue::Bool(b) => write!(f, "{}", b),
            SettingValue::Json(v) => write!(f, "{}", v),
        }
    }
}

impl Default for SettingValue {
    fn default() -> Self {
        SettingValue::Json(serde_json::Value::Null)
    }
}

impl From<String> for SettingValue {
    fn from(s: String) -> Self {
        SettingValue::String(s)
    }
}

impl From<&str> for SettingValue {
    fn from(s: &str) -> Self {
        SettingValue::String(s.to_string())
    }
}

impl From<i64> for SettingValue {
    fn from(n: i64) -> Self {
        SettingValue::Int(n)
    }
}

impl From<i32> for SettingValue {
    fn from(n: i32) -> Self {
        SettingValue::Int(n as i64)
    }
}

impl From<f64> for SettingValue {
    fn from(n: f64) -> Self {
        SettingValue::Float(n)
    }
}

impl From<bool> for SettingValue {
    fn from(b: bool) -> Self {
        SettingValue::Bool(b)
    }
}

impl From<serde_json::Value> for SettingValue {
    fn from(v: serde_json::Value) -> Self {
        SettingValue::Json(v)
    }
}

// ============================================================================
// SettingDefinition - Configuration item metadata
// ============================================================================

/// Definition of a configuration item.
///
/// This contains metadata about a setting including its key, type,
/// default value, validation rules, and allowed scopes.
///
/// # Example
///
/// ```rust
/// use orthic_settings::{SettingDefinition, ValueType, SettingValue};
///
/// let definition = SettingDefinition {
///     id: 1,
///     key: "pii.action".to_string(),
///     display_name: "PII Detection Action".to_string(),
///     description: Some("Action to take when PII is detected".to_string()),
///     category: "security".to_string(),
///     value_type: ValueType::Enum,
///     default_value: SettingValue::String("log_only".to_string()),
///     validation: None,
///     enum_values: Some(vec!["disabled".to_string(), "log_only".to_string(), "block".to_string(), "mask".to_string()]),
///     allowed_scopes: vec!["global".to_string(), "tenant".to_string()],
///     is_sensitive: false,
///     is_readonly: false,
///     is_enabled: true,
///     created_at: chrono::Utc::now(),
///     updated_at: chrono::Utc::now(),
/// };
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingDefinition {
    /// Unique identifier
    pub id: i32,
    /// Unique key (e.g., "pii.action", "quota.rpm_default")
    pub key: String,
    /// Human-readable name
    pub display_name: String,
    /// Optional description
    pub description: Option<String>,
    /// Category for grouping (e.g., "security", "quota", "audit")
    pub category: String,
    /// Expected value type
    pub value_type: ValueType,
    /// Default value when not overridden
    pub default_value: SettingValue,
    /// JSON Schema or simple validation rules
    pub validation: Option<serde_json::Value>,
    /// Allowed values for enum type
    #[serde(default)]
    pub enum_values: Option<Vec<String>>,
    /// Scopes where this setting can be overridden
    pub allowed_scopes: Vec<String>,
    /// Whether the value should be masked in logs/API responses
    pub is_sensitive: bool,
    /// Whether the value can be modified via API
    pub is_readonly: bool,
    /// Whether the setting is active
    pub is_enabled: bool,
    /// Creation timestamp
    pub created_at: DateTime<Utc>,
    /// Last update timestamp
    pub updated_at: DateTime<Utc>,
}

impl SettingDefinition {
    /// Checks if the given scope is allowed for this setting.
    pub fn is_scope_allowed(&self, scope: &Scope) -> bool {
        self.allowed_scopes.contains(&scope.scope_type().to_string())
    }

    /// Validates a value against this definition.
    ///
    /// Returns `Ok(())` if valid, or a specific [`SettingsError`] if invalid.
    ///
    /// # Errors
    ///
    /// - [`SettingsError::TypeMismatch`] if the value type doesn't match the definition
    /// - [`SettingsError::InvalidEnumValue`] if an enum value is not in the allowed list
    pub fn validate_value(&self, key: &str, value: &SettingValue) -> Result<(), SettingsError> {
        // Check type compatibility
        if !value.matches_type(&self.value_type) {
            return Err(SettingsError::type_mismatch(
                key,
                self.value_type,
                value.type_name(),
            ));
        }

        // Check enum values
        if self.value_type == ValueType::Enum {
            if let Some(allowed) = &self.enum_values {
                if let Some(s) = value.as_str() {
                    if !allowed.iter().any(|v| v == s) {
                        return Err(SettingsError::invalid_enum_value(
                            key,
                            s,
                            allowed.clone(),
                        ));
                    }
                }
            }
        }

        Ok(())
    }
}

// ============================================================================
// SettingRecord - Database record for a setting value
// ============================================================================

/// A stored setting value with scope and metadata.
///
/// This represents a row in the `settings_values` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingRecord {
    /// Unique identifier
    pub id: i32,
    /// Setting key (references definition)
    pub setting_key: String,
    /// Scope type ("global" or "tenant")
    pub scope: String,
    /// Scope identifier (tenant_id for tenant scope)
    pub scope_id: Option<String>,
    /// The actual value
    pub value: serde_json::Value,
    /// Version number for optimistic locking
    pub version: i32,
    /// Who created this record
    pub created_by: Option<String>,
    /// Who last updated this record
    pub updated_by: Option<String>,
    /// Creation timestamp
    pub created_at: DateTime<Utc>,
    /// Last update timestamp
    pub updated_at: DateTime<Utc>,
}

impl SettingRecord {
    /// Converts the record's scope fields to a [`Scope`].
    pub fn to_scope(&self) -> Scope {
        Scope::from_db(&self.scope, self.scope_id.as_deref())
    }

    /// Converts the record's value to a [`SettingValue`].
    pub fn to_setting_value(&self) -> SettingValue {
        SettingValue::Json(self.value.clone())
    }
}

// ============================================================================
// SettingWithSource - Value with provenance information
// ============================================================================

/// A setting value along with information about where it came from.
///
/// This is useful for debugging configuration inheritance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingWithSource {
    /// The setting key
    pub key: String,
    /// The effective value
    pub value: SettingValue,
    /// The scope where the value was found
    pub effective_scope: Scope,
    /// The full inheritance chain that was checked
    pub inheritance_chain: Vec<InheritanceEntry>,
}

/// An entry in the inheritance chain showing what value exists at each scope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InheritanceEntry {
    /// The scope level
    pub scope: Scope,
    /// The value at this scope (None if not set)
    pub value: Option<SettingValue>,
    /// Whether this scope was the one that provided the effective value
    pub is_source: bool,
}

// ============================================================================
// ChangeAction - Type of configuration change
// ============================================================================

/// Type of change made to a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeAction {
    /// Setting was created
    Created,
    /// Setting was updated
    Updated,
    /// Setting was deleted
    Deleted,
}

impl ChangeAction {
    /// Parses from a database string.
    pub fn from_db(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "created" | "insert" => ChangeAction::Created,
            "updated" | "update" => ChangeAction::Updated,
            "deleted" | "delete" => ChangeAction::Deleted,
            _ => ChangeAction::Updated,
        }
    }

    /// Returns the database string representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            ChangeAction::Created => "created",
            ChangeAction::Updated => "updated",
            ChangeAction::Deleted => "deleted",
        }
    }
}

impl fmt::Display for ChangeAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ============================================================================
// SettingChangedEvent - Hot-reload notification
// ============================================================================

/// Event emitted when a setting changes.
///
/// Used for cache invalidation and hot-reload notifications.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingChangedEvent {
    /// The setting key that changed
    pub key: String,
    /// The scope where the change occurred
    pub scope: Scope,
    /// The type of change
    pub action: ChangeAction,
    /// The old value (for updates and deletes)
    pub old_value: Option<SettingValue>,
    /// The new value (for creates and updates)
    pub new_value: Option<SettingValue>,
    /// When the change occurred
    pub timestamp: DateTime<Utc>,
    /// Who made the change
    pub actor: Option<String>,
}

impl SettingChangedEvent {
    /// Creates a new change event.
    pub fn new(
        key: impl Into<String>,
        scope: Scope,
        action: ChangeAction,
        old_value: Option<SettingValue>,
        new_value: Option<SettingValue>,
        actor: Option<String>,
    ) -> Self {
        Self {
            key: key.into(),
            scope,
            action,
            old_value,
            new_value,
            timestamp: Utc::now(),
            actor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scope_chain() {
        let global = Scope::Global;
        assert_eq!(global.chain(), vec![Scope::Global]);
        assert_eq!(global.parent(), None);

        let tenant = Scope::Tenant("acme".into());
        assert_eq!(
            tenant.chain(),
            vec![Scope::Tenant("acme".into()), Scope::Global]
        );
        assert_eq!(tenant.parent(), Some(Scope::Global));
    }

    #[test]
    fn test_scope_from_db() {
        assert_eq!(Scope::from_db("global", None), Scope::Global);
        assert_eq!(
            Scope::from_db("tenant", Some("acme")),
            Scope::Tenant("acme".into())
        );
        assert_eq!(Scope::from_db("tenant", None), Scope::Global);
    }

    #[test]
    fn test_setting_value_conversions() {
        let str_val = SettingValue::from("hello");
        assert_eq!(str_val.as_str(), Some("hello"));

        let int_val = SettingValue::from(42i64);
        assert_eq!(int_val.as_i64(), Some(42));

        let bool_val = SettingValue::from(true);
        assert_eq!(bool_val.as_bool(), Some(true));

        let float_val = SettingValue::from(3.14f64);
        assert_eq!(float_val.as_f64(), Some(3.14));
    }

    #[test]
    fn test_setting_value_type_matching() {
        let str_val = SettingValue::String("test".into());
        assert!(str_val.matches_type(&ValueType::String));
        assert!(str_val.matches_type(&ValueType::Enum));
        assert!(!str_val.matches_type(&ValueType::Int));

        let int_val = SettingValue::Int(42);
        assert!(int_val.matches_type(&ValueType::Int));
        assert!(!int_val.matches_type(&ValueType::String));
    }

    #[test]
    fn test_value_type_parsing() {
        assert_eq!(ValueType::from_db("string"), ValueType::String);
        assert_eq!(ValueType::from_db("int"), ValueType::Int);
        assert_eq!(ValueType::from_db("integer"), ValueType::Int);
        assert_eq!(ValueType::from_db("bool"), ValueType::Bool);
        assert_eq!(ValueType::from_db("boolean"), ValueType::Bool);
        assert_eq!(ValueType::from_db("json"), ValueType::Json);
        assert_eq!(ValueType::from_db("enum"), ValueType::Enum);
    }
}
