//! Database models - Auto-generated from schema.
//!
//! Regenerate: ./scripts/gen-model.sh --sql migrations/*.sql --output src/models.rs
//!
//! Pattern: Entity + Changeset
//! - Entity: Complete database row (FromRow, for queries)
//! - Changeset: Mutation parameters (all Option, for insert/update)

use chrono::{DateTime, Utc};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgRow;
use sqlx::{FromRow, Row};

// ============================================================================
// Provider
// ============================================================================

/// Provider entity.
///
/// Note: api_key uses SecretString for memory protection.
/// The secret is auto-zeroized on drop and redacted in Debug/Display.
///
/// For encrypted API keys (BYOK), use api_key_encrypted + api_key_nonce.
/// The plaintext api_key field is for backward compatibility during migration.
#[derive(Clone, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    #[serde(skip_serializing)]
    pub api_key: Option<SecretString>,
    /// Encrypted API key (AES-256-GCM ciphertext).
    #[serde(skip_serializing)]
    pub api_key_encrypted: Option<Vec<u8>>,
    /// AES-GCM nonce for api_key_encrypted.
    #[serde(skip_serializing)]
    pub api_key_nonce: Option<Vec<u8>>,
    pub source: String,
    pub owner_id: Option<String>,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Provider")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("provider_type", &self.provider_type)
            .field("mode", &self.mode)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("api_key_encrypted", &self.api_key_encrypted.as_ref().map(|v| format!("[{} bytes]", v.len())))
            .field("source", &self.source)
            .field("owner_id", &self.owner_id)
            .field("owner_type", &self.owner_type)
            .field("organization_id", &self.organization_id)
            .field("enabled", &self.enabled)
            .field("metadata", &self.metadata)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

impl<'r> FromRow<'r, PgRow> for Provider {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            provider_type: row.try_get("provider_type")?,
            mode: row.try_get("mode")?,
            base_url: row.try_get("base_url")?,
            api_key: row
                .try_get::<Option<String>, _>("api_key")?
                .map(SecretString::from),
            api_key_encrypted: row.try_get("api_key_encrypted")?,
            api_key_nonce: row.try_get("api_key_nonce")?,
            source: row.try_get("source")?,
            owner_id: row.try_get("owner_id")?,
            owner_type: row.try_get("owner_type")?,
            organization_id: row.try_get("organization_id")?,
            enabled: row.try_get("enabled")?,
            metadata: row.try_get("metadata")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

impl Provider {
    /// Get the api_key as plaintext (brief exposure for forwarding).
    /// This returns the plaintext api_key field (backward compatibility).
    pub fn api_key_plaintext(&self) -> Option<&str> {
        self.api_key.as_ref().map(|s| s.expose_secret())
    }

    /// Check if this provider has an encrypted API key.
    pub fn has_encrypted_key(&self) -> bool {
        self.api_key_encrypted.is_some() && self.api_key_nonce.is_some()
    }

    /// Get encrypted data for decryption.
    /// Returns (ciphertext, nonce) if encrypted key exists.
    pub fn encrypted_key_data(&self) -> Option<(&[u8], [u8; 12])> {
        match (&self.api_key_encrypted, &self.api_key_nonce) {
            (Some(ciphertext), Some(nonce)) if nonce.len() == 12 => {
                let mut nonce_arr = [0u8; 12];
                nonce_arr.copy_from_slice(nonce);
                Some((ciphertext, nonce_arr))
            }
            _ => None,
        }
    }
}

/// Provider changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderChangeset {
    pub name: Option<String>,
    pub provider_type: Option<String>,
    pub mode: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<Option<String>>,
    /// Encrypted API key (AES-256-GCM ciphertext).
    #[serde(skip_serializing)]
    pub api_key_encrypted: Option<Option<Vec<u8>>>,
    /// AES-GCM nonce for api_key_encrypted.
    #[serde(skip_serializing)]
    pub api_key_nonce: Option<Option<Vec<u8>>>,
    pub source: Option<String>,
    pub owner_id: Option<Option<String>>,
    pub owner_type: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl ProviderChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn mode(mut self, v: impl Into<String>) -> Self {
        self.mode = Some(v.into());
        self
    }

    pub fn base_url(mut self, v: impl Into<String>) -> Self {
        self.base_url = Some(v.into());
        self
    }

    pub fn api_key(mut self, v: Option<String>) -> Self {
        self.api_key = Some(v);
        self
    }

    pub fn source(mut self, v: impl Into<String>) -> Self {
        self.source = Some(v.into());
        self
    }

    pub fn owner_id(mut self, v: Option<String>) -> Self {
        self.owner_id = Some(v);
        self
    }

    pub fn owner_type(mut self, v: impl Into<String>) -> Self {
        self.owner_type = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    /// Set encrypted API key.
    pub fn api_key_encrypted(mut self, ciphertext: Vec<u8>, nonce: Vec<u8>) -> Self {
        self.api_key_encrypted = Some(Some(ciphertext));
        self.api_key_nonce = Some(Some(nonce));
        // Clear plaintext when setting encrypted
        self.api_key = Some(None);
        self
    }
}

// ============================================================================
// Endpoint
// ============================================================================

/// Endpoint entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub rpm_limit_monthly: Option<i32>,
    pub fallback_endpoint_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    /// Endpoint-level PII action override.
    /// NULL = use Settings default, "block"/"mask"/"log_only"/"disabled" = override
    pub pii_action: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Endpoint changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EndpointChangeset {
    pub name: Option<String>,
    pub model: Option<String>,
    pub provider_id: Option<String>,
    pub owner_id: Option<String>,
    pub owner_type: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub rpm_limit: Option<Option<i32>>,
    pub tpm_limit: Option<Option<i32>>,
    pub rpd_limit: Option<Option<i32>>,
    pub tpd_limit: Option<Option<i64>>,
    pub tpm_limit_monthly: Option<Option<i64>>,
    pub rpm_limit_monthly: Option<Option<i32>>,
    pub fallback_endpoint_id: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
    /// Endpoint-level PII action override.
    pub pii_action: Option<Option<String>>,
}

impl EndpointChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
        self
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn owner_type(mut self, v: impl Into<String>) -> Self {
        self.owner_type = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn rpm_limit(mut self, v: Option<i32>) -> Self {
        self.rpm_limit = Some(v);
        self
    }

    pub fn tpm_limit(mut self, v: Option<i32>) -> Self {
        self.tpm_limit = Some(v);
        self
    }

    pub fn rpd_limit(mut self, v: Option<i32>) -> Self {
        self.rpd_limit = Some(v);
        self
    }

    pub fn tpd_limit(mut self, v: Option<i64>) -> Self {
        self.tpd_limit = Some(v);
        self
    }

    pub fn tpm_limit_monthly(mut self, v: Option<i64>) -> Self {
        self.tpm_limit_monthly = Some(v);
        self
    }

    pub fn rpm_limit_monthly(mut self, v: Option<i32>) -> Self {
        self.rpm_limit_monthly = Some(v);
        self
    }

    pub fn fallback_endpoint_id(mut self, v: Option<String>) -> Self {
        self.fallback_endpoint_id = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    /// Set endpoint-level PII action override.
    /// Pass `None` to use Settings default, or `Some("block"|"mask"|"log_only"|"disabled")`.
    pub fn pii_action(mut self, v: Option<String>) -> Self {
        self.pii_action = Some(v);
        self
    }
}

// ============================================================================
// ApiKey
// ============================================================================

/// ApiKey entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: String,
    pub key_hash: String,
    pub key_prefix: String,
    pub name: Option<String>,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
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

/// ApiKey changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApiKeyChangeset {
    pub key_hash: Option<String>,
    pub key_prefix: Option<String>,
    pub name: Option<Option<String>>,
    pub owner_id: Option<String>,
    pub owner_type: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub allowed_endpoint_ids: Option<Option<Vec<String>>>,
    pub rpm_limit: Option<Option<i32>>,
    pub tpm_limit: Option<Option<i32>>,
    pub rpd_limit: Option<Option<i32>>,
    pub tpd_limit: Option<Option<i64>>,
    pub enabled: Option<bool>,
    pub expires_at: Option<Option<DateTime<Utc>>>,
    pub last_used_at: Option<Option<DateTime<Utc>>>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl ApiKeyChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key_hash(mut self, v: impl Into<String>) -> Self {
        self.key_hash = Some(v.into());
        self
    }

    pub fn key_prefix(mut self, v: impl Into<String>) -> Self {
        self.key_prefix = Some(v.into());
        self
    }

    pub fn name(mut self, v: Option<String>) -> Self {
        self.name = Some(v);
        self
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn owner_type(mut self, v: impl Into<String>) -> Self {
        self.owner_type = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn allowed_endpoint_ids(mut self, v: Option<Vec<String>>) -> Self {
        self.allowed_endpoint_ids = Some(v);
        self
    }

    pub fn rpm_limit(mut self, v: Option<i32>) -> Self {
        self.rpm_limit = Some(v);
        self
    }

    pub fn tpm_limit(mut self, v: Option<i32>) -> Self {
        self.tpm_limit = Some(v);
        self
    }

    pub fn rpd_limit(mut self, v: Option<i32>) -> Self {
        self.rpd_limit = Some(v);
        self
    }

    pub fn tpd_limit(mut self, v: Option<i64>) -> Self {
        self.tpd_limit = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn expires_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn last_used_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_used_at = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

// ============================================================================
// UsageRecord
// ============================================================================

/// UsageRecord entity.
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

/// UsageRecord changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageRecordChangeset {
    pub api_key_id: Option<String>,
    pub endpoint_id: Option<String>,
    pub provider_id: Option<String>,
    pub owner_id: Option<String>,
    pub model: Option<String>,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub total_tokens: Option<i32>,
    pub latency_ms: Option<Option<i32>>,
    pub status: Option<String>,
    pub error_code: Option<Option<String>>,
    pub provider_cost: Option<Option<i64>>,
    pub service_fee: Option<Option<i64>>,
    pub total_cost: Option<Option<i64>>,
    pub is_byok: Option<Option<bool>>,
}

impl UsageRecordChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn api_key_id(mut self, v: impl Into<String>) -> Self {
        self.api_key_id = Some(v.into());
        self
    }

    pub fn endpoint_id(mut self, v: impl Into<String>) -> Self {
        self.endpoint_id = Some(v.into());
        self
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
        self
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn input_tokens(mut self, v: i32) -> Self {
        self.input_tokens = Some(v);
        self
    }

    pub fn output_tokens(mut self, v: i32) -> Self {
        self.output_tokens = Some(v);
        self
    }

    pub fn total_tokens(mut self, v: i32) -> Self {
        self.total_tokens = Some(v);
        self
    }

    pub fn latency_ms(mut self, v: Option<i32>) -> Self {
        self.latency_ms = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn error_code(mut self, v: Option<String>) -> Self {
        self.error_code = Some(v);
        self
    }

    pub fn provider_cost(mut self, v: Option<i64>) -> Self {
        self.provider_cost = Some(v);
        self
    }

    pub fn service_fee(mut self, v: Option<i64>) -> Self {
        self.service_fee = Some(v);
        self
    }

    pub fn total_cost(mut self, v: Option<i64>) -> Self {
        self.total_cost = Some(v);
        self
    }

    pub fn is_byok(mut self, v: Option<bool>) -> Self {
        self.is_byok = Some(v);
        self
    }

}

// ============================================================================
// ModelPricing
// ============================================================================

/// ModelPricing entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ModelPricing {
    pub id: String,
    pub provider_type: String,
    pub model_pattern: String,
    pub input_price_per_million: i64,
    pub output_price_per_million: i64,
    pub effective_from: DateTime<Utc>,
    pub effective_to: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ModelPricing changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelPricingChangeset {
    pub provider_type: Option<String>,
    pub model_pattern: Option<String>,
    pub input_price_per_million: Option<i64>,
    pub output_price_per_million: Option<i64>,
    pub effective_from: Option<DateTime<Utc>>,
    pub effective_to: Option<Option<DateTime<Utc>>>,
}

impl ModelPricingChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn model_pattern(mut self, v: impl Into<String>) -> Self {
        self.model_pattern = Some(v.into());
        self
    }

    pub fn input_price_per_million(mut self, v: i64) -> Self {
        self.input_price_per_million = Some(v);
        self
    }

    pub fn output_price_per_million(mut self, v: i64) -> Self {
        self.output_price_per_million = Some(v);
        self
    }

    pub fn effective_from(mut self, v: DateTime<Utc>) -> Self {
        self.effective_from = Some(v);
        self
    }

    pub fn effective_to(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.effective_to = Some(v);
        self
    }

}

// ============================================================================
// CreditAccount
// ============================================================================

/// CreditAccount entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CreditAccount {
    pub id: String,
    pub owner_id: String,
    pub balance: i64,
    pub currency: String,
    pub credit_limit: Option<i64>,
    pub status: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// CreditAccount changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreditAccountChangeset {
    pub owner_id: Option<String>,
    pub balance: Option<i64>,
    pub currency: Option<String>,
    pub credit_limit: Option<Option<i64>>,
    pub status: Option<String>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl CreditAccountChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn balance(mut self, v: i64) -> Self {
        self.balance = Some(v);
        self
    }

    pub fn currency(mut self, v: impl Into<String>) -> Self {
        self.currency = Some(v.into());
        self
    }

    pub fn credit_limit(mut self, v: Option<i64>) -> Self {
        self.credit_limit = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

// ============================================================================
// CreditTransaction
// ============================================================================

/// CreditTransaction entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CreditTransaction {
    pub id: i64,
    pub account_id: String,
    pub r#type: String,
    pub amount: i64,
    pub balance_after: i64,
    pub reference_id: Option<String>,
    pub description: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// CreditTransaction changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreditTransactionChangeset {
    pub account_id: Option<String>,
    pub r#type: Option<String>,
    pub amount: Option<i64>,
    pub balance_after: Option<i64>,
    pub reference_id: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl CreditTransactionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn account_id(mut self, v: impl Into<String>) -> Self {
        self.account_id = Some(v.into());
        self
    }

    pub fn r#type(mut self, v: impl Into<String>) -> Self {
        self.r#type = Some(v.into());
        self
    }

    pub fn amount(mut self, v: i64) -> Self {
        self.amount = Some(v);
        self
    }

    pub fn balance_after(mut self, v: i64) -> Self {
        self.balance_after = Some(v);
        self
    }

    pub fn reference_id(mut self, v: Option<String>) -> Self {
        self.reference_id = Some(v);
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

// ============================================================================
// UsageCost
// ============================================================================

/// UsageCost entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UsageCost {
    pub id: i64,
    pub usage_record_id: i64,
    pub owner_id: String,
    pub endpoint_id: String,
    pub provider_type: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub input_cost: i64,
    pub output_cost: i64,
    pub total_cost: i64,
    pub service_fee: i64,
    pub billing_mode: String,
    pub created_at: DateTime<Utc>,
}

/// UsageCost changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageCostChangeset {
    pub usage_record_id: Option<i64>,
    pub owner_id: Option<String>,
    pub endpoint_id: Option<String>,
    pub provider_type: Option<String>,
    pub model: Option<String>,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub input_cost: Option<i64>,
    pub output_cost: Option<i64>,
    pub total_cost: Option<i64>,
    pub service_fee: Option<i64>,
    pub billing_mode: Option<String>,
}

impl UsageCostChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn usage_record_id(mut self, v: i64) -> Self {
        self.usage_record_id = Some(v);
        self
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn endpoint_id(mut self, v: impl Into<String>) -> Self {
        self.endpoint_id = Some(v.into());
        self
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn input_tokens(mut self, v: i32) -> Self {
        self.input_tokens = Some(v);
        self
    }

    pub fn output_tokens(mut self, v: i32) -> Self {
        self.output_tokens = Some(v);
        self
    }

    pub fn input_cost(mut self, v: i64) -> Self {
        self.input_cost = Some(v);
        self
    }

    pub fn output_cost(mut self, v: i64) -> Self {
        self.output_cost = Some(v);
        self
    }

    pub fn total_cost(mut self, v: i64) -> Self {
        self.total_cost = Some(v);
        self
    }

    pub fn service_fee(mut self, v: i64) -> Self {
        self.service_fee = Some(v);
        self
    }

    pub fn billing_mode(mut self, v: impl Into<String>) -> Self {
        self.billing_mode = Some(v.into());
        self
    }

}

// ============================================================================
// ByokMonthlyUsage
// ============================================================================

/// ByokMonthlyUsage entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ByokMonthlyUsage {
    pub owner_id: String,
    pub month: chrono::NaiveDate,
    pub request_count: i64,
    pub free_limit: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ByokMonthlyUsage changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ByokMonthlyUsageChangeset {
    pub owner_id: Option<String>,
    pub month: Option<chrono::NaiveDate>,
    pub request_count: Option<i64>,
    pub free_limit: Option<i64>,
}

impl ByokMonthlyUsageChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn month(mut self, v: chrono::NaiveDate) -> Self {
        self.month = Some(v);
        self
    }

    pub fn request_count(mut self, v: i64) -> Self {
        self.request_count = Some(v);
        self
    }

    pub fn free_limit(mut self, v: i64) -> Self {
        self.free_limit = Some(v);
        self
    }

}

// ============================================================================
// Organization
// ============================================================================

/// Organization entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Organization {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub owner_user_id: String,
    pub settings: Option<serde_json::Value>,
    pub max_members: Option<i32>,
    pub max_endpoints: Option<i32>,
    pub max_api_keys: Option<i32>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Organization changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrganizationChangeset {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub owner_user_id: Option<String>,
    pub settings: Option<Option<serde_json::Value>>,
    pub max_members: Option<Option<i32>>,
    pub max_endpoints: Option<Option<i32>>,
    pub max_api_keys: Option<Option<i32>>,
    pub status: Option<String>,
}

impl OrganizationChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn slug(mut self, v: impl Into<String>) -> Self {
        self.slug = Some(v.into());
        self
    }

    pub fn owner_user_id(mut self, v: impl Into<String>) -> Self {
        self.owner_user_id = Some(v.into());
        self
    }

    pub fn settings(mut self, v: Option<serde_json::Value>) -> Self {
        self.settings = Some(v);
        self
    }

    pub fn max_members(mut self, v: Option<i32>) -> Self {
        self.max_members = Some(v);
        self
    }

    pub fn max_endpoints(mut self, v: Option<i32>) -> Self {
        self.max_endpoints = Some(v);
        self
    }

    pub fn max_api_keys(mut self, v: Option<i32>) -> Self {
        self.max_api_keys = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

}

// ============================================================================
// OrganizationMember
// ============================================================================

/// OrganizationMember entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct OrganizationMember {
    pub id: String,
    pub organization_id: String,
    pub user_id: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// OrganizationMember changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrganizationMemberChangeset {
    pub organization_id: Option<String>,
    pub user_id: Option<String>,
    pub role: Option<String>,
}

impl OrganizationMemberChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

    pub fn role(mut self, v: impl Into<String>) -> Self {
        self.role = Some(v.into());
        self
    }

}

// ============================================================================
// Team
// ============================================================================

/// Team entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Team changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeamChangeset {
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub description: Option<Option<String>>,
}

impl TeamChangeset {
    pub fn new() -> Self {
        Self::default()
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

}

// ============================================================================
// TeamMember
// ============================================================================

/// TeamMember entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct TeamMember {
    pub id: String,
    pub team_id: String,
    pub user_id: String,
    pub created_at: DateTime<Utc>,
}

/// TeamMember changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeamMemberChangeset {
    pub team_id: Option<String>,
    pub user_id: Option<String>,
}

impl TeamMemberChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn team_id(mut self, v: impl Into<String>) -> Self {
        self.team_id = Some(v.into());
        self
    }

    pub fn user_id(mut self, v: impl Into<String>) -> Self {
        self.user_id = Some(v.into());
        self
    }

}

// ============================================================================
// AuditLog
// ============================================================================

/// AuditLog entity.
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

/// AuditLog changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditLogChangeset {
    pub actor_id: Option<String>,
    pub actor_type: Option<String>,
    pub actor_ip: Option<Option<String>>,
    pub organization_id: Option<Option<String>>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub resource_id: Option<Option<String>>,
    pub details: Option<Option<serde_json::Value>>,
    pub request_id: Option<Option<String>>,
    pub user_agent: Option<Option<String>>,
    pub status: Option<String>,
    pub error_message: Option<Option<String>>,
}

impl AuditLogChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn actor_id(mut self, v: impl Into<String>) -> Self {
        self.actor_id = Some(v.into());
        self
    }

    pub fn actor_type(mut self, v: impl Into<String>) -> Self {
        self.actor_type = Some(v.into());
        self
    }

    pub fn actor_ip(mut self, v: Option<String>) -> Self {
        self.actor_ip = Some(v);
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn action(mut self, v: impl Into<String>) -> Self {
        self.action = Some(v.into());
        self
    }

    pub fn resource_type(mut self, v: impl Into<String>) -> Self {
        self.resource_type = Some(v.into());
        self
    }

    pub fn resource_id(mut self, v: Option<String>) -> Self {
        self.resource_id = Some(v);
        self
    }

    pub fn details(mut self, v: Option<serde_json::Value>) -> Self {
        self.details = Some(v);
        self
    }

    pub fn request_id(mut self, v: Option<String>) -> Self {
        self.request_id = Some(v);
        self
    }

    pub fn user_agent(mut self, v: Option<String>) -> Self {
        self.user_agent = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn error_message(mut self, v: Option<String>) -> Self {
        self.error_message = Some(v);
        self
    }

}

// ============================================================================
// Webhook
// ============================================================================

/// Webhook entity.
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

/// Webhook changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebhookChangeset {
    pub owner_id: Option<String>,
    pub owner_type: Option<String>,
    pub name: Option<String>,
    pub url: Option<String>,
    pub secret: Option<Option<String>>,
    pub events: Option<Vec<String>>,
    pub enabled: Option<bool>,
    pub retry_count: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub headers: Option<Option<serde_json::Value>>,
    pub last_triggered_at: Option<Option<DateTime<Utc>>>,
    pub last_success_at: Option<Option<DateTime<Utc>>>,
    pub last_failure_at: Option<Option<DateTime<Utc>>>,
    pub failure_count: Option<i32>,
}

impl WebhookChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn owner_type(mut self, v: impl Into<String>) -> Self {
        self.owner_type = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn url(mut self, v: impl Into<String>) -> Self {
        self.url = Some(v.into());
        self
    }

    pub fn secret(mut self, v: Option<String>) -> Self {
        self.secret = Some(v);
        self
    }

    pub fn events(mut self, v: Vec<String>) -> Self {
        self.events = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn retry_count(mut self, v: i32) -> Self {
        self.retry_count = Some(v);
        self
    }

    pub fn timeout_seconds(mut self, v: i32) -> Self {
        self.timeout_seconds = Some(v);
        self
    }

    pub fn headers(mut self, v: Option<serde_json::Value>) -> Self {
        self.headers = Some(v);
        self
    }

    pub fn last_triggered_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_triggered_at = Some(v);
        self
    }

    pub fn last_success_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_success_at = Some(v);
        self
    }

    pub fn last_failure_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_failure_at = Some(v);
        self
    }

    pub fn failure_count(mut self, v: i32) -> Self {
        self.failure_count = Some(v);
        self
    }

}

// ============================================================================
// WebhookDelivery
// ============================================================================

/// WebhookDelivery entity.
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

/// WebhookDelivery changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebhookDeliveryChangeset {
    pub webhook_id: Option<String>,
    pub event_type: Option<String>,
    pub payload: Option<serde_json::Value>,
    pub attempt: Option<i32>,
    pub status_code: Option<Option<i32>>,
    pub response_body: Option<Option<String>>,
    pub response_time_ms: Option<Option<i32>>,
    pub status: Option<String>,
    pub error_message: Option<Option<String>>,
    pub delivered_at: Option<Option<DateTime<Utc>>>,
}

impl WebhookDeliveryChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn webhook_id(mut self, v: impl Into<String>) -> Self {
        self.webhook_id = Some(v.into());
        self
    }

    pub fn event_type(mut self, v: impl Into<String>) -> Self {
        self.event_type = Some(v.into());
        self
    }

    pub fn payload(mut self, v: serde_json::Value) -> Self {
        self.payload = Some(v);
        self
    }

    pub fn attempt(mut self, v: i32) -> Self {
        self.attempt = Some(v);
        self
    }

    pub fn status_code(mut self, v: Option<i32>) -> Self {
        self.status_code = Some(v);
        self
    }

    pub fn response_body(mut self, v: Option<String>) -> Self {
        self.response_body = Some(v);
        self
    }

    pub fn response_time_ms(mut self, v: Option<i32>) -> Self {
        self.response_time_ms = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn error_message(mut self, v: Option<String>) -> Self {
        self.error_message = Some(v);
        self
    }

    pub fn delivered_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.delivered_at = Some(v);
        self
    }

}

// ============================================================================
// ChatLog
// ============================================================================

/// ChatLog entity - high-frequency LLM chat API logs.
///
/// Separate from AuditLog for performance. 7-day retention by default.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ChatLog {
    pub id: i64,
    pub request_id: String,

    // Identity
    pub api_key_id: Option<String>,
    pub organization_id: Option<String>,
    pub team_id: Option<String>,

    // Request info
    pub model: Option<String>,
    pub provider: Option<String>,
    pub endpoint_id: Option<String>,
    pub is_streaming: Option<bool>,

    // Token statistics
    pub tokens_in: Option<i32>,
    pub tokens_out: Option<i32>,
    pub tokens_total: Option<i32>,

    // Cost (microcents: 1/1000000 USD)
    pub cost_microcents: Option<i64>,

    // Performance
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,

    // Status
    pub status: String,
    pub status_code: Option<i16>,
    pub error_message: Option<String>,

    // Risk
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,

    pub created_at: DateTime<Utc>,
}

/// ChatLog changeset for insert.
#[derive(Debug, Clone, Default)]
pub struct ChatLogChangeset {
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
    pub cost_microcents: Option<i64>,
    pub latency_ms: Option<i32>,
    pub ttft_ms: Option<i32>,
    pub status: String,
    pub status_code: Option<i16>,
    pub error_message: Option<String>,
    pub risk_level: Option<String>,
    pub risk_types: Option<Vec<String>>,
}

impl ChatLogChangeset {
    pub fn new(request_id: impl Into<String>, status: impl Into<String>) -> Self {
        Self {
            request_id: request_id.into(),
            status: status.into(),
            ..Default::default()
        }
    }

    pub fn api_key_id(mut self, v: impl Into<String>) -> Self {
        self.api_key_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn team_id(mut self, v: impl Into<String>) -> Self {
        self.team_id = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn provider(mut self, v: impl Into<String>) -> Self {
        self.provider = Some(v.into());
        self
    }

    pub fn endpoint_id(mut self, v: impl Into<String>) -> Self {
        self.endpoint_id = Some(v.into());
        self
    }

    pub fn is_streaming(mut self, v: bool) -> Self {
        self.is_streaming = Some(v);
        self
    }

    pub fn tokens_in(mut self, v: i32) -> Self {
        self.tokens_in = Some(v);
        self
    }

    pub fn tokens_out(mut self, v: i32) -> Self {
        self.tokens_out = Some(v);
        self
    }

    pub fn cost_microcents(mut self, v: i64) -> Self {
        self.cost_microcents = Some(v);
        self
    }

    pub fn latency_ms(mut self, v: i32) -> Self {
        self.latency_ms = Some(v);
        self
    }

    pub fn ttft_ms(mut self, v: i32) -> Self {
        self.ttft_ms = Some(v);
        self
    }

    pub fn status_code(mut self, v: i16) -> Self {
        self.status_code = Some(v);
        self
    }

    pub fn error_message(mut self, v: impl Into<String>) -> Self {
        self.error_message = Some(v.into());
        self
    }

    pub fn risk_level(mut self, v: impl Into<String>) -> Self {
        self.risk_level = Some(v.into());
        self
    }

    pub fn risk_types(mut self, v: Vec<String>) -> Self {
        self.risk_types = Some(v);
        self
    }
}

// ============================================================================
// Special Types
// ============================================================================

/// API Key with secret (returned only on creation).
#[derive(Debug, Clone, Serialize)]
pub struct ApiKeyWithSecret {
    #[serde(flatten)]
    pub key: ApiKey,
    pub secret: String,
}

// ============================================================================
// PiiRule
// ============================================================================

/// PII detection rule entity.
///
/// Rules can be builtin (shipped with the system) or custom (user-defined).
/// Builtin rules cannot be deleted, only enabled/disabled.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PiiRule {
    pub id: i32,

    // Identification
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,

    // Detection
    pub pattern: String,
    pub validator_name: Option<String>,
    #[sqlx(try_from = "rust_decimal::Decimal")]
    pub confidence: f64,

    // Masking
    pub mask_mode: String,
    pub mask_pattern: Option<String>,

    // Classification
    pub category: String,
    pub risk_level: String,

    // State
    pub is_builtin: bool,
    pub is_enabled: bool,
    pub priority: i32,

    // Audit
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// PII rule changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PiiRuleChangeset {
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
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
}

impl PiiRuleChangeset {
    pub fn new() -> Self {
        Self::default()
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

    pub fn confidence(mut self, v: f64) -> Self {
        self.confidence = Some(v);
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

    pub fn is_enabled(mut self, v: bool) -> Self {
        self.is_enabled = Some(v);
        self
    }

    pub fn priority(mut self, v: i32) -> Self {
        self.priority = Some(v);
        self
    }
}
