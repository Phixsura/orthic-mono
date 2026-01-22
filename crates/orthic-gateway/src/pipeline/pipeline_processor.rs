//! DAG-based pipeline processor.
//!
//! Fully DAG-based request processing architecture with filter, audit, and rate limiting support.
//! Uses GatewayCache for high-performance configuration lookups with immediate invalidation.
//! All per-route configuration is driven by RouteConfig.

use crate::audit::AuditLogger;
use crate::quota::QuotaChecker;
use orthic_common::{ErrorCode, OrthicError};
use orthic_storage::{BillingStore, GatewayCache, UsageRecordChangeset};
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

use super::dag::{Phase, Pipeline, PipelineContext, Step};
use super::handlers::{
    AuditHandler, AuthHandler, BillingHandler, BudgetHandler, CacheBackend, CacheLookupHandler, CacheStoreHandler,
    CreditHandler, InjectionHandler, InputGuardrailHandler, NonceCache,
    OutputGuardrailHandler, PromptHandler, ProviderKeyHandler, QuotaHandler, QuotaRollbackHandler,
    RedisCache, RequestTransformHandler, ResponseTransformHandler, SignatureHandler, TieredCache,
    TokenLimitHandler, TokenizerHandler, UsageHandler, WebhookClient,
};
use crate::routing::ProviderKeySelector;
use super::ResponseHeaders;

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
            budget_handler: Arc::new(BudgetHandler::new(redis_conn)),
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

        Self {
            gateway_cache,
            billing_store,
            quota_checker,
            audit_logger,
            nonce_cache: NonceCache::in_memory(),
            webhook_client: Arc::new(WebhookClient::new()),
            cache_backend: Some(Arc::new(tiered_cache)),
            provider_key_selector: Arc::new(ProviderKeySelector::new(store)),
            budget_handler: Arc::new(BudgetHandler::new(redis_conn)),
        }
    }

    /// Build pre-request auth phase (must run first).
    ///
    /// Steps: auth
    fn pre_req_auth_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_request_auth")
            .with_step(
                Step::new("auth").with_handler(Box::new(AuthHandler::new(self.gateway_cache.clone()))),
            )
    }

    /// Build pre-request provider key selection phase (after auth).
    ///
    /// Steps: provider_key
    /// Selects a specific ProviderKey when multi-key rotation is enabled.
    fn pre_req_provider_key_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_request_provider_key")
            .with_step(
                Step::new("provider_key").with_handler(Box::new(
                    ProviderKeyHandler::new(
                        self.provider_key_selector.clone(),
                        self.quota_checker.clone(),
                    )
                )),
            )
    }

    /// Build pre-request security phase (parallel execution).
    ///
    /// Steps: signature | injection | input_guardrails (all independent after auth)
    fn pre_req_security_phase(&self) -> Phase<PipelineContext> {
        // These handlers only depend on auth result, can run in parallel
        Phase::parallel("pre_request_security")
            .with_step(
                Step::new("signature")
                    .with_handler(Box::new(SignatureHandler::with_nonce_cache(self.nonce_cache.clone()))),
            )
            .with_step(
                Step::new("injection")
                    .with_handler(Box::new(InjectionHandler::new())),
            )
            .with_step(
                Step::new("input_guardrails")
                    .with_handler(Box::new(InputGuardrailHandler::with_webhook_client(self.webhook_client.clone()))),
            )
    }

    /// Build pre-forward cache phase (may short-circuit on hit).
    fn pre_fwd_cache_phase(&self) -> Option<Phase<PipelineContext>> {
        self.cache_backend.as_ref().map(|backend| {
            Phase::sequential("pre_forward_cache")
                .with_step(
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
                Step::new("quota").with_handler(Box::new(QuotaHandler::new(self.quota_checker.clone()))),
            )
            .with_step(
                Step::new("credit").with_handler(Box::new(CreditHandler::new(self.billing_store.clone()))),
            )
            .with_step(
                Step::new("budget").with_handler(Box::new(BudgetHandler::new(self.gateway_cache.redis_conn()))),
            )
    }

    /// Build pre-forward audit phase.
    fn pre_fwd_audit_phase(&self) -> Phase<PipelineContext> {
        Phase::sequential("pre_forward_audit")
            .with_step(
                Step::new("audit_request")
                    .with_handler(Box::new(AuditHandler::for_request(self.audit_logger.clone()))),
            )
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
            .with_step(
                Step::new("output_guardrails")
                    .with_handler(Box::new(OutputGuardrailHandler::with_webhook_client(self.webhook_client.clone()))),
            )
            .with_step(
                Step::new("response_transform")
                    .with_handler(Box::new(ResponseTransformHandler::new())),
            );

        let mut builder = Pipeline::builder().post_response(output_phase);

        // Phase 2: Cache store (sequential - needs transformed response)
        if let Some(ref backend) = self.cache_backend {
            let cache_phase = Phase::sequential("post_response_cache")
                .with_step(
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
            .with_step(
                Step::new("audit_response")
                    .with_handler(Box::new(AuditHandler::for_response(self.audit_logger.clone()))),
            );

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
        let rollback_phase = Phase::sequential("error_rollback")
            .with_step(
                Step::new("quota_rollback")
                    .with_handler(Box::new(QuotaRollbackHandler::new(self.quota_checker.clone()))),
            );

        // Phase 2: Recording (parallel - independent operations)
        let record_phase = Phase::parallel("error_record")
            .with_step(
                Step::new("usage")
                    .with_handler(Box::new(UsageHandler::new(store))),
            )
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

        // Phase 1: pre_request (identity & validation)
        pipe.execute_pre_request(ctx).await.map_err(|e| {
            let err = e.first_error();
            OrthicError::new(err.code, err.message.clone())
        })?;
        debug_!(logid = %ctx.logid, "pre_request completed");

        // Phase 2: pre_forward (resource reservation)
        pipe.execute_pre_forward(ctx).await.map_err(|e| {
            let err = e.first_error();
            OrthicError::new(err.code, err.message.clone())
        })?;
        debug_!(logid = %ctx.logid, "pre_forward completed");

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

        // Store original route ID for tracking
        ctx.set_original_route_id(auth.route.id.clone());

        // PERF (PERF-H002 fix): Batch fetch all fallback providers upfront to avoid N+1 queries
        let provider_ids: Vec<String> = auth
            .target
            .fallbacks
            .iter()
            .map(|t| t.provider_id.clone())
            .collect();

        let providers_map = match self.gateway_cache.get_providers_batch(&provider_ids).await {
            Ok(map) => map,
            Err(e) => {
                warn_!(
                    route_id = %auth.route.id,
                    error = %e,
                    "failed to batch fetch fallback providers"
                );
                std::collections::HashMap::new()
            }
        };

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
                    continue;
                }
            };

            // Create fallback auth context
            let fallback_auth = crate::routing::RouteAuthContext {
                api_key: auth.api_key.clone(),
                route: auth.route.clone(),
                route_config: auth.route_config.clone(),
                parsed_config: auth.parsed_config.clone(),
                provider: fallback_provider,
                target: crate::routing::ResolvedTarget::new(
                    fallback_target.provider_id.clone(),
                    fallback_target.model.clone(),
                ),
                selected_provider_key: None, // Fallback doesn't inherit key selection
            };

            // Create a new context for the fallback attempt
            let fallback_ctx = PipelineContext::new(ctx.logid.clone());
            if let Some(key) = ctx.api_key() {
                fallback_ctx.set_api_key(key.clone());
            }
            fallback_ctx.set_auth(fallback_auth);
            if let Some(req) = ctx.request() {
                fallback_ctx.set_request(req.clone());
            }
            fallback_ctx.set_stream(ctx.is_stream());
            fallback_ctx.set_original_route_id(auth.route.id.clone());

            // Try running pipeline with fallback (skip auth since we already have it)
            match self.exec(&fallback_ctx, false).await {
                Ok(()) => {
                    debug_!(
                        route_id = %auth.route.id,
                        fallback_idx = idx,
                        fallback_provider = %fallback_target.provider_id,
                        "fallback succeeded"
                    );
                    // Copy fallback context data back to original context
                    let (input, output) = fallback_ctx.tokens();
                    ctx.set_tokens(input, output);
                    let (est_in, est_out) = (
                        fallback_ctx.estimated_input_tokens(),
                        fallback_ctx.estimated_output_tokens(),
                    );
                    ctx.set_estimated_tokens(est_in, est_out);
                    return Some(Ok(()));
                }
                Err(e) => {
                    warn_!(
                        route_id = %auth.route.id,
                        fallback_idx = idx,
                        error = %e,
                        "fallback attempt failed, trying next"
                    );
                    continue;
                }
            }
        }

        warn_!(
            route_id = %auth.route.id,
            fallback_count = auth.target.fallbacks.len(),
            "all fallback targets exhausted"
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

        // Record budget spend (if budget configured)
        if let Some(auth) = ctx.auth() {
            if let Some(quota) = &auth.parsed_config.quota {
                if quota.budget.is_some() {
                    let (provider_cost, service_fee) = ctx.cost();
                    let total_cost = provider_cost + service_fee;
                    if total_cost > 0 {
                        if let Err(e) = self.budget_handler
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

            let (input_tokens, output_tokens) = ctx.tokens();
            let (provider_cost, service_fee) = ctx.cost();

            // Get cache-related data from context
            let cache_hit = ctx.get::<bool>("cache_hit").unwrap_or(false);
            let cached_input_tokens: Option<i32> = ctx.get::<i32>("cached_input_tokens");
            let cache_write_tokens: Option<i32> = ctx.get::<i32>("cache_write_tokens");

            let record = UsageRecordChangeset::new()
                .api_key_id(&auth.api_key.id)
                .route_id(&route_id)
                .provider_id(&auth.provider.id)
                .workspace_id(&auth.api_key.workspace_id)
                .model(&auth.target.model)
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
                use base64::{Engine, engine::general_purpose::STANDARD};
                STANDARD.decode(encrypted).ok()
                    .and_then(|decoded| String::from_utf8(decoded).ok())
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
        let accumulated: String = ctx
            .get::<String>("stream_content")
            .unwrap_or_default();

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
