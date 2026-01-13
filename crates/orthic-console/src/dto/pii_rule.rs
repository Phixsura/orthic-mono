//! PII rule DTOs for API layer.

use crate::service::{PiiRuleInfo, PiiRulesList};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Query parameters for listing PII rules.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListPiiRulesParams {
    pub category: Option<String>,
    pub enabled_only: Option<bool>,
}

/// Request to create a PII rule.
/// Matches airlock-gateway format (confidence as f64).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreatePiiRuleRequest {
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub pattern: String,
    pub validator_name: Option<String>,
    pub confidence: Option<f64>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<String>,
    pub category: String,
    pub risk_level: Option<String>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
}

/// Request to update a PII rule.
/// Matches airlock-gateway format (confidence as f64).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UpdatePiiRuleRequest {
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub pattern: Option<String>,
    pub validator_name: Option<String>,
    pub confidence: Option<f64>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<String>,
    pub category: Option<String>,
    pub risk_level: Option<String>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
}

/// PII rule response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PiiRuleResponse {
    pub id: i32,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub pattern: String,
    pub validator_name: Option<String>,
    pub confidence: f64,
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

/// List of PII rules response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PiiRulesListResponse {
    pub rules: Vec<PiiRuleResponse>,
}

/// Reload response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ReloadResponse {
    pub success: bool,
    pub message: String,
}

impl From<PiiRuleInfo> for PiiRuleResponse {
    fn from(info: PiiRuleInfo) -> Self {
        // Convert confidence from String to f64 (service layer stores as String)
        let confidence = info.confidence.parse::<f64>().unwrap_or(0.95);

        Self {
            id: info.id,
            name: info.name,
            display_name: info.display_name,
            description: info.description,
            pattern: info.pattern,
            validator_name: info.validator_name,
            confidence,
            mask_mode: info.mask_mode,
            mask_pattern: info.mask_pattern,
            category: info.category,
            risk_level: info.risk_level,
            is_builtin: info.is_builtin,
            is_enabled: info.is_enabled,
            priority: info.priority,
            created_at: info.created_at,
            updated_at: info.updated_at,
        }
    }
}

impl From<PiiRulesList> for PiiRulesListResponse {
    fn from(list: PiiRulesList) -> Self {
        Self {
            rules: list.items.into_iter().map(Into::into).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_pii_rule_request_deserialize() {
        let json = r#"{
            "name": "test_rule",
            "display_name": "Test Rule",
            "pattern": "\\d+",
            "category": "test"
        }"#;
        let req: CreatePiiRuleRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.name, "test_rule");
        assert_eq!(req.display_name, "Test Rule");
        assert_eq!(req.pattern, "\\d+");
        assert_eq!(req.category, "test");
    }

    #[test]
    fn test_update_pii_rule_request_deserialize() {
        let json = r#"{"is_enabled": false}"#;
        let req: UpdatePiiRuleRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.is_enabled, Some(false));
    }
}
