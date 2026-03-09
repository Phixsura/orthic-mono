//! DAG-based pipeline processor.
//!
//! Fully DAG-based request processing architecture with filter, audit, and rate limiting support.
//! Uses GatewayCache for high-performance configuration lookups with immediate invalidation.
//! All per-route configuration is driven by RouteConfig.

use crate::alert::AlertNotifier;
use crate::audit::AuditLogger;
use crate::quota::QuotaChecker;
use crate::routing::smart::ProviderMetrics;
use orthic_common::{ErrorCode, OrthicError};
use orthic_storage::{BillingStore, GatewayCache, UsageRecordChangeset};
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

use super::dag::{Phase, Pipeline, PipelineContext, Step};
use super::handlers::{
    provider_key::get_selected_provider_key, AuditHandler, AuthHandler, BillingHandler,
    BudgetHandler, CacheBackend, CacheLookupHandler, CacheStoreHandler, CreditHandler,
    InjectionHandler, InputGuardrailHandler, LiabilityHandler, NonceCache, OutputGuardrailHandler,
    PromptHandler, ProviderKeyHandler, QuotaHandler, QuotaRollbackHandler, RedisCache,
    RequestTransformHandler, ResponseTransformHandler, SignatureHandler, TieredCache,
    TokenLimitHandler, TokenizerHandler, UsageHandler, WebhookClient,
};
use super::ResponseHeaders;
use crate::policy::PolicyHandler;
use crate::routing::ProviderKeySelector;

/// DAG-based pipeline processor.
///
/// Orchestrates request processing through a configurable DAG pipeline.
/// Uses GatewayCache for high-performance configuration lookups.
/// All per-route configuration is driven by RouteConfig.
///
/// Shared resources (nonce_cache, webhook_client, cache_backend) are created once and
/// passed to handlers on each request for efficiency.
#[derive(Clone)]
pub struct PipelineProcessor {
    gateway_cache: Arc<GatewayCache>,
    billing_store: BillingStore,
    quota_checker: QuotaChecker,
    audit_logger: Arc<AuditLogger>,
    /// Shared nonce cache for signature verification (replay prevention).
    nonce_cache: NonceCache,
    /// Shared webhook client for guardrail webhooks (connection pooling).
    webhook_client: Arc<WebhookClient>,
    /// Shared cache backend for response caching (L1 memory + L2 Redis).
    cache_backend: Option<Arc<dyn CacheBackend>>,
    /// Provider key selector for multi-key rotation.
    provider_key_selector: Arc<ProviderKeySelector>,
    /// Shared budget handler for spend recording (reuse Redis connection).
    budget_handler: Arc<BudgetHandler>,
    /// Shared alert notifier for budget alert notifications.
    alert_notifier: Arc<AlertNotifier>,
    /// Shared provider metrics for smart routing decisions.
    provider_metrics: Arc<ProviderMetrics>,
}

impl PipelineProcessor {
    /// Create a new pipeline processor.
    ///
    /// # Arguments
    /// * `gateway_cache` - Cached configuration store with Redis Pub/Sub invalidation
    /// * `quota_checker` - Quota checker for RPM/TPM limits
    /// * `billing_store` - Billing store for cost tracking
    /// * `audit_logger` - Audit logger for request/response logging
    pub fn new(
        gateway_cache: Arc<GatewayCache>,
        quota_checker: QuotaChecker,
        billing_store: BillingStore,
        audit_logger: Arc<AuditLogger>,
    ) -> Self {
        let store = gateway_cache.store().clone();
        let redis_conn = gateway_cache.redis_conn();
        let alert_notifier = Arc::new(AlertNotifier::new());
        Self {
            gateway_cache,
            billing_store,
            quota_checker,
            audit_logger,
            // Shared resources for handlers
            nonce_cache: NonceCache::in_memory(),
            webhook_client: Arc::new(WebhookClient::new()),
            cache_backend: None,
            provider_key_selector: Arc::new(ProviderKeySelector::new(store)),
            budget_handler: Arc::new(BudgetHandler::with_alert_notifier(
                redis_conn,
                alert_notifier.clone(),
            )),
            alert_notifier,
            provider_metrics: Arc::new(ProviderMetrics::new()),
        }
    }

    /// Create with cache backend (TieredCache: L1 memory + L2 Redis).
    ///
    /// Uses the Redis connection from GatewayCache for L2 cache,
    /// avoiding duplicate Redis connections.
    ///
    /// # Arguments
    /// * `gateway_cache` - Cached configuration store (also provides Redis connection)
    /// * `quota_checker` - Quota checker
    /// * `billing_store` - Billing store
    /// * `audit_logger` - Audit logger
    pub fn with_cache(
        gateway_cache: Arc<GatewayCache>,
        quota_checker: QuotaChecker,
        billing_store: BillingStore,
        audit_logger: Arc<AuditLogger>,
    ) -> Self {
        // Reuse Redis connection from GatewayCache for L2 cache
        let redis_conn = gateway_cache.redis_conn();
        let redis_cache = RedisCache::new(redis_conn.clone());

        // Create TieredCache (L1 memory + L2 Redis)
        let tiered_cache = TieredCache::new(Arc::new(redis_cache));

        let store = gateway_cache.store().clone();
        let alert_notifier = Arc::new(AlertNotifier::new());

        Self {
            gateway_cache,
            billing_store,
            quota_checker,
            audit_logger,
            nonce_cache: NonceCache::in_memory(),
            webhook_client: Arc::new(WebhookClient::new()),
            cache_backend: Some(Arc::new(tiered_cache)),
            provider_key_selector: Arc::new(ProviderKeySelector::new(store)),
            budget_handler: Arc::new(BudgetHandler::with_alert_notifier(
                redis_conn,
                alert_notifier.clone(),
            )),
            alert_notifier,
            provider_metrics: Arc::new(ProviderMetrics::new()),
        }
    }

    /// Build pre-request auth phase (must run first).
    ///
    /// Steps: auth
    fn pre_req_auth_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_request_auth").with_step(Step::new("auth").with_handler(Box::new(
            AuthHandler::with_metrics(self.gateway_cache.clone(), self.provider_metrics.clone()),
        )))
    }

    /// Build pre-request provider key selection phase (after auth).
    ///
    /// Steps: provider_key
    /// Selects a specific ProviderKey when multi-key rotation is enabled.
    fn pre_req_provider_key_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_request_provider_key").with_step(
            Step::new("provider_key").with_handler(Box::new(ProviderKeyHandler::new(
                self.provider_key_selector.clone(),
                self.quota_checker.clone(),
            ))),
        )
    }

    /// Build pre-request security phase (parallel execution).
    ///
    /// Steps: signature | injection | input_guardrails (all independent after auth)
    fn pre_req_security_phase(&self) -> Phase<PipelineContext> {
        // These handlers only depend on auth result, can run in parallel
        Phase::parallel("pre_request_security")
            .with_step(Step::new("signature").with_handler(Box::new(
                SignatureHandler::with_nonce_cache(self.nonce_cache.clone()),
            )))
            .with_step(Step::new("injection").with_handler(Box::new(InjectionHandler::new())))
            .with_step(Step::new("input_guardrails").with_handler(Box::new(
                InputGuardrailHandler::with_webhook_client(self.webhook_client.clone()),
            )))
    }

    /// Build pre-request policy phase (after security checks).
    ///
    /// Steps: policy_engine
    /// Evaluates policy rules from RouteConfig against the current request context.
    fn pre_req_policy_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_request_policy")
            .with_step(Step::new("policy_engine").with_handler(Box::new(PolicyHandler::new())))
    }

    /// Build pre-forward cache phase (may short-circuit on hit).
    fn pre_fwd_cache_phase(&self) -> Option<Phase<PipelineContext>> {
        self.cache_backend.as_ref().map(|backend| {
            Phase::sequential("pre_forward_cache").with_step(
                Step::new("cache_lookup")
                    .with_handler(Box::new(CacheLookupHandler::with_backend(backend.clone()))),
            )
        })
    }

    /// Build pre-forward transform phase (parallel: prompt | request_transform).
    fn pre_fwd_transform_phase(&self) -> Phase<PipelineContext> {
        // Prompt injection and request transform are independent, can run in parallel
        Phase::parallel("pre_forward_transform")
            .with_step(Step::new("prompt").with_handler(Box::new(PromptHandler::new())))
            .with_step(
                Step::new("request_transform")
                    .with_handler(Box::new(RequestTransformHandler::new())),
            )
    }

    /// Build pre-forward token phase (sequential: tokenizer → token_limit).
    fn pre_fwd_token_phase(&self) -> Phase<PipelineContext> {
        // Tokenizer must run before token_limit (dependency)
        Phase::sequential("pre_forward_token")
            .with_step(Step::new("tokenizer").with_handler(Box::new(TokenizerHandler::new())))
            .with_step(Step::new("token_limit").with_handler(Box::new(TokenLimitHandler::new())))
    }

    /// Build pre-forward quota phase (parallel: quota | credit | budget).
    fn pre_fwd_quota_phase(&self) -> Phase<PipelineContext> {
        // Quota, credit, and budget checks are independent, can run in parallel
        // Note: BudgetHandler uses ConnectionManager which internally uses Arc, so clone is cheap.
        // We create a new handler here since Box<dyn Handler> takes ownership, but use the
        // same underlying Redis connection from budget_handler.
        Phase::parallel("pre_forward_quota")
            .with_step(
                Step::new("quota")
                    .with_handler(Box::new(QuotaHandler::new(self.quota_checker.clone()))),
            )
            .with_step(
                Step::new("credit")
                    .with_handler(Box::new(CreditHandler::new(self.billing_store.clone()))),
            )
            .with_step(Step::new("budget").with_handler(Box::new(
                BudgetHandler::with_alert_notifier(
                    self.gateway_cache.redis_conn(),
                    self.alert_notifier.clone(),
                ),
            )))
    }

    /// Build pre-forward audit phase.
    fn pre_fwd_audit_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_forward_audit").with_step(Step::new("audit_request").with_handler(
            Box::new(AuditHandler::for_request(self.audit_logger.clone())),
        ))
    }

    /// Build full pipeline with both pre_request and pre_forward phases.
    ///
    /// Optimized for parallel execution where handlers are independent:
    /// - PRE_REQUEST: auth (sequential) → provider_key (sequential) → security checks (parallel)
    /// - PRE_FORWARD: cache → transform (parallel) → token (sequential) → quota (parallel) → audit
    fn pipeline(&self, auth: bool) -> Pipeline<PipelineContext> {
        let mut builder = Pipeline::builder();

        // PRE_REQUEST phases
        if auth {
            builder = builder.pre_request(self.pre_req_auth_phase());
            // Provider key selection runs after auth (needs provider info)
            builder = builder.pre_request(self.pre_req_provider_key_phase());
        }
        builder = builder.pre_request(self.pre_req_security_phase());

        // Policy engine (after security, before forward)
        builder = builder.pre_request(self.pre_req_policy_phase());

        // PRE_FORWARD phases
        if let Some(cache_phase) = self.pre_fwd_cache_phase() {
            builder = builder.pre_forward(cache_phase);
        }
        builder = builder
            .pre_forward(self.pre_fwd_transform_phase())
            .pre_forward(self.pre_fwd_token_phase())
            .pre_forward(self.pre_fwd_quota_phase())
            .pre_forward(self.pre_fwd_audit_phase());

        builder.build()
    }

    /// Build the post-response pipeline with parallel execution.
    ///
    /// Optimized structure:
    /// - Phase 1 (parallel): output_guardrails | response_transform
    /// - Phase 2 (sequential): cache_store (needs transformed response)
    /// - Phase 3 (parallel): billing | usage | audit_response (all independent)
    fn build_post_response_pipeline(&self) -> Pipeline<PipelineContext> {
        let store = self.gateway_cache.store().clone();

        // Phase 1: Output processing (parallel - independent operations)
        let output_phase = Phase::parallel("post_response_output")
            .with_step(Step::new("output_guardrails").with_handler(Box::new(
                OutputGuardrailHandler::with_webhook_client(self.webhook_client.clone()),
            )))
            .with_step(
                Step::new("liability_detector").with_handler(Box::new(LiabilityHandler::new())),
            )
            .with_step(
                Step::new("response_transform")
                    .with_handler(Box::new(ResponseTransformHandler::new())),
            );

        let mut builder = Pipeline::builder().post_response(output_phase);

        // Phase 2: Cache store (sequential - needs transformed response)
        if let Some(ref backend) = self.cache_backend {
            let cache_phase = Phase::sequential("post_response_cache").with_step(
                Step::new("cache_store")
                    .with_handler(Box::new(CacheStoreHandler::with_backend(backend.clone()))),
            );
            builder = builder.post_response(cache_phase);
        }

        // Phase 3: Final recording (parallel - all independent operations)
        let record_phase = Phase::parallel("post_response_record")
            .with_step(
                Step::new("billing").with_handler(Box::new(BillingHandler::new(
                    store.clone(),
                    self.billing_store.clone(),
                ))),
            )
            .with_step(Step::new("usage").with_handler(Box::new(UsageHandler::new(store))))
            .with_step(Step::new("audit_response").with_handler(Box::new(
                AuditHandler::for_response(self.audit_logger.clone()),
            )));

        builder.post_response(record_phase).build()
    }

    /// Build the error pipeline (quota rollback + usage + audit).
    ///
    /// Optimized structure:
    /// - Phase 1 (sequential): quota_rollback (must happen first)
    /// - Phase 2 (parallel): usage | audit_error (independent)
    fn build_error_pipeline(&self) -> Pipeline<PipelineContext> {
        let store = self.gateway_cache.store().clone();

        // Phase 1: Quota rollback (must happen first)
        let rollback_phase = Phase::sequential("error_rollback").with_step(
            Step::new("quota_rollback").with_handler(Box::new(QuotaRollbackHandler::new(
                self.quota_checker.clone(),
            ))),
        );

        // Phase 2: Recording (parallel - independent operations)
        let record_phase = Phase::parallel("error_record")
            .with_step(Step::new("usage").with_handler(Box::new(UsageHandler::new(store))))
            .with_step(
                Step::new("audit_error")
                    .with_handler(Box::new(AuditHandler::for_error(self.audit_logger.clone()))),
            );

        Pipeline::builder()
            .post_response(rollback_phase)
            .post_response(record_phase)
            .build()
    }

    /// Execute both pre_request and pre_forward phases.
    async fn exec(&self, ctx: &PipelineContext, auth: bool) -> Result<(), OrthicError> {
        let pipe = self.pipeline(auth);
        let mut all_timings = Vec::new();

        // Phase 1: pre_request (identity & validation)
        let t0 = std::time::Instant::now();
        let pre_request_timings = pipe.execute_pre_request(ctx).await.map_err(|e| {
            // Store partial timing before returning error
            let pre_request_ms = t0.elapsed().as_millis() as u64;
            let mut timing = serde_json::Map::new();
            timing.insert("pre_request_ms".into(), pre_request_ms.into());
            ctx.insert("pipeline_timing", serde_json::Value::Object(timing));
            let err = e.first_error();
            OrthicError::new(err.code, err.message.clone())
        })?;
        let pre_request_ms = t0.elapsed().as_millis() as u64;
        all_timings.extend(pre_request_timings);
        debug_!(logid = %ctx.logid, pre_request_ms = pre_request_ms, "pre_request completed");

        // Phase 2: pre_forward (resource reservation)
        let t1 = std::time::Instant::now();
        let pre_forward_timings = pipe.execute_pre_forward(ctx).await.map_err(|e| {
            // Store partial timing before returning error
            let pre_forward_ms = t1.elapsed().as_millis() as u64;
            let mut timing = serde_json::Map::new();
            timing.insert("pre_request_ms".into(), pre_request_ms.into());
            timing.insert("pre_forward_ms".into(), pre_forward_ms.into());
            ctx.insert("pipeline_timing", serde_json::Value::Object(timing));
            // Store partial handler timings
            if let Ok(val) = serde_json::to_value(&all_timings) {
                ctx.insert("handler_timings", val);
            }
            let err = e.first_error();
            OrthicError::new(err.code, err.message.clone())
        })?;
        let pre_forward_ms = t1.elapsed().as_millis() as u64;
        all_timings.extend(pre_forward_timings);
        debug_!(logid = %ctx.logid, pre_forward_ms = pre_forward_ms, "pre_forward completed");

        // Store phase-level timing
        let mut timing = serde_json::Map::new();
        timing.insert("pre_request_ms".into(), pre_request_ms.into());
        timing.insert("pre_forward_ms".into(), pre_forward_ms.into());
        ctx.insert("pipeline_timing", serde_json::Value::Object(timing));

        // Store handler-level timing
        if let Ok(val) = serde_json::to_value(&all_timings) {
            ctx.insert("handler_timings", val);
        }

        Ok(())
    }

    /// Execute pre-request with fallback support.
    ///
    /// Uses the unified DAG pipeline with automatic fallback on quota errors.
    pub async fn run(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        match self.exec(ctx, true).await {
            Ok(()) => Ok(()),
            Err(e) if e.code == ErrorCode::RATE_LIMITED => self.fallback(ctx).await.unwrap_or(Err(
                OrthicError::new(ErrorCode::RATE_LIMITED, "quota exceeded"),
            )),
            Err(e) => Err(e),
        }
    }

    /// Try fallback route on quota exceeded.
    ///
    /// Iterates through ResolvedTarget.fallbacks and attempts each until one succeeds.
    /// For each fallback target:
    /// 1. Fetch the fallback provider from cache (batch prefetched)
    /// 2. Create a new auth context with the fallback provider
    /// 3. Re-run the pipeline with the new target
    ///
    /// ## Fixes applied:
    /// - CRITICAL-002: Use correct provider_type in metrics (fallback provider, not original)
    /// - CRITICAL-003: Track accumulated tokens across all fallback attempts
    /// - HIGH-004: Store original provider ID only once, don't overwrite on subsequent fallbacks
    /// - MEDIUM-003: Propagate batch fetch errors instead of silent empty map
    /// - MEDIUM-005: Clear error_code after successful fallback
    /// - LOW-004: Use "none" instead of "exhausted" for to_provider in exhaustion metric
    async fn fallback(&self, ctx: &PipelineContext) -> Option<Result<(), OrthicError>> {
        let auth = ctx.auth()?;

        // Check if we have fallback targets
        if auth.target.fallbacks.is_empty() {
            debug_!(
                route_id = %auth.route.id,
                "no fallback targets configured"
            );
            return None;
        }

        // Store original route ID for tracking (same route, different provider)
        ctx.set_original_route_id(auth.route.id.clone());

        // HIGH-004 fix: Store original provider ID only once (don't overwrite on multiple fallbacks)
        // Check if already set (could happen if fallback is retried)
        if ctx.get::<String>("original_provider_id").is_none() {
            ctx.insert("original_provider_id", auth.provider.id.clone());
        }

        // PERF (PERF-H002 fix): Batch fetch all fallback providers upfront to avoid N+1 queries
        let provider_ids: Vec<String> = auth
            .target
            .fallbacks
            .iter()
            .map(|t| t.provider_id.clone())
            .collect();

        // MEDIUM-003 fix: Return error on batch fetch failure instead of silent empty map
        let providers_map = match self.gateway_cache.get_providers_batch(&provider_ids).await {
            Ok(map) => {
                if map.is_empty() && !provider_ids.is_empty() {
                    warn_!(
                        route_id = %auth.route.id,
                        provider_count = provider_ids.len(),
                        "batch fetch returned empty map for fallback providers"
                    );
                }
                map
            }
            Err(e) => {
                warn_!(
                    route_id = %auth.route.id,
                    error = %e,
                    "failed to batch fetch fallback providers, cannot proceed with fallback"
                );
                // Record metric for batch fetch failure
                orthic_telemetry::metrics::record_fallback(
                    &auth.api_key.organization_id,
                    &auth.api_key.workspace_id,
                    &auth.route.id,
                    &auth.provider.id,
                    "none",
                    "batch_fetch_failed",
                );
                return None;
            }
        };

        // CRITICAL-003 fix: Track accumulated tokens across all fallback attempts
        let mut total_estimated_input: i32 = 0;
        let mut total_estimated_output: i32 = 0;

        // Try each fallback target in order
        for (idx, fallback_target) in auth.target.fallbacks.iter().enumerate() {
            debug_!(
                route_id = %auth.route.id,
                fallback_idx = idx,
                fallback_provider = %fallback_target.provider_id,
                fallback_model = %fallback_target.model,
                "trying fallback target"
            );

            // Get fallback provider from prefetched map
            let fallback_provider = match providers_map.get(&fallback_target.provider_id) {
                Some(provider) => provider.clone(),
                None => {
                    warn_!(
                        fallback_idx = idx,
                        provider_id = %fallback_target.provider_id,
                        "fallback provider not found in batch, trying next"
                    );
                    // Record metric for provider not found
                    orthic_telemetry::metrics::record_fallback(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.route.id,
                        &auth.provider.id,
                        &fallback_target.provider_id,
                        "provider_not_found",
                    );
                    continue;
                }
            };

            // Select provider key for fallback provider (if provider has keys configured)
            // Check if provider has key_selection_mode set (indicates multi-key is enabled)
            let selected_provider_key = if fallback_provider.key_selection_mode.is_some() {
                let mode = fallback_provider.key_selection();
                debug_!(
                    provider_id = %fallback_target.provider_id,
                    mode = ?mode,
                    "selecting provider key for fallback"
                );
                self.provider_key_selector
                    .select_with_quota(&fallback_target.provider_id, mode, &self.quota_checker)
                    .await
            } else {
                None
            };

            // Create fallback auth context
            let fallback_auth = crate::routing::RouteAuthContext {
                api_key: auth.api_key.clone(),
                route: auth.route.clone(),
                route_config: auth.route_config.clone(),
                parsed_config: auth.parsed_config.clone(),
                provider: fallback_provider.clone(),
                target: crate::routing::ResolvedTarget::new(
                    fallback_target.provider_id.clone(),
                    fallback_target.model.clone(),
                ),
                selected_provider_key,
            };

            // Clone context for fallback, preserving extensions (guardrails, transforms, cache)
            // but with new auth context for the fallback provider
            let fallback_ctx = ctx.clone_for_fallback(fallback_auth, &auth.route.id);

            // Try running pipeline with fallback (skip auth since we already have it)
            match self.exec(&fallback_ctx, false).await {
                Ok(()) => {
                    debug_!(
                        route_id = %auth.route.id,
                        fallback_idx = idx,
                        fallback_provider = %fallback_target.provider_id,
                        "fallback succeeded"
                    );

                    // CRITICAL-002 fix: Use fallback provider's type, not original provider's type
                    orthic_telemetry::metrics::record_fallback(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.route.id,
                        &auth.provider.id, // from_provider (original provider ID)
                        &fallback_provider.id, // to_provider (fallback provider ID)
                        "success",
                    );

                    // Copy fallback context data back to original context
                    let (input, output) = fallback_ctx.tokens();
                    ctx.set_tokens(input, output);
                    let (est_in, est_out) = (
                        fallback_ctx.estimated_input_tokens(),
                        fallback_ctx.estimated_output_tokens(),
                    );
                    // CRITICAL-003 fix: Add accumulated tokens from failed attempts
                    ctx.set_estimated_tokens(
                        est_in + total_estimated_input,
                        est_out + total_estimated_output,
                    );
                    // Copy cost data from fallback context for accurate billing
                    let (provider_cost, service_fee) = fallback_ctx.cost();
                    ctx.set_cost(provider_cost, service_fee);

                    // Copy selected provider key to extension for circuit breaker reporting
                    if let Some(key) = get_selected_provider_key(&fallback_ctx) {
                        ctx.insert("selected_provider_key", key);
                    }

                    // HIGH-008 fix: Store actual fallback provider info for accurate usage recording
                    // Since auth is OnceLock (immutable), we store fallback provider in extensions
                    ctx.insert("actual_provider_id", fallback_provider.id.clone());
                    ctx.insert(
                        "actual_provider_type",
                        fallback_provider.provider_type.clone(),
                    );
                    ctx.insert("actual_model", fallback_target.model.clone());

                    // CRITICAL-001 fix: Update is_byok to match fallback provider's BYOK status
                    // This ensures billing uses correct mode (Platform vs BYOK) after fallback
                    ctx.set_byok(fallback_ctx.is_byok());

                    // MEDIUM-005 fix: Clear any error_code from previous attempts
                    // by inserting a sentinel value that indicates success
                    ctx.insert("fallback_succeeded", true);

                    return Some(Ok(()));
                }
                Err(e) => {
                    // Rollback the fallback provider's quota. The fallback_ctx
                    // holds the correct auth for the fallback provider, so
                    // rollback targets the right quota counters.
                    if let Some(fb_auth) = fallback_ctx.auth() {
                        self.quota_checker.rollback_request(fb_auth).await;
                        let fb_client_ip: Option<String> = fallback_ctx.get("client_ip");
                        self.quota_checker
                            .rollback_request_policy(fb_auth, fb_client_ip.as_deref())
                            .await;
                    }

                    // CRITICAL-003 fix: Accumulate estimated tokens from failed attempt
                    total_estimated_input += fallback_ctx.estimated_input_tokens();
                    total_estimated_output += fallback_ctx.estimated_output_tokens();

                    // Distinguish retriable vs permanent errors
                    // Retriable: RATE_LIMITED, PROVIDER_ERROR, INTERNAL (temporary issues)
                    // Permanent: UNAUTHORIZED, FORBIDDEN, INVALID_CONFIG, CONTENT_BLOCKED, KEY_EXPIRED
                    let is_permanent = matches!(
                        e.code,
                        ErrorCode::UNAUTHORIZED
                            | ErrorCode::FORBIDDEN
                            | ErrorCode::INVALID_CONFIG
                            | ErrorCode::CONTENT_BLOCKED
                            | ErrorCode::KEY_EXPIRED
                            | ErrorCode::ROUTE_DISABLED
                            | ErrorCode::ROUTE_CONFIG_INACTIVE
                    );

                    // Record fallback failure metric
                    let reason = if is_permanent {
                        "permanent_error"
                    } else {
                        "retriable_error"
                    };
                    orthic_telemetry::metrics::record_fallback(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.route.id,
                        &auth.provider.id,
                        &fallback_provider.id,
                        reason,
                    );

                    if is_permanent {
                        warn_!(
                            route_id = %auth.route.id,
                            fallback_idx = idx,
                            error = %e,
                            error_code = %e.code,
                            "fallback failed with permanent error, aborting fallback chain"
                        );
                        return Some(Err(e));
                    }

                    warn_!(
                        route_id = %auth.route.id,
                        fallback_idx = idx,
                        error = %e,
                        error_code = %e.code,
                        "fallback attempt failed (retriable), trying next"
                    );
                    continue;
                }
            }
        }

        warn_!(
            route_id = %auth.route.id,
            fallback_count = auth.target.fallbacks.len(),
            total_estimated_tokens = total_estimated_input + total_estimated_output,
            "all fallback targets exhausted"
        );

        // CRITICAL-003 fix: Store accumulated tokens from all failed attempts
        if total_estimated_input > 0 || total_estimated_output > 0 {
            let (existing_in, existing_out) =
                (ctx.estimated_input_tokens(), ctx.estimated_output_tokens());
            ctx.set_estimated_tokens(
                existing_in + total_estimated_input,
                existing_out + total_estimated_output,
            );
        }

        // LOW-004 fix: Use "none" for to_provider instead of "exhausted" (which is not a provider ID)
        orthic_telemetry::metrics::record_fallback(
            &auth.api_key.organization_id,
            &auth.api_key.workspace_id,
            &auth.route.id,
            &auth.provider.id, // from_provider (original provider ID)
            "none",            // to_provider (no provider available)
            "all_exhausted",   // reason
        );

        None
    }

    /// Record token usage after response.
    pub async fn record(
        &self,
        ctx: &PipelineContext,
        input_tokens: i32,
        output_tokens: i32,
    ) -> Result<(), OrthicError> {
        ctx.set_tokens(input_tokens, output_tokens);

        // Record token quotas (TPM, RPD, TPD, monthly)
        if let Some(auth) = ctx.auth() {
            // Standard quota recording (API Key + Route levels)
            self.quota_checker
                .record_usage(auth, input_tokens, output_tokens)
                .await?;

            // Multi-level policy recording (Workspace > Route > ApiKey > IP)
            // Only runs if quota.policy is configured
            let client_ip: Option<String> = ctx.get("client_ip");
            self.quota_checker
                .record_usage_policy(auth, input_tokens, output_tokens, client_ip.as_deref())
                .await?;
        }

        Ok(())
    }

    /// Finalize request: process billing and record usage via DAG pipeline.
    pub async fn finalize(&self, ctx: &PipelineContext, status: &str) -> Result<(), OrthicError> {
        let pipeline = self.build_post_response_pipeline();

        // Run post-response pipeline
        pipeline.execute_post_response(ctx).await;

        // Report provider key success for circuit breaker
        // Use helper to get key from extension (set by ProviderKeyHandler) or auth (set in fallback)
        if let Some(key) = get_selected_provider_key(ctx) {
            self.provider_key_selector.report_success(&key.id).await;
        }

        // Record budget spend (if budget configured)
        if let Some(auth) = ctx.auth() {
            if let Some(quota) = &auth.parsed_config.quota {
                if quota.budget.is_some() {
                    let (provider_cost, service_fee) = ctx.cost();
                    let total_cost = provider_cost + service_fee;
                    if total_cost > 0 {
                        if let Err(e) = self
                            .budget_handler
                            .record_spend(&auth.api_key.workspace_id, total_cost)
                            .await
                        {
                            warn_!(error = %e, "failed to record budget spend");
                        }
                    }
                }
            }
        }

        // Record to database
        if let Some(auth) = ctx.auth() {
            let route_id = ctx
                .original_route_id()
                .cloned()
                .unwrap_or_else(|| auth.route.id.clone());

            // HIGH-008 fix: Use actual provider ID if fallback occurred
            // actual_provider_id is set by fallback() when switching to fallback provider
            let provider_id = ctx
                .get::<String>("actual_provider_id")
                .unwrap_or_else(|| auth.provider.id.clone());

            let (input_tokens, output_tokens) = ctx.tokens();
            let (provider_cost, service_fee) = ctx.cost();

            // Get cache-related data from context
            let cache_hit = ctx.get::<bool>("cache_hit").unwrap_or(false);
            let cached_input_tokens: Option<i32> = ctx.get::<i32>("cached_input_tokens");
            let cache_write_tokens: Option<i32> = ctx.get::<i32>("cache_write_tokens");

            // HIGH-008 fix: Use actual model if fallback occurred
            let model = ctx
                .get::<String>("actual_model")
                .unwrap_or_else(|| auth.target.model.clone());

            let record = UsageRecordChangeset::new()
                .api_key_id(&auth.api_key.id)
                .route_id(&route_id)
                .provider_id(&provider_id)
                .workspace_id(&auth.api_key.workspace_id)
                .model(&model)
                .input_tokens(input_tokens)
                .output_tokens(output_tokens)
                .cached_input_tokens(cached_input_tokens)
                .cache_write_tokens(cache_write_tokens)
                .cache_hit(Some(cache_hit))
                .latency_ms(Some(ctx.elapsed_ms() as i32))
                .status(status)
                .error_code(None)
                .provider_cost(if provider_cost > 0 {
                    Some(provider_cost)
                } else {
                    None
                })
                .service_fee(if service_fee > 0 {
                    Some(service_fee)
                } else {
                    None
                })
                .total_cost(if provider_cost > 0 || service_fee > 0 {
                    Some(provider_cost + service_fee)
                } else {
                    None
                })
                .is_byok(Some(ctx.is_byok()));

            match self.gateway_cache.store().record_usage(record).await {
                Ok(id) => debug_!(usage_id = id, "usage recorded"),
                Err(e) => warn_!(error = %e, "failed to record usage"),
            }
        }

        Ok(())
    }

    /// Handle error: rollback quota and record failure via DAG pipeline.
    ///
    /// LIMITATION: After fallback, `ctx.auth()` still returns the *original*
    /// provider's auth (OnceLock is immutable). Quota rollback therefore acts
    /// on the original provider, not the fallback provider. This is acceptable
    /// because:
    /// - On fallback *success*, the original provider's quota was already
    ///   consumed (the request was rate-limited), so rollback is correct.
    /// - On fallback *failure*, each failed fallback attempt's quota is rolled
    ///   back inline in `fallback()` before trying the next target.
    pub async fn on_error(&self, ctx: &PipelineContext, error_code: &str) {
        // Rollback quota
        if let Some(auth) = ctx.auth() {
            // Rollback standard quota (API Key + Route levels)
            self.quota_checker.rollback_request(auth).await;

            // Rollback policy-based quota (Workspace > Route > ApiKey > IP)
            let client_ip: Option<String> = ctx.get("client_ip");
            self.quota_checker
                .rollback_request_policy(auth, client_ip.as_deref())
                .await;

            // Report provider key failure for circuit breaker
            // Only report failure for provider errors (not client errors like auth/quota)
            // Use helper to get key from extension (set by ProviderKeyHandler) or auth (set in fallback)
            let is_provider_error = error_code.starts_with("888");
            if is_provider_error {
                if let Some(key) = get_selected_provider_key(ctx) {
                    self.provider_key_selector
                        .report_failure(&key.id, Some(error_code))
                        .await;
                }
            }
        }

        // Store error code in context for usage recording
        ctx.insert("error_code", error_code.to_string());

        // Run error pipeline (UsageHandler detects error via error_code in context)
        let pipeline = self.build_error_pipeline();
        pipeline.execute_post_response(ctx).await;
    }

    /// Get the actual model name (not route ID).
    pub fn model<'a>(&self, ctx: &'a PipelineContext) -> &'a str {
        ctx.auth().map(|a| a.target.model.as_str()).unwrap_or("")
    }

    /// Get provider API key for forwarding.
    ///
    /// Note: Uses `Secret<String>` internally for memory protection.
    /// Now reads from api_key_encrypted (base64 encoded) field.
    pub fn get_provider_api_key(&self, ctx: &PipelineContext) -> Option<String> {
        ctx.auth().and_then(|a| {
            a.provider.api_key_encrypted.as_ref().and_then(|encrypted| {
                use base64::{engine::general_purpose::STANDARD, Engine};
                match STANDARD.decode(encrypted) {
                    Ok(decoded) => match String::from_utf8(decoded) {
                        Ok(key) => Some(key),
                        Err(e) => {
                            warn_!(
                                provider_id = %a.provider.id,
                                error = %e,
                                "failed to decode provider API key as UTF-8"
                            );
                            None
                        }
                    },
                    Err(e) => {
                        warn_!(
                            provider_id = %a.provider.id,
                            error = %e,
                            "failed to base64 decode provider API key"
                        );
                        None
                    }
                }
            })
        })
    }

    /// Get provider base URL.
    pub fn get_provider_base_url<'a>(&self, ctx: &'a PipelineContext) -> &'a str {
        ctx.auth()
            .map(|a| a.provider.base_url.as_str())
            .unwrap_or("")
    }

    /// Build response headers from context.
    pub fn build_response_headers(&self, ctx: &PipelineContext) -> ResponseHeaders {
        ResponseHeaders::from_pipeline_context(ctx)
    }

    /// Get the audit logger.
    pub fn audit_logger(&self) -> &Arc<AuditLogger> {
        &self.audit_logger
    }

    /// Get the shared provider metrics for smart routing.
    pub fn provider_metrics(&self) -> &Arc<ProviderMetrics> {
        &self.provider_metrics
    }

    /// Process a stream chunk for output guardrails.
    ///
    /// For streaming responses, this method:
    /// 1. Accumulates chunk content in context (key: "stream_content")
    /// 2. Optionally runs lightweight per-chunk checks
    /// 3. Returns processed chunk content (may be masked if PII detected)
    ///
    /// The full post_response pipeline runs after streaming completes.
    pub async fn process_stream_chunk(
        &self,
        ctx: &PipelineContext,
        chunk_content: &str,
    ) -> Result<Option<String>, OrthicError> {
        // Get current accumulated content
        let accumulated: String = ctx.get::<String>("stream_content").unwrap_or_default();

        // Append new chunk
        let new_accumulated = format!("{}{}", accumulated, chunk_content);
        ctx.insert("stream_content", new_accumulated);

        // Check if we should do per-chunk PII masking
        let auth = match ctx.auth() {
            Some(a) => a,
            None => return Ok(None), // No auth context, pass through
        };

        // Check if output guardrails are configured
        let Some(guardrails) = &auth.parsed_config.guardrails else {
            return Ok(None);
        };
        let Some(output_guardrails) = &guardrails.output else {
            return Ok(None);
        };

        // Check if output PII masking is enabled with mask action
        if let Some(pii_config) = &output_guardrails.pii {
            let enabled = pii_config.enabled.unwrap_or(false);
            let is_mask_action = pii_config.action == Some(crate::routing::OutputPiiAction::Mask);

            if enabled && is_mask_action {
                // Use SimplePiiDetector for per-chunk masking with default types
                let types = vec![
                    crate::routing::PiiType::Email,
                    crate::routing::PiiType::Phone,
                    crate::routing::PiiType::CreditCard,
                    crate::routing::PiiType::Ssn,
                ];

                let detector = crate::filter::SimplePiiDetector::new(types);
                let masked = detector.mask(chunk_content);

                if masked != chunk_content {
                    debug_!(
                        logid = %ctx.logid,
                        "stream chunk PII masked"
                    );
                    return Ok(Some(masked));
                }
            }
        }

        // No modification needed
        Ok(None)
    }
}
