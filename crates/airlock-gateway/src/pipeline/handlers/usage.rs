//! Usage recording handler.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_storage::{Store, UsageRecordChangeset};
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

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let endpoint_id = ctx
            .original_endpoint_id()
            .cloned()
            .unwrap_or_else(|| auth.endpoint.id.clone());

        let (provider_cost, service_fee) = ctx.cost();

        let record = UsageRecordChangeset::new()
            .api_key_id(&auth.api_key.id)
            .endpoint_id(&endpoint_id)
            .provider_id(&auth.provider.id)
            .owner_id(&auth.api_key.owner_id)
            .model(&auth.endpoint.model)
            .input_tokens(ctx.input_tokens())
            .output_tokens(ctx.output_tokens())
            .latency_ms(Some(ctx.elapsed_ms() as i32))
            .status("success")
            .error_code(None)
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
            })
            .is_byok(Some(ctx.is_byok()));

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

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // This handler is only called on error paths
        // The error info should be in context extensions
        let error_code: String = ctx
            .get::<String>("error_code")
            .unwrap_or_else(|| "unknown_error".to_string());

        if let Some(auth) = ctx.auth() {
            let record = UsageRecordChangeset::new()
                .api_key_id(&auth.api_key.id)
                .endpoint_id(&auth.endpoint.id)
                .provider_id(&auth.provider.id)
                .owner_id(&auth.api_key.owner_id)
                .model(&auth.endpoint.model)
                .input_tokens(0)
                .output_tokens(0)
                .latency_ms(Some(ctx.elapsed_ms() as i32))
                .status("error")
                .error_code(Some(error_code.clone()))
                .is_byok(Some(ctx.is_byok()));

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
