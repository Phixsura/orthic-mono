//! Credit checking handler.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_common::ErrorCode;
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

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Skip for BYOK mode
        if ctx.is_byok() {
            debug_!(
                logid = %ctx.logid,
                "skipping credit check for BYOK"
            );
            return Ok(());
        }

        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let workspace_id = &auth.api_key.workspace_id;

        debug_!(
            logid = %ctx.logid,
            workspace_id = %workspace_id,
            "checking credits"
        );

        // Get pricing for estimation
        let pricing = self
            .billing
            .get_pricing(&auth.provider.provider_type, &auth.target.model)
            .await
            .map_err(|e| OrthicError::internal(format!("Failed to get pricing: {}", e)))?;

        // Use estimated tokens
        let estimated_input = if ctx.estimated_input_tokens() > 0 {
            ctx.estimated_input_tokens()
        } else {
            1000 // Default estimate
        };
        let estimated_output = if ctx.estimated_output_tokens() > 0 {
            ctx.estimated_output_tokens()
        } else {
            1000 // Default estimate
        };

        let (_, _, estimated_cost) =
            self.billing
                .calculate_cost(&pricing, estimated_input, estimated_output);

        // Check balance
        let has_credits = self
            .billing
            .check_balance(workspace_id, estimated_cost)
            .await
            .map_err(|e| OrthicError::internal(format!("Balance check failed: {}", e)))?;

        if !has_credits {
            return Err(OrthicError::new(
                ErrorCode::INSUFFICIENT_CREDITS,
                "Insufficient credits",
            ));
        }

        debug_!(
            logid = %ctx.logid,
            workspace_id = %workspace_id,
            estimated_cost = estimated_cost,
            "credit check passed"
        );

        Ok(())
    }
}
