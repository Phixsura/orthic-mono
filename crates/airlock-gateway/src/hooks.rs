//! Enterprise hooks implementation.
//!
//! Implements the `airlock_core::Hooks` trait with full enterprise features:
//! - API key authentication
//! - Request signature verification (optional)
//! - Quota checking (RPM, TPM, TPD)
//! - Credit checking (Platform mode)
//! - Billing and usage recording
//! - Provider API key encryption/decryption
//!
//! This bridges `airlock_core::ProxyService` with enterprise functionality.
//! Uses CachedStore for high-performance configuration lookups with
//! immediate cache invalidation via Redis Pub/Sub.

use crate::config::HttpClientConfig;
use crate::context_store::ContextStore;
use crate::filter::PiiDetection;
use crate::forwarder::{DynamicForwarder, RetryConfig};
use crate::pipeline::{PipelineContext, PipelineProcessor, SettingsStoreType};
use crate::quota::QuotaChecker;
use crate::signature::{SignatureData, SignatureVerifier};
use airlock_core::{HookContext, Hooks, ProxyError, Usage};
use airlock_providers::{ChatRequest, ChatResponse, ChatStream, ProviderError};
use async_trait::async_trait;
use bytes::Bytes;
use orthic_common::OrthicError;
use orthic_storage::{
    encryption::{EncryptedData, EncryptionService},
    BillingStore, CachedStore, Provider,
};
use orthic_telemetry::{debug_, info_, metrics, warn_};
use secrecy::ExposeSecret;
use std::sync::Arc;

/// Keys for storing enterprise context in HookContext extensions.
mod ext_keys {
    pub const API_KEY: &str = "api_key";
    pub const ENDPOINT_ID: &str = "endpoint_id";
    pub const OWNER_ID: &str = "owner_id";
    pub const PROVIDER_ID: &str = "provider_id";
    pub const IS_BYOK: &str = "is_byok";
}

/// Enterprise hooks for airlock-core ProxyService.
///
/// Provides authentication, quota, billing, and audit capabilities.
/// Uses a high-performance context store with TTL-based cleanup.
/// Configuration lookups are cached with immediate invalidation via Redis Pub/Sub.
///
/// Retry logic is handled at the hooks layer, giving full visibility
/// into each retry attempt and enabling quota checks before retrying.
pub struct EnterpriseHooks {
    processor: PipelineProcessor,
    forwarder: Arc<DynamicForwarder>,
    /// Quota checker for retry decisions.
    quota: QuotaChecker,
    /// Retry configuration.
    retry_config: RetryConfig,
    /// Active request contexts with TTL-based expiration.
    contexts: Arc<ContextStore>,
    /// Optional signature verifier for request signing.
    signature_verifier: Option<SignatureVerifier>,
    /// Optional encryption service for Provider API keys.
    encryption: Option<Arc<EncryptionService>>,
}

impl EnterpriseHooks {
    /// Create new enterprise hooks with cached store (uses default HTTP client config).
    pub fn new(cached_store: Arc<CachedStore>, quota: QuotaChecker, billing: BillingStore) -> Self {
        Self::with_options(
            cached_store,
            quota,
            billing,
            RetryConfig::default(),
            None,
            None,
            None,
        )
    }

    /// Create new enterprise hooks with custom retry configuration.
    pub fn with_retry_config(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        retry_config: RetryConfig,
    ) -> Self {
        Self::with_options(cached_store, quota, billing, retry_config, None, None, None)
    }

    /// Create new enterprise hooks with encryption service.
    pub fn with_encryption(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Arc<EncryptionService>,
    ) -> Self {
        Self::with_options(
            cached_store,
            quota,
            billing,
            RetryConfig::default(),
            None,
            Some(encryption),
            None,
        )
    }

    /// Create new enterprise hooks with HTTP client configuration.
    pub fn with_http_config(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        http_config: &HttpClientConfig,
    ) -> Self {
        Self::with_options(
            cached_store,
            quota,
            billing,
            RetryConfig::default(),
            None,
            None,
            Some(http_config),
        )
    }

    /// Create new enterprise hooks with encryption and HTTP client configuration.
    pub fn with_encryption_and_http_config(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Arc<EncryptionService>,
        http_config: &HttpClientConfig,
    ) -> Self {
        Self::with_options(
            cached_store,
            quota,
            billing,
            RetryConfig::default(),
            None,
            Some(encryption),
            Some(http_config),
        )
    }

    /// Create new enterprise hooks with all options.
    pub fn with_options(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        retry_config: RetryConfig,
        signature_verifier: Option<SignatureVerifier>,
        encryption: Option<Arc<EncryptionService>>,
        http_config: Option<&HttpClientConfig>,
    ) -> Self {
        Self::with_all_options(
            cached_store,
            quota,
            billing,
            retry_config,
            signature_verifier,
            encryption,
            http_config,
            None,
            None,
        )
    }

    /// Create new enterprise hooks with settings store for dynamic configuration.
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
            RetryConfig::default(),
            None,
            None,
            None,
            Some(settings),
            None,
        )
    }

    /// Create new enterprise hooks with all options including settings and PII detector.
    #[allow(clippy::too_many_arguments)]
    pub fn with_all_options(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        retry_config: RetryConfig,
        signature_verifier: Option<SignatureVerifier>,
        encryption: Option<Arc<EncryptionService>>,
        http_config: Option<&HttpClientConfig>,
        settings: Option<Arc<SettingsStoreType>>,
        pii_detector: Option<Arc<dyn PiiDetection>>,
    ) -> Self {
        let contexts = Arc::new(ContextStore::new());
        contexts.start_cleanup_task(); // Now takes &Arc<Self>

        let forwarder = match http_config {
            Some(cfg) => Arc::new(DynamicForwarder::with_config(cfg)),
            None => Arc::new(DynamicForwarder::new()),
        };

        // Create processor with all options including settings and pii_detector
        let processor = PipelineProcessor::with_all_options(
            cached_store,
            quota.clone(),
            billing,
            crate::pipeline::PipelineConfig::default(),
            settings,
            pii_detector,
        );

        Self {
            processor,
            forwarder,
            quota,
            retry_config,
            contexts,
            signature_verifier,
            encryption,
        }
    }

    /// Get the DynamicForwarder for provider resolution.
    pub fn forwarder(&self) -> Arc<DynamicForwarder> {
        self.forwarder.clone()
    }

    /// Get context store metrics for monitoring.
    pub fn context_metrics(&self) -> crate::context_store::ContextStoreMetrics {
        self.contexts.metrics()
    }

    /// Get PipelineContext for a request (cloned from store).
    fn get_context(&self, request_id: &str) -> Option<PipelineContext> {
        self.contexts.get(request_id)
    }

    /// Store PipelineContext for a request.
    fn store_context(&self, request_id: &str, ctx: PipelineContext) {
        self.contexts.insert(request_id, ctx);
    }

    /// Remove PipelineContext for a request.
    fn remove_context(&self, request_id: &str) -> Option<PipelineContext> {
        self.contexts.remove(request_id)
    }

    /// Update PipelineContext in store (replaces existing).
    fn update_context(&self, request_id: &str, ctx: PipelineContext) {
        self.contexts.insert(request_id, ctx);
    }

    /// Decrypt provider API key if encrypted.
    ///
    /// Returns the decrypted key string if the provider has an encrypted key
    /// and encryption service is available. Returns None otherwise.
    async fn decrypt_provider_key(&self, provider: &Provider) -> Option<String> {
        // Check if provider has encrypted key data
        let ciphertext_hex = provider.api_key_encrypted.as_ref()?;
        let nonce_b64 = provider.api_key_nonce.as_ref()?;

        // Decode ciphertext from hex, nonce from base64
        let ciphertext = hex::decode(ciphertext_hex).ok()?;
        let nonce_vec =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, nonce_b64).ok()?;

        // Convert nonce Vec<u8> to [u8; 12]
        let nonce: [u8; 12] = nonce_vec.try_into().ok()?;

        // Get encryption service
        let encryption = self.encryption.as_ref()?;

        // Build encrypted data
        let encrypted = EncryptedData { ciphertext, nonce };

        // Decrypt (org_id None for BYOK user-level keys)
        match encryption
            .decrypt_api_key(provider.organization_id.as_deref(), &encrypted)
            .await
        {
            Ok(secret) => {
                debug_!(
                    provider_id = %provider.id,
                    "decrypted provider API key"
                );
                Some(secret.expose_secret().to_string())
            }
            Err(e) => {
                warn_!(
                    provider_id = %provider.id,
                    error = %e,
                    "failed to decrypt provider API key"
                );
                None
            }
        }
    }

    /// Forward a chat request with retry logic.
    ///
    /// Retries are controlled at the hooks layer, allowing:
    /// - Quota checks before each retry
    /// - Full visibility into retry attempts
    /// - Configurable retry behavior per endpoint
    async fn forward_with_retry(
        &self,
        request_id: &str,
        provider: &Provider,
        request: &ChatRequest,
        pipeline_ctx: &PipelineContext,
    ) -> Result<ChatResponse, ProviderError> {
        // Decrypt API key if provider has encrypted key
        let decrypted_key = self.decrypt_provider_key(provider).await;
        let mut last_error = None;
        let provider_name = &provider.provider_type;

        for attempt in 0..=self.retry_config.max_retries {
            // Before retry (skip for first attempt)
            if attempt > 0 {
                if !self.should_retry(pipeline_ctx, &last_error, attempt).await {
                    break;
                }
                let delay = self.retry_config.delay(attempt - 1);
                debug_!(
                    request_id = %request_id,
                    attempt = attempt,
                    delay_ms = delay.as_millis() as u64,
                    "retrying after delay"
                );
                tokio::time::sleep(delay).await;
            }

            let start = std::time::Instant::now();
            let result = self
                .forwarder
                .chat_once_with_key(provider, request, decrypted_key.as_deref())
                .await;

            // Record provider latency
            let latency_ms = start.elapsed().as_millis() as u64;
            metrics::record_provider_latency(provider_name, latency_ms);

            match result {
                Ok(resp) => {
                    if attempt > 0 {
                        info_!(
                            request_id = %request_id,
                            attempt = attempt,
                            "request succeeded after retry"
                        );
                    }
                    return Ok(resp);
                }
                Err(e) if DynamicForwarder::is_retryable_error(&e) => {
                    // Record provider error
                    metrics::record_provider_error(provider_name, Self::error_type(&e));
                    warn_!(
                        request_id = %request_id,
                        attempt = attempt,
                        error = %e,
                        "retryable error"
                    );
                    last_error = Some(e);
                }
                Err(e) => {
                    // Record provider error
                    metrics::record_provider_error(provider_name, Self::error_type(&e));
                    debug_!(
                        request_id = %request_id,
                        attempt = attempt,
                        error = %e,
                        "non-retryable error"
                    );
                    return Err(e);
                }
            }
        }

        Err(last_error.unwrap_or_else(|| ProviderError::Request("max retries exceeded".into())))
    }

    /// Map ProviderError to error type string for metrics.
    fn error_type(error: &ProviderError) -> &'static str {
        match error {
            ProviderError::Timeout => "timeout",
            ProviderError::RateLimited => "rate_limit",
            ProviderError::Auth(_) => "auth",
            ProviderError::Unavailable(_) => "unavailable",
            ProviderError::Request(_) => "request",
        }
    }

    /// Check if a retry should be attempted.
    async fn should_retry(
        &self,
        pipeline_ctx: &PipelineContext,
        error: &Option<ProviderError>,
        attempt: u32,
    ) -> bool {
        // Check quota headroom before retrying
        if let Some(auth) = pipeline_ctx.auth() {
            if !self.quota.retry_allowed(auth).await {
                warn_!(
                    request_id = %pipeline_ctx.request_id,
                    attempt = attempt,
                    "retry blocked: quota limit reached"
                );
                return false;
            }
        }

        // Check error type
        match error {
            Some(ProviderError::RateLimited) => {
                debug_!(attempt = attempt, "not retrying: rate limited by provider");
                false
            }
            Some(ProviderError::Auth(_)) => {
                debug_!(attempt = attempt, "not retrying: auth error");
                false
            }
            _ => true,
        }
    }

    /// Forward a streaming chat request with retry logic.
    ///
    /// Note: For streaming, retry only applies to the initial connection.
    /// Once streaming starts, retries are not possible.
    async fn forward_stream_with_retry(
        &self,
        request_id: &str,
        provider: &Provider,
        request: &ChatRequest,
        pipeline_ctx: &PipelineContext,
    ) -> Result<ChatStream, ProviderError> {
        // Decrypt API key if provider has encrypted key
        let decrypted_key = self.decrypt_provider_key(provider).await;
        let mut last_error = None;
        let provider_name = &provider.provider_type;

        for attempt in 0..=self.retry_config.max_retries {
            if attempt > 0 {
                if !self.should_retry(pipeline_ctx, &last_error, attempt).await {
                    break;
                }
                let delay = self.retry_config.delay(attempt - 1);
                debug_!(
                    request_id = %request_id,
                    attempt = attempt,
                    delay_ms = delay.as_millis() as u64,
                    "retrying stream after delay"
                );
                tokio::time::sleep(delay).await;
            }

            let start = std::time::Instant::now();
            let result = self
                .forwarder
                .chat_stream_with_key(provider, request, decrypted_key.as_deref())
                .await;

            // Record connection latency (time to first byte)
            let latency_ms = start.elapsed().as_millis() as u64;
            metrics::record_provider_latency(provider_name, latency_ms);

            match result {
                Ok(stream) => {
                    if attempt > 0 {
                        info_!(
                            request_id = %request_id,
                            attempt = attempt,
                            "stream succeeded after retry"
                        );
                    }
                    return Ok(stream);
                }
                Err(e) if DynamicForwarder::is_retryable_error(&e) => {
                    // Record provider error
                    metrics::record_provider_error(provider_name, Self::error_type(&e));
                    warn_!(
                        request_id = %request_id,
                        attempt = attempt,
                        error = %e,
                        "retryable stream error"
                    );
                    last_error = Some(e);
                }
                Err(e) => {
                    // Record provider error
                    metrics::record_provider_error(provider_name, Self::error_type(&e));
                    debug_!(
                        request_id = %request_id,
                        attempt = attempt,
                        error = %e,
                        "non-retryable stream error"
                    );
                    return Err(e);
                }
            }
        }

        Err(last_error.unwrap_or_else(|| ProviderError::Request("max retries exceeded".into())))
    }
}

#[async_trait]
impl Hooks for EnterpriseHooks {
    /// Called when a request is received.
    ///
    /// Creates initial pipeline context with API key.
    /// Performs signature verification if enabled.
    /// Actual authentication happens in before_forward via unified DAG pipeline.
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), OrthicError> {
        // Extract API key from extensions (must be set by caller)
        let api_key = ctx
            .extensions
            .get(ext_keys::API_KEY)
            .ok_or_else(|| OrthicError::unauthorized("API key not provided"))?
            .to_string();

        debug_!(
            request_id = %ctx.request_id,
            model = %ctx.model,
            "enterprise on_request: initializing context"
        );

        // Signature verification (if enabled)
        if let Some(ref verifier) = self.signature_verifier {
            if verifier.is_enabled() {
                // Extract signature data from extensions
                let method = ctx.extensions.get("http_method").unwrap_or("POST");
                let path = ctx
                    .extensions
                    .get("http_path")
                    .unwrap_or("/v1/chat/completions");
                let body_hash_hex = ctx
                    .extensions
                    .get("body_hash")
                    .ok_or_else(|| OrthicError::unauthorized("body hash missing"))?;
                let timestamp = ctx
                    .extensions
                    .get("sig_timestamp")
                    .ok_or_else(|| OrthicError::unauthorized("X-Signature-Timestamp required"))?;
                let nonce = ctx
                    .extensions
                    .get("sig_nonce")
                    .ok_or_else(|| OrthicError::unauthorized("X-Signature-Nonce required"))?;
                let signature = ctx
                    .extensions
                    .get("sig_value")
                    .ok_or_else(|| OrthicError::unauthorized("X-Signature required"))?;

                // Decode body hash from hex
                let body_hash = hex::decode(body_hash_hex)
                    .map_err(|_| OrthicError::internal("invalid body hash format"))?;

                let sig_data = SignatureData {
                    api_key: &api_key,
                    method,
                    path,
                    timestamp,
                    nonce,
                    body_hash: &body_hash,
                    signature,
                };

                verifier.verify(sig_data).await.map_err(|e| {
                    warn_!(
                        request_id = %ctx.request_id,
                        error = %e,
                        "signature verification failed"
                    );
                    OrthicError::unauthorized(e.to_string())
                })?;

                debug_!(
                    request_id = %ctx.request_id,
                    "signature verification passed"
                );
            }
        }

        // Create pipeline context with API key (auth happens in before_forward)
        let pipeline_ctx = PipelineContext::new(ctx.request_id.clone());
        pipeline_ctx.set_api_key(api_key);

        // Store context for before_forward
        self.store_context(&ctx.request_id, pipeline_ctx);

        info_!(
            request_id = %ctx.request_id,
            "enterprise on_request: context initialized"
        );

        Ok(())
    }

    /// Called before forwarding the request to the provider.
    ///
    /// Executes the unified DAG pipeline (auth + filter + quota + credit).
    /// Modifies request with actual model name.
    async fn before_forward(
        &self,
        ctx: &mut HookContext,
        request: &mut ChatRequest,
    ) -> Result<(), OrthicError> {
        let pipeline_ctx = self
            .get_context(&ctx.request_id)
            .ok_or_else(|| OrthicError::internal("request context not found"))?;

        // Set the request in context for AuthHandler to extract endpoint_id
        pipeline_ctx.set_request(request.clone());

        debug_!(
            request_id = %ctx.request_id,
            model = %request.model,
            "enterprise before_forward: executing unified DAG pipeline"
        );

        // Execute unified DAG pipeline (auth + filter + quota + credit)
        self.processor.run(&pipeline_ctx).await?;

        // Store additional context in HookContext extensions
        if let Some(auth) = pipeline_ctx.auth() {
            ctx.extensions
                .insert(ext_keys::ENDPOINT_ID, auth.endpoint.id.clone());
            ctx.extensions
                .insert(ext_keys::OWNER_ID, auth.api_key.owner_id.clone());
            ctx.extensions
                .insert(ext_keys::PROVIDER_ID, auth.provider.id.clone());
            ctx.extensions.insert(
                ext_keys::IS_BYOK,
                (auth.provider.source == "byok").to_string(),
            );
        }

        // Update request with actual model name (not endpoint ID)
        let actual_model = self.processor.model(&pipeline_ctx);
        request.model = actual_model.to_string();

        // Store updated context back
        self.update_context(&ctx.request_id, pipeline_ctx);

        info_!(
            request_id = %ctx.request_id,
            model = %request.model,
            "enterprise before_forward: DAG pipeline completed"
        );

        Ok(())
    }

    /// Called for each chunk in a streaming response.
    ///
    /// Refreshes context TTL to support long-running requests (e.g., deep research).
    async fn on_stream_chunk(&self, ctx: &HookContext, _chunk: &Bytes) -> Result<(), OrthicError> {
        // Refresh TTL for long-running streaming requests
        self.contexts.touch(&ctx.request_id);
        Ok(())
    }

    /// Called after the response completes successfully.
    ///
    /// Records usage and processes billing.
    async fn after_response(
        &self,
        ctx: &mut HookContext,
        usage: &Usage,
    ) -> Result<(), OrthicError> {
        let pipeline_ctx = match self.remove_context(&ctx.request_id) {
            Some(c) => c,
            None => {
                warn_!(request_id = %ctx.request_id, "context not found in after_response");
                return Ok(()); // Don't fail, just log
            }
        };

        debug_!(
            request_id = %ctx.request_id,
            input_tokens = usage.input_tokens,
            output_tokens = usage.output_tokens,
            "enterprise after_response: recording usage"
        );

        // Record token usage
        if let Err(e) = self
            .processor
            .record(&pipeline_ctx, usage.input_tokens, usage.output_tokens)
            .await
        {
            warn_!(error = %e, "failed to record usage");
        }

        // Process billing and finalize
        if let Err(e) = self.processor.finalize(&pipeline_ctx, "success").await {
            warn_!(error = %e, "billing finalization failed");
        }

        // Record token metrics
        if let Some(auth) = pipeline_ctx.auth() {
            metrics::record_tokens(
                &auth.provider.provider_type,
                &auth.endpoint.model,
                usage.input_tokens as u32,
                usage.output_tokens as u32,
            );
        }

        info_!(
            request_id = %ctx.request_id,
            input_tokens = usage.input_tokens,
            output_tokens = usage.output_tokens,
            "enterprise after_response: completed"
        );

        Ok(())
    }

    /// Called when an error occurs during request processing.
    ///
    /// Rolls back quota reservations and records the failure.
    async fn on_error(&self, ctx: &HookContext, error: &ProxyError) {
        debug_!(
            request_id = %ctx.request_id,
            error = %error,
            "enterprise on_error: handling error"
        );

        if let Some(pipeline_ctx) = self.remove_context(&ctx.request_id) {
            // Derive error code as string for logging
            let error_code = match error {
                ProxyError::Hook(e) => e.error_code().to_string(),
                ProxyError::Provider(_) => "8880004".to_string(), // ErrorCode::PROVIDER_ERROR
                ProxyError::Internal(_) => "8880001".to_string(), // ErrorCode::INTERNAL
            };

            // Handle error: rollback quota and record failure
            self.processor.on_error(&pipeline_ctx, &error_code).await;
        }

        warn_!(
            request_id = %ctx.request_id,
            error = %error,
            "enterprise on_error: completed"
        );
    }

    /// Forward non-streaming requests using DynamicForwarder with retry.
    ///
    /// Retry logic is handled at the hooks layer for full visibility and control.
    async fn forward_chat(
        &self,
        ctx: &HookContext,
        request: &ChatRequest,
    ) -> Option<Result<ChatResponse, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.request_id)?;

        debug_!(
            request_id = %ctx.request_id,
            model = %request.model,
            max_retries = self.retry_config.max_retries,
            "enterprise forward_chat with retry"
        );

        let auth = pipeline_ctx.auth()?;
        Some(
            self.forward_with_retry(&ctx.request_id, &auth.provider, request, &pipeline_ctx)
                .await,
        )
    }

    /// Forward streaming requests using DynamicForwarder with retry.
    ///
    /// Note: Retry only applies to initial connection establishment.
    async fn forward_chat_stream(
        &self,
        ctx: &HookContext,
        request: &ChatRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.request_id)?;

        debug_!(
            request_id = %ctx.request_id,
            model = %request.model,
            max_retries = self.retry_config.max_retries,
            "enterprise forward_chat_stream with retry"
        );

        let auth = pipeline_ctx.auth()?;
        Some(
            self.forward_stream_with_retry(&ctx.request_id, &auth.provider, request, &pipeline_ctx)
                .await,
        )
    }
}

/// Builder for creating EnterpriseHooks with all dependencies.
pub struct EnterpriseHooksBuilder {
    cached_store: Option<Arc<CachedStore>>,
    quota: Option<QuotaChecker>,
    billing: Option<BillingStore>,
}

impl EnterpriseHooksBuilder {
    pub fn new() -> Self {
        Self {
            cached_store: None,
            quota: None,
            billing: None,
        }
    }

    pub fn cached_store(mut self, cached_store: Arc<CachedStore>) -> Self {
        self.cached_store = Some(cached_store);
        self
    }

    pub fn quota(mut self, quota: QuotaChecker) -> Self {
        self.quota = Some(quota);
        self
    }

    pub fn billing(mut self, billing: BillingStore) -> Self {
        self.billing = Some(billing);
        self
    }

    pub fn build(self) -> Result<EnterpriseHooks, &'static str> {
        let cached_store = self.cached_store.ok_or("cached_store is required")?;
        let quota = self.quota.ok_or("quota is required")?;
        let billing = self.billing.ok_or("billing is required")?;

        Ok(EnterpriseHooks::new(cached_store, quota, billing))
    }
}

impl Default for EnterpriseHooksBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ext_keys() {
        assert_eq!(ext_keys::API_KEY, "api_key");
        assert_eq!(ext_keys::ENDPOINT_ID, "endpoint_id");
    }
}
