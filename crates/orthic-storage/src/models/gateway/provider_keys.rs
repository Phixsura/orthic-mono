//! Provider Key entity and changeset.
//!
//! Provider Keys enable multiple API keys per provider for:
//! - Load balancing and rotation
//! - Failover and redundancy
//! - Per-key rate limits and cost tracking

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::str::FromStr;

/// Health status for a provider key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    #[default]
    Healthy,
    Degraded,
    Unhealthy,
}

impl HealthStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Unhealthy => "unhealthy",
        }
    }
}

impl FromStr for HealthStatus {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "degraded" => Self::Degraded,
            "unhealthy" => Self::Unhealthy,
            _ => Self::Healthy,
        })
    }
}

/// Key selection mode for providers with multiple keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KeySelectionMode {
    /// Select based on weight (higher weight = more likely)
    #[default]
    Weighted,
    /// Rotate through keys in order
    RoundRobin,
    /// Random selection
    Random,
    /// Try in priority order, use next on failure
    Fallback,
    /// Select key with lowest current_cost_usd
    LeastCost,
}

impl KeySelectionMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Weighted => "weighted",
            Self::RoundRobin => "round_robin",
            Self::Random => "random",
            Self::Fallback => "fallback",
            Self::LeastCost => "least_cost",
        }
    }
}

impl FromStr for KeySelectionMode {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "round_robin" => Self::RoundRobin,
            "random" => Self::Random,
            "fallback" => Self::Fallback,
            "least_cost" => Self::LeastCost,
            _ => Self::Weighted,
        })
    }
}

/// Provider Key entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ProviderKey {
    pub id: String,
    pub provider_id: String,
    pub workspace_id: String,
    pub organization_id: String,

    // Basic info
    pub name: String,
    pub description: Option<String>,

    // Encrypted API key
    #[serde(skip_serializing)]
    pub encrypted_key: String,
    #[serde(skip_serializing)]
    pub key_nonce: String,
    pub key_prefix: Option<String>,

    // Selection configuration
    pub enabled: bool,
    pub weight: i32,
    pub priority: i32,

    // Rate limits
    pub rate_limit_rpm: Option<i32>,
    pub rate_limit_tpm: Option<i32>,
    pub rate_limit_rpd: Option<i32>,
    pub rate_limit_tpd: Option<i64>,

    // Cost tracking
    pub max_cost_usd: Option<Decimal>,
    pub current_cost_usd: Decimal,
    pub cost_reset_at: Option<DateTime<Utc>>,

    // Health status
    pub health_status: String,
    pub last_used_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub error_count: i32,
    pub consecutive_failures: i32,

    // Audit
    pub creator_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub rotated_at: Option<DateTime<Utc>>,
}

impl ProviderKey {
    /// Get health status as enum.
    pub fn health(&self) -> HealthStatus {
        self.health_status.parse().unwrap_or_default()
    }

    /// Check if key is available for selection.
    pub fn is_available(&self) -> bool {
        self.enabled && self.health() != HealthStatus::Unhealthy
    }

    /// Check if key is within cost limit.
    pub fn is_within_cost_limit(&self) -> bool {
        match self.max_cost_usd {
            Some(max) => self.current_cost_usd < max,
            None => true,
        }
    }

    /// Check if key can be used (enabled, healthy, within limits).
    pub fn can_use(&self) -> bool {
        self.is_available() && self.is_within_cost_limit()
    }
}

/// Provider Key changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderKeyChangeset {
    pub provider_id: Option<String>,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<Option<String>>,

    // Encrypted key (set during create/rotate)
    #[serde(skip)]
    pub encrypted_key: Option<String>,
    #[serde(skip)]
    pub key_nonce: Option<String>,
    pub key_prefix: Option<Option<String>>,

    // Selection configuration
    pub enabled: Option<bool>,
    pub weight: Option<i32>,
    pub priority: Option<i32>,

    // Rate limits
    pub rate_limit_rpm: Option<Option<i32>>,
    pub rate_limit_tpm: Option<Option<i32>>,
    pub rate_limit_rpd: Option<Option<i32>>,
    pub rate_limit_tpd: Option<Option<i64>>,

    // Cost tracking
    pub max_cost_usd: Option<Option<Decimal>>,
    pub current_cost_usd: Option<Decimal>,
    pub cost_reset_at: Option<Option<DateTime<Utc>>>,

    // Health status
    pub health_status: Option<String>,
    pub last_used_at: Option<Option<DateTime<Utc>>>,
    pub last_error: Option<Option<String>>,
    pub error_count: Option<i32>,
    pub consecutive_failures: Option<i32>,

    // Audit
    pub creator_id: Option<String>,
    pub rotated_at: Option<Option<DateTime<Utc>>>,
}

impl ProviderKeyChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
        self
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn encrypted_key(mut self, v: impl Into<String>) -> Self {
        self.encrypted_key = Some(v.into());
        self
    }

    pub fn key_nonce(mut self, v: impl Into<String>) -> Self {
        self.key_nonce = Some(v.into());
        self
    }

    pub fn key_prefix(mut self, v: Option<String>) -> Self {
        self.key_prefix = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn weight(mut self, v: i32) -> Self {
        self.weight = Some(v);
        self
    }

    pub fn priority(mut self, v: i32) -> Self {
        self.priority = Some(v);
        self
    }

    pub fn rate_limit_rpm(mut self, v: Option<i32>) -> Self {
        self.rate_limit_rpm = Some(v);
        self
    }

    pub fn rate_limit_tpm(mut self, v: Option<i32>) -> Self {
        self.rate_limit_tpm = Some(v);
        self
    }

    pub fn max_cost_usd(mut self, v: Option<Decimal>) -> Self {
        self.max_cost_usd = Some(v);
        self
    }

    pub fn health_status(mut self, v: HealthStatus) -> Self {
        self.health_status = Some(v.as_str().to_string());
        self
    }

    pub fn last_used_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_used_at = Some(v);
        self
    }

    pub fn last_error(mut self, v: Option<String>) -> Self {
        self.last_error = Some(v);
        self
    }

    pub fn error_count(mut self, v: i32) -> Self {
        self.error_count = Some(v);
        self
    }

    pub fn consecutive_failures(mut self, v: i32) -> Self {
        self.consecutive_failures = Some(v);
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }

    pub fn rotated_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.rotated_at = Some(v);
        self
    }
}

/// Summary of a provider key (for listing, without sensitive data).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderKeySummary {
    pub id: String,
    pub provider_id: String,
    pub name: String,
    pub description: Option<String>,
    pub key_prefix: Option<String>,
    pub enabled: bool,
    pub weight: i32,
    pub priority: i32,
    pub health_status: String,
    pub last_used_at: Option<DateTime<Utc>>,
    pub error_count: i32,
    pub rate_limit_rpm: Option<i32>,
    pub max_cost_usd: Option<Decimal>,
    pub current_cost_usd: Decimal,
    pub created_at: DateTime<Utc>,
    pub rotated_at: Option<DateTime<Utc>>,
}

impl From<ProviderKey> for ProviderKeySummary {
    fn from(pk: ProviderKey) -> Self {
        Self {
            id: pk.id,
            provider_id: pk.provider_id,
            name: pk.name,
            description: pk.description,
            key_prefix: pk.key_prefix,
            enabled: pk.enabled,
            weight: pk.weight,
            priority: pk.priority,
            health_status: pk.health_status,
            last_used_at: pk.last_used_at,
            error_count: pk.error_count,
            rate_limit_rpm: pk.rate_limit_rpm,
            max_cost_usd: pk.max_cost_usd,
            current_cost_usd: pk.current_cost_usd,
            created_at: pk.created_at,
            rotated_at: pk.rotated_at,
        }
    }
}
