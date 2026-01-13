//! PII rules service for orthic-console.
//!
//! Provides business logic for managing PII detection rules including:
//! - CRUD operations for custom rules
//! - Enable/disable builtin rules
//! - Hot-reload notification via Redis

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use orthic_storage::{PiiRule, PiiRuleChangeset, PiiRuleStore, Store};
use serde::{Deserialize, Serialize};

/// Redis channel for PII rules hot-reload notifications.
const PII_RELOAD_CHANNEL: &str = "pii:reload";

/// PII rule service.
pub struct PiiRuleService {
    store: PiiRuleStore,
    redis: Option<redis::Client>,
}

/// Query parameters for listing PII rules.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListPiiRulesQuery {
    pub category: Option<String>,
    pub enabled_only: Option<bool>,
}

/// Parameters for creating a PII rule.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreatePiiRuleParams {
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub pattern: String,
    pub validator_name: Option<String>,
    pub confidence: Option<String>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<String>,
    pub category: String,
    pub risk_level: Option<String>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
}

/// Parameters for updating a PII rule.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UpdatePiiRuleParams {
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub pattern: Option<String>,
    pub validator_name: Option<String>,
    pub confidence: Option<String>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<String>,
    pub category: Option<String>,
    pub risk_level: Option<String>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
}

/// PII rule info for API responses.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PiiRuleInfo {
    pub id: i32,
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
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List of PII rules response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PiiRulesList {
    pub items: Vec<PiiRuleInfo>,
    pub total: usize,
}

impl PiiRuleService {
    /// Create a new PII rule service.
    pub fn new(store: Store) -> Self {
        let pii_store = PiiRuleStore::new(store.pool().clone());
        Self {
            store: pii_store,
            redis: None,
        }
    }

    /// Create with Redis for hot-reload notifications.
    pub fn with_redis(store: Store, redis_url: &str) -> Self {
        let pii_store = PiiRuleStore::new(store.pool().clone());
        let redis = redis::Client::open(redis_url).ok();
        Self {
            store: pii_store,
            redis,
        }
    }

    /// List PII rules with optional filtering.
    pub async fn list_rules(&self, query: ListPiiRulesQuery) -> ConsoleResult<PiiRulesList> {
        let rules = if query.enabled_only.unwrap_or(false) {
            if let Some(category) = query.category {
                self.store
                    .list_by_category(&category)
                    .await
                    .map_err(|e| ConsoleError::internal(e.to_string()))?
            } else {
                self.store
                    .list_enabled()
                    .await
                    .map_err(|e| ConsoleError::internal(e.to_string()))?
            }
        } else {
            self.store
                .list_all()
                .await
                .map_err(|e| ConsoleError::internal(e.to_string()))?
        };

        let total = rules.len();
        let items: Vec<PiiRuleInfo> = rules.into_iter().map(PiiRuleInfo::from).collect();

        Ok(PiiRulesList { items, total })
    }

    /// Get a single PII rule by ID.
    pub async fn get_rule(&self, id: i32) -> ConsoleResult<PiiRuleInfo> {
        let rule = self
            .store
            .get(id)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        Ok(PiiRuleInfo::from(rule))
    }

    /// Create a new custom PII rule.
    /// Automatically triggers reload notification after creation.
    pub async fn create_rule(&self, params: CreatePiiRuleParams) -> ConsoleResult<PiiRuleInfo> {
        let changeset = PiiRuleChangeset::new()
            .name(&params.name)
            .display_name(&params.display_name)
            .pattern(&params.pattern)
            .category(&params.category)
            .description(params.description)
            .validator_name(params.validator_name)
            .confidence(params.confidence.as_deref().unwrap_or("0.95"))
            .mask_mode(params.mask_mode.as_deref().unwrap_or("partial"))
            .mask_pattern(params.mask_pattern)
            .risk_level(params.risk_level.as_deref().unwrap_or("medium"))
            .is_enabled(params.is_enabled.unwrap_or(true))
            .priority(params.priority.unwrap_or(100));

        let id = self
            .store
            .create(changeset)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Get the created rule
        let rule = self
            .store
            .get(id)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Trigger reload notification
        let _ = self.reload_rules().await;

        Ok(PiiRuleInfo::from(rule))
    }

    /// Update a PII rule.
    /// Automatically triggers reload notification after update.
    ///
    /// Note: Builtin rules can only have is_enabled updated.
    pub async fn update_rule(
        &self,
        id: i32,
        params: UpdatePiiRuleParams,
    ) -> ConsoleResult<PiiRuleInfo> {
        let mut changeset = PiiRuleChangeset::new();

        if let Some(name) = params.name {
            changeset = changeset.name(&name);
        }
        if let Some(display_name) = params.display_name {
            changeset = changeset.display_name(&display_name);
        }
        if let Some(description) = params.description {
            changeset = changeset.description(Some(description));
        }
        if let Some(pattern) = params.pattern {
            changeset = changeset.pattern(&pattern);
        }
        if let Some(validator_name) = params.validator_name {
            changeset = changeset.validator_name(Some(validator_name));
        }
        if let Some(confidence) = params.confidence {
            changeset = changeset.confidence(&confidence);
        }
        if let Some(mask_mode) = params.mask_mode {
            changeset = changeset.mask_mode(&mask_mode);
        }
        if let Some(mask_pattern) = params.mask_pattern {
            changeset = changeset.mask_pattern(Some(mask_pattern));
        }
        if let Some(category) = params.category {
            changeset = changeset.category(&category);
        }
        if let Some(risk_level) = params.risk_level {
            changeset = changeset.risk_level(&risk_level);
        }
        if let Some(is_enabled) = params.is_enabled {
            changeset = changeset.is_enabled(is_enabled);
        }
        if let Some(priority) = params.priority {
            changeset = changeset.priority(priority);
        }

        self.store
            .update(id, changeset)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Get the updated rule
        let rule = self
            .store
            .get(id)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Trigger reload notification
        let _ = self.reload_rules().await;

        Ok(PiiRuleInfo::from(rule))
    }

    /// Delete a custom PII rule.
    /// Automatically triggers reload notification after deletion.
    ///
    /// Note: Builtin rules cannot be deleted.
    pub async fn delete_rule(&self, id: i32) -> ConsoleResult<()> {
        self.store
            .delete(id)
            .await
            .map_err(|e| ConsoleError::internal(e.to_string()))?;

        // Trigger reload notification
        let _ = self.reload_rules().await;

        Ok(())
    }

    /// Trigger a hot-reload of PII rules.
    ///
    /// Publishes a message to Redis to notify all gateway instances.
    pub async fn reload_rules(&self) -> ConsoleResult<()> {
        if let Some(ref redis) = self.redis {
            let mut conn = redis
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| ConsoleError::internal(format!("Redis connection failed: {}", e)))?;

            redis::cmd("PUBLISH")
                .arg(PII_RELOAD_CHANNEL)
                .arg("reload")
                .query_async::<i32>(&mut conn)
                .await
                .map_err(|e| ConsoleError::internal(format!("Redis publish failed: {}", e)))?;
        }

        Ok(())
    }
}

impl From<PiiRule> for PiiRuleInfo {
    fn from(rule: PiiRule) -> Self {
        Self {
            id: rule.id,
            name: rule.name,
            display_name: rule.display_name,
            description: rule.description,
            pattern: rule.pattern,
            validator_name: rule.validator_name,
            confidence: rule.confidence,
            mask_mode: rule.mask_mode,
            mask_pattern: rule.mask_pattern,
            category: rule.category,
            risk_level: rule.risk_level,
            is_builtin: rule.is_builtin,
            is_enabled: rule.is_enabled,
            priority: rule.priority,
            created_at: rule.created_at,
            updated_at: rule.updated_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_pii_rules_query_defaults() {
        let query = ListPiiRulesQuery::default();
        assert!(query.category.is_none());
        assert!(query.enabled_only.is_none());
    }

    #[test]
    fn test_update_pii_rule_params_defaults() {
        let params = UpdatePiiRuleParams::default();
        assert!(params.name.is_none());
        assert!(params.is_enabled.is_none());
    }
}
