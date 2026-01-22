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
        let auth = match ctx.auth() {
            Some(a) => a,
            None => return Ok(()), // No auth context, skip recording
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

        let mut record = UsageRecordChangeset::new()
            .api_key_id(&auth.api_key.id)
            .route_id(&route_id)
            .provider_id(&auth.provider.id)
            .workspace_id(&auth.api_key.workspace_id)
            .model(&auth.target.model)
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
                    Some(provider_cost + service_fee)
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
