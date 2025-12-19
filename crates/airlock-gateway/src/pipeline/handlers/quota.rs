//! Quota checking handler.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::quota::QuotaChecker;
use async_trait::async_trait;
use orthic_common::ErrorCode;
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

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), OrthicError> {
        let auth = ctx
            .auth
            .as_ref()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        debug_!(
            request_id = %ctx.request_id,
            endpoint_id = %auth.endpoint.id,
            "checking quota"
        );

        self.quota.check_request(auth).await.map_err(|e| {
            if e.code == ErrorCode::RATE_LIMITED || e.code == ErrorCode::QUOTA_EXCEEDED {
                OrthicError::rate_limited(e.message.clone())
            } else {
                OrthicError::internal(e.message.clone())
            }
        })?;

        debug_!(
            request_id = %ctx.request_id,
            endpoint_id = %auth.endpoint.id,
            "quota check passed"
        );

        Ok(())
    }

    async fn on_error(&self, ctx: &PipelineContext, _error: &OrthicError) {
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

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), OrthicError> {
        if let Some(auth) = &ctx.auth {
            self.quota.rollback_request(auth).await;
        }
        Ok(())
    }

    fn required(&self) -> bool {
        false // Don't fail on rollback errors
    }
}
