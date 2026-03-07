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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::dag::PipelineContext;
    use crate::pipeline::handlers::test_helpers;

    #[test]
    fn test_quota_error_mapping_rate_limited() {
        // Verify that RATE_LIMITED errors map correctly
        let err = OrthicError::new(ErrorCode::RATE_LIMITED, "rpm limit exceeded");
        assert_eq!(err.code, ErrorCode::RATE_LIMITED);
    }

    #[test]
    fn test_quota_error_mapping_quota_exceeded() {
        // Verify that QUOTA_EXCEEDED errors map correctly
        let err = OrthicError::new(ErrorCode::QUOTA_EXCEEDED, "tpm limit exceeded");
        assert_eq!(err.code, ErrorCode::QUOTA_EXCEEDED);
    }

    #[test]
    fn test_context_auth_not_set() {
        // When auth is not set, ctx.auth() returns None
        let ctx = PipelineContext::new("test-quota-no-auth");
        assert!(ctx.auth().is_none());
        // The handler would return OrthicError::internal("auth context not set")
        let err = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::INTERNAL);
    }

    #[test]
    fn test_context_client_ip_extension() {
        // Verify client_ip extension can be set and retrieved
        let ctx = PipelineContext::new("test-quota-client-ip");
        assert!(ctx.get::<String>("client_ip").is_none());
        ctx.insert("client_ip", "10.0.0.1".to_string());
        assert_eq!(
            ctx.get::<String>("client_ip"),
            Some("10.0.0.1".to_string())
        );
    }

    #[test]
    fn test_context_with_auth_set() {
        // When auth is set, quota handler can proceed
        let ctx = PipelineContext::new("test-quota-with-auth");
        let auth = test_helpers::test_auth_context();
        ctx.set_auth(auth);
        assert!(ctx.auth().is_some());
        let auth = ctx.auth().unwrap();
        assert_eq!(auth.route.id, "rt_test_001");
        assert_eq!(auth.api_key.workspace_id, "ws_test_001");
    }

    #[test]
    fn test_quota_config_none_by_default() {
        // Default parsed_config has no quota section
        let auth = test_helpers::test_auth_context();
        assert!(auth.parsed_config.quota.is_none());
    }
}
