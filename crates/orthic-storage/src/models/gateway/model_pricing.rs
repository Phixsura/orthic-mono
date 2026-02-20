//! ModelPricing entity and changeset.
//!
//! Stores LLM model pricing data with versioning and sync tracking.
//! Prices are stored in internal units (microcents for USD, 微分 for CNY).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Data source for pricing information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PricingSource {
    /// Manually entered via Console
    #[default]
    Manual,
    /// Synced from LiteLLM API
    LiteLLM,
    /// Synced from provider's official API
    ProviderApi,
    /// Loaded from static JSON files
    StaticFile,
}

impl PricingSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::LiteLLM => "litellm",
            Self::ProviderApi => "provider_api",
            Self::StaticFile => "static_file",
        }
    }
}

impl std::fmt::Display for PricingSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// ModelPricing entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ModelPricing {
    pub id: String,

    // Model identification
    pub provider_type: String,
    pub model_id: String,
    pub display_name: Option<String>,

    // Region and currency
    pub region: String,
    pub currency: String,

    // Pricing (per 1M tokens, in internal units)
    pub input_price_per_million: i64,
    pub output_price_per_million: i64,
    pub cache_read_price_per_million: Option<i64>,
    pub cache_write_price_per_million: Option<i64>,

    // Model capabilities
    pub context_window: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub supports_vision: Option<bool>,
    pub supports_function_calling: Option<bool>,
    pub supports_streaming: Option<bool>,

    // Data source tracking
    pub source: String,
    pub source_url: Option<String>,
    pub source_version: Option<String>,

    // Status
    pub enabled: bool,
    pub deprecated: bool,
    pub deprecated_at: Option<DateTime<Utc>>,
    pub replacement_model_id: Option<String>,

    // Timestamps
    pub effective_from: DateTime<Utc>,
    pub effective_until: Option<DateTime<Utc>>,
    pub synced_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ModelPricing {
    /// Check if this pricing is currently active.
    pub fn is_active(&self) -> bool {
        self.enabled
            && !self.deprecated
            && self.effective_from <= Utc::now()
            && self.effective_until.is_none_or(|until| until > Utc::now())
    }

    /// Calculate cost for given token counts.
    ///
    /// Returns cost in internal units (microcents/微分).
    pub fn calculate_cost(&self, input_tokens: i64, output_tokens: i64) -> i64 {
        let input_cost = input_tokens.saturating_mul(self.input_price_per_million) / 1_000_000;
        let output_cost = output_tokens.saturating_mul(self.output_price_per_million) / 1_000_000;
        input_cost.saturating_add(output_cost)
    }

    /// Calculate cost including cache hits.
    pub fn calculate_cost_with_cache(
        &self,
        input_tokens: i64,
        output_tokens: i64,
        cache_read_tokens: i64,
        cache_write_tokens: i64,
    ) -> i64 {
        let input_cost = input_tokens.saturating_mul(self.input_price_per_million) / 1_000_000;
        let output_cost = output_tokens.saturating_mul(self.output_price_per_million) / 1_000_000;

        let cache_read_cost = self
            .cache_read_price_per_million
            .map_or(0, |price| cache_read_tokens.saturating_mul(price) / 1_000_000);

        let cache_write_cost = self
            .cache_write_price_per_million
            .map_or(0, |price| cache_write_tokens.saturating_mul(price) / 1_000_000);

        input_cost
            .saturating_add(output_cost)
            .saturating_add(cache_read_cost)
            .saturating_add(cache_write_cost)
    }
}

/// ModelPricing changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelPricingChangeset {
    // Model identification
    pub provider_type: Option<String>,
    pub model_id: Option<String>,
    pub display_name: Option<Option<String>>,

    // Region and currency
    pub region: Option<String>,
    pub currency: Option<String>,

    // Pricing
    pub input_price_per_million: Option<i64>,
    pub output_price_per_million: Option<i64>,
    pub cache_read_price_per_million: Option<Option<i64>>,
    pub cache_write_price_per_million: Option<Option<i64>>,

    // Model capabilities
    pub context_window: Option<Option<i32>>,
    pub max_output_tokens: Option<Option<i32>>,
    pub supports_vision: Option<Option<bool>>,
    pub supports_function_calling: Option<Option<bool>>,
    pub supports_streaming: Option<Option<bool>>,

    // Data source tracking
    pub source: Option<String>,
    pub source_url: Option<Option<String>>,
    pub source_version: Option<Option<String>>,

    // Status
    pub enabled: Option<bool>,
    pub deprecated: Option<bool>,
    pub deprecated_at: Option<Option<DateTime<Utc>>>,
    pub replacement_model_id: Option<Option<String>>,

    // Timestamps
    pub effective_from: Option<DateTime<Utc>>,
    pub effective_until: Option<Option<DateTime<Utc>>>,
    pub synced_at: Option<Option<DateTime<Utc>>>,
}

impl ModelPricingChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn model_id(mut self, v: impl Into<String>) -> Self {
        self.model_id = Some(v.into());
        self
    }

    pub fn display_name(mut self, v: impl Into<String>) -> Self {
        self.display_name = Some(Some(v.into()));
        self
    }

    pub fn region(mut self, v: impl Into<String>) -> Self {
        self.region = Some(v.into());
        self
    }

    pub fn currency(mut self, v: impl Into<String>) -> Self {
        self.currency = Some(v.into());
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

    pub fn cache_read_price_per_million(mut self, v: i64) -> Self {
        self.cache_read_price_per_million = Some(Some(v));
        self
    }

    pub fn cache_write_price_per_million(mut self, v: i64) -> Self {
        self.cache_write_price_per_million = Some(Some(v));
        self
    }

    pub fn context_window(mut self, v: i32) -> Self {
        self.context_window = Some(Some(v));
        self
    }

    pub fn max_output_tokens(mut self, v: i32) -> Self {
        self.max_output_tokens = Some(Some(v));
        self
    }

    pub fn supports_vision(mut self, v: bool) -> Self {
        self.supports_vision = Some(Some(v));
        self
    }

    pub fn supports_function_calling(mut self, v: bool) -> Self {
        self.supports_function_calling = Some(Some(v));
        self
    }

    pub fn supports_streaming(mut self, v: bool) -> Self {
        self.supports_streaming = Some(Some(v));
        self
    }

    pub fn source(mut self, v: PricingSource) -> Self {
        self.source = Some(v.to_string());
        self
    }

    pub fn source_url(mut self, v: impl Into<String>) -> Self {
        self.source_url = Some(Some(v.into()));
        self
    }

    pub fn source_version(mut self, v: impl Into<String>) -> Self {
        self.source_version = Some(Some(v.into()));
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn deprecated(mut self, v: bool) -> Self {
        self.deprecated = Some(v);
        self
    }

    pub fn effective_from(mut self, v: DateTime<Utc>) -> Self {
        self.effective_from = Some(v);
        self
    }

    pub fn effective_until(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.effective_until = Some(v);
        self
    }

    pub fn synced_at(mut self, v: DateTime<Utc>) -> Self {
        self.synced_at = Some(Some(v));
        self
    }
}

/// Pricing sync history record.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PricingSyncHistory {
    pub id: i64,
    pub source: String,
    pub source_url: Option<String>,
    pub region: String,

    // Sync results
    pub status: String,
    pub models_total: i32,
    pub models_added: i32,
    pub models_updated: i32,
    pub models_unchanged: i32,
    pub models_deprecated: i32,

    // Error tracking
    pub error_message: Option<String>,
    pub errors: Option<serde_json::Value>,

    // Timestamps
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<i32>,
}

/// Sync status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncStatus {
    Success,
    Partial,
    Failed,
}

impl SyncStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Partial => "partial",
            Self::Failed => "failed",
        }
    }
}

impl std::fmt::Display for SyncStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_cost() {
        let pricing = ModelPricing {
            id: "test".into(),
            provider_type: "openai".into(),
            model_id: "gpt-4o".into(),
            display_name: Some("GPT-4o".into()),
            region: "us".into(),
            currency: "USD".into(),
            input_price_per_million: 2_500_000,  // $2.50/1M
            output_price_per_million: 10_000_000, // $10.00/1M
            cache_read_price_per_million: Some(1_250_000),
            cache_write_price_per_million: None,
            context_window: Some(128000),
            max_output_tokens: Some(16384),
            supports_vision: Some(true),
            supports_function_calling: Some(true),
            supports_streaming: Some(true),
            source: "manual".into(),
            source_url: None,
            source_version: None,
            enabled: true,
            deprecated: false,
            deprecated_at: None,
            replacement_model_id: None,
            effective_from: Utc::now(),
            effective_until: None,
            synced_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        // 1000 input tokens, 500 output tokens
        // Input: 1000 * 2.5M / 1M = 2500 microcents = $0.0025
        // Output: 500 * 10M / 1M = 5000 microcents = $0.005
        // Total: 7500 microcents = $0.0075
        let cost = pricing.calculate_cost(1000, 500);
        assert_eq!(cost, 7500);
    }

    #[test]
    fn test_calculate_cost_cn() {
        let pricing = ModelPricing {
            id: "test".into(),
            provider_type: "deepseek".into(),
            model_id: "deepseek-chat".into(),
            display_name: Some("DeepSeek Chat".into()),
            region: "cn".into(),
            currency: "CNY".into(),
            input_price_per_million: 1_000_000,  // ¥1/1M
            output_price_per_million: 2_000_000, // ¥2/1M
            cache_read_price_per_million: Some(100_000),
            cache_write_price_per_million: Some(1_000_000),
            context_window: Some(64000),
            max_output_tokens: Some(8192),
            supports_vision: Some(false),
            supports_function_calling: Some(true),
            supports_streaming: Some(true),
            source: "static_file".into(),
            source_url: None,
            source_version: None,
            enabled: true,
            deprecated: false,
            deprecated_at: None,
            replacement_model_id: None,
            effective_from: Utc::now(),
            effective_until: None,
            synced_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        // 1000 input tokens, 500 output tokens
        // Input: 1000 * 1M / 1M = 1000 微分 = ¥0.001
        // Output: 500 * 2M / 1M = 1000 微分 = ¥0.001
        // Total: 2000 微分 = ¥0.002
        let cost = pricing.calculate_cost(1000, 500);
        assert_eq!(cost, 2000);
    }
}
