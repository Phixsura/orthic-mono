//! Credit checking handler.

use crate::pipeline::dag::{Handler, PipelineContext, StepError};
use async_trait::async_trait;
use orthic_storage::BillingStore;
use orthic_telemetry::debug_;

/// Handler for credit balance checking (Platform mode).
pub struct CreditHandler {
    billing: BillingStore,
}

impl CreditHandler {
    pub fn new(billing: BillingStore) -> Self {
        Self { billing }
    }
}

#[async_trait]
impl Handler<PipelineContext> for CreditHandler {
    fn name(&self) -> &'static str {
        "credit"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        // Skip for BYOK mode
        if ctx.is_byok {
            debug_!(
                request_id = %ctx.request_id,
                "skipping credit check for BYOK"
            );
            return Ok(());
        }

        let auth = ctx
            .auth
            .as_ref()
            .ok_or_else(|| StepError::internal("credit", "auth context not set"))?;

        let owner_id = &auth.api_key.owner_id;

        debug_!(
            request_id = %ctx.request_id,
            owner_id = %owner_id,
            "checking credits"
        );

        // Get pricing for estimation
        let pricing = self
            .billing
            .get_pricing(&auth.provider.provider_type, &auth.endpoint.model)
            .await
            .map_err(|e| StepError::internal("credit", format!("Failed to get pricing: {}", e)))?;

        // Use estimated tokens
        let estimated_input = if ctx.estimated_input_tokens > 0 {
            ctx.estimated_input_tokens
        } else {
            1000 // Default estimate
        };
        let estimated_output = if ctx.estimated_output_tokens > 0 {
            ctx.estimated_output_tokens
        } else {
            1000 // Default estimate
        };

        let (_, _, estimated_cost) =
            self.billing
                .calculate_cost(&pricing, estimated_input, estimated_output);

        // Check balance
        let has_credits = self
            .billing
            .check_balance(owner_id, estimated_cost)
            .await
            .map_err(|e| StepError::internal("credit", format!("Balance check failed: {}", e)))?;

        if !has_credits {
            return Err(StepError::new(
                "credit",
                402,
                "insufficient_credits",
                "Insufficient credits",
            ));
        }

        debug_!(
            request_id = %ctx.request_id,
            owner_id = %owner_id,
            estimated_cost = estimated_cost,
            "credit check passed"
        );

        Ok(())
    }
}
