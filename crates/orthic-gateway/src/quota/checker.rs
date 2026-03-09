//! Quota checker that combines API Key and Route quota limits.
//!
//! Both API Key and Route quotas must pass (additive check).
//! Route-level limits are read from `parsed_config.quota` in RouteConfig's config_yaml.
//!
//! Supports two rate limiting algorithms:
//! - **Fixed Window** (default): Simple counter per time bucket
//! - **Token Bucket**: Smooth rate limiting with burst support
//!
//! Multi-level Policy (when `quota.policy` is configured):
//! - Workspace > Route > ApiKey > IP
//! - All configured levels must pass (additive check)

use super::bucket::{BucketConfig, TokenBucket};
use super::counter::{EntityType, QuotaCounter, QuotaLimits};
use crate::routing::RouteAuthContext;
use orthic_common::{ErrorCode, OrthicError};
use orthic_route_protocol::QuotaLevelConfig;
use orthic_telemetry::{debug_, info_, metrics, warn_};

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
            metrics::set_quota_remaining(&quota_labels, (rpm_limit as i64) - current);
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
        let total_tokens = input_tokens.saturating_add(output_tokens);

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
    ///
    /// MEDIUM-001 fix: Logs rollback failures to aid debugging stuck counters.
    /// Counter TTL ensures eventual consistency (typically 2 minutes).
    pub async fn rollback_request(&self, ctx: &RouteAuthContext) {
        // Rollback API Key RPM if it was counted
        if ctx.api_key.rpm_limit.is_some() {
            if let Err(e) = self
                .counter
                .rollback_request(EntityType::ApiKey, &ctx.api_key.id)
                .await
            {
                warn_!(
                    api_key_id = %ctx.api_key.id,
                    error = %e,
                    "failed to rollback API key RPM quota (will expire via TTL)"
                );
            }
        }

        // Rollback Route RPM if it was counted
        if let Some(quota) = &ctx.parsed_config.quota {
            if quota.rpm.is_some() {
                if let Err(e) = self
                    .counter
                    .rollback_request(EntityType::Route, &ctx.route.id)
                    .await
                {
                    warn_!(
                        route_id = %ctx.route.id,
                        error = %e,
                        "failed to rollback route RPM quota (will expire via TTL)"
                    );
                }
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

    // =========================================================================
    // Multi-level Policy Methods
    // =========================================================================

    /// Check request against multi-level quota policy.
    ///
    /// When `quota.policy` is configured, checks all levels in priority order:
    /// 1. Workspace (if configured)
    /// 2. Route (if configured in policy)
    /// 3. API Key (if configured in policy)
    /// 4. IP Address (if configured)
    ///
    /// All configured levels must pass (additive check).
    pub async fn check_request_policy(
        &self,
        ctx: &RouteAuthContext,
        client_ip: Option<&str>,
    ) -> Result<(), OrthicError> {
        let policy = match ctx
            .parsed_config
            .quota
            .as_ref()
            .and_then(|q| q.policy.as_ref())
        {
            Some(p) => p,
            None => return Ok(()), // No policy configured, use standard check
        };

        // Check Workspace level (highest priority)
        if let Some(workspace_config) = &policy.workspace {
            self.check_level(
                EntityType::Workspace,
                &ctx.api_key.workspace_id,
                workspace_config,
                ctx,
            )
            .await?;
        }

        // Check Route level
        if let Some(route_config) = &policy.route {
            self.check_level(EntityType::Route, &ctx.route.id, route_config, ctx)
                .await?;
        }

        // Check API Key level (may override API key settings)
        if let Some(api_key_config) = &policy.api_key {
            self.check_level(EntityType::ApiKey, &ctx.api_key.id, api_key_config, ctx)
                .await?;
        }

        // Check IP Address level
        if let Some(ip_config) = &policy.ip {
            if let Some(ip) = client_ip {
                self.check_level(EntityType::IpAddress, ip, ip_config, ctx)
                    .await?;
            }
        }

        debug_!(
            route_id = %ctx.route.id,
            api_key_id = %ctx.api_key.id,
            "multi-level quota policy check passed"
        );

        Ok(())
    }

    /// Check a single level of the quota policy.
    async fn check_level(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        config: &QuotaLevelConfig,
        ctx: &RouteAuthContext,
    ) -> Result<(), OrthicError> {
        // Check RPM
        if let Some(rpm_limit) = config.rpm {
            let current = self
                .counter
                .check_request(entity_type, entity_id, Some(rpm_limit))
                .await
                .map_err(|_| {
                    let quota_labels = metrics::QuotaLabels {
                        org_id: &ctx.api_key.organization_id,
                        workspace_id: &ctx.api_key.workspace_id,
                        quota_type: "rpm",
                    };
                    metrics::record_quota_exceeded(&quota_labels);

                    info_!(
                        entity_type = ?entity_type,
                        entity_id = %entity_id,
                        limit = rpm_limit,
                        "quota policy level exceeded"
                    );

                    OrthicError::new(
                        ErrorCode::RATE_LIMITED,
                        format!(
                            "{} rpm limit {} exceeded",
                            entity_type.display_name(),
                            rpm_limit
                        ),
                    )
                })?;

            debug_!(
                entity_type = ?entity_type,
                entity_id = %entity_id,
                current = current,
                limit = rpm_limit,
                "quota policy level RPM check passed"
            );
        }

        Ok(())
    }

    /// Record token usage against multi-level quota policy.
    ///
    /// Records usage at all configured levels in the policy.
    pub async fn record_usage_policy(
        &self,
        ctx: &RouteAuthContext,
        input_tokens: i32,
        output_tokens: i32,
        client_ip: Option<&str>,
    ) -> Result<(), OrthicError> {
        let policy = match ctx
            .parsed_config
            .quota
            .as_ref()
            .and_then(|q| q.policy.as_ref())
        {
            Some(p) => p,
            None => return Ok(()), // No policy configured
        };

        let total_tokens = input_tokens.saturating_add(output_tokens);

        // Record at Workspace level
        if let Some(workspace_config) = &policy.workspace {
            self.record_level_tokens(
                EntityType::Workspace,
                &ctx.api_key.workspace_id,
                total_tokens,
                workspace_config,
            )
            .await?;
        }

        // Record at Route level
        if let Some(route_config) = &policy.route {
            self.record_level_tokens(EntityType::Route, &ctx.route.id, total_tokens, route_config)
                .await?;
        }

        // Record at API Key level
        if let Some(api_key_config) = &policy.api_key {
            self.record_level_tokens(
                EntityType::ApiKey,
                &ctx.api_key.id,
                total_tokens,
                api_key_config,
            )
            .await?;
        }

        // Record at IP level
        if let Some(ip_config) = &policy.ip {
            if let Some(ip) = client_ip {
                self.record_level_tokens(EntityType::IpAddress, ip, total_tokens, ip_config)
                    .await?;
            }
        }

        Ok(())
    }

    /// Record tokens at a specific policy level.
    async fn record_level_tokens(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        tokens: i32,
        config: &QuotaLevelConfig,
    ) -> Result<(), OrthicError> {
        let limits = QuotaLimits {
            rpm: None, // Already checked in check_level
            tpm: config.tpm,
            rpd: config.rpd,
            tpd: config.tpd,
            tpm_monthly: None,
        };

        self.counter
            .record_tokens(entity_type, entity_id, tokens, &limits)
            .await
    }

    /// Rollback RPM counters for policy levels.
    ///
    /// MEDIUM-001 fix: Logs rollback failures to aid debugging stuck counters.
    pub async fn rollback_request_policy(&self, ctx: &RouteAuthContext, client_ip: Option<&str>) {
        let policy = match ctx
            .parsed_config
            .quota
            .as_ref()
            .and_then(|q| q.policy.as_ref())
        {
            Some(p) => p,
            None => return,
        };

        // Rollback each configured level, logging failures
        if policy.workspace.as_ref().is_some_and(|c| c.rpm.is_some()) {
            if let Err(e) = self
                .counter
                .rollback_request(EntityType::Workspace, &ctx.api_key.workspace_id)
                .await
            {
                warn_!(
                    workspace_id = %ctx.api_key.workspace_id,
                    error = %e,
                    "failed to rollback workspace RPM quota"
                );
            }
        }

        if policy.route.as_ref().is_some_and(|c| c.rpm.is_some()) {
            if let Err(e) = self
                .counter
                .rollback_request(EntityType::Route, &ctx.route.id)
                .await
            {
                warn_!(
                    route_id = %ctx.route.id,
                    error = %e,
                    "failed to rollback route policy RPM quota"
                );
            }
        }

        if policy.api_key.as_ref().is_some_and(|c| c.rpm.is_some()) {
            if let Err(e) = self
                .counter
                .rollback_request(EntityType::ApiKey, &ctx.api_key.id)
                .await
            {
                warn_!(
                    api_key_id = %ctx.api_key.id,
                    error = %e,
                    "failed to rollback api_key policy RPM quota"
                );
            }
        }

        if let Some(ip) = client_ip {
            if policy.ip.as_ref().is_some_and(|c| c.rpm.is_some()) {
                if let Err(e) = self
                    .counter
                    .rollback_request(EntityType::IpAddress, ip)
                    .await
                {
                    warn_!(
                        ip = %ip,
                        error = %e,
                        "failed to rollback IP policy RPM quota"
                    );
                }
            }
        }
    }

    // =========================================================================
    // Provider Key Quota Methods
    // =========================================================================

    /// Check request against provider key rate limits.
    ///
    /// Provider keys can have their own rate limits (rpm, rpd) separate from
    /// API key and route limits.
    pub async fn check_provider_key_request(
        &self,
        key_id: &str,
        rpm_limit: Option<i32>,
        rpd_limit: Option<i32>,
    ) -> Result<(), OrthicError> {
        // Check RPM
        if let Some(rpm) = rpm_limit {
            self.counter
                .check_request(EntityType::ProviderKey, key_id, Some(rpm))
                .await
                .map_err(|e| {
                    warn_!(
                        key_id = %key_id,
                        limit = rpm,
                        "provider key rpm limit exceeded"
                    );
                    OrthicError::new(
                        ErrorCode::RATE_LIMITED,
                        format!("provider key rpm limit {} exceeded: {}", rpm, e),
                    )
                })?;

            debug_!(
                key_id = %key_id,
                rpm_limit = rpm,
                "provider key rpm check passed"
            );
        }

        // Check RPD using record_tokens with rpd limit only
        if let Some(rpd) = rpd_limit {
            let limits = QuotaLimits {
                rpm: None,
                tpm: None,
                rpd: Some(rpd),
                tpd: None,
                tpm_monthly: None,
            };
            // Record 0 tokens to just check RPD (requests per day)
            self.counter
                .record_tokens(EntityType::ProviderKey, key_id, 0, &limits)
                .await
                .map_err(|e| {
                    warn_!(
                        key_id = %key_id,
                        limit = rpd,
                        "provider key rpd limit exceeded"
                    );
                    OrthicError::new(
                        ErrorCode::RATE_LIMITED,
                        format!("provider key rpd limit {} exceeded: {}", rpd, e),
                    )
                })?;

            debug_!(
                key_id = %key_id,
                rpd_limit = rpd,
                "provider key rpd check passed"
            );
        }

        Ok(())
    }

    /// Record token usage against provider key limits.
    ///
    /// Checks TPM and TPD limits for the provider key.
    pub async fn record_provider_key_usage(
        &self,
        key_id: &str,
        tokens: i32,
        tpm_limit: Option<i32>,
        tpd_limit: Option<i64>,
    ) -> Result<(), OrthicError> {
        let limits = QuotaLimits {
            rpm: None, // Already checked in check_provider_key_request
            tpm: tpm_limit,
            rpd: None, // Already checked in check_provider_key_request
            tpd: tpd_limit,
            tpm_monthly: None,
        };

        self.counter
            .record_tokens(EntityType::ProviderKey, key_id, tokens, &limits)
            .await
            .inspect_err(|_| {
                warn_!(
                    key_id = %key_id,
                    tokens = tokens,
                    "provider key token limit exceeded"
                );
            })?;

        debug_!(
            key_id = %key_id,
            tokens = tokens,
            "provider key token usage recorded"
        );

        Ok(())
    }

    /// Rollback RPM counter for provider key on request failure.
    pub async fn rollback_provider_key_request(&self, key_id: &str) {
        if let Err(e) = self
            .counter
            .rollback_request(EntityType::ProviderKey, key_id)
            .await
        {
            warn_!(
                key_id = %key_id,
                error = %e,
                "failed to rollback provider key request counter"
            );
        }
    }

    /// Check if retry is allowed for provider key based on RPM limit.
    pub async fn provider_key_retry_allowed(&self, key_id: &str, rpm_limit: Option<i32>) -> bool {
        self.counter
            .retry_allowed(EntityType::ProviderKey, key_id, rpm_limit)
            .await
    }
}
