//! Settings DTOs for API layer.

use crate::service::{
    AuditLogEntryInfo, InheritanceEntryInfo, SettingDefinitionInfo, SettingValueWithSource,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Query parameters for listing definitions.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListDefinitionsParams {
    pub category: Option<String>,
    pub include_disabled: Option<bool>,
}

/// Query parameters for getting a setting value.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GetValueParams {
    pub key: String,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
}

/// Request to set a setting value.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SetValueRequest {
    pub key: String,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
    pub value: serde_json::Value,
    pub comment: Option<String>,
}

/// Request to delete a setting value.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DeleteValueParams {
    pub key: String,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
}

/// Request for batch get.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BatchGetRequest {
    pub keys: Vec<String>,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
}

/// Query parameters for audit log.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AuditLogParams {
    pub key: Option<String>,
    pub scope: Option<String>,
    pub scope_id: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
}

/// Setting definition response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingDefinitionResponse {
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

/// List of setting definitions response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingDefinitionsListResponse {
    pub definitions: Vec<SettingDefinitionResponse>,
}

/// Scope response type (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingScopeResponse {
    #[serde(rename = "type")]
    pub scope_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// Setting value response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingValueResponse {
    pub key: String,
    pub value: serde_json::Value,
    pub scope: SettingScopeResponse,
}

/// Setting value with source response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct SettingValueWithSourceResponse {
    pub key: String,
    pub value: serde_json::Value,
    pub effective_scope: SettingScopeResponse,
    pub inheritance_chain: Vec<InheritanceEntryResponse>,
}

/// Inheritance entry response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct InheritanceEntryResponse {
    pub scope: SettingScopeResponse,
    pub value: Option<serde_json::Value>,
    pub is_source: bool,
}

/// Batch get response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct BatchGetResponse {
    pub settings: HashMap<String, serde_json::Value>,
}

/// Audit log entry response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct AuditLogEntryResponse {
    pub id: i64,
    pub setting_key: String,
    pub scope: SettingScopeResponse,
    pub action: String,
    pub old_value: Option<serde_json::Value>,
    pub new_value: Option<serde_json::Value>,
    pub actor_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Audit log list response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct AuditLogListResponse {
    pub entries: Vec<AuditLogEntryResponse>,
}

/// Delete response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct DeleteValueResponse {
    pub deleted: bool,
}

impl From<SettingDefinitionInfo> for SettingDefinitionResponse {
    fn from(info: SettingDefinitionInfo) -> Self {
        Self {
            id: info.id,
            key: info.key,
            display_name: info.display_name,
            description: info.description,
            category: info.category,
            value_type: info.value_type,
            default_value: info.default_value,
            validation: info.validation,
            enum_values: info.enum_values,
            allowed_scopes: info.allowed_scopes,
            is_sensitive: info.is_sensitive,
            is_readonly: info.is_readonly,
            is_enabled: info.is_enabled,
            created_at: info.created_at,
            updated_at: info.updated_at,
        }
    }
}

impl From<SettingValueWithSource> for SettingValueWithSourceResponse {
    fn from(sws: SettingValueWithSource) -> Self {
        Self {
            key: sws.key,
            value: sws.value,
            effective_scope: SettingScopeResponse {
                scope_type: sws.effective_scope,
                id: sws.effective_scope_id,
            },
            inheritance_chain: sws
                .inheritance_chain
                .into_iter()
                .map(InheritanceEntryResponse::from)
                .collect(),
        }
    }
}

impl From<InheritanceEntryInfo> for InheritanceEntryResponse {
    fn from(info: InheritanceEntryInfo) -> Self {
        Self {
            scope: SettingScopeResponse {
                scope_type: info.scope,
                id: info.scope_id,
            },
            value: info.value,
            is_source: info.is_source,
        }
    }
}

impl From<AuditLogEntryInfo> for AuditLogEntryResponse {
    fn from(info: AuditLogEntryInfo) -> Self {
        Self {
            id: info.id,
            setting_key: info.setting_key,
            scope: SettingScopeResponse {
                scope_type: info.scope,
                id: info.scope_id,
            },
            action: info.action,
            old_value: info.old_value,
            new_value: info.new_value,
            actor_id: info.actor_id,
            created_at: info.created_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_value_request_deserialize() {
        let json = r#"{
            "key": "pii.action",
            "scope": "tenant",
            "scope_id": "acme",
            "value": "mask"
        }"#;
        let req: SetValueRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.key, "pii.action");
        assert_eq!(req.scope, Some("tenant".to_string()));
        assert_eq!(req.scope_id, Some("acme".to_string()));
    }

    #[test]
    fn test_batch_get_request_deserialize() {
        let json = r#"{
            "keys": ["pii.action", "quota.rpm_default"],
            "scope": "global"
        }"#;
        let req: BatchGetRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.keys.len(), 2);
        assert_eq!(req.scope, Some("global".to_string()));
    }
}
