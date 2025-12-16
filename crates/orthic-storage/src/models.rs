//! Database models for Provider, Endpoint, and API Key.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

// ============================================================
// Provider
// ============================================================

/// Model provider stored in database.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub source: String,
    pub owner_id: Option<String>,
    pub owner_type: String,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New provider for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewProvider {
    pub name: String,
    pub provider_type: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    pub base_url: String,
    pub api_key: Option<String>,
    #[serde(default = "default_source")]
    pub source: String,
    pub owner_id: Option<String>,
    #[serde(default = "default_owner_type")]
    pub owner_type: String,
    pub metadata: Option<serde_json::Value>,
}

fn default_mode() -> String {
    "compatible".to_string()
}

fn default_source() -> String {
    "byok".to_string()
}

// ============================================================
// Endpoint
// ============================================================

/// Endpoint stored in database.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub fallback_endpoint_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New endpoint for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewEndpoint {
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    #[serde(default = "default_owner_type")]
    pub owner_type: String,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub fallback_endpoint_id: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

// ============================================================
// API Key
// ============================================================

/// API Key stored in database.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: String,
    pub key_hash: String,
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
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New API Key for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewApiKey {
    pub name: Option<String>,
    pub owner_id: String,
    #[serde(default = "default_owner_type")]
    pub owner_type: String,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
    pub metadata: Option<serde_json::Value>,
}

fn default_owner_type() -> String {
    "user".to_string()
}

/// API Key with the full key (returned only on creation).
#[derive(Debug, Clone, Serialize)]
pub struct ApiKeyWithSecret {
    #[serde(flatten)]
    pub key: ApiKey,
    pub secret: String,
}

// ============================================================
// Usage Record
// ============================================================

/// Usage record for billing and analytics.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UsageRecord {
    pub id: i64,
    pub api_key_id: String,
    pub endpoint_id: String,
    pub provider_id: String,
    pub owner_id: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub total_tokens: i32,
    pub latency_ms: Option<i32>,
    pub status: String,
    pub error_code: Option<String>,
    pub provider_cost: Option<i64>,
    pub service_fee: Option<i64>,
    pub total_cost: Option<i64>,
    pub is_byok: Option<bool>,
    pub created_at: DateTime<Utc>,
}

/// New usage record for insertion.
#[derive(Debug, Clone)]
pub struct NewUsageRecord {
    pub api_key_id: String,
    pub endpoint_id: String,
    pub provider_id: String,
    pub owner_id: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub latency_ms: Option<i32>,
    pub status: String,
    pub error_code: Option<String>,
    pub provider_cost: Option<i64>,
    pub service_fee: Option<i64>,
    pub total_cost: Option<i64>,
    pub is_byok: bool,
}

// ============================================================
// BYOK Monthly Usage
// ============================================================

/// BYOK monthly usage tracking.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ByokMonthlyUsage {
    pub owner_id: String,
    pub month: chrono::NaiveDate,
    pub request_count: i64,
    pub free_limit: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ============================================================
// Organization (Multi-tenancy)
// ============================================================

/// Organization for multi-tenancy support.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub owner_user_id: String,
    pub settings: Option<serde_json::Value>,
    pub max_members: i32,
    pub max_endpoints: i32,
    pub max_api_keys: i32,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New organization for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewOrganization {
    pub name: String,
    pub slug: String,
    pub owner_user_id: String,
    pub settings: Option<serde_json::Value>,
    pub max_members: Option<i32>,
    pub max_endpoints: Option<i32>,
    pub max_api_keys: Option<i32>,
}

/// Organization member.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct OrganizationMember {
    pub id: String,
    pub organization_id: String,
    pub user_id: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New organization member for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewOrganizationMember {
    pub organization_id: String,
    pub user_id: String,
    #[serde(default = "default_member_role")]
    pub role: String,
}

fn default_member_role() -> String {
    "member".to_string()
}

// ============================================================
// Team
// ============================================================

/// Team within an organization.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New team for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTeam {
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
}

/// Team member.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct TeamMember {
    pub id: String,
    pub team_id: String,
    pub user_id: String,
    pub created_at: DateTime<Utc>,
}

/// New team member for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTeamMember {
    pub team_id: String,
    pub user_id: String,
}

// ============================================================
// Audit Log
// ============================================================

/// Audit log entry for tracking all actions.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: i64,
    pub actor_id: String,
    pub actor_type: String,
    pub actor_ip: Option<String>,
    pub organization_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub details: Option<serde_json::Value>,
    pub request_id: Option<String>,
    pub user_agent: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// New audit log entry for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAuditLog {
    pub actor_id: String,
    pub actor_type: String,
    pub actor_ip: Option<String>,
    pub organization_id: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub details: Option<serde_json::Value>,
    pub request_id: Option<String>,
    pub user_agent: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
}

// ============================================================
// Webhook
// ============================================================

/// Webhook configuration.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Webhook {
    pub id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    pub headers: Option<serde_json::Value>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_failure_at: Option<DateTime<Utc>>,
    pub failure_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// New webhook for insertion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewWebhook {
    pub owner_id: String,
    #[serde(default = "default_owner_type")]
    pub owner_type: String,
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    #[serde(default = "default_retry_count")]
    pub retry_count: Option<i32>,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: Option<i32>,
    pub headers: Option<serde_json::Value>,
}

fn default_retry_count() -> Option<i32> {
    Some(3)
}

fn default_timeout() -> Option<i32> {
    Some(30)
}

/// Webhook delivery record.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct WebhookDelivery {
    pub id: i64,
    pub webhook_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub attempt: i32,
    pub status_code: Option<i32>,
    pub response_body: Option<String>,
    pub response_time_ms: Option<i32>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub delivered_at: Option<DateTime<Utc>>,
}

/// New webhook delivery for insertion.
#[derive(Debug, Clone)]
pub struct NewWebhookDelivery {
    pub webhook_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
}
