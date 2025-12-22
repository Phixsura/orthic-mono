//! Quota checker that combines API Key and Endpoint quota limits.
//!
//! Both API Key and Endpoint quotas must pass (additive check).
//!
//! Supports two rate limiting algorithms:
//! - **Fixed Window** (default): Simple counter per time bucket
//! - **Token Bucket**: Smooth rate limiting with burst support

use super::bucket::{BucketConfig, TokenBucket};
use super::counter::{EntityType, QuotaCounter, QuotaLimits};
use crate::auth::AuthContext;
use orthic_common::{ErrorCode, OrthicError};
use orthic_telemetry::{debug_, warn_, metrics};

/// Quota checker that validates both API Key and Endpoint limits.
#[derive(Clone)]
pub struct QuotaChecker {
    counter: QuotaCounter,
    /// Optional token bucket for smooth RPM limiting.
    bucket: Option<TokenBucket>,
    /// Use token bucket for RPM checks.
    use_bucket: bool,
}

impl QuotaChecker {
    /// Create a new quota checker with an existing counter.
    pub fn new(counter: QuotaCounter) -> Self {
        Self {
            counter,
            bucket: None,
            use_bucket: false,
        }
    }

    /// Create quota checker with token bucket for smooth rate limiting.
    pub fn with_bucket(counter: QuotaCounter, bucket: TokenBucket) -> Self {
        Self {
            counter,
            bucket: Some(bucket),
            use_bucket: true,
        }
    }

    /// Connect to Redis and create a quota checker.
    pub async fn connect(redis_url: &str) -> Result<Self, OrthicError> {
        let counter = QuotaCounter::connect(redis_url).await?;
        Ok(Self::new(counter))
    }

    /// Connect to Redis and create a quota checker with token bucket.
    pub async fn connect_with_bucket(redis_url: &str) -> Result<Self, OrthicError> {
        let conn = super::counter::create_redis_connection(redis_url).await?;
        let counter = QuotaCounter::new(conn.clone());
        let bucket = TokenBucket::new(conn);
        Ok(Self::with_bucket(counter, bucket))
    }

    /// Check if a request is allowed based on RPM limits.
    /// Both API Key RPM and Endpoint RPM must pass.
    ///
    /// Uses token bucket algorithm if enabled, otherwise fixed window.
    pub async fn check_request(&self, ctx: &AuthContext) -> Result<(), OrthicError> {
        if self.use_bucket {
            self.check_request_bucket(ctx).await
        } else {
            self.check_request_counter(ctx).await
        }
    }

    /// Check request using fixed window counter.
    async fn check_request_counter(&self, ctx: &AuthContext) -> Result<(), OrthicError> {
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
                "api key rpm check passed (counter)"
            );
            // Record API key RPM usage metric
            metrics::update_quota_usage(&ctx.api_key.id, "rpm", current as u64, rpm_limit as u64);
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
                "endpoint rpm check passed (counter)"
            );
            // Record endpoint RPM usage metric
            metrics::update_quota_usage(&ctx.endpoint.id, "rpm", current as u64, rpm_limit as u64);
        }

        Ok(())
    }

    /// Check request using token bucket algorithm.
    async fn check_request_bucket(&self, ctx: &AuthContext) -> Result<(), OrthicError> {
        let bucket = self.bucket.as_ref().ok_or_else(|| {
            OrthicError::internal("token bucket not configured")
        })?;

        // Check API Key RPM
        if let Some(rpm_limit) = ctx.api_key.rpm_limit {
            let config = BucketConfig::from_rpm(rpm_limit);
            let result = bucket
                .acquire_rpm("key", &ctx.api_key.id, &config)
                .await?;

            if !result.allowed {
                debug_!(
                    api_key_id = %ctx.api_key.id,
                    remaining = result.remaining,
                    rpm_limit = rpm_limit,
                    "api key rpm check failed (bucket)"
                );
                // Record quota exceeded metric
                metrics::record_quota_exceeded(&ctx.api_key.id, "rpm");
                return Err(OrthicError::new(
                    ErrorCode::RATE_LIMITED,
                    format!("api key rpm limit {} exceeded", rpm_limit),
                ));
            }

            debug_!(
                api_key_id = %ctx.api_key.id,
                remaining = result.remaining,
                rpm_limit = rpm_limit,
                "api key rpm check passed (bucket)"
            );
            // Record usage metric (remaining tokens out of limit)
            let used = rpm_limit as u64 - result.remaining as u64;
            metrics::update_quota_usage(&ctx.api_key.id, "rpm", used, rpm_limit as u64);
        }

        // Check Endpoint RPM
        if let Some(rpm_limit) = ctx.endpoint.rpm_limit {
            let config = BucketConfig::from_rpm(rpm_limit);
            let result = bucket
                .acquire_rpm("ep", &ctx.endpoint.id, &config)
                .await?;

            if !result.allowed {
                debug_!(
                    endpoint_id = %ctx.endpoint.id,
                    remaining = result.remaining,
                    rpm_limit = rpm_limit,
                    "endpoint rpm check failed (bucket)"
                );
                // Record quota exceeded metric
                metrics::record_quota_exceeded(&ctx.endpoint.id, "rpm");
                return Err(OrthicError::new(
                    ErrorCode::RATE_LIMITED,
                    format!("endpoint rpm limit {} exceeded", rpm_limit),
                ));
            }

            debug_!(
                endpoint_id = %ctx.endpoint.id,
                remaining = result.remaining,
                rpm_limit = rpm_limit,
                "endpoint rpm check passed (bucket)"
            );
            // Record usage metric
            let used = rpm_limit as u64 - result.remaining as u64;
            metrics::update_quota_usage(&ctx.endpoint.id, "rpm", used, rpm_limit as u64);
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
            // Record quota exceeded metric for token limits
            if api_key_limits.tpm.is_some() {
                metrics::record_quota_exceeded(&ctx.api_key.id, "tpm");
            }
            if api_key_limits.tpd.is_some() {
                metrics::record_quota_exceeded(&ctx.api_key.id, "tpd");
            }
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
            // Record quota exceeded metric for token limits
            if endpoint_limits.tpm.is_some() {
                metrics::record_quota_exceeded(&ctx.endpoint.id, "tpm");
            }
            if endpoint_limits.tpd.is_some() {
                metrics::record_quota_exceeded(&ctx.endpoint.id, "tpd");
            }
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

    /// Get token bucket reference if enabled.
    pub fn bucket(&self) -> Option<&TokenBucket> {
        self.bucket.as_ref()
    }

    /// Check if token bucket mode is enabled.
    pub fn is_bucket_enabled(&self) -> bool {
        self.use_bucket
    }
}
