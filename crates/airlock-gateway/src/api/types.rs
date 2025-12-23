//! API request/response types for management API.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ============================================================
// Provider API Types
// ============================================================

/// List providers response.
#[derive(Debug, Serialize)]
pub struct ListProvidersResponse {
    pub providers: Vec<ProviderResponse>,
}

/// Provider response (hides sensitive data).
#[derive(Debug, Serialize)]
pub struct ProviderResponse {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    pub source: String,
    pub owner_id: Option<String>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Maximum allowed length for string fields.
const MAX_NAME_LENGTH: usize = 255;
const MAX_KEY_LENGTH: usize = 1024;
const MAX_URL_LENGTH: usize = 2048;

/// Create provider request.
#[derive(Debug, Deserialize)]
pub struct CreateProviderRequest {
    pub name: String,
    pub provider_type: String,
    /// Provider mode: "compatible" (OpenAI-compatible) or "native" (native protocol).
    pub mode: String,
    pub base_url: Option<String>,
    pub api_key: String,
}

impl CreateProviderRequest {
    /// Validate the request fields.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.is_empty() || self.name.len() > MAX_NAME_LENGTH {
            return Err("name must be 1-255 characters");
        }
        if self.provider_type.is_empty() || self.provider_type.len() > 64 {
            return Err("provider_type must be 1-64 characters");
        }
        if self.api_key.is_empty() || self.api_key.len() > MAX_KEY_LENGTH {
            return Err("api_key must be 1-1024 characters");
        }
        if let Some(url) = &self.base_url {
            if url.len() > MAX_URL_LENGTH {
                return Err("base_url must be at most 2048 characters");
            }
        }
        Ok(())
    }
}

/// Update provider request.
#[derive(Debug, Deserialize)]
pub struct UpdateProviderRequest {
    pub name: Option<String>,
    pub api_key: Option<String>,
    pub enabled: Option<bool>,
}

// ============================================================
// Endpoint API Types
// ============================================================

/// List endpoints response.
#[derive(Debug, Serialize)]
pub struct ListEndpointsResponse {
    pub endpoints: Vec<EndpointResponse>,
}

/// Endpoint response.
#[derive(Debug, Serialize)]
pub struct EndpointResponse {
    pub id: String,
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub fallback_endpoint_id: Option<String>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Create endpoint request.
#[derive(Debug, Deserialize)]
pub struct CreateEndpointRequest {
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub fallback_endpoint_id: Option<String>,
}

impl CreateEndpointRequest {
    /// Validate the request fields.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.is_empty() || self.name.len() > MAX_NAME_LENGTH {
            return Err("name must be 1-255 characters");
        }
        if self.model.is_empty() || self.model.len() > MAX_NAME_LENGTH {
            return Err("model must be 1-255 characters");
        }
        if self.provider_id.is_empty() || self.provider_id.len() > 64 {
            return Err("provider_id must be 1-64 characters");
        }
        // Validate rate limits are non-negative if provided
        if let Some(rpm) = self.rpm_limit {
            if rpm < 0 {
                return Err("rpm_limit must be non-negative");
            }
        }
        if let Some(tpm) = self.tpm_limit {
            if tpm < 0 {
                return Err("tpm_limit must be non-negative");
            }
        }
        Ok(())
    }
}

/// Update endpoint request.
#[derive(Debug, Deserialize)]
pub struct UpdateEndpointRequest {
    pub name: Option<String>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub enabled: Option<bool>,
}

// ============================================================
// API Key Types
// ============================================================

/// List API keys response.
#[derive(Debug, Serialize)]
pub struct ListApiKeysResponse {
    pub keys: Vec<ApiKeyResponse>,
}

/// API key response (no secret).
#[derive(Debug, Serialize)]
pub struct ApiKeyResponse {
    pub id: String,
    pub key_prefix: String,
    pub name: Option<String>,
    pub owner_id: String,
    pub owner_type: String,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub enabled: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Create API key response (includes secret, shown only once).
#[derive(Debug, Serialize)]
pub struct CreateApiKeyResponse {
    pub id: String,
    pub key: String, // Full key, only returned once
    pub key_prefix: String,
    pub name: Option<String>,
    pub owner_id: String,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
}

/// Create API key request.
#[derive(Debug, Deserialize)]
pub struct CreateApiKeyRequest {
    pub name: Option<String>,
    /// Owner type: "user", "team", or "organization".
    pub owner_type: String,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
}

/// Update API key request.
#[derive(Debug, Deserialize)]
pub struct UpdateApiKeyRequest {
    pub name: Option<String>,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub enabled: Option<bool>,
}

// ============================================================
// Usage API Types
// ============================================================

/// Usage query parameters.
#[derive(Debug, Deserialize)]
pub struct UsageQueryParams {
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    pub group_by: Option<String>, // "endpoint" or "day"
}

/// Usage summary response.
#[derive(Debug, Serialize)]
pub struct UsageResponse {
    pub summary: UsageSummaryResponse,
    pub by_endpoint: Option<Vec<EndpointUsageResponse>>,
}

/// Usage summary.
#[derive(Debug, Serialize)]
pub struct UsageSummaryResponse {
    pub total_requests: i64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cost: i64, // microcents
    pub total_service_fee: i64,
}

/// Usage by endpoint.
#[derive(Debug, Serialize)]
pub struct EndpointUsageResponse {
    pub endpoint_id: String,
    pub model: String,
    pub request_count: i64,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub total_cost: i64,
}

// ============================================================
// Credits API Types
// ============================================================

/// Credits response.
#[derive(Debug, Serialize)]
pub struct CreditsResponse {
    pub balance: i64, // microcents
    pub currency: String,
    pub credit_limit: Option<i64>,
}

// ============================================================
// Chat Logs API Types
// ============================================================

/// List chat logs response.
#[derive(Debug, Serialize)]
pub struct ListChatLogsResponse {
    pub data: Vec<ChatLogResponse>,
    pub pagination: PaginationResponse,
}

/// Pagination info.
#[derive(Debug, Serialize)]
pub struct PaginationResponse {
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

/// Single chat log response.
#[derive(Debug, Serialize)]
pub struct ChatLogResponse {
    pub request_id: String,
    pub api_key_id: Option<String>,
    pub organization_id: Option<String>,
    pub team_id: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub endpoint_id: Option<String>,
    pub is_streaming: Option<bool>,
    pub tokens_in: Option<i32>,
    pub tokens_out: Option<i32>,
    pub tokens_total: Option<i32>,
    /// Cost in USD (converted from microcents).
    pub cost_usd: Option<f64>,
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,
    pub status: String,
    pub status_code: Option<i16>,
    pub error_message: Option<String>,
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
}

/// Chat logs stats response.
#[derive(Debug, Serialize)]
pub struct ChatLogsStatsResponse {
    pub data: Vec<ChatLogStatsEntry>,
    pub period: PeriodResponse,
}

/// Stats entry (grouped).
#[derive(Debug, Serialize)]
pub struct ChatLogStatsEntry {
    pub group_value: Option<String>,
    pub request_count: i64,
    pub success_count: i64,
    pub error_count: i64,
    pub total_tokens_in: i64,
    pub total_tokens_out: i64,
    /// Total cost in USD.
    pub total_cost_usd: f64,
    pub avg_latency_ms: Option<f64>,
    pub p95_latency_ms: Option<i32>,
}

/// Period for stats.
#[derive(Debug, Serialize)]
pub struct PeriodResponse {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

// ============================================================
// PII Rules API Types
// ============================================================

/// List PII rules response.
#[derive(Debug, Serialize)]
pub struct ListPiiRulesResponse {
    pub rules: Vec<PiiRuleResponse>,
}

/// PII rule response.
#[derive(Debug, Serialize)]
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

/// Create PII rule request.
#[derive(Debug, Deserialize)]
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
    pub priority: Option<i32>,
    pub is_enabled: Option<bool>,
}

/// Update PII rule request.
#[derive(Debug, Deserialize)]
pub struct UpdatePiiRuleRequest {
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub description: Option<Option<String>>,
    pub pattern: Option<String>,
    pub validator_name: Option<Option<String>>,
    pub confidence: Option<f64>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<Option<String>>,
    pub category: Option<String>,
    pub risk_level: Option<String>,
    pub priority: Option<i32>,
    pub is_enabled: Option<bool>,
}

// ============================================================
// Error Types
// ============================================================

/// API error response.
#[derive(Debug, Serialize)]
pub struct ApiError {
    pub error: ApiErrorDetail,
}

#[derive(Debug, Serialize)]
pub struct ApiErrorDetail {
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(code: &str, message: &str) -> Self {
        Self {
            error: ApiErrorDetail {
                code: code.to_string(),
                message: message.to_string(),
            },
        }
    }

    pub fn not_found(resource: &str) -> Self {
        Self::new("not_found", &format!("{} not found", resource))
    }

    pub fn bad_request(message: &str) -> Self {
        Self::new("bad_request", message)
    }

    pub fn unauthorized() -> Self {
        Self::new("unauthorized", "Authentication required")
    }

    pub fn forbidden(message: &str) -> Self {
        Self::new("forbidden", message)
    }

    pub fn internal(message: &str) -> Self {
        Self::new("internal_error", message)
    }
}

// ============================================================
// Settings API Types
// ============================================================

/// List settings definitions response.
#[derive(Debug, Serialize)]
pub struct ListSettingsDefinitionsResponse {
    pub definitions: Vec<SettingDefinitionResponse>,
}

/// Setting definition response.
#[derive(Debug, Serialize)]
pub struct SettingDefinitionResponse {
    pub id: i32,
    pub key: String,
    pub display_name: String,
    pub description: Option<String>,
    pub category: String,
    pub value_type: String,
    pub default_value: serde_json::Value,
    pub enum_values: Option<Vec<String>>,
    pub allowed_scopes: Vec<String>,
    pub is_sensitive: bool,
    pub is_readonly: bool,
    pub is_enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Get setting value response.
#[derive(Debug, Serialize)]
pub struct GetSettingResponse {
    pub key: String,
    pub value: serde_json::Value,
    pub scope: SettingScopeResponse,
}

/// Setting value with source information.
#[derive(Debug, Serialize)]
pub struct GetSettingWithSourceResponse {
    pub key: String,
    pub value: serde_json::Value,
    pub effective_scope: SettingScopeResponse,
    pub inheritance_chain: Vec<InheritanceEntryResponse>,
}

/// Scope response type.
#[derive(Debug, Serialize)]
pub struct SettingScopeResponse {
    #[serde(rename = "type")]
    pub scope_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// Inheritance chain entry.
#[derive(Debug, Serialize)]
pub struct InheritanceEntryResponse {
    pub scope: SettingScopeResponse,
    pub value: Option<serde_json::Value>,
    pub is_source: bool,
}

/// List setting values response.
#[derive(Debug, Serialize)]
pub struct ListSettingValuesResponse {
    pub values: Vec<SettingValueResponse>,
}

/// Setting value response.
#[derive(Debug, Serialize)]
pub struct SettingValueResponse {
    pub id: i32,
    pub setting_key: String,
    pub scope: SettingScopeResponse,
    pub value: serde_json::Value,
    pub version: i32,
    pub created_by: Option<String>,
    pub updated_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Batch get settings response.
#[derive(Debug, Serialize)]
pub struct BatchGetSettingsResponse {
    pub settings: std::collections::HashMap<String, serde_json::Value>,
}

/// Set setting value request.
#[derive(Debug, Deserialize)]
pub struct SetSettingRequest {
    pub value: serde_json::Value,
}

impl SetSettingRequest {
    /// Validate the request fields.
    pub fn validate(&self) -> Result<(), &'static str> {
        // Value can be any valid JSON
        Ok(())
    }
}

/// Batch set settings request.
#[derive(Debug, Deserialize)]
pub struct BatchSetSettingsRequest {
    pub settings: std::collections::HashMap<String, serde_json::Value>,
}

/// Settings audit log response.
#[derive(Debug, Serialize)]
pub struct ListSettingsAuditLogResponse {
    pub entries: Vec<SettingsAuditLogEntryResponse>,
}

/// Settings audit log entry.
#[derive(Debug, Serialize)]
pub struct SettingsAuditLogEntryResponse {
    pub id: i64,
    pub setting_key: String,
    pub scope: SettingScopeResponse,
    pub action: String,
    pub old_value: Option<serde_json::Value>,
    pub new_value: Option<serde_json::Value>,
    pub actor_id: Option<String>,
    pub created_at: DateTime<Utc>,
}
