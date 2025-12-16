//! Quota checking handler.

use crate::pipeline::dag::{Handler, PipelineContext, StepError};
use crate::quota::{QuotaChecker, QuotaError};
use async_trait::async_trait;
use orthic_telemetry::debug_;

/// Handler for quota checking (RPM before request).
pub struct QuotaHandler {
    quota: QuotaChecker,
}

impl QuotaHandler {
    pub fn new(quota: QuotaChecker) -> Self {
        Self { quota }
    }
}

#[async_trait]
impl Handler<PipelineContext> for QuotaHandler {
    fn name(&self) -> &'static str {
        "quota"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        let auth = ctx
            .auth
            .as_ref()
            .ok_or_else(|| StepError::internal("quota", "auth context not set"))?;

        debug_!(
            request_id = %ctx.request_id,
            endpoint_id = %auth.endpoint.id,
            "checking quota"
        );

        self.quota.check_request(auth).await.map_err(|e| match e {
            QuotaError::Exceeded {
                quota_type,
                limit,
                current,
            } => StepError::rate_limited(
                "quota",
                format!("{} limit exceeded: {}/{} used", quota_type, current, limit),
            ),
            QuotaError::Redis(e) => StepError::internal("quota", format!("Redis error: {}", e)),
        })?;

        debug_!(
            request_id = %ctx.request_id,
            endpoint_id = %auth.endpoint.id,
            "quota check passed"
        );

        Ok(())
    }

    async fn on_error(&self, ctx: &PipelineContext, _error: &StepError) {
        // Rollback quota on any error
        if let Some(auth) = &ctx.auth {
            self.quota.rollback_request(auth).await;
        }
    }
}

/// Handler for quota rollback on error.
///
/// This is a separate handler that can be added to post-error phases.
pub struct QuotaRollbackHandler {
    quota: QuotaChecker,
}

impl QuotaRollbackHandler {
    pub fn new(quota: QuotaChecker) -> Self {
        Self { quota }
    }
}

#[async_trait]
impl Handler<PipelineContext> for QuotaRollbackHandler {
    fn name(&self) -> &'static str {
        "quota_rollback"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        if let Some(auth) = &ctx.auth {
            self.quota.rollback_request(auth).await;
        }
        Ok(())
    }

    fn required(&self) -> bool {
        false // Don't fail on rollback errors
    }
}
