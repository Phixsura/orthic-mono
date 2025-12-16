//! Usage recording handler.

use crate::pipeline::dag::{Handler, PipelineContext, StepError};
use async_trait::async_trait;
use orthic_storage::{NewUsageRecord, Store};
use orthic_telemetry::{debug_, warn_};

/// Handler for recording usage to database.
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

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        let auth = ctx
            .auth
            .as_ref()
            .ok_or_else(|| StepError::internal("usage", "auth context not set"))?;

        let record = NewUsageRecord {
            api_key_id: auth.api_key.id.clone(),
            endpoint_id: ctx
                .original_endpoint_id
                .clone()
                .unwrap_or_else(|| auth.endpoint.id.clone()),
            provider_id: auth.provider.id.clone(),
            owner_id: auth.api_key.owner_id.clone(),
            model: auth.endpoint.model.clone(),
            input_tokens: ctx.input_tokens,
            output_tokens: ctx.output_tokens,
            latency_ms: Some(ctx.elapsed_ms() as i32),
            status: "success".to_string(),
            error_code: None,
            provider_cost: if ctx.provider_cost > 0 {
                Some(ctx.provider_cost)
            } else {
                None
            },
            service_fee: if ctx.service_fee > 0 {
                Some(ctx.service_fee)
            } else {
                None
            },
            total_cost: if ctx.provider_cost > 0 || ctx.service_fee > 0 {
                Some(ctx.provider_cost + ctx.service_fee)
            } else {
                None
            },
            is_byok: ctx.is_byok,
        };

        match self.store.record_usage(record).await {
            Ok(id) => {
                debug_!(
                    request_id = %ctx.request_id,
                    usage_id = id,
                    "usage recorded"
                );
                Ok(())
            }
            Err(e) => {
                warn_!(
                    request_id = %ctx.request_id,
                    error = %e,
                    "failed to record usage"
                );
                // Don't fail the request for usage recording errors
                Ok(())
            }
        }
    }

    fn required(&self) -> bool {
        false // Usage recording failure shouldn't fail the request
    }
}

/// Handler for recording failed requests.
pub struct UsageErrorHandler {
    store: Store,
}

impl UsageErrorHandler {
    pub fn new(store: Store) -> Self {
        Self { store }
    }
}

#[async_trait]
impl Handler<PipelineContext> for UsageErrorHandler {
    fn name(&self) -> &'static str {
        "usage_error"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        // This handler is only called on error paths
        // The error info should be in context extensions
        let error_code = ctx
            .get::<String>("error_code")
            .map(|s| s.as_str())
            .unwrap_or("unknown_error");

        if let Some(auth) = &ctx.auth {
            let record = NewUsageRecord {
                api_key_id: auth.api_key.id.clone(),
                endpoint_id: auth.endpoint.id.clone(),
                provider_id: auth.provider.id.clone(),
                owner_id: auth.api_key.owner_id.clone(),
                model: auth.endpoint.model.clone(),
                input_tokens: 0,
                output_tokens: 0,
                latency_ms: Some(ctx.elapsed_ms() as i32),
                status: "error".to_string(),
                error_code: Some(error_code.to_string()),
                provider_cost: None,
                service_fee: None,
                total_cost: None,
                is_byok: ctx.is_byok,
            };

            if let Err(e) = self.store.record_usage(record).await {
                warn_!(
                    request_id = %ctx.request_id,
                    error = %e,
                    "failed to record error usage"
                );
            }
        }

        Ok(())
    }

    fn required(&self) -> bool {
        false
    }
}
