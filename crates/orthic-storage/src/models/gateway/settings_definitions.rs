//! SettingsDefinition entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// SettingsDefinition entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SettingsDefinition {
    pub key: String,
    pub display_name: String,
    pub description: Option<String>,
    pub category: String,
    pub value_type: String,
    pub default_value: Option<String>,
    pub validation_regex: Option<String>,
    pub min_value: Option<i64>,
    pub max_value: Option<i64>,
    pub allowed_values: Option<Vec<String>>,
    pub is_sensitive: bool,
    pub is_readonly: bool,
    pub scope_levels: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// SettingsDefinition changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsDefinitionChangeset {
    pub key: Option<String>,
    pub display_name: Option<String>,
    pub description: Option<Option<String>>,
    pub category: Option<String>,
    pub value_type: Option<String>,
    pub default_value: Option<Option<String>>,
    pub validation_regex: Option<Option<String>>,
    pub min_value: Option<Option<i64>>,
    pub max_value: Option<Option<i64>>,
    pub allowed_values: Option<Option<Vec<String>>>,
    pub is_sensitive: Option<bool>,
    pub is_readonly: Option<bool>,
    pub scope_levels: Option<Vec<String>>,
}

impl SettingsDefinitionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key(mut self, v: impl Into<String>) -> Self {
        self.key = Some(v.into());
        self
    }

    pub fn display_name(mut self, v: impl Into<String>) -> Self {
        self.display_name = Some(v.into());
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn category(mut self, v: impl Into<String>) -> Self {
        self.category = Some(v.into());
        self
    }

    pub fn value_type(mut self, v: impl Into<String>) -> Self {
        self.value_type = Some(v.into());
        self
    }

    pub fn default_value(mut self, v: Option<String>) -> Self {
        self.default_value = Some(v);
        self
    }

    pub fn validation_regex(mut self, v: Option<String>) -> Self {
        self.validation_regex = Some(v);
        self
    }

    pub fn min_value(mut self, v: Option<i64>) -> Self {
        self.min_value = Some(v);
        self
    }

    pub fn max_value(mut self, v: Option<i64>) -> Self {
        self.max_value = Some(v);
        self
    }

    pub fn allowed_values(mut self, v: Option<Vec<String>>) -> Self {
        self.allowed_values = Some(v);
        self
    }

    pub fn is_sensitive(mut self, v: bool) -> Self {
        self.is_sensitive = Some(v);
        self
    }

    pub fn is_readonly(mut self, v: bool) -> Self {
        self.is_readonly = Some(v);
        self
    }

    pub fn scope_levels(mut self, v: Vec<String>) -> Self {
        self.scope_levels = Some(v);
        self
    }

}

