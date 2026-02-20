//! PiiRule entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// PiiRule entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PiiRule {
    pub id: i32,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub pattern: String,
    pub validator_name: Option<String>,
    pub confidence: String,
    pub mask_mode: String,
    pub mask_pattern: Option<String>,
    pub category: String,
    pub risk_level: String,
    pub is_builtin: bool,
    pub is_enabled: bool,
    pub priority: i32,
    pub creator_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// PiiRule changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PiiRuleChangeset {
    pub workspace_id: Option<Option<String>>,
    pub organization_id: Option<Option<String>>,
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub description: Option<Option<String>>,
    pub pattern: Option<String>,
    pub validator_name: Option<Option<String>>,
    pub confidence: Option<String>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<Option<String>>,
    pub category: Option<String>,
    pub risk_level: Option<String>,
    pub is_builtin: Option<bool>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
    pub creator_id: Option<Option<String>>,
}

impl PiiRuleChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: Option<String>) -> Self {
        self.workspace_id = Some(v);
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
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

    pub fn pattern(mut self, v: impl Into<String>) -> Self {
        self.pattern = Some(v.into());
        self
    }

    pub fn validator_name(mut self, v: Option<String>) -> Self {
        self.validator_name = Some(v);
        self
    }

    pub fn confidence(mut self, v: impl Into<String>) -> Self {
        self.confidence = Some(v.into());
        self
    }

    pub fn mask_mode(mut self, v: impl Into<String>) -> Self {
        self.mask_mode = Some(v.into());
        self
    }

    pub fn mask_pattern(mut self, v: Option<String>) -> Self {
        self.mask_pattern = Some(v);
        self
    }

    pub fn category(mut self, v: impl Into<String>) -> Self {
        self.category = Some(v.into());
        self
    }

    pub fn risk_level(mut self, v: impl Into<String>) -> Self {
        self.risk_level = Some(v.into());
        self
    }

    pub fn is_builtin(mut self, v: bool) -> Self {
        self.is_builtin = Some(v);
        self
    }

    pub fn is_enabled(mut self, v: bool) -> Self {
        self.is_enabled = Some(v);
        self
    }

    pub fn priority(mut self, v: i32) -> Self {
        self.priority = Some(v);
        self
    }

    pub fn creator_id(mut self, v: Option<String>) -> Self {
        self.creator_id = Some(v);
        self
    }
}
