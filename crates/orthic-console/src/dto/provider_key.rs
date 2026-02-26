//! Provider Key DTOs for request/response.
//!
//! Provider Keys enable multiple API keys per provider for:
//! - Load balancing and rotation
//! - Failover and redundancy
//! - Per-key rate limits and cost tracking

use chrono::{DateTime, Utc};
use orthic_storage::{HealthStatus, KeySelectionMode, ProviderKey, ProviderKeySummary};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Request to create a new provider key.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CreateProviderKeyRequest {
    /// Display name for the key.
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: Option<String>,
    /// The API key (plain text, will be encrypted).
    pub api_key: String,
    /// Whether the key is enabled for selection.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Weight for weighted selection (higher = more traffic).
    #[serde(default = "default_weight")]
    pub weight: i32,
    /// Priority for fallback selection (lower = higher priority).
    #[serde(default)]
    pub priority: i32,
    /// Rate limit: requests per minute.
    #[serde(default)]
    pub rate_limit_rpm: Option<i32>,
    /// Rate limit: tokens per minute.
    #[serde(default)]
    pub rate_limit_tpm: Option<i32>,
    /// Rate limit: requests per day.
    #[serde(default)]
    pub rate_limit_rpd: Option<i32>,
    /// Rate limit: tokens per day.
    #[serde(default)]
    pub rate_limit_tpd: Option<i64>,
    /// Maximum monthly cost in USD.
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub max_cost_usd: Option<Decimal>,
}

fn default_enabled() -> bool {
    true
}

fn default_weight() -> i32 {
    100
}

/// Request to update a provider key.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateProviderKeyRequest {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New description.
    #[serde(default)]
    pub description: Option<Option<String>>,
    /// Enable or disable the key.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// New weight for weighted selection.
    #[serde(default)]
    pub weight: Option<i32>,
    /// New priority for fallback selection.
    #[serde(default)]
    pub priority: Option<i32>,
    /// New rate limit: requests per minute.
    #[serde(default)]
    pub rate_limit_rpm: Option<Option<i32>>,
    /// New rate limit: tokens per minute.
    #[serde(default)]
    pub rate_limit_tpm: Option<Option<i32>>,
    /// New rate limit: requests per day.
    #[serde(default)]
    pub rate_limit_rpd: Option<Option<i32>>,
    /// New rate limit: tokens per day.
    #[serde(default)]
    pub rate_limit_tpd: Option<Option<i64>>,
    /// New maximum monthly cost in USD.
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Option<String>>))]
    pub max_cost_usd: Option<Option<Decimal>>,
}

/// Request to rotate a provider key.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RotateProviderKeyRequest {
    /// The new API key (plain text, will be encrypted).
    pub api_key: String,
}

/// Request to update provider's key selection mode.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateKeySelectionRequest {
    /// Key selection mode.
    pub mode: KeySelectionModeDto,
}

/// Key selection mode DTO.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum KeySelectionModeDto {
    /// Select based on weight (higher weight = more likely).
    Weighted,
    /// Rotate through keys in order.
    RoundRobin,
    /// Random selection.
    Random,
    /// Try in priority order, use next on failure.
    Fallback,
    /// Select key with lowest current_cost_usd.
    LeastCost,
}

impl From<KeySelectionMode> for KeySelectionModeDto {
    fn from(mode: KeySelectionMode) -> Self {
        match mode {
            KeySelectionMode::Weighted => Self::Weighted,
            KeySelectionMode::RoundRobin => Self::RoundRobin,
            KeySelectionMode::Random => Self::Random,
            KeySelectionMode::Fallback => Self::Fallback,
            KeySelectionMode::LeastCost => Self::LeastCost,
        }
    }
}

impl From<KeySelectionModeDto> for KeySelectionMode {
    fn from(dto: KeySelectionModeDto) -> Self {
        match dto {
            KeySelectionModeDto::Weighted => Self::Weighted,
            KeySelectionModeDto::RoundRobin => Self::RoundRobin,
            KeySelectionModeDto::Random => Self::Random,
            KeySelectionModeDto::Fallback => Self::Fallback,
            KeySelectionModeDto::LeastCost => Self::LeastCost,
        }
    }
}

/// Health status DTO.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum HealthStatusDto {
    Healthy,
    Degraded,
    Unhealthy,
}

impl From<HealthStatus> for HealthStatusDto {
    fn from(status: HealthStatus) -> Self {
        match status {
            HealthStatus::Healthy => Self::Healthy,
            HealthStatus::Degraded => Self::Degraded,
            HealthStatus::Unhealthy => Self::Unhealthy,
        }
    }
}

/// Provider key response (summary, without sensitive data).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ProviderKeyResponse {
    pub id: String,
    pub provider_id: String,
    pub name: String,
    pub description: Option<String>,
    /// Key prefix for identification (e.g., "sk-proj-abc...").
    pub key_prefix: Option<String>,
    pub enabled: bool,
    pub weight: i32,
    pub priority: i32,
    pub health_status: HealthStatusDto,
    pub last_used_at: Option<DateTime<Utc>>,
    pub error_count: i32,
    pub rate_limit_rpm: Option<i32>,
    pub rate_limit_tpm: Option<i32>,
    pub rate_limit_rpd: Option<i32>,
    pub rate_limit_tpd: Option<i64>,
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub max_cost_usd: Option<Decimal>,
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub current_cost_usd: Decimal,
    pub created_at: DateTime<Utc>,
    pub rotated_at: Option<DateTime<Utc>>,
}

impl From<ProviderKey> for ProviderKeyResponse {
    fn from(pk: ProviderKey) -> Self {
        // Capture health status before moving fields
        let health_status = pk.health().into();
        Self {
            id: pk.id,
            provider_id: pk.provider_id,
            name: pk.name,
            description: pk.description,
            key_prefix: pk.key_prefix,
            enabled: pk.enabled,
            weight: pk.weight,
            priority: pk.priority,
            health_status,
            last_used_at: pk.last_used_at,
            error_count: pk.error_count,
            rate_limit_rpm: pk.rate_limit_rpm,
            rate_limit_tpm: pk.rate_limit_tpm,
            rate_limit_rpd: pk.rate_limit_rpd,
            rate_limit_tpd: pk.rate_limit_tpd,
            max_cost_usd: pk.max_cost_usd,
            current_cost_usd: pk.current_cost_usd,
            created_at: pk.created_at,
            rotated_at: pk.rotated_at,
        }
    }
}

impl From<ProviderKeySummary> for ProviderKeyResponse {
    fn from(pk: ProviderKeySummary) -> Self {
        Self {
            id: pk.id,
            provider_id: pk.provider_id,
            name: pk.name,
            description: pk.description,
            key_prefix: pk.key_prefix,
            enabled: pk.enabled,
            weight: pk.weight,
            priority: pk.priority,
            health_status: pk
                .health_status
                .parse::<HealthStatus>()
                .unwrap_or_default()
                .into(),
            last_used_at: pk.last_used_at,
            error_count: pk.error_count,
            rate_limit_rpm: pk.rate_limit_rpm,
            rate_limit_tpm: None,
            rate_limit_rpd: None,
            rate_limit_tpd: None,
            max_cost_usd: pk.max_cost_usd,
            current_cost_usd: pk.current_cost_usd,
            created_at: pk.created_at,
            rotated_at: pk.rotated_at,
        }
    }
}

/// Provider key list response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ProviderKeyListResponse {
    pub keys: Vec<ProviderKeyResponse>,
    /// Current key selection mode for the provider.
    pub selection_mode: KeySelectionModeDto,
}

/// Provider key with API key response (returned only on create/rotate).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ProviderKeyWithSecretResponse {
    #[serde(flatten)]
    pub key: ProviderKeyResponse,
    /// The full API key (only shown once on create/rotate).
    /// Store this securely - it cannot be retrieved again.
    pub api_key: String,
}
