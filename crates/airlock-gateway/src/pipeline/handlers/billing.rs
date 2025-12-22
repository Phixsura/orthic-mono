//! Billing handler for credit deduction.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use chrono::{Datelike, NaiveDate, Utc};
use orthic_storage::{BillingStore, Store};
use orthic_telemetry::{debug_, warn_, metrics};

/// BYOK free tier limit per month.
const BYOK_FREE_LIMIT: i64 = 1_000_000;

/// BYOK service fee percentage (5%).
const BYOK_FEE_PERCENT: i32 = 5;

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

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), OrthicError> {
        let auth = ctx
            .auth
            .as_ref()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let owner_id = auth.api_key.owner_id.clone();
        let input_tokens = ctx.input_tokens;
        let output_tokens = ctx.output_tokens;
        let provider_type = auth.provider.provider_type.clone();
        let model = auth.endpoint.model.clone();
        let endpoint_id = auth.endpoint.id.clone();
        let is_byok = ctx.is_byok;

        // Get pricing
        let pricing = self
            .billing
            .get_pricing(&provider_type, &model)
            .await
            .map_err(|e| OrthicError::internal(format!("Failed to get pricing: {}", e)))?;

        // Calculate cost
        let (input_cost, output_cost, total_cost) =
            self.billing
                .calculate_cost(&pricing, input_tokens, output_tokens);

        if is_byok {
            // BYOK mode: check free tier, calculate service fee
            let (service_fee, should_charge) = self
                .calculate_byok_fee(&owner_id, total_cost)
                .await
                .map_err(OrthicError::internal)?;

            if should_charge && service_fee > 0 {
                self.billing
                    .charge(
                        &owner_id,
                        service_fee,
                        &endpoint_id,
                        Some("BYOK service fee"),
                    )
                    .await
                    .map_err(|e| {
                        warn_!(error = %e, "failed to charge BYOK service fee");
                        OrthicError::internal(format!("Charge failed: {}", e))
                    })?;

                // Record credit consumption metric
                metrics::record_credit_consumed(&owner_id, service_fee as u64);
            }

            ctx.set_cost(0, service_fee);
            debug_!(
                request_id = %ctx.request_id,
                owner_id = %owner_id,
                service_fee = service_fee,
                "BYOK billing processed"
            );
        } else {
            // Platform mode: charge full cost
            self.billing
                .charge(
                    &owner_id,
                    total_cost,
                    &endpoint_id,
                    Some(&format!(
                        "{}:{} ({}+{} tokens)",
                        model, endpoint_id, input_tokens, output_tokens
                    )),
                )
                .await
                .map_err(|e| {
                    warn_!(error = %e, "failed to charge credits");
                    OrthicError::internal(format!("Charge failed: {}", e))
                })?;

            // Record credit consumption metric
            metrics::record_credit_consumed(&owner_id, total_cost as u64);

            ctx.set_cost(total_cost, 0);
            debug_!(
                request_id = %ctx.request_id,
                owner_id = %owner_id,
                input_cost = input_cost,
                output_cost = output_cost,
                total_cost = total_cost,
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
        owner_id: &str,
        cost_basis: i64,
    ) -> Result<(i64, bool), String> {
        let now = Utc::now();
        let month = NaiveDate::from_ymd_opt(now.year(), now.month(), 1)
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());

        let (current_count, within_free_tier) = self
            .store
            .increment_byok_usage_atomic(owner_id, month, BYOK_FREE_LIMIT)
            .await
            .map_err(|e| e.to_string())?;

        if within_free_tier {
            debug_!(
                owner_id = %owner_id,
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
                owner_id = %owner_id,
                current_count = current_count,
                cost_basis = cost_basis,
                service_fee = service_fee,
                "BYOK service fee calculated"
            );
            Ok((service_fee, true))
        }
    }
}
