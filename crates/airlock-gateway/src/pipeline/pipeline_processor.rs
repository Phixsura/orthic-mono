//! DAG-based pipeline processor.
//!
//! Fully DAG-based request processing architecture with filter, audit, and rate limiting support.

use crate::audit::AuditLogger;
use crate::auth::{ApiKeyAuth, AuthContext, AuthError};
use crate::quota::{QuotaChecker, QuotaError, UsageRecorder};
use crate::ratelimit::{RateLimitConfig, SlidingWindow};
use orthic_storage::{BillingStore, NewUsageRecord, Store};
use orthic_telemetry::{debug_, info_, warn_};
use std::sync::Arc;
use thiserror::Error;

use super::dag::{Phase, Pipeline, PipelineContext, Step, StepError};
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

/// DAG-based pipeline processor.
///
/// Orchestrates request processing through a configurable DAG pipeline.
#[derive(Clone)]
pub struct PipelineProcessor {
    store: Store,
    billing: BillingStore,
    quota: QuotaChecker,
    auth: ApiKeyAuth,
    recorder: UsageRecorder,
    config: PipelineConfig,
    audit_logger: Option<Arc<AuditLogger>>,
    rate_limiter: Option<Arc<SlidingWindow>>,
}

impl PipelineProcessor {
    /// Create a new pipeline processor with default config.
    pub fn new(store: Store, quota: QuotaChecker, billing: BillingStore) -> Self {
        Self::with_config(store, quota, billing, PipelineConfig::default())
    }

    /// Create a new pipeline processor with custom config.
    pub fn with_config(
        store: Store,
        quota: QuotaChecker,
        billing: BillingStore,
        config: PipelineConfig,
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

        Self {
            auth: ApiKeyAuth::new(store.clone()),
            recorder: UsageRecorder::new(store.clone()),
            store,
            billing,
            quota,
            config,
            audit_logger,
            rate_limiter,
        }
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
            phase = phase.with_step(Step::new("filter").with_handler(Box::new(
                FilterHandler::new(self.config.filter_config.clone()),
            )));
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
        let mut phase = Phase::sequential("post_response")
            // Billing step
            .with_step(
                Step::new("billing").with_handler(Box::new(BillingHandler::new(
                    self.store.clone(),
                    self.billing.clone(),
                ))),
            )
            // Usage recording step
            .with_step(
                Step::new("usage").with_handler(Box::new(UsageHandler::new(self.store.clone()))),
            );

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
        let mut phase = Phase::sequential("error_handling")
            // Quota rollback
            .with_step(
                Step::new("quota_rollback")
                    .with_handler(Box::new(QuotaRollbackHandler::new(self.quota.clone()))),
            )
            // Error usage recording
            .with_step(
                Step::new("usage_error")
                    .with_handler(Box::new(UsageErrorHandler::new(self.store.clone()))),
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

    /// Map DAG step error to PipelineError.
    fn to_err(step_error: &StepError) -> PipelineError {
        match step_error.code.as_str() {
            "unauthorized" => PipelineError::Auth(AuthError::InvalidKey),
            "forbidden" => PipelineError::Auth(AuthError::EndpointNotAllowed),
            "not_found" => PipelineError::Auth(AuthError::EndpointNotFound),
            "unavailable" => PipelineError::Auth(AuthError::ProviderNotFound),
            "rate_limit_exceeded" | "quota_exceeded" => Self::quota_err(),
            "insufficient_credits" => PipelineError::InsufficientCredits,
            _ => PipelineError::Step(step_error.clone()),
        }
    }

    /// Create quota exceeded error.
    fn quota_err() -> PipelineError {
        PipelineError::Quota(QuotaError::Exceeded {
            quota_type: "rpm".to_string(),
            limit: 0,
            current: 0,
        })
    }

    /// Execute both pre_request and pre_forward phases.
    async fn exec(&self, ctx: &mut PipelineContext, auth: bool) -> Result<(), PipelineError> {
        let pipe = self.pipeline(auth);

        // Phase 1: pre_request (identity & validation)
        pipe.execute_pre_request(ctx)
            .await
            .map_err(|e| Self::to_err(e.first_error()))?;
        debug_!(request_id = %ctx.request_id, "pre_request completed");

        // Phase 2: pre_forward (resource reservation)
        pipe.execute_pre_forward(ctx)
            .await
            .map_err(|e| Self::to_err(e.first_error()))?;
        debug_!(request_id = %ctx.request_id, "pre_forward completed");

        Ok(())
    }

    /// Execute pre-request with fallback support.
    ///
    /// Uses the unified DAG pipeline with automatic fallback on quota errors.
    pub async fn run(&self, ctx: &mut PipelineContext) -> Result<(), PipelineError> {
        match self.exec(ctx, true).await {
            Ok(()) => Ok(()),
            Err(PipelineError::Quota(_)) => {
                self.fallback(ctx).await.unwrap_or(Err(Self::quota_err()))
            }
            Err(e) => Err(e),
        }
    }

    /// Try fallback endpoint on quota exceeded.
    async fn fallback(&self, ctx: &mut PipelineContext) -> Option<Result<(), PipelineError>> {
        let auth = ctx.auth.as_ref()?;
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
                return Some(Err(Self::quota_err()));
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
            return Some(Err(Self::quota_err()));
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
                return Some(Err(Self::quota_err()));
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
            fallback_endpoint = %ctx.auth.as_ref().unwrap().endpoint.id,
            "using fallback endpoint"
        );

        // Run pipeline without auth on fallback
        Some(self.exec(ctx, false).await)
    }

    /// Record token usage after response.
    pub async fn record(
        &self,
        ctx: &mut PipelineContext,
        input_tokens: i32,
        output_tokens: i32,
    ) -> Result<(), PipelineError> {
        ctx.set_tokens(input_tokens, output_tokens);

        // Record token quotas (TPM, RPD, TPD, monthly)
        if let Some(auth) = &ctx.auth {
            self.quota
                .record_usage(auth, input_tokens, output_tokens)
                .await
                .map_err(PipelineError::Quota)?;
        }

        Ok(())
    }

    /// Finalize request: process billing and record usage via DAG pipeline.
    pub async fn finalize(
        &self,
        ctx: &mut PipelineContext,
        status: &str,
    ) -> Result<(), PipelineError> {
        let pipeline = self.build_post_response_pipeline();

        // Run post-response pipeline
        pipeline.execute_post_response(ctx).await;

        // Record to database
        if let Some(auth) = &ctx.auth {
            let record = NewUsageRecord {
                api_key_id: auth.api_key.id.clone(),
                endpoint_id: ctx
                    .original_endpoint_id
                    .clone()
                    .unwrap_or_else(|| auth.endpoint.id.clone()),
                provider_id: auth.provider.id.clone(),
                owner_id: auth.api_key.owner_id.clone(),
                model: auth.endpoint.model.clone(),
                input_tokens: ctx.input_tokens,
                output_tokens: ctx.output_tokens,
                latency_ms: Some(ctx.elapsed_ms() as i32),
                status: status.to_string(),
                error_code: None,
                provider_cost: if ctx.provider_cost > 0 {
                    Some(ctx.provider_cost)
                } else {
                    None
                },
                service_fee: if ctx.service_fee > 0 {
                    Some(ctx.service_fee)
                } else {
                    None
                },
                total_cost: if ctx.provider_cost > 0 || ctx.service_fee > 0 {
                    Some(ctx.provider_cost + ctx.service_fee)
                } else {
                    None
                },
                is_byok: ctx.is_byok,
            };

            match self.store.record_usage(record).await {
                Ok(id) => debug_!(usage_id = id, "usage recorded"),
                Err(e) => warn_!(error = %e, "failed to record usage"),
            }
        }

        Ok(())
    }

    /// Handle error: rollback quota and record failure via DAG pipeline.
    pub async fn on_error(&self, ctx: &mut PipelineContext, error_code: &str) {
        // Rollback quota
        if let Some(auth) = &ctx.auth {
            self.quota.rollback_request(auth).await;
        }

        // Record failure
        if let Some(auth) = &ctx.auth {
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
        ctx.auth
            .as_ref()
            .map(|a| a.endpoint.model.as_str())
            .unwrap_or("")
    }

    /// Get provider API key for forwarding.
    pub fn get_provider_api_key<'a>(&self, ctx: &'a PipelineContext) -> Option<&'a str> {
        ctx.auth
            .as_ref()
            .and_then(|a| a.provider.api_key.as_deref())
    }

    /// Get provider base URL.
    pub fn get_provider_base_url<'a>(&self, ctx: &'a PipelineContext) -> &'a str {
        ctx.auth
            .as_ref()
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

/// Pipeline processor errors.
#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("auth error: {0}")]
    Auth(#[from] AuthError),
    #[error("quota error: {0}")]
    Quota(#[from] QuotaError),
    #[error("insufficient credits")]
    InsufficientCredits,
    #[error("step error: {0}")]
    Step(#[from] StepError),
    #[error("internal error: {0}")]
    Internal(String),
}

impl PipelineError {
    /// Convert to HTTP status code.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::Auth(e) => e.status_code(),
            Self::Quota(_) => 429,
            Self::InsufficientCredits => 402,
            Self::Step(e) => e.status,
            Self::Internal(_) => 500,
        }
    }

    /// Convert to numeric error code.
    pub fn error_code(&self) -> i32 {
        use orthic_common::ErrorCode;
        match self {
            Self::Auth(e) => e.numeric_error_code(),
            Self::Quota(_) => ErrorCode::RATE_LIMITED.code(),
            Self::InsufficientCredits => ErrorCode::INSUFFICIENT_CREDITS.code(),
            Self::Step(_) => ErrorCode::PIPELINE.code(),
            Self::Internal(_) => ErrorCode::INTERNAL.code(),
        }
    }
}
