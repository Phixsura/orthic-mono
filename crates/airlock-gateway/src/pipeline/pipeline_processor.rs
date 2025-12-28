//! DAG-based pipeline processor.
//!
//! Fully DAG-based request processing architecture with filter, audit, and rate limiting support.
//! Uses CachedStore for high-performance configuration lookups with immediate invalidation.
//! Supports dynamic settings for per-tenant configuration via orthic-settings.

use crate::audit::AuditLogger;
use crate::auth::{ApiKeyAuth, AuthContext};
use crate::filter::PiiDetection;
use crate::quota::{QuotaChecker, UsageRecorder};
use crate::ratelimit::{RateLimitConfig, SlidingWindow};
use orthic_common::{ErrorCode, OrthicError};
use orthic_settings::{CachedSettingsStore, PgSettingsStore};
use orthic_storage::{BillingStore, CachedStore, UsageRecordChangeset};
use orthic_telemetry::{debug_, info_, warn_};
use std::sync::Arc;

use super::dag::{Phase, Pipeline, PipelineContext, Step};
use super::handlers::{
    AuditHandler, AuthHandler, BillingHandler, CreditHandler, FilterConfig, FilterHandler,
    QuotaHandler, QuotaRollbackHandler, RateLimitHandler, TokenizerHandler, UsageErrorHandler,
    UsageHandler,
};
use super::ResponseHeaders;

/// Configuration for PipelineProcessor.
#[derive(Clone)]
pub struct PipelineConfig {
    /// Enable content filtering (PII, injection, sensitive words).
    pub filter_enabled: bool,
    /// Filter configuration.
    pub filter_config: FilterConfig,
    /// Enable audit logging.
    pub audit_enabled: bool,
    /// Enable rate limiting.
    pub ratelimit_enabled: bool,
    /// Rate limit configuration.
    pub ratelimit_config: RateLimitConfig,
    /// Enable credit checking (Platform mode).
    /// When disabled, requests bypass credit balance checks.
    pub credit_enabled: bool,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            filter_enabled: true,
            filter_config: FilterConfig::default(),
            audit_enabled: true,
            ratelimit_enabled: false, // Disabled by default (quota handles RPM)
            ratelimit_config: RateLimitConfig::default(),
            credit_enabled: false, // Disabled by default for now
        }
    }
}

/// Type alias for settings store.
pub type SettingsStoreType = CachedSettingsStore<PgSettingsStore>;

/// DAG-based pipeline processor.
///
/// Orchestrates request processing through a configurable DAG pipeline.
/// Uses CachedStore for high-performance configuration lookups.
/// Supports dynamic settings for per-tenant configuration.
#[derive(Clone)]
pub struct PipelineProcessor {
    cached_store: Arc<CachedStore>,
    billing: BillingStore,
    quota: QuotaChecker,
    auth: ApiKeyAuth,
    recorder: UsageRecorder,
    config: PipelineConfig,
    audit_logger: Option<Arc<AuditLogger>>,
    rate_limiter: Option<Arc<SlidingWindow>>,
    /// Settings store for dynamic per-tenant configuration.
    settings: Option<Arc<SettingsStoreType>>,
    /// PII detector for content filtering.
    pii_detector: Option<Arc<dyn PiiDetection>>,
}

impl PipelineProcessor {
    /// Create a new pipeline processor with default config.
    pub fn new(cached_store: Arc<CachedStore>, quota: QuotaChecker, billing: BillingStore) -> Self {
        Self::with_config(cached_store, quota, billing, PipelineConfig::default())
    }

    /// Create a new pipeline processor with custom config.
    pub fn with_config(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        config: PipelineConfig,
    ) -> Self {
        Self::with_all_options(cached_store, quota, billing, config, None, None)
    }

    /// Create a new pipeline processor with settings store.
    pub fn with_settings(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        settings: Arc<SettingsStoreType>,
    ) -> Self {
        Self::with_all_options(
            cached_store,
            quota,
            billing,
            PipelineConfig::default(),
            Some(settings),
            None,
        )
    }

    /// Create a new pipeline processor with all options.
    pub fn with_all_options(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        config: PipelineConfig,
        settings: Option<Arc<SettingsStoreType>>,
        pii_detector: Option<Arc<dyn PiiDetection>>,
    ) -> Self {
        let audit_logger = if config.audit_enabled {
            Some(Arc::new(AuditLogger::new()))
        } else {
            None
        };

        let rate_limiter = if config.ratelimit_enabled {
            Some(Arc::new(SlidingWindow::new(
                config.ratelimit_config.clone(),
            )))
        } else {
            None
        };

        let store = cached_store.store().clone();

        Self {
            auth: ApiKeyAuth::new(cached_store.clone()),
            recorder: UsageRecorder::new(store),
            cached_store,
            billing,
            quota,
            config,
            audit_logger,
            rate_limiter,
            settings,
            pii_detector,
        }
    }

    /// Get the settings store if configured.
    pub fn settings(&self) -> Option<&Arc<SettingsStoreType>> {
        self.settings.as_ref()
    }

    /// Build pre-request phase (identity & validation).
    ///
    /// Steps: auth (optional), filter, ratelimit
    fn pre_req_phase(&self, auth: bool) -> Phase<PipelineContext> {
        let mut phase = Phase::sequential("pre_request");

        if auth {
            phase = phase.with_step(
                Step::new("auth").with_handler(Box::new(AuthHandler::new(self.auth.clone()))),
            );
        }

        if self.config.filter_enabled {
            // Use with_full_config to include pii_detector and settings
            let filter_handler = FilterHandler::with_full_config(
                self.config.filter_config.clone(),
                self.pii_detector.clone(),
                self.settings.clone(),
            );
            phase = phase.with_step(Step::new("filter").with_handler(Box::new(filter_handler)));
        }

        if let Some(limiter) = &self.rate_limiter {
            phase = phase.with_step(
                Step::new("ratelimit")
                    .with_handler(Box::new(RateLimitHandler::new(limiter.clone()))),
            );
        }

        phase
    }

    /// Build pre-forward phase (resource reservation).
    ///
    /// Steps: tokenizer, quota, credit, audit_request
    fn pre_fwd_phase(&self) -> Phase<PipelineContext> {
        let mut phase = Phase::sequential("pre_forward");

        phase =
            phase.with_step(Step::new("tokenizer").with_handler(Box::new(TokenizerHandler::new())));

        phase = phase.with_step(
            Step::new("quota").with_handler(Box::new(QuotaHandler::new(self.quota.clone()))),
        );

        if self.config.credit_enabled {
            phase = phase.with_step(
                Step::new("credit")
                    .with_handler(Box::new(CreditHandler::new(self.billing.clone()))),
            );
        }

        if let Some(logger) = &self.audit_logger {
            phase = phase.with_step(
                Step::new("audit_request")
                    .with_handler(Box::new(AuditHandler::for_request(logger.clone()))),
            );
        }

        phase
    }

    /// Build full pipeline with both pre_request and pre_forward phases.
    fn pipeline(&self, auth: bool) -> Pipeline<PipelineContext> {
        Pipeline::builder()
            .pre_request(self.pre_req_phase(auth))
            .pre_forward(self.pre_fwd_phase())
            .build()
    }

    /// Build the post-response pipeline (billing + usage + audit).
    fn build_post_response_pipeline(&self) -> Pipeline<PipelineContext> {
        let store = self.cached_store.store().clone();
        let mut phase = Phase::sequential("post_response")
            // Billing step
            .with_step(
                Step::new("billing").with_handler(Box::new(BillingHandler::new(
                    store.clone(),
                    self.billing.clone(),
                ))),
            )
            // Usage recording step
            .with_step(Step::new("usage").with_handler(Box::new(UsageHandler::new(store.clone()))));

        // Audit: log response
        if let Some(logger) = &self.audit_logger {
            phase = phase.with_step(
                Step::new("audit_response")
                    .with_handler(Box::new(AuditHandler::for_response(logger.clone()))),
            );
        }

        Pipeline::builder().post_response(phase).build()
    }

    /// Build the error pipeline (quota rollback + error usage + audit).
    fn build_error_pipeline(&self) -> Pipeline<PipelineContext> {
        let store = self.cached_store.store().clone();
        let mut phase = Phase::sequential("error_handling")
            // Quota rollback
            .with_step(
                Step::new("quota_rollback")
                    .with_handler(Box::new(QuotaRollbackHandler::new(self.quota.clone()))),
            )
            // Error usage recording
            .with_step(
                Step::new("usage_error")
                    .with_handler(Box::new(UsageErrorHandler::new(store.clone()))),
            );

        // Audit: log error
        if let Some(logger) = &self.audit_logger {
            phase = phase.with_step(
                Step::new("audit_error")
                    .with_handler(Box::new(AuditHandler::for_error(logger.clone()))),
            );
        }

        Pipeline::builder().post_response(phase).build()
    }

    /// Execute both pre_request and pre_forward phases.
    async fn exec(&self, ctx: &PipelineContext, auth: bool) -> Result<(), OrthicError> {
        let pipe = self.pipeline(auth);

        // Phase 1: pre_request (identity & validation)
        pipe.execute_pre_request(ctx).await.map_err(|e| {
            let err = e.first_error();
            OrthicError::new(err.code, err.message.clone())
        })?;
        debug_!(request_id = %ctx.request_id, "pre_request completed");

        // Phase 2: pre_forward (resource reservation)
        pipe.execute_pre_forward(ctx).await.map_err(|e| {
            let err = e.first_error();
            OrthicError::new(err.code, err.message.clone())
        })?;
        debug_!(request_id = %ctx.request_id, "pre_forward completed");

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

    /// Try fallback endpoint on quota exceeded.
    async fn fallback(&self, ctx: &PipelineContext) -> Option<Result<(), OrthicError>> {
        let auth = ctx.auth()?;
        let fallback_id = auth.endpoint.fallback_endpoint_id.as_ref()?;

        info_!(
            original = %auth.endpoint.id,
            fallback = %fallback_id,
            "attempting fallback"
        );

        let original_endpoint_id = auth.endpoint.id.clone();
        let original_owner_id = auth.endpoint.owner_id.clone();
        let api_key = auth.api_key.clone();

        // Get fallback endpoint
        let fallback_endpoint = match self.auth.store().get_endpoint(fallback_id).await {
            Ok(ep) => ep,
            Err(e) => {
                warn_!(error = %e, "fallback endpoint not found");
                return Some(Err(OrthicError::new(
                    ErrorCode::RATE_LIMITED,
                    "quota exceeded",
                )));
            }
        };

        // SECURITY: Verify fallback endpoint belongs to same owner
        if fallback_endpoint.owner_id != original_owner_id {
            warn_!(
                original_owner = %original_owner_id,
                fallback_owner = %fallback_endpoint.owner_id,
                fallback_id = %fallback_id,
                "fallback endpoint owner mismatch - security violation"
            );
            return Some(Err(OrthicError::new(
                ErrorCode::RATE_LIMITED,
                "quota exceeded",
            )));
        }

        // Get provider for fallback
        let fallback_provider = match self
            .auth
            .store()
            .get_provider(&fallback_endpoint.provider_id)
            .await
        {
            Ok(p) => p,
            Err(e) => {
                warn_!(error = %e, "fallback provider not found");
                return Some(Err(OrthicError::new(
                    ErrorCode::RATE_LIMITED,
                    "quota exceeded",
                )));
            }
        };

        // Set fallback context
        let new_auth = AuthContext {
            api_key,
            endpoint: fallback_endpoint,
            provider: fallback_provider,
        };
        ctx.set_fallback(&original_endpoint_id, new_auth);

        info_!(
            original_endpoint = %original_endpoint_id,
            fallback_endpoint = %ctx.auth().unwrap().endpoint.id,
            "using fallback endpoint"
        );

        // Run pipeline without auth on fallback
        Some(self.exec(ctx, false).await)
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
            self.quota
                .record_usage(auth, input_tokens, output_tokens)
                .await?;
        }

        Ok(())
    }

    /// Finalize request: process billing and record usage via DAG pipeline.
    pub async fn finalize(&self, ctx: &PipelineContext, status: &str) -> Result<(), OrthicError> {
        let pipeline = self.build_post_response_pipeline();

        // Run post-response pipeline
        pipeline.execute_post_response(ctx).await;

        // Record to database
        if let Some(auth) = ctx.auth() {
            let endpoint_id = ctx
                .original_endpoint_id()
                .cloned()
                .unwrap_or_else(|| auth.endpoint.id.clone());

            let (input_tokens, output_tokens) = ctx.tokens();
            let (provider_cost, service_fee) = ctx.cost();

            let record = UsageRecordChangeset::new()
                .api_key_id(&auth.api_key.id)
                .endpoint_id(&endpoint_id)
                .provider_id(&auth.provider.id)
                .owner_id(&auth.api_key.owner_id)
                .model(&auth.endpoint.model)
                .input_tokens(input_tokens)
                .output_tokens(output_tokens)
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

            match self.cached_store.store().record_usage(record).await {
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
            self.quota.rollback_request(auth).await;
        }

        // Record failure
        if let Some(auth) = ctx.auth() {
            self.recorder
                .record_failure(auth, ctx.elapsed_ms() as i32, error_code);
        }

        // Store error code in context for usage recording
        ctx.insert("error_code", error_code.to_string());

        // Run error pipeline
        let pipeline = self.build_error_pipeline();
        pipeline.execute_post_response(ctx).await;
    }

    /// Get the actual model name (not endpoint ID).
    pub fn model<'a>(&self, ctx: &'a PipelineContext) -> &'a str {
        ctx.auth().map(|a| a.endpoint.model.as_str()).unwrap_or("")
    }

    /// Get provider API key for forwarding.
    ///
    /// Note: Uses `Secret<String>` internally for memory protection.
    pub fn get_provider_api_key<'a>(&self, ctx: &'a PipelineContext) -> Option<&'a str> {
        ctx.auth().and_then(|a| a.provider.api_key.as_deref())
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

    /// Get the pipeline configuration.
    pub fn config(&self) -> &PipelineConfig {
        &self.config
    }

    /// Get the audit logger if enabled.
    pub fn audit_logger(&self) -> Option<&Arc<AuditLogger>> {
        self.audit_logger.as_ref()
    }
}
