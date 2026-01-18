//! Quota checking handler.
//!
//! Supports both standard quota checking (API Key + Route) and
//! multi-level policy checking (Workspace > Route > ApiKey > IP).

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::quota::QuotaChecker;
use async_trait::async_trait;
use orthic_common::ErrorCode;
use orthic_telemetry::debug_;

/// Handler for quota checking (RPM before request).
///
/// When `quota.policy` is configured in RouteConfig, performs hierarchical
/// rate limiting across Workspace > Route > ApiKey > IP levels.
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

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        // Get client IP for IP-level rate limiting (optional)
        let client_ip: Option<String> = ctx.get("client_ip");

        debug_!(
            logid = %ctx.logid,
            route_id = %auth.route.id,
            has_policy = auth.parsed_config.quota.as_ref().is_some_and(|q| q.policy.is_some()),
            client_ip = ?client_ip,
            "checking quota"
        );

        // Standard quota check (API Key + Route levels)
        self.quota.check_request(auth).await.map_err(|e| {
            if e.code == ErrorCode::RATE_LIMITED || e.code == ErrorCode::QUOTA_EXCEEDED {
                OrthicError::rate_limited(e.message)
            } else {
                OrthicError::internal(e.message)
            }
        })?;

        // Multi-level policy check (Workspace > Route > ApiKey > IP)
        // Only runs if quota.policy is configured
        self.quota
            .check_request_policy(auth, client_ip.as_deref())
            .await
            .map_err(|e| {
                if e.code == ErrorCode::RATE_LIMITED || e.code == ErrorCode::QUOTA_EXCEEDED {
                    OrthicError::rate_limited(e.message)
                } else {
                    OrthicError::internal(e.message)
                }
            })?;

        debug_!(
            logid = %ctx.logid,
            route_id = %auth.route.id,
            "quota check passed"
        );

        Ok(())
    }

    async fn on_error(&self, ctx: &PipelineContext, _error: &OrthicError) {
        // Rollback quota on any error
        if let Some(auth) = ctx.auth() {
            let client_ip: Option<String> = ctx.get("client_ip");

            // Rollback standard quota
            self.quota.rollback_request(auth).await;

            // Rollback policy-based quota
            self.quota
                .rollback_request_policy(auth, client_ip.as_deref())
                .await;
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

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        if let Some(auth) = ctx.auth() {
            self.quota.rollback_request(auth).await;
        }
        Ok(())
    }

    fn required(&self) -> bool {
        false // Don't fail on rollback errors
    }
}
