//! Quota checker that combines API Key and Route quota limits.
//!
//! Both API Key and Route quotas must pass (additive check).
//! Route-level limits are read from `parsed_config.quota` in RouteConfig's config_yaml.
//!
//! Supports two rate limiting algorithms:
//! - **Fixed Window** (default): Simple counter per time bucket
//! - **Token Bucket**: Smooth rate limiting with burst support

use super::bucket::{BucketConfig, TokenBucket};
use super::counter::{EntityType, QuotaCounter, QuotaLimits};
use crate::routing::RouteAuthContext;
use orthic_common::{ErrorCode, OrthicError};
use orthic_telemetry::{debug_, metrics, warn_};

/// Quota checker that validates both API Key and Route limits.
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
    /// Both API Key RPM and Route RPM must pass.
    ///
    /// Uses token bucket algorithm if enabled, otherwise fixed window.
    pub async fn check_request(&self, ctx: &RouteAuthContext) -> Result<(), OrthicError> {
        if self.use_bucket {
            self.check_request_bucket(ctx).await
        } else {
            self.check_request_counter(ctx).await
        }
    }

    /// Check request using fixed window counter.
    async fn check_request_counter(&self, ctx: &RouteAuthContext) -> Result<(), OrthicError> {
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
            // Record quota usage metrics
            let quota_labels = metrics::QuotaLabels {
                org_id: &ctx.api_key.organization_id,
                workspace_id: &ctx.api_key.workspace_id,
                quota_type: "rpm",
            };
            metrics::set_quota_remaining(&quota_labels, (rpm_limit as i64) - (current as i64));
            metrics::set_quota_limit(&quota_labels, rpm_limit as i64);
        }

        // Check Route RPM from parsed_config.quota
        if let Some(quota) = &ctx.parsed_config.quota {
            if let Some(rpm_limit) = quota.rpm {
                let current = self
                    .counter
                    .check_request(EntityType::Route, &ctx.route.id, Some(rpm_limit))
                    .await?;
                debug_!(
                    route_id = %ctx.route.id,
                    rpm_current = current,
                    rpm_limit = rpm_limit,
                    "route rpm check passed (counter)"
                );
                // Route quota metrics are recorded at workspace level in hooks.rs
            }
        }

        Ok(())
    }

    /// Check request using token bucket algorithm.
    async fn check_request_bucket(&self, ctx: &RouteAuthContext) -> Result<(), OrthicError> {
        let bucket = self
            .bucket
            .as_ref()
            .ok_or_else(|| OrthicError::internal("token bucket not configured"))?;

        // Check API Key RPM
        if let Some(rpm_limit) = ctx.api_key.rpm_limit {
            let config = BucketConfig::from_rpm(rpm_limit);
            let result = bucket.acquire_rpm("key", &ctx.api_key.id, &config).await?;

            let quota_labels = metrics::QuotaLabels {
                org_id: &ctx.api_key.organization_id,
                workspace_id: &ctx.api_key.workspace_id,
                quota_type: "rpm",
            };

            if !result.allowed {
                debug_!(
                    api_key_id = %ctx.api_key.id,
                    remaining = result.remaining,
                    rpm_limit = rpm_limit,
                    "api key rpm check failed (bucket)"
                );
                metrics::record_quota_exceeded(&quota_labels);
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
            metrics::set_quota_remaining(&quota_labels, result.remaining as i64);
            metrics::set_quota_limit(&quota_labels, rpm_limit as i64);
        }

        // Check Route RPM from parsed_config.quota
        if let Some(quota) = &ctx.parsed_config.quota {
            if let Some(rpm_limit) = quota.rpm {
                let config = BucketConfig::from_rpm(rpm_limit);
                let result = bucket.acquire_rpm("route", &ctx.route.id, &config).await?;

                let quota_labels = metrics::QuotaLabels {
                    org_id: &ctx.api_key.organization_id,
                    workspace_id: &ctx.api_key.workspace_id,
                    quota_type: "rpm",
                };

                if !result.allowed {
                    debug_!(
                        route_id = %ctx.route.id,
                        remaining = result.remaining,
                        rpm_limit = rpm_limit,
                        "route rpm check failed (bucket)"
                    );
                    metrics::record_quota_exceeded(&quota_labels);
                    return Err(OrthicError::new(
                        ErrorCode::RATE_LIMITED,
                        format!("route rpm limit {} exceeded", rpm_limit),
                    ));
                }

                debug_!(
                    route_id = %ctx.route.id,
                    remaining = result.remaining,
                    rpm_limit = rpm_limit,
                    "route rpm check passed (bucket)"
                );
                // Route quota metrics recorded at workspace level
            }
        }

        Ok(())
    }

    /// Record token usage after response.
    /// Both API Key and Route token limits are checked.
    pub async fn record_usage(
        &self,
        ctx: &RouteAuthContext,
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
            let quota_labels = metrics::QuotaLabels {
                org_id: &ctx.api_key.organization_id,
                workspace_id: &ctx.api_key.workspace_id,
                quota_type: "tpm",
            };
            metrics::record_quota_exceeded(&quota_labels);
            return Err(e);
        }

        // Record Route token usage from parsed_config.quota
        if let Some(quota) = &ctx.parsed_config.quota {
            let route_limits = QuotaLimits {
                rpm: None, // Already checked in check_request
                tpm: quota.tpm,
                rpd: quota.rpd,
                tpd: quota.tpd,
                tpm_monthly: None,
            };

            if let Err(e) = self
                .counter
                .record_tokens(
                    EntityType::Route,
                    &ctx.route.id,
                    total_tokens,
                    &route_limits,
                )
                .await
            {
                warn_!(
                    route_id = %ctx.route.id,
                    error = %e,
                    "route quota exceeded"
                );
                let quota_labels = metrics::QuotaLabels {
                    org_id: &ctx.api_key.organization_id,
                    workspace_id: &ctx.api_key.workspace_id,
                    quota_type: "tpm",
                };
                metrics::record_quota_exceeded(&quota_labels);
                return Err(e);
            }
        }

        debug_!(
            api_key_id = %ctx.api_key.id,
            route_id = %ctx.route.id,
            input_tokens = input_tokens,
            output_tokens = output_tokens,
            "usage recorded"
        );

        Ok(())
    }

    /// Rollback RPM counters on request failure.
    pub async fn rollback_request(&self, ctx: &RouteAuthContext) {
        // Rollback API Key RPM if it was counted
        if ctx.api_key.rpm_limit.is_some() {
            let _ = self
                .counter
                .rollback_request(EntityType::ApiKey, &ctx.api_key.id)
                .await;
        }

        // Rollback Route RPM if it was counted
        if let Some(quota) = &ctx.parsed_config.quota {
            if quota.rpm.is_some() {
                let _ = self
                    .counter
                    .rollback_request(EntityType::Route, &ctx.route.id)
                    .await;
            }
        }
    }

    /// Check if retry is allowed based on current quota usage.
    /// Returns true if both API Key and Route RPM limits allow retry.
    pub async fn retry_allowed(&self, ctx: &RouteAuthContext) -> bool {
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

        // Check Route RPM headroom from parsed_config.quota
        if let Some(quota) = &ctx.parsed_config.quota {
            if let Some(rpm_limit) = quota.rpm {
                let route_ok = self
                    .counter
                    .retry_allowed(EntityType::Route, &ctx.route.id, Some(rpm_limit))
                    .await;

                if !route_ok {
                    debug_!(
                        route_id = %ctx.route.id,
                        "retry blocked: route rpm limit reached"
                    );
                    return false;
                }
            }
        }

        true
    }
}
