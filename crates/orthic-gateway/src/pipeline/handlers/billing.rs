//! Billing handler for credit deduction.
//!
//! Supports:
//! - Platform mode: charge full token cost
//! - BYOK mode: charge service fee only (after free tier)
//! - Cache hit: no charge (tokens from cache)
//! - Cache tokens: reduced cost for cached input (10%), increased for cache write (125%)

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use chrono::{Datelike, NaiveDate, Utc};
use orthic_storage::{BillingStore, Store};
use orthic_telemetry::{debug_, info_, warn_};

/// BYOK free tier limit per month.
const BYOK_FREE_LIMIT: i64 = 1_000_000;

/// BYOK service fee percentage (5%).
const BYOK_FEE_PERCENT: i32 = 5;

/// Fallback date for billing calculations (first day of 2024).
/// This is used when date parsing fails, which should never happen for valid UTC timestamps.
fn fallback_billing_date() -> NaiveDate {
    // SAFETY: 2024-01-01 is a valid date, this will never panic
    NaiveDate::from_ymd_opt(2024, 1, 1).expect("2024-01-01 is a valid date")
}

/// Default fallback pricing when database has no pricing data.
/// Uses conservative estimates: $1 input / $3 output per 1M tokens.
fn default_fallback_pricing(provider_type: &str, model: &str) -> orthic_storage::models::gateway::ModelPricing {
    orthic_storage::models::gateway::ModelPricing {
        id: "default".to_string(),
        provider_type: provider_type.to_string(),
        model_id: model.to_string(),
        display_name: None,
        region: "us".to_string(),
        currency: "USD".to_string(),
        input_price_per_million: 1_000_000,  // $1 per 1M tokens
        output_price_per_million: 3_000_000, // $3 per 1M tokens
        cache_read_price_per_million: Some(100_000),  // $0.10 per 1M (10% of input)
        cache_write_price_per_million: Some(1_250_000), // $1.25 per 1M (125% of input)
        context_window: None,
        max_output_tokens: None,
        supports_vision: None,
        supports_function_calling: None,
        supports_streaming: None,
        source: "fallback".to_string(),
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
    }
}

/// Handler for processing billing after response.
pub struct BillingHandler {
    store: Store,
    billing: BillingStore,
}

impl BillingHandler {
    pub fn new(store: Store, billing: BillingStore) -> Self {
        Self { store, billing }
    }
}

#[async_trait]
impl Handler<PipelineContext> for BillingHandler {
    fn name(&self) -> &'static str {
        "billing"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Skip billing for cache hits - response served from cache, no provider cost
        if ctx.get::<bool>("cache_hit").unwrap_or(false) {
            info_!(
                logid = %ctx.logid,
                "cache hit, skipping billing"
            );
            ctx.set_cost(0, 0);
            return Ok(());
        }

        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let workspace_id = auth.api_key.workspace_id.clone();
        let input_tokens = ctx.input_tokens();
        let output_tokens = ctx.output_tokens();
        let provider_type = auth.provider.provider_type.clone();
        let model = auth.target.model.clone();
        let route_id = auth.route.id.clone();
        let is_byok = ctx.is_byok();

        // Get pricing from database with fallback to default pricing
        let pricing = match self.billing.get_pricing(&provider_type, &model).await {
            Ok(p) => p,
            Err(e) => {
                warn_!(
                    logid = %ctx.logid,
                    provider = %provider_type,
                    model = %model,
                    error = %e,
                    "database pricing not found, using default fallback"
                );
                default_fallback_pricing(&provider_type, &model)
            }
        };

        // Get cached token counts from context (set by provider response)
        let cached_input_tokens = ctx.get::<i32>("cached_input_tokens").unwrap_or(0);
        let cache_write_tokens = ctx.get::<i32>("cache_write_tokens").unwrap_or(0);

        // Calculate cost with cache token support
        let (input_cost, output_cost, cached_cost, total_cost) = self.billing.calculate_cost_with_cache(
            &pricing,
            input_tokens,
            output_tokens,
            cached_input_tokens,
            cache_write_tokens,
        );

        if is_byok {
            // BYOK mode: check free tier, calculate service fee
            let (service_fee, should_charge) = self
                .calculate_byok_fee(&workspace_id, total_cost)
                .await
                .map_err(OrthicError::internal)?;

            if should_charge && service_fee > 0 {
                self.billing
                    .charge(
                        &workspace_id,
                        service_fee,
                        &route_id,
                        Some("BYOK service fee"),
                    )
                    .await
                    .map_err(|e| {
                        warn_!(error = %e, "failed to charge BYOK service fee");
                        OrthicError::internal(format!("Charge failed: {}", e))
                    })?;
                // Note: Cost metrics recorded in hooks.rs via record_success()
            }

            ctx.set_cost(0, service_fee);
            debug_!(
                logid = %ctx.logid,
                workspace_id = %workspace_id,
                service_fee = service_fee,
                "BYOK billing processed"
            );
        } else {
            // Platform mode: charge full cost
            self.billing
                .charge(
                    &workspace_id,
                    total_cost,
                    &route_id,
                    Some(&format!(
                        "{}:{} ({}+{} tokens)",
                        model, route_id, input_tokens, output_tokens
                    )),
                )
                .await
                .map_err(|e| {
                    warn_!(error = %e, "failed to charge credits");
                    OrthicError::internal(format!("Charge failed: {}", e))
                })?;
            // Note: Cost metrics recorded in hooks.rs via record_success()

            ctx.set_cost(total_cost, 0);
            debug_!(
                logid = %ctx.logid,
                workspace_id = %workspace_id,
                input_cost = input_cost,
                output_cost = output_cost,
                cached_cost = cached_cost,
                total_cost = total_cost,
                cached_input_tokens = cached_input_tokens,
                cache_write_tokens = cache_write_tokens,
                "Platform billing processed"
            );
        }

        Ok(())
    }

    fn required(&self) -> bool {
        // Billing failure shouldn't fail the user's request (response already sent)
        false
    }
}

impl BillingHandler {
    async fn calculate_byok_fee(
        &self,
        workspace_id: &str,
        cost_basis: i64,
    ) -> Result<(i64, bool), String> {
        let now = Utc::now();
        let month = NaiveDate::from_ymd_opt(now.year(), now.month(), 1)
            .unwrap_or_else(fallback_billing_date);

        let (current_count, within_free_tier) = self
            .store
            .increment_byok_usage_atomic(workspace_id, month, BYOK_FREE_LIMIT)
            .await
            .map_err(|e| e.to_string())?;

        if within_free_tier {
            debug_!(
                workspace_id = %workspace_id,
                current_count = current_count,
                free_limit = BYOK_FREE_LIMIT,
                "within BYOK free tier"
            );
            Ok((0, false))
        } else {
            let service_fee = self
                .billing
                .calculate_service_fee(cost_basis, BYOK_FEE_PERCENT);
            debug_!(
                workspace_id = %workspace_id,
                current_count = current_count,
                cost_basis = cost_basis,
                service_fee = service_fee,
                "BYOK service fee calculated"
            );
            Ok((service_fee, true))
        }
    }
}
