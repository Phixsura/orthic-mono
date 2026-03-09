//! Pricing service for managing LLM model pricing data.
//!
//! Supports multiple data sources:
//! - Manual entry via Console API
//! - External API sync (LiteLLM, provider APIs)
//! - Static JSON files (fallback)

use chrono::{DateTime, Utc};
use orthic_common::{OrthicError, RegionConfig};
use orthic_telemetry::warn_;
use orthic_storage::models::gateway::{
    ModelPricing, ModelPricingChangeset, PricingSource, PricingSyncHistory,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use std::path::Path;

/// Generate a pricing ID.
fn gen_pricing_id() -> String {
    format!("price_{}", nanoid::nanoid!(16))
}

/// Pricing service for CRUD operations and sync.
#[derive(Clone)]
pub struct PricingService {
    pool: PgPool,
    region: RegionConfig,
}

impl PricingService {
    pub fn new(pool: PgPool, region: RegionConfig) -> Self {
        Self { pool, region }
    }

    /// Get pricing for a specific model.
    pub async fn get_pricing(
        &self,
        provider_type: &str,
        model_id: &str,
    ) -> Result<Option<ModelPricing>, OrthicError> {
        let pricing = sqlx::query_as::<_, ModelPricing>(
            r#"
            SELECT * FROM model_pricing
            WHERE provider_type = $1
              AND model_id = $2
              AND region = $3
              AND enabled = true
              AND (effective_until IS NULL OR effective_until > NOW())
            ORDER BY effective_from DESC
            LIMIT 1
            "#,
        )
        .bind(provider_type)
        .bind(model_id)
        .bind(&self.region.code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| OrthicError::database(e.to_string()))?;

        Ok(pricing)
    }

    /// List all pricing for a provider.
    pub async fn list_by_provider(
        &self,
        provider_type: &str,
    ) -> Result<Vec<ModelPricing>, OrthicError> {
        let pricing = sqlx::query_as::<_, ModelPricing>(
            r#"
            SELECT * FROM model_pricing
            WHERE provider_type = $1
              AND region = $2
              AND enabled = true
              AND (effective_until IS NULL OR effective_until > NOW())
            ORDER BY model_id
            LIMIT 5000
            "#,
        )
        .bind(provider_type)
        .bind(&self.region.code)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| OrthicError::database(e.to_string()))?;

        Ok(pricing)
    }

    /// List all active pricing.
    pub async fn list_all(&self) -> Result<Vec<ModelPricing>, OrthicError> {
        let pricing = sqlx::query_as::<_, ModelPricing>(
            r#"
            SELECT * FROM model_pricing
            WHERE region = $1
              AND enabled = true
              AND (effective_until IS NULL OR effective_until > NOW())
            ORDER BY provider_type, model_id
            LIMIT 5000
            "#,
        )
        .bind(&self.region.code)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| OrthicError::database(e.to_string()))?;

        Ok(pricing)
    }

    /// Create or update pricing entry.
    pub async fn upsert(
        &self,
        changeset: ModelPricingChangeset,
    ) -> Result<ModelPricing, OrthicError> {
        let id = gen_pricing_id();
        let now = Utc::now();

        let pricing = sqlx::query_as::<_, ModelPricing>(
            r#"
            INSERT INTO model_pricing (
                id, provider_type, model_id, display_name,
                region, currency,
                input_price_per_million, output_price_per_million,
                cache_read_price_per_million, cache_write_price_per_million,
                context_window, max_output_tokens,
                supports_vision, supports_function_calling, supports_streaming,
                source, source_url, source_version,
                enabled, deprecated,
                effective_from, synced_at,
                created_at, updated_at
            ) VALUES (
                $1, $2, $3, $4,
                $5, $6,
                $7, $8,
                $9, $10,
                $11, $12,
                $13, $14, $15,
                $16, $17, $18,
                $19, $20,
                $21, $22,
                $23, $24
            )
            ON CONFLICT (provider_type, model_id, region, effective_from)
            DO UPDATE SET
                display_name = EXCLUDED.display_name,
                input_price_per_million = EXCLUDED.input_price_per_million,
                output_price_per_million = EXCLUDED.output_price_per_million,
                cache_read_price_per_million = EXCLUDED.cache_read_price_per_million,
                cache_write_price_per_million = EXCLUDED.cache_write_price_per_million,
                context_window = EXCLUDED.context_window,
                max_output_tokens = EXCLUDED.max_output_tokens,
                supports_vision = EXCLUDED.supports_vision,
                supports_function_calling = EXCLUDED.supports_function_calling,
                supports_streaming = EXCLUDED.supports_streaming,
                source = EXCLUDED.source,
                source_url = EXCLUDED.source_url,
                source_version = EXCLUDED.source_version,
                synced_at = EXCLUDED.synced_at,
                updated_at = $24
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(
            changeset
                .provider_type
                .as_ref()
                .ok_or_else(|| OrthicError::invalid_param("provider_type required"))?,
        )
        .bind(
            changeset
                .model_id
                .as_ref()
                .ok_or_else(|| OrthicError::invalid_param("model_id required"))?,
        )
        .bind(changeset.display_name.flatten())
        .bind(changeset.region.as_ref().unwrap_or(&self.region.code))
        .bind(changeset.currency.as_ref().unwrap_or(&self.region.currency))
        .bind(
            changeset
                .input_price_per_million
                .ok_or_else(|| OrthicError::invalid_param("input_price_per_million required"))?,
        )
        .bind(
            changeset
                .output_price_per_million
                .ok_or_else(|| OrthicError::invalid_param("output_price_per_million required"))?,
        )
        .bind(changeset.cache_read_price_per_million.flatten())
        .bind(changeset.cache_write_price_per_million.flatten())
        .bind(changeset.context_window.flatten())
        .bind(changeset.max_output_tokens.flatten())
        .bind(changeset.supports_vision.flatten().unwrap_or(false))
        .bind(
            changeset
                .supports_function_calling
                .flatten()
                .unwrap_or(true),
        )
        .bind(changeset.supports_streaming.flatten().unwrap_or(true))
        .bind(changeset.source.as_deref().unwrap_or("manual"))
        .bind(changeset.source_url.flatten())
        .bind(changeset.source_version.flatten())
        .bind(changeset.enabled.unwrap_or(true))
        .bind(changeset.deprecated.unwrap_or(false))
        .bind(changeset.effective_from.unwrap_or(now))
        .bind(changeset.synced_at.flatten())
        .bind(now)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| OrthicError::database(e.to_string()))?;

        Ok(pricing)
    }

    /// Sync pricing from static JSON files.
    pub async fn sync_from_files(&self, pricing_path: &Path) -> Result<SyncResult, OrthicError> {
        let mut result = SyncResult::default();
        let started_at = Utc::now();

        // Read all JSON files in the pricing directory
        let entries = std::fs::read_dir(pricing_path).map_err(|e| {
            OrthicError::internal(format!("Failed to read pricing directory: {}", e))
        })?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }

            match self.sync_provider_file(&path).await {
                Ok(provider_result) => {
                    result.models_added += provider_result.models_added;
                    result.models_updated += provider_result.models_updated;
                    result.models_unchanged += provider_result.models_unchanged;
                    result.models_total += provider_result.models_total;
                }
                Err(e) => {
                    result.errors.push(SyncError {
                        source: path.display().to_string(),
                        error: e.to_string(),
                    });
                }
            }
        }

        result.status = if result.errors.is_empty() {
            "success".to_string()
        } else if result.models_added > 0 || result.models_updated > 0 {
            "partial".to_string()
        } else {
            "failed".to_string()
        };

        // Record sync history
        if let Err(e) = self
            .record_sync_history(&result, "static_file", None, started_at)
            .await
        {
            warn_!(error = %e, "failed to record pricing sync history");
        }

        Ok(result)
    }

    /// Sync a single provider's pricing file.
    async fn sync_provider_file(&self, path: &Path) -> Result<SyncResult, OrthicError> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| OrthicError::internal(format!("Failed to read file: {}", e)))?;

        let provider_pricing: ProviderPricingFile = serde_json::from_str(&content)
            .map_err(|e| OrthicError::internal(format!("Failed to parse JSON: {}", e)))?;

        let mut result = SyncResult::default();

        for (model_id, model_info) in provider_pricing.models {
            result.models_total += 1;

            let changeset = ModelPricingChangeset::new()
                .provider_type(&provider_pricing.provider)
                .model_id(&model_id)
                .display_name(model_info.display_name.unwrap_or_else(|| model_id.clone()))
                .region(&self.region.code)
                .currency(&self.region.currency)
                .input_price_per_million(model_info.input_price_per_million)
                .output_price_per_million(model_info.output_price_per_million)
                .source(PricingSource::StaticFile)
                .synced_at(Utc::now());

            let changeset = if let Some(v) = model_info.cache_read_price_per_million {
                changeset.cache_read_price_per_million(v)
            } else {
                changeset
            };

            let changeset = if let Some(v) = model_info.cache_write_price_per_million {
                changeset.cache_write_price_per_million(v)
            } else {
                changeset
            };

            let changeset = if let Some(v) = model_info.context_window {
                changeset.context_window(v)
            } else {
                changeset
            };

            let changeset = if let Some(v) = model_info.max_output_tokens {
                changeset.max_output_tokens(v)
            } else {
                changeset
            };

            let changeset = if let Some(v) = model_info.supports_vision {
                changeset.supports_vision(v)
            } else {
                changeset
            };

            let changeset = if let Some(v) = model_info.supports_function_calling {
                changeset.supports_function_calling(v)
            } else {
                changeset
            };

            let changeset = if let Some(v) = model_info.supports_streaming {
                changeset.supports_streaming(v)
            } else {
                changeset
            };

            // Check if pricing already exists and is the same
            if let Some(existing) = self
                .get_pricing(&provider_pricing.provider, &model_id)
                .await?
            {
                if existing.input_price_per_million == model_info.input_price_per_million
                    && existing.output_price_per_million == model_info.output_price_per_million
                {
                    result.models_unchanged += 1;
                    continue;
                }
                result.models_updated += 1;
            } else {
                result.models_added += 1;
            }

            self.upsert(changeset).await?;
        }

        Ok(result)
    }

    /// Record sync history for audit.
    async fn record_sync_history(
        &self,
        result: &SyncResult,
        source: &str,
        source_url: Option<&str>,
        started_at: DateTime<Utc>,
    ) -> Result<(), OrthicError> {
        let completed_at = Utc::now();
        let errors_json = if result.errors.is_empty() {
            None
        } else {
            Some(serde_json::to_value(&result.errors).unwrap_or_default())
        };

        sqlx::query(
            r#"
            INSERT INTO pricing_sync_history (
                source, source_url, region,
                status, models_total, models_added, models_updated,
                models_unchanged, models_deprecated,
                error_message, errors,
                started_at, completed_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
        )
        .bind(source)
        .bind(source_url)
        .bind(&self.region.code)
        .bind(&result.status)
        .bind(result.models_total)
        .bind(result.models_added)
        .bind(result.models_updated)
        .bind(result.models_unchanged)
        .bind(result.models_deprecated)
        .bind(result.errors.first().map(|e| &e.error))
        .bind(&errors_json)
        .bind(started_at)
        .bind(completed_at)
        .execute(&self.pool)
        .await
        .map_err(|e| OrthicError::database(e.to_string()))?;

        Ok(())
    }

    /// Get sync history.
    pub async fn get_sync_history(
        &self,
        limit: i32,
    ) -> Result<Vec<PricingSyncHistory>, OrthicError> {
        let history = sqlx::query_as::<_, PricingSyncHistory>(
            r#"
            SELECT * FROM pricing_sync_history
            WHERE region = $1
            ORDER BY started_at DESC
            LIMIT $2
            "#,
        )
        .bind(&self.region.code)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| OrthicError::database(e.to_string()))?;

        Ok(history)
    }
}

/// Sync result statistics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncResult {
    pub status: String,
    pub models_total: i32,
    pub models_added: i32,
    pub models_updated: i32,
    pub models_unchanged: i32,
    pub models_deprecated: i32,
    pub errors: Vec<SyncError>,
}

/// Sync error details.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncError {
    pub source: String,
    pub error: String,
}

/// Provider pricing file format (matches config/pricing/*/*.json).
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct ProviderPricingFile {
    provider: String,
    currency: String,
    #[serde(default)]
    description: Option<String>,
    models: HashMap<String, ModelPricingInfo>,
}

/// Model pricing info in file.
#[derive(Debug, Deserialize)]
struct ModelPricingInfo {
    display_name: Option<String>,
    input_price_per_million: i64,
    output_price_per_million: i64,
    cache_read_price_per_million: Option<i64>,
    cache_write_price_per_million: Option<i64>,
    context_window: Option<i32>,
    max_output_tokens: Option<i32>,
    supports_vision: Option<bool>,
    supports_function_calling: Option<bool>,
    supports_streaming: Option<bool>,
}

// ============================================================
// API DTOs
// ============================================================

/// Pricing info for API responses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingInfo {
    pub id: String,
    pub provider_type: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub region: String,
    pub currency: String,
    pub currency_symbol: String,

    // Pricing (formatted for display)
    pub input_price_per_million: i64,
    pub output_price_per_million: i64,
    pub input_price_display: String,
    pub output_price_display: String,

    // Capabilities
    pub context_window: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub supports_vision: bool,
    pub supports_function_calling: bool,
    pub supports_streaming: bool,

    // Status
    pub source: String,
    pub deprecated: bool,
    pub synced_at: Option<DateTime<Utc>>,
}

impl PricingInfo {
    pub fn from_model(pricing: ModelPricing, region: &RegionConfig) -> Self {
        Self {
            id: pricing.id,
            provider_type: pricing.provider_type,
            model_id: pricing.model_id,
            display_name: pricing.display_name,
            region: pricing.region,
            currency: pricing.currency,
            currency_symbol: region.currency_symbol.clone(),
            input_price_per_million: pricing.input_price_per_million,
            output_price_per_million: pricing.output_price_per_million,
            input_price_display: region.format_amount(pricing.input_price_per_million),
            output_price_display: region.format_amount(pricing.output_price_per_million),
            context_window: pricing.context_window,
            max_output_tokens: pricing.max_output_tokens,
            supports_vision: pricing.supports_vision.unwrap_or(false),
            supports_function_calling: pricing.supports_function_calling.unwrap_or(true),
            supports_streaming: pricing.supports_streaming.unwrap_or(true),
            source: pricing.source,
            deprecated: pricing.deprecated,
            synced_at: pricing.synced_at,
        }
    }
}

/// Create/update pricing params.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertPricingParams {
    pub provider_type: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub input_price_per_million: i64,
    pub output_price_per_million: i64,
    pub cache_read_price_per_million: Option<i64>,
    pub cache_write_price_per_million: Option<i64>,
    pub context_window: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub supports_vision: Option<bool>,
    pub supports_function_calling: Option<bool>,
    pub supports_streaming: Option<bool>,
}

impl From<UpsertPricingParams> for ModelPricingChangeset {
    fn from(params: UpsertPricingParams) -> Self {
        let mut changeset = ModelPricingChangeset::new()
            .provider_type(params.provider_type)
            .model_id(params.model_id)
            .input_price_per_million(params.input_price_per_million)
            .output_price_per_million(params.output_price_per_million)
            .source(PricingSource::Manual);

        if let Some(v) = params.display_name {
            changeset = changeset.display_name(v);
        }
        if let Some(v) = params.cache_read_price_per_million {
            changeset = changeset.cache_read_price_per_million(v);
        }
        if let Some(v) = params.cache_write_price_per_million {
            changeset = changeset.cache_write_price_per_million(v);
        }
        if let Some(v) = params.context_window {
            changeset = changeset.context_window(v);
        }
        if let Some(v) = params.max_output_tokens {
            changeset = changeset.max_output_tokens(v);
        }
        if let Some(v) = params.supports_vision {
            changeset = changeset.supports_vision(v);
        }
        if let Some(v) = params.supports_function_calling {
            changeset = changeset.supports_function_calling(v);
        }
        if let Some(v) = params.supports_streaming {
            changeset = changeset.supports_streaming(v);
        }

        changeset
    }
}
