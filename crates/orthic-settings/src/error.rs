//! Error types for orthic-settings.
//!
//! This module defines all error types that can occur when working with settings.
//!
//! # Error Conversion
//!
//! `SettingsError` implements `From<SettingsError> for OrthicError`, allowing
//! automatic conversion when using `?` in functions returning `orthic_common::Result<T>`.
//!
//! Settings errors use the 900_xxxx error code range:
//! - 900_0001: Unknown key
//! - 900_0003: Scope not allowed
//! - 900_0004: Type mismatch
//! - 900_0005: Validation failed
//! - 900_0006: Read only
//! - 900_0007: Invalid enum value

use crate::types::{Scope, ValueType};
use orthic_common::{ErrorCode, OrthicError};
use thiserror::Error;

/// The main error type for settings operations.
#[derive(Debug, Error)]
pub enum SettingsError {
    /// Setting key not found in definitions.
    #[error("unknown setting key: {0}")]
    UnknownKey(String),

    /// Scope not allowed for this setting.
    #[error("scope '{scope}' not allowed for setting '{key}', allowed: {allowed:?}")]
    ScopeNotAllowed {
        key: String,
        scope: Scope,
        allowed: Vec<String>,
    },

    /// Type mismatch between value and definition.
    #[error("type mismatch for '{key}': expected {expected}, got {actual}")]
    TypeMismatch {
        key: String,
        expected: ValueType,
        actual: String,
    },

    /// Value validation failed.
    #[error("validation failed for '{key}': {reason}")]
    ValidationFailed { key: String, reason: String },

    /// Setting is read-only and cannot be modified.
    #[error("setting '{0}' is read-only")]
    ReadOnly(String),

    /// Enum value not in allowed list.
    #[error("invalid enum value '{value}' for '{key}', allowed: {allowed:?}")]
    InvalidEnumValue {
        key: String,
        value: String,
        allowed: Vec<String>,
    },

    /// Database error.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    /// Serialization/deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Cache error.
    #[error("cache error: {0}")]
    Cache(String),

    /// Configuration error.
    #[error("configuration error: {0}")]
    Config(String),

    /// Redis error (when redis feature is enabled).
    #[cfg(feature = "redis")]
    #[error("redis error: {0}")]
    Redis(#[from] redis::RedisError),

    /// Internal error.
    #[error("internal error: {0}")]
    Internal(String),
}

impl SettingsError {
    /// Creates a new ScopeNotAllowed error.
    pub fn scope_not_allowed(key: impl Into<String>, scope: Scope, allowed: Vec<String>) -> Self {
        SettingsError::ScopeNotAllowed {
            key: key.into(),
            scope,
            allowed,
        }
    }

    /// Creates a new TypeMismatch error.
    pub fn type_mismatch(
        key: impl Into<String>,
        expected: ValueType,
        actual: impl Into<String>,
    ) -> Self {
        SettingsError::TypeMismatch {
            key: key.into(),
            expected,
            actual: actual.into(),
        }
    }

    /// Creates a new ValidationFailed error.
    pub fn validation_failed(key: impl Into<String>, reason: impl Into<String>) -> Self {
        SettingsError::ValidationFailed {
            key: key.into(),
            reason: reason.into(),
        }
    }

    /// Creates a new InvalidEnumValue error.
    pub fn invalid_enum_value(
        key: impl Into<String>,
        value: impl Into<String>,
        allowed: Vec<String>,
    ) -> Self {
        SettingsError::InvalidEnumValue {
            key: key.into(),
            value: value.into(),
            allowed,
        }
    }

    /// Returns true if this is a "not found" type error.
    pub fn is_not_found(&self) -> bool {
        matches!(self, SettingsError::UnknownKey(_))
    }

    /// Returns true if this is a validation error.
    pub fn is_validation_error(&self) -> bool {
        matches!(
            self,
            SettingsError::TypeMismatch { .. }
                | SettingsError::ValidationFailed { .. }
                | SettingsError::InvalidEnumValue { .. }
                | SettingsError::ScopeNotAllowed { .. }
        )
    }

    /// Returns true if this is a database error.
    pub fn is_database_error(&self) -> bool {
        matches!(self, SettingsError::Database(_))
    }

    /// Returns an error code for metrics/logging.
    pub fn error_code(&self) -> &'static str {
        match self {
            SettingsError::UnknownKey(_) => "UNKNOWN_KEY",
            SettingsError::ScopeNotAllowed { .. } => "SCOPE_NOT_ALLOWED",
            SettingsError::TypeMismatch { .. } => "TYPE_MISMATCH",
            SettingsError::ValidationFailed { .. } => "VALIDATION_FAILED",
            SettingsError::ReadOnly(_) => "READ_ONLY",
            SettingsError::InvalidEnumValue { .. } => "INVALID_ENUM_VALUE",
            SettingsError::Database(_) => "DATABASE_ERROR",
            SettingsError::Serialization(_) => "SERIALIZATION_ERROR",
            SettingsError::Cache(_) => "CACHE_ERROR",
            SettingsError::Config(_) => "CONFIG_ERROR",
            #[cfg(feature = "redis")]
            SettingsError::Redis(_) => "REDIS_ERROR",
            SettingsError::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

/// Result type alias for settings operations.
pub type Result<T> = std::result::Result<T, SettingsError>;

// ============================================================================
// OrthicError Integration
// ============================================================================

impl From<SettingsError> for OrthicError {
    fn from(err: SettingsError) -> Self {
        let code = match &err {
            SettingsError::UnknownKey(_) => ErrorCode::SETTINGS_UNKNOWN_KEY,
            SettingsError::ScopeNotAllowed { .. } => ErrorCode::SETTINGS_SCOPE_NOT_ALLOWED,
            SettingsError::TypeMismatch { .. } => ErrorCode::SETTINGS_TYPE_MISMATCH,
            SettingsError::ValidationFailed { .. } => ErrorCode::SETTINGS_VALIDATION_FAILED,
            SettingsError::ReadOnly(_) => ErrorCode::SETTINGS_READ_ONLY,
            SettingsError::InvalidEnumValue { .. } => ErrorCode::SETTINGS_INVALID_ENUM,
            // Infrastructure errors use shared 888_xxxx codes
            SettingsError::Database(_) => ErrorCode::DATABASE,
            SettingsError::Serialization(_) => ErrorCode::SERIALIZATION,
            SettingsError::Cache(_) => ErrorCode::CACHE,
            SettingsError::Config(_) => ErrorCode::CONFIG,
            #[cfg(feature = "redis")]
            SettingsError::Redis(_) => ErrorCode::CACHE,
            SettingsError::Internal(_) => ErrorCode::INTERNAL,
        };
        OrthicError::new(code, err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes() {
        let err = SettingsError::UnknownKey("foo".into());
        assert_eq!(err.error_code(), "UNKNOWN_KEY");
        assert!(err.is_not_found());

        let err = SettingsError::type_mismatch("baz", ValueType::Int, "string");
        assert_eq!(err.error_code(), "TYPE_MISMATCH");
        assert!(err.is_validation_error());

        let err =
            SettingsError::invalid_enum_value("mode", "invalid", vec!["a".into(), "b".into()]);
        assert_eq!(err.error_code(), "INVALID_ENUM_VALUE");
        assert!(err.is_validation_error());
    }

    #[test]
    fn test_error_display() {
        let err = SettingsError::UnknownKey("test.key".into());
        assert_eq!(err.to_string(), "unknown setting key: test.key");

        let err = SettingsError::type_mismatch("pii.action", ValueType::String, "int");
        assert!(err.to_string().contains("pii.action"));
        assert!(err.to_string().contains("string"));
        assert!(err.to_string().contains("int"));

        let err = SettingsError::invalid_enum_value("mode", "bad", vec!["good".into()]);
        assert!(err.to_string().contains("mode"));
        assert!(err.to_string().contains("bad"));
    }

    #[test]
    fn test_into_orthic_error() {
        // Test business error conversion
        let err = SettingsError::UnknownKey("test.key".into());
        let orthic_err: OrthicError = err.into();
        assert_eq!(orthic_err.error_code(), 9000001); // SETTINGS_UNKNOWN_KEY

        let err = SettingsError::type_mismatch("key", ValueType::Int, "string");
        let orthic_err: OrthicError = err.into();
        assert_eq!(orthic_err.error_code(), 9000004); // SETTINGS_TYPE_MISMATCH

        let err = SettingsError::invalid_enum_value("key", "bad", vec!["good".into()]);
        let orthic_err: OrthicError = err.into();
        assert_eq!(orthic_err.error_code(), 9000007); // SETTINGS_INVALID_ENUM

        let err = SettingsError::ReadOnly("readonly.key".into());
        let orthic_err: OrthicError = err.into();
        assert_eq!(orthic_err.error_code(), 9000006); // SETTINGS_READ_ONLY

        // Test infrastructure error conversion (uses 888_xxxx)
        let err = SettingsError::Internal("something went wrong".into());
        let orthic_err: OrthicError = err.into();
        assert_eq!(orthic_err.error_code(), 8880001); // INTERNAL
    }
}
