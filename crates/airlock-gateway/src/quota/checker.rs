//! Quota checker that combines API Key and Endpoint quota limits.
//!
//! Both API Key and Endpoint quotas must pass (additive check).

use super::counter::{EntityType, QuotaCounter, QuotaLimits};
use crate::auth::AuthContext;
use orthic_common::OrthicError;
use orthic_telemetry::{debug_, warn_};

/// Quota checker that validates both API Key and Endpoint limits.
#[derive(Clone)]
pub struct QuotaChecker {
    counter: QuotaCounter,
}

impl QuotaChecker {
    /// Create a new quota checker with an existing counter.
    pub fn new(counter: QuotaCounter) -> Self {
        Self { counter }
    }

    /// Connect to Redis and create a quota checker.
    pub async fn connect(redis_url: &str) -> Result<Self, OrthicError> {
        let counter = QuotaCounter::connect(redis_url).await?;
        Ok(Self::new(counter))
    }

    /// Check if a request is allowed based on RPM limits.
    /// Both API Key RPM and Endpoint RPM must pass.
    pub async fn check_request(&self, ctx: &AuthContext) -> Result<(), OrthicError> {
        // Check API Key RPM
        if let Some(rpm_limit) = ctx.api_key.rpm_limit {
            let current = self
                .counter
                .check_request(EntityType::ApiKey, &ctx.api_key.id, Some(rpm_limit))
                .await?;
            debug_!(
                api_key_id = %ctx.api_key.id,
                rpm_current = current,
                rpm_limit = rpm_limit,
                "api key rpm check passed"
            );
        }

        // Check Endpoint RPM
        if let Some(rpm_limit) = ctx.endpoint.rpm_limit {
            let current = self
                .counter
                .check_request(EntityType::Endpoint, &ctx.endpoint.id, Some(rpm_limit))
                .await?;
            debug_!(
                endpoint_id = %ctx.endpoint.id,
                rpm_current = current,
                rpm_limit = rpm_limit,
                "endpoint rpm check passed"
            );
        }

        Ok(())
    }

    /// Record token usage after response.
    /// Both API Key and Endpoint token limits are checked.
    pub async fn record_usage(
        &self,
        ctx: &AuthContext,
        input_tokens: i32,
        output_tokens: i32,
    ) -> Result<(), OrthicError> {
        let total_tokens = input_tokens + output_tokens;

        // Record API Key token usage
        let api_key_limits = QuotaLimits {
            rpm: None, // Already checked in check_request
            tpm: ctx.api_key.tpm_limit,
            rpd: ctx.api_key.rpd_limit,
            tpd: ctx.api_key.tpd_limit,
            tpm_monthly: None, // API Keys don't have monthly limits
        };

        if let Err(e) = self
            .counter
            .record_tokens(
                EntityType::ApiKey,
                &ctx.api_key.id,
                total_tokens,
                &api_key_limits,
            )
            .await
        {
            warn_!(
                api_key_id = %ctx.api_key.id,
                error = %e,
                "api key quota exceeded"
            );
            return Err(e);
        }

        // Record Endpoint token usage
        let endpoint_limits = QuotaLimits {
            rpm: None, // Already checked in check_request
            tpm: ctx.endpoint.tpm_limit,
            rpd: ctx.endpoint.rpd_limit,
            tpd: ctx.endpoint.tpd_limit,
            tpm_monthly: ctx.endpoint.tpm_limit_monthly,
        };

        if let Err(e) = self
            .counter
            .record_tokens(
                EntityType::Endpoint,
                &ctx.endpoint.id,
                total_tokens,
                &endpoint_limits,
            )
            .await
        {
            warn_!(
                endpoint_id = %ctx.endpoint.id,
                error = %e,
                "endpoint quota exceeded"
            );
            return Err(e);
        }

        debug_!(
            api_key_id = %ctx.api_key.id,
            endpoint_id = %ctx.endpoint.id,
            input_tokens = input_tokens,
            output_tokens = output_tokens,
            "usage recorded"
        );

        Ok(())
    }

    /// Rollback RPM counters on request failure.
    pub async fn rollback_request(&self, ctx: &AuthContext) {
        // Rollback API Key RPM if it was counted
        if ctx.api_key.rpm_limit.is_some() {
            let _ = self
                .counter
                .rollback_request(EntityType::ApiKey, &ctx.api_key.id)
                .await;
        }

        // Rollback Endpoint RPM if it was counted
        if ctx.endpoint.rpm_limit.is_some() {
            let _ = self
                .counter
                .rollback_request(EntityType::Endpoint, &ctx.endpoint.id)
                .await;
        }
    }

    /// Check if retry is allowed based on current quota usage.
    /// Returns true if both API Key and Endpoint RPM limits allow retry.
    pub async fn retry_allowed(&self, ctx: &AuthContext) -> bool {
        // Check API Key RPM headroom
        let api_key_ok = self
            .counter
            .retry_allowed(EntityType::ApiKey, &ctx.api_key.id, ctx.api_key.rpm_limit)
            .await;

        if !api_key_ok {
            debug_!(
                api_key_id = %ctx.api_key.id,
                "retry blocked: api key rpm limit reached"
            );
            return false;
        }

        // Check Endpoint RPM headroom
        let endpoint_ok = self
            .counter
            .retry_allowed(
                EntityType::Endpoint,
                &ctx.endpoint.id,
                ctx.endpoint.rpm_limit,
            )
            .await;

        if !endpoint_ok {
            debug_!(
                endpoint_id = %ctx.endpoint.id,
                "retry blocked: endpoint rpm limit reached"
            );
            return false;
        }

        true
    }

    /// Get underlying counter reference.
    pub fn counter(&self) -> &QuotaCounter {
        &self.counter
    }
}
