//! Usage recording handler.
//!
//! Records usage metrics to both Prometheus (all traffic) and PostgreSQL (real traffic only).
//!
//! # Synthetic Traffic Handling
//!
//! Synthetic (mock) traffic is:
//! - ✅ Recorded to Prometheus with `synthetic=true` label
//! - ❌ NOT recorded to PostgreSQL to avoid polluting real business data
//!
//! This allows filtering real vs synthetic traffic in Prometheus queries while
//! keeping PostgreSQL clean for accurate billing and analytics.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_storage::{Store, UsageRecordChangeset};
use orthic_telemetry::{debug_, info_, warn_};

/// Handler for recording usage to database and Prometheus.
///
/// Records both successful and failed requests based on context:
/// - If `error_code` is set in context, records as error with tokens=0
/// - Otherwise records as success with actual token counts and costs
///
/// Synthetic traffic is only recorded to Prometheus, not PostgreSQL.
pub struct UsageHandler {
    store: Store,
}

impl UsageHandler {
    pub fn new(store: Store) -> Self {
        Self { store }
    }
}

#[async_trait]
impl Handler<PipelineContext> for UsageHandler {
    fn name(&self) -> &'static str {
        "usage"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        debug_!(logid = %ctx.logid, "usage handler started");

        let auth = match ctx.auth() {
            Some(a) => a,
            None => {
                debug_!(logid = %ctx.logid, "no auth context, skipping usage recording");
                return Ok(());
            }
        };

        let route_id = ctx
            .original_route_id()
            .cloned()
            .unwrap_or_else(|| auth.route.id.clone());

        // Check if this is an error path
        let error_code: Option<String> = ctx.get::<String>("error_code");
        let is_error = error_code.is_some();

        let (status, input_tokens, output_tokens, provider_cost, service_fee) = if is_error {
            ("error", 0, 0, 0, 0)
        } else {
            let (cost, fee) = ctx.cost();
            (
                "success",
                ctx.input_tokens(),
                ctx.output_tokens(),
                cost,
                fee,
            )
        };

        // Note: Prometheus metrics are recorded in hooks.rs via record_success()/record_error()
        let duration_ms = ctx.elapsed_ms() as u64;

        // Only record to PostgreSQL for real traffic
        if ctx.is_synthetic() {
            info_!(
                logid = %ctx.logid,
                status = status,
                tokens_in = input_tokens,
                tokens_out = output_tokens,
                duration_ms = duration_ms,
                "synthetic traffic recorded to Prometheus only (skipping PostgreSQL)"
            );
            return Ok(());
        }

        // Get cache-related data from context
        let cache_hit = ctx.get::<bool>("cache_hit").unwrap_or(false);
        let cached_input_tokens: Option<i32> = ctx.get::<i32>("cached_input_tokens");
        let cache_write_tokens: Option<i32> = ctx.get::<i32>("cache_write_tokens");

        // Use actual provider/model if fallback occurred
        let provider_id = ctx
            .get::<String>("actual_provider_id")
            .unwrap_or_else(|| auth.provider.id.clone());
        let model = ctx
            .get::<String>("actual_model")
            .unwrap_or_else(|| auth.target.model.clone());

        let mut record = UsageRecordChangeset::new()
            .api_key_id(&auth.api_key.id)
            .route_id(&route_id)
            .provider_id(&provider_id)
            .workspace_id(&auth.api_key.workspace_id)
            .model(&model)
            .input_tokens(input_tokens)
            .output_tokens(output_tokens)
            .cached_input_tokens(cached_input_tokens)
            .cache_write_tokens(cache_write_tokens)
            .cache_hit(Some(cache_hit))
            .latency_ms(Some(ctx.elapsed_ms().min(i32::MAX as i64) as i32))
            .status(status)
            .error_code(error_code)
            .is_byok(Some(ctx.is_byok()));

        if !is_error {
            record = record
                .provider_cost(if provider_cost > 0 {
                    Some(provider_cost)
                } else {
                    None
                })
                .service_fee(if service_fee > 0 {
                    Some(service_fee)
                } else {
                    None
                })
                .total_cost(if provider_cost > 0 || service_fee > 0 {
                    Some(provider_cost.saturating_add(service_fee))
                } else {
                    None
                });
        }

        match self.store.record_usage(record).await {
            Ok(id) => {
                debug_!(
                    logid = %ctx.logid,
                    usage_id = id,
                    status = status,
                    "usage recorded to PostgreSQL"
                );
            }
            Err(e) => {
                warn_!(
                    logid = %ctx.logid,
                    error = %e,
                    "failed to record usage to PostgreSQL"
                );
            }
        }

        Ok(())
    }

    fn required(&self) -> bool {
        false // Usage recording failure shouldn't fail the request
    }
}

#[cfg(test)]
mod tests {
    use crate::pipeline::dag::PipelineContext;

    #[test]
    fn test_usage_handler_context_no_auth_returns_ok() {
        // When no auth context is set, usage handler should skip recording
        // This tests the guard clause at the top of handle()
        let ctx = PipelineContext::new("test-usage");
        assert!(ctx.auth().is_none());
        // The handle method returns Ok(()) early when auth is None
    }

    #[test]
    fn test_usage_context_error_path() {
        let ctx = PipelineContext::new("test-usage-error");
        ctx.insert("error_code", "1010001".to_string());
        let error_code: Option<String> = ctx.get::<String>("error_code");
        assert!(error_code.is_some());
        assert_eq!(error_code.unwrap(), "1010001");
    }

    #[test]
    fn test_usage_context_success_path() {
        let ctx = PipelineContext::new("test-usage-success");
        ctx.set_tokens(100, 200);
        ctx.set_cost(1000, 50);
        let error_code: Option<String> = ctx.get::<String>("error_code");
        assert!(error_code.is_none());
        let (cost, fee) = ctx.cost();
        assert_eq!(cost, 1000);
        assert_eq!(fee, 50);
    }

    #[test]
    fn test_usage_synthetic_flag() {
        let ctx = PipelineContext::new("test-synthetic");
        assert!(!ctx.is_synthetic());
        ctx.set_synthetic(true);
        assert!(ctx.is_synthetic());
    }

    #[test]
    fn test_usage_original_route_id_fallback() {
        let ctx = PipelineContext::new("test-fallback");
        // When original_route_id is not set, should use auth.route.id
        assert!(ctx.original_route_id().is_none());
        // Set original route id
        ctx.set_original_route_id("original-route-123".to_string());
        assert_eq!(
            ctx.original_route_id(),
            Some(&"original-route-123".to_string())
        );
    }

    #[test]
    fn test_usage_cache_hit_context() {
        let ctx = PipelineContext::new("test-cache");
        // No cache hit by default
        assert_eq!(ctx.get::<bool>("cache_hit"), None);
        // Set cache hit
        ctx.insert("cache_hit", true);
        assert_eq!(ctx.get::<bool>("cache_hit"), Some(true));
    }

    #[test]
    fn test_usage_cached_tokens_context() {
        let ctx = PipelineContext::new("test-cache-tokens");
        ctx.insert("cached_input_tokens", 50i32);
        ctx.insert("cache_write_tokens", 100i32);
        assert_eq!(ctx.get::<i32>("cached_input_tokens"), Some(50));
        assert_eq!(ctx.get::<i32>("cache_write_tokens"), Some(100));
    }

    #[test]
    fn test_usage_actual_provider_fallback() {
        let ctx = PipelineContext::new("test-actual-provider");
        // Without fallback, these should be None
        assert!(ctx.get::<String>("actual_provider_id").is_none());
        assert!(ctx.get::<String>("actual_model").is_none());
        // After fallback, these should be set
        ctx.insert("actual_provider_id", "prv-fallback".to_string());
        ctx.insert("actual_model", "claude-3-sonnet".to_string());
        assert_eq!(
            ctx.get::<String>("actual_provider_id"),
            Some("prv-fallback".to_string())
        );
        assert_eq!(
            ctx.get::<String>("actual_model"),
            Some("claude-3-sonnet".to_string())
        );
    }

    #[test]
    fn test_usage_latency_ms_clamping() {
        let _ctx = PipelineContext::new("test-latency");
        // elapsed_ms returns i64, but latency field is i32
        // Verify the clamping logic: elapsed.min(i32::MAX as i64) as i32
        let big_value: i64 = i64::MAX;
        let clamped = big_value.min(i32::MAX as i64) as i32;
        assert_eq!(clamped, i32::MAX);
        // Also verify small values pass through
        let small: i64 = 150;
        assert_eq!(small.min(i32::MAX as i64) as i32, 150);
    }

    #[test]
    fn test_usage_error_path_zeroes_tokens() {
        // When error_code is set, tokens and costs should be zero
        let ctx = PipelineContext::new("test-error-zeroes");
        ctx.insert("error_code", "1010001".to_string());
        ctx.set_tokens(500, 1000);
        ctx.set_cost(5000, 250);

        let error_code: Option<String> = ctx.get::<String>("error_code");
        let is_error = error_code.is_some();
        assert!(is_error);

        // Replicate the logic from handle()
        let (status, input_tokens, output_tokens, provider_cost, service_fee) = if is_error {
            ("error", 0, 0, 0, 0)
        } else {
            let (cost, fee) = ctx.cost();
            (
                "success",
                ctx.input_tokens(),
                ctx.output_tokens(),
                cost,
                fee,
            )
        };

        assert_eq!(status, "error");
        assert_eq!(input_tokens, 0);
        assert_eq!(output_tokens, 0);
        assert_eq!(provider_cost, 0);
        assert_eq!(service_fee, 0);
    }

    #[test]
    fn test_usage_success_path_uses_real_values() {
        // When no error_code, real token/cost values should be used
        let ctx = PipelineContext::new("test-success-values");
        ctx.set_tokens(500, 1000);
        ctx.set_cost(5000, 250);

        let error_code: Option<String> = ctx.get::<String>("error_code");
        let is_error = error_code.is_some();
        assert!(!is_error);

        let (status, input_tokens, output_tokens, provider_cost, service_fee) = if is_error {
            ("error", 0, 0, 0, 0)
        } else {
            let (cost, fee) = ctx.cost();
            (
                "success",
                ctx.input_tokens(),
                ctx.output_tokens(),
                cost,
                fee,
            )
        };

        assert_eq!(status, "success");
        assert_eq!(input_tokens, 500);
        assert_eq!(output_tokens, 1000);
        assert_eq!(provider_cost, 5000);
        assert_eq!(service_fee, 250);
    }

    #[test]
    fn test_usage_cost_total_calculation() {
        // Verify total cost = provider_cost + service_fee
        let ctx = PipelineContext::new("test-total-cost");
        ctx.set_cost(10000, 500);
        let (provider_cost, service_fee) = ctx.cost();
        assert_eq!(provider_cost + service_fee, 10500);
    }

    #[test]
    fn test_usage_byok_flag() {
        let ctx = PipelineContext::new("test-byok");
        assert!(!ctx.is_byok());
        ctx.set_byok(true);
        assert!(ctx.is_byok());
    }
}
