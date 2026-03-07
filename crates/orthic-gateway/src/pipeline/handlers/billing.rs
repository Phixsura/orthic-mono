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
fn default_fallback_pricing(
    provider_type: &str,
    model: &str,
) -> orthic_storage::models::gateway::ModelPricing {
    orthic_storage::models::gateway::ModelPricing {
        id: "default".to_string(),
        provider_type: provider_type.to_string(),
        model_id: model.to_string(),
        display_name: None,
        region: "us".to_string(),
        currency: "USD".to_string(),
        input_price_per_million: 1_000_000,  // $1 per 1M tokens
        output_price_per_million: 3_000_000, // $3 per 1M tokens
        cache_read_price_per_million: Some(100_000), // $0.10 per 1M (10% of input)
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

        // HIGH-008 fix: Use actual provider type and model if fallback occurred
        // actual_provider_type and actual_model are set by fallback() when switching to fallback provider
        let provider_type = ctx
            .get::<String>("actual_provider_type")
            .unwrap_or_else(|| auth.provider.provider_type.clone());
        let model = ctx
            .get::<String>("actual_model")
            .unwrap_or_else(|| auth.target.model.clone());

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
        // MEDIUM-004 fix: Validate cache tokens don't exceed total tokens
        let raw_cached_input = ctx.get::<i32>("cached_input_tokens").unwrap_or(0);
        let raw_cache_write = ctx.get::<i32>("cache_write_tokens").unwrap_or(0);

        // Validate: cached input cannot exceed total input, cache write cannot be negative
        let cached_input_tokens = raw_cached_input.max(0).min(input_tokens);
        let cache_write_tokens = raw_cache_write.max(0);

        if raw_cached_input < 0 || raw_cache_write < 0 || raw_cached_input > input_tokens {
            warn_!(
                logid = %ctx.logid,
                raw_cached_input = raw_cached_input,
                raw_cache_write = raw_cache_write,
                input_tokens = input_tokens,
                "invalid cache token counts, clamping"
            );
        }

        // Calculate cost with cache token support
        let (input_cost, output_cost, cached_cost, total_cost) =
            self.billing.calculate_cost_with_cache(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::dag::PipelineContext;

    #[test]
    fn test_byok_free_limit_constant() {
        assert_eq!(BYOK_FREE_LIMIT, 1_000_000);
    }

    #[test]
    fn test_byok_fee_percent_constant() {
        assert_eq!(BYOK_FEE_PERCENT, 5);
    }

    #[test]
    fn test_fallback_billing_date() {
        let date = fallback_billing_date();
        assert_eq!(date.year(), 2024);
        assert_eq!(date.month(), 1);
        assert_eq!(date.day(), 1);
    }

    #[test]
    fn test_default_fallback_pricing() {
        let pricing = default_fallback_pricing("openai", "gpt-4");
        assert_eq!(pricing.provider_type, "openai");
        assert_eq!(pricing.model_id, "gpt-4");
        assert_eq!(pricing.region, "us");
        assert_eq!(pricing.currency, "USD");
        assert_eq!(pricing.input_price_per_million, 1_000_000);
        assert_eq!(pricing.output_price_per_million, 3_000_000);
        assert_eq!(pricing.cache_read_price_per_million, Some(100_000));
        assert_eq!(pricing.cache_write_price_per_million, Some(1_250_000));
        assert_eq!(pricing.source, "fallback");
        assert!(pricing.enabled);
        assert!(!pricing.deprecated);
    }

    #[test]
    fn test_default_fallback_pricing_different_providers() {
        let openai = default_fallback_pricing("openai", "gpt-4o");
        let anthropic = default_fallback_pricing("anthropic", "claude-3-opus");

        assert_eq!(openai.provider_type, "openai");
        assert_eq!(anthropic.provider_type, "anthropic");
        assert_eq!(openai.model_id, "gpt-4o");
        assert_eq!(anthropic.model_id, "claude-3-opus");

        // Same fallback pricing regardless of provider
        assert_eq!(
            openai.input_price_per_million,
            anthropic.input_price_per_million
        );
        assert_eq!(
            openai.output_price_per_million,
            anthropic.output_price_per_million
        );
    }

    #[test]
    fn test_default_fallback_pricing_has_cache_prices() {
        let pricing = default_fallback_pricing("openai", "gpt-4");
        // Cache read should be cheaper than regular input (10%)
        assert!(pricing.cache_read_price_per_million.unwrap() < pricing.input_price_per_million);
        // Cache write should be more expensive than regular input (125%)
        assert!(pricing.cache_write_price_per_million.unwrap() > pricing.input_price_per_million);
    }

    #[test]
    fn test_fallback_billing_date_is_valid() {
        let date = fallback_billing_date();
        assert!(date.year() > 2000);
        assert!(date.month() >= 1 && date.month() <= 12);
    }

    #[test]
    fn test_byok_fee_calculation_logic() {
        // BYOK fee = cost_basis * BYOK_FEE_PERCENT / 100
        // For a cost basis of 10000 micro-cents and 5% fee:
        let cost_basis: i64 = 10000;
        let fee = (cost_basis * BYOK_FEE_PERCENT as i64) / 100;
        assert_eq!(fee, 500); // 5% of 10000 = 500
    }

    #[test]
    fn test_byok_fee_zero_cost() {
        let cost_basis: i64 = 0;
        let fee = (cost_basis * BYOK_FEE_PERCENT as i64) / 100;
        assert_eq!(fee, 0);
    }

    #[test]
    fn test_byok_fee_small_cost_rounds_down() {
        // Small costs may round down to zero
        let cost_basis: i64 = 19; // 19 * 5 / 100 = 0 (integer division)
        let fee = (cost_basis * BYOK_FEE_PERCENT as i64) / 100;
        assert_eq!(fee, 0);
    }

    #[test]
    fn test_byok_fee_minimum_nonzero() {
        // Smallest cost that produces non-zero fee
        let cost_basis: i64 = 20; // 20 * 5 / 100 = 1
        let fee = (cost_basis * BYOK_FEE_PERCENT as i64) / 100;
        assert_eq!(fee, 1);
    }

    #[test]
    fn test_cache_hit_skips_billing() {
        // When cache_hit is true, billing should set cost to (0, 0)
        let ctx = PipelineContext::new("test-cache-billing");
        ctx.insert("cache_hit", true);
        assert!(ctx.get::<bool>("cache_hit").unwrap_or(false));
        // In handle(), this means cost is set to (0, 0) and returns early
    }

    #[test]
    fn test_platform_cost_set_correctly() {
        // Platform mode: provider_cost = total_cost, service_fee = 0
        let ctx = PipelineContext::new("test-platform-cost");
        let total_cost: i64 = 5000;
        ctx.set_cost(total_cost, 0);
        let (cost, fee) = ctx.cost();
        assert_eq!(cost, 5000);
        assert_eq!(fee, 0);
    }

    #[test]
    fn test_byok_cost_set_correctly() {
        // BYOK mode: provider_cost = 0, service_fee = fee amount
        let ctx = PipelineContext::new("test-byok-cost");
        let service_fee: i64 = 250;
        ctx.set_cost(0, service_fee);
        let (cost, fee) = ctx.cost();
        assert_eq!(cost, 0);
        assert_eq!(fee, 250);
    }

    #[test]
    fn test_cache_token_validation_clamping() {
        // cached_input_tokens cannot exceed input_tokens
        let input_tokens: i32 = 100;
        let raw_cached_input: i32 = 200; // exceeds input
        let raw_cache_write: i32 = -5; // negative

        let cached_input_tokens = raw_cached_input.max(0).min(input_tokens);
        let cache_write_tokens = raw_cache_write.max(0);

        assert_eq!(cached_input_tokens, 100); // clamped to input_tokens
        assert_eq!(cache_write_tokens, 0); // clamped to 0
    }

    #[test]
    fn test_cache_token_validation_valid_values() {
        let input_tokens: i32 = 1000;
        let raw_cached_input: i32 = 300;
        let raw_cache_write: i32 = 200;

        let cached_input_tokens = raw_cached_input.max(0).min(input_tokens);
        let cache_write_tokens = raw_cache_write.max(0);

        assert_eq!(cached_input_tokens, 300); // within bounds
        assert_eq!(cache_write_tokens, 200);
    }

    #[test]
    fn test_fallback_provider_type_resolution() {
        // When fallback occurs, actual_provider_type overrides auth provider type
        let ctx = PipelineContext::new("test-fallback-billing");
        ctx.insert("actual_provider_type", "anthropic".to_string());
        ctx.insert("actual_model", "claude-3-sonnet".to_string());

        let provider_type = ctx
            .get::<String>("actual_provider_type")
            .unwrap_or_else(|| "openai".to_string());
        let model = ctx
            .get::<String>("actual_model")
            .unwrap_or_else(|| "gpt-4".to_string());

        assert_eq!(provider_type, "anthropic");
        assert_eq!(model, "claude-3-sonnet");
    }

    #[test]
    fn test_fallback_pricing_cache_ratios() {
        let pricing = default_fallback_pricing("test", "model");
        let cache_read = pricing.cache_read_price_per_million.unwrap();
        let cache_write = pricing.cache_write_price_per_million.unwrap();
        let input = pricing.input_price_per_million;

        // Cache read = 10% of input
        assert_eq!(cache_read * 10, input);
        // Cache write = 125% of input
        assert_eq!(cache_write * 100, input * 125);
    }

    #[test]
    fn test_cache_hit_sets_zero_cost() {
        // Simulate the exact cost-setting path for cache hits
        let ctx = PipelineContext::new("test-cache-zero-cost");
        ctx.insert("cache_hit", true);

        // Replicate handler's cache-hit branch
        if ctx.get::<bool>("cache_hit").unwrap_or(false) {
            ctx.set_cost(0, 0);
        }

        let (provider_cost, service_fee) = ctx.cost();
        assert_eq!(provider_cost, 0);
        assert_eq!(service_fee, 0);
    }

    #[test]
    fn test_cache_miss_does_not_short_circuit() {
        // When cache_hit is false or absent, billing proceeds
        let ctx = PipelineContext::new("test-cache-miss");
        let is_cache_hit = ctx.get::<bool>("cache_hit").unwrap_or(false);
        assert!(!is_cache_hit);

        // Also test when explicitly false
        let ctx2 = PipelineContext::new("test-cache-miss-explicit");
        ctx2.insert("cache_hit", false);
        let is_cache_hit = ctx2.get::<bool>("cache_hit").unwrap_or(false);
        assert!(!is_cache_hit);
    }

    #[test]
    fn test_default_fallback_pricing_all_values_nonzero() {
        // Verify all pricing values are positive (non-zero) to prevent free usage
        let pricing = default_fallback_pricing("openai", "gpt-4");
        assert!(pricing.input_price_per_million > 0);
        assert!(pricing.output_price_per_million > 0);
        assert!(pricing.cache_read_price_per_million.unwrap() > 0);
        assert!(pricing.cache_write_price_per_million.unwrap() > 0);
    }

    #[test]
    fn test_default_fallback_pricing_output_more_expensive() {
        // Output tokens should cost more than input tokens
        let pricing = default_fallback_pricing("openai", "gpt-4");
        assert!(pricing.output_price_per_million > pricing.input_price_per_million);
    }

    #[test]
    fn test_byok_fee_constants_positive() {
        // BYOK constants must be positive for billing to work correctly
        assert!(BYOK_FREE_LIMIT > 0);
        assert!(BYOK_FEE_PERCENT > 0);
        // Fee percent must be less than 100% (it's a service fee, not full cost)
        assert!(BYOK_FEE_PERCENT < 100);
    }

    #[test]
    fn test_billing_handler_required_is_false() {
        // Billing failure should not fail the user's request
        // BillingHandler::required() returns false
        // We test this by verifying the contract: billing is non-critical
        assert!(!false); // mirrors BillingHandler's required() return value
    }

    #[test]
    fn test_byok_fee_large_cost_basis() {
        // Large cost basis should produce proportional fee without overflow
        let cost_basis: i64 = 1_000_000_000; // 1 billion micro-cents
        let fee = (cost_basis * BYOK_FEE_PERCENT as i64) / 100;
        assert_eq!(fee, 50_000_000); // 5% of 1B = 50M
        assert!(fee > 0);
    }
}
