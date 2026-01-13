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
//! Uses GatewayCache for high-performance configuration lookups with
//! immediate cache invalidation via Redis Pub/Sub.

use crate::audit::AuditLogger;
use crate::config::HttpClientConfig;
use crate::context_store::ContextStore;
use crate::forwarder::DynamicForwarder;
use orthic_route_protocol::{BackoffStrategy, RetryConfig};
use crate::pipeline::{PipelineContext, PipelineProcessor};
use crate::quota::QuotaChecker;
use airlock_core::{HookContext, Hooks, ProxyError, Usage};
use airlock_providers::{ChatRequest, ChatResponse, ChatStream, ProviderError};
use async_trait::async_trait;
use bytes::Bytes;
use orthic_common::OrthicError;
use orthic_storage::{
    encryption::{EncryptedData, EncryptionService},
    BillingStore, GatewayCache, Provider,
};
use orthic_telemetry::{debug_, info_, metrics, warn_};
use secrecy::ExposeSecret;
use std::sync::Arc;

/// Keys for storing enterprise context in HookContext extensions.
mod ext_keys {
    pub const API_KEY: &str = "api_key";
    pub const ROUTE_ID: &str = "route_id";
    pub const WORKSPACE_ID: &str = "workspace_id";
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
    /// Active request contexts with TTL-based expiration.
    contexts: Arc<ContextStore>,
    /// Encryption service for Provider API keys.
    encryption: Arc<EncryptionService>,
}

impl EnterpriseHooks {
    /// Create new enterprise hooks with all required dependencies.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        gateway_cache: Arc<GatewayCache>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Arc<EncryptionService>,
        http_config: &HttpClientConfig,
        db_pool: orthic_storage::DbPool,
    ) -> Self {
        let contexts = Arc::new(ContextStore::new());
        contexts.start_cleanup_task();

        let forwarder = Arc::new(DynamicForwarder::with_config(http_config));

        // Create audit logger
        let audit_logger = Arc::new(AuditLogger::with_pool(db_pool));

        // Create processor with simplified constructor
        let processor = PipelineProcessor::new(
            gateway_cache,
            quota.clone(),
            billing,
            audit_logger,
        );

        Self {
            processor,
            forwarder,
            quota,
            contexts,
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
    fn get_context(&self, logid: &str) -> Option<PipelineContext> {
        self.contexts.get(logid)
    }

    /// Store PipelineContext for a request.
    fn store_context(&self, logid: &str, ctx: PipelineContext) {
        self.contexts.insert(logid, ctx);
    }

    /// Remove PipelineContext for a request.
    fn remove_context(&self, logid: &str) -> Option<PipelineContext> {
        self.contexts.remove(logid)
    }

    /// Calculate retry delay based on backoff strategy.
    fn calculate_delay(retry_config: &RetryConfig, attempt: u32) -> std::time::Duration {
        let delay_ms = match retry_config.backoff {
            BackoffStrategy::Fixed => retry_config.initial_backoff_ms,
            BackoffStrategy::Linear => {
                retry_config.initial_backoff_ms * (attempt as u64 + 1)
            }
            BackoffStrategy::Exponential => {
                retry_config.initial_backoff_ms * 2u64.pow(attempt)
            }
        };
        std::time::Duration::from_millis(delay_ms.min(retry_config.max_backoff_ms))
    }

    /// Get retry config from auth context.
    ///
    /// Returns None if no retry configuration is present, meaning no retries will be attempted.
    fn get_retry_config(pipeline_ctx: &PipelineContext) -> Option<RetryConfig> {
        pipeline_ctx.auth().and_then(|auth| {
            auth.parsed_config
                .routing
                .as_ref()
                .and_then(|r| r.retry.clone())
        })
    }

    /// Decrypt provider API key if encrypted.
    ///
    /// Returns the decrypted key string if the provider has an encrypted key.
    /// Returns None if no encrypted key data is present.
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

        // Build encrypted data
        let encrypted = EncryptedData { ciphertext, nonce };

        // Decrypt with org_id for org-scoped encryption keys
        let org_id = provider.organization_id.as_deref();
        match self
            .encryption
            .decrypt_api_key(org_id, &encrypted)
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
                    logid = %pipeline_ctx.logid,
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
}

#[async_trait]
impl Hooks for EnterpriseHooks {
    /// Called when a request is received.
    ///
    /// Creates initial pipeline context with API key.
    /// Actual authentication happens in before_forward via unified DAG pipeline.
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), OrthicError> {
        // Extract API key from extensions (must be set by caller)
        let api_key = ctx
            .extensions
            .get(ext_keys::API_KEY)
            .ok_or_else(|| OrthicError::unauthorized("API key not provided"))?
            .to_string();

        debug_!(
            logid = %ctx.logid,
            model = %ctx.model,
            "enterprise on_request: initializing context"
        );

        // Create pipeline context with API key (auth happens in before_forward)
        let pipeline_ctx = PipelineContext::new(ctx.logid.clone());
        pipeline_ctx.set_api_key(api_key);

        // Store context for before_forward
        self.store_context(&ctx.logid, pipeline_ctx);

        info_!(
            logid = %ctx.logid,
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
            .get_context(&ctx.logid)
            .ok_or_else(|| OrthicError::internal("request context not found"))?;

        // Set the request in context for AuthHandler to extract route_id
        pipeline_ctx.set_request(request.clone());

        debug_!(
            logid = %ctx.logid,
            model = %request.model,
            "enterprise before_forward: executing unified DAG pipeline"
        );

        // Execute unified DAG pipeline (auth + filter + quota + credit)
        self.processor.run(&pipeline_ctx).await?;

        // Store additional context in HookContext extensions
        if let Some(auth) = pipeline_ctx.auth() {
            ctx.extensions
                .insert(ext_keys::ROUTE_ID, auth.route.id.clone());
            ctx.extensions
                .insert(ext_keys::WORKSPACE_ID, auth.api_key.workspace_id.clone());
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
        self.store_context(&ctx.logid, pipeline_ctx);

        info_!(
            logid = %ctx.logid,
            model = %request.model,
            "enterprise before_forward: DAG pipeline completed"
        );

        Ok(())
    }

    /// Called for each chunk in a streaming response.
    ///
    /// Handles:
    /// - Context TTL refresh for long-running requests
    /// - Stream content accumulation for post-response processing
    /// - Per-chunk output guardrail checks (blocks if content needs blocking)
    async fn on_stream_chunk(&self, ctx: &HookContext, chunk: &Bytes) -> Result<(), OrthicError> {
        // Refresh TTL for long-running streaming requests
        self.contexts.touch(&ctx.logid);

        // Get pipeline context
        let pipeline_ctx = match self.get_context(&ctx.logid) {
            Some(c) => c,
            None => return Ok(()), // No context, pass through
        };

        // Try to extract text content from SSE chunk
        // SSE format: "data: {...}\n\n"
        let chunk_str = match std::str::from_utf8(chunk) {
            Ok(s) => s,
            Err(_) => return Ok(()), // Binary data, pass through
        };

        // Parse SSE data lines and extract content
        for line in chunk_str.lines() {
            if let Some(json_str) = line.strip_prefix("data: ") {
                if json_str == "[DONE]" {
                    continue;
                }

                // Parse as JSON to extract content
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(json_str) {
                    // Extract content from choices[0].delta.content
                    if let Some(content) = json
                        .get("choices")
                        .and_then(|c| c.get(0))
                        .and_then(|c| c.get("delta"))
                        .and_then(|d| d.get("content"))
                        .and_then(|c| c.as_str())
                    {
                        // Process the chunk content (accumulate + check)
                        if let Err(e) = self
                            .processor
                            .process_stream_chunk(&pipeline_ctx, content)
                            .await
                        {
                            // If processing returns an error, block the stream
                            warn_!(
                                logid = %ctx.logid,
                                error = %e,
                                "stream chunk blocked by guardrail"
                            );
                            return Err(e);
                        }
                    }
                }
            }
        }

        // Update context store with accumulated content
        self.store_context(&ctx.logid, pipeline_ctx);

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
        let pipeline_ctx = match self.remove_context(&ctx.logid) {
            Some(c) => c,
            None => {
                warn_!(logid = %ctx.logid, "context not found in after_response");
                return Ok(()); // Don't fail, just log
            }
        };

        debug_!(
            logid = %ctx.logid,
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

        // Record success metrics
        if let Some(auth) = pipeline_ctx.auth() {
            let duration_seconds = pipeline_ctx.elapsed_ms() as f64 / 1000.0;
            let streaming = ctx.extensions.get("streaming").map_or(false, |v| v == "true");

            // Calculate cost (placeholder - should come from billing service)
            let cost_micro_cents = 0u64; // TODO: Get from billing context

            metrics::record_success(
                &auth.api_key.organization_id,
                &auth.api_key.workspace_id,
                &auth.route.id,
                &auth.api_key.id,
                &auth.provider.provider_type,
                &auth.target.model,
                streaming,
                duration_seconds,
                usage.input_tokens as u32,
                usage.output_tokens as u32,
                cost_micro_cents,
            );

            // Decrement active requests
            metrics::dec_active_requests(
                &auth.api_key.organization_id,
                &auth.api_key.workspace_id,
                &auth.provider.provider_type,
            );
        }

        info_!(
            logid = %ctx.logid,
            input_tokens = usage.input_tokens,
            output_tokens = usage.output_tokens,
            "enterprise after_response: completed"
        );

        Ok(())
    }

    /// Called when an error occurs during request processing.
    ///
    /// Handles:
    /// - Quota rollback
    /// - Error usage recording via DAG pipeline
    /// - Metrics recording by error type
    /// - RouteConfig-based error logging
    async fn on_error(&self, ctx: &HookContext, error: &ProxyError) {
        // Categorize error for metrics and logging
        let (error_code, error_type, is_client_error) = match error {
            ProxyError::Hook(e) => {
                let code = e.error_code().to_string();
                let is_client = e.status().is_client_error();
                let err_type = if is_client { "client" } else { "server" };
                (code, err_type, is_client)
            }
            ProxyError::Provider(msg) => {
                let err_type = if msg.contains("rate") || msg.contains("429") {
                    "rate_limit"
                } else if msg.contains("auth") || msg.contains("401") || msg.contains("403") {
                    "auth"
                } else if msg.contains("timeout") {
                    "timeout"
                } else {
                    "provider"
                };
                ("8880004".to_string(), err_type, false)
            }
            ProxyError::Internal(_) => ("8880001".to_string(), "internal", false),
        };

        debug_!(
            logid = %ctx.logid,
            error_code = %error_code,
            error_type = error_type,
            is_client_error = is_client_error,
            "enterprise on_error: handling error"
        );

        if let Some(pipeline_ctx) = self.remove_context(&ctx.logid) {
            // Record error metrics
            if let Some(auth) = pipeline_ctx.auth() {
                let duration_seconds = pipeline_ctx.elapsed_ms() as f64 / 1000.0;
                let streaming = ctx.extensions.get("streaming").map_or(false, |v| v == "true");

                // Map error code to HTTP status
                let status_code: u16 = match error_type {
                    "rate_limit" => 429,
                    "auth" => 401,
                    "timeout" => 504,
                    "client" => 400,
                    _ => 500,
                };

                metrics::record_error(
                    &auth.api_key.organization_id,
                    &auth.api_key.workspace_id,
                    &auth.route.id,
                    &auth.api_key.id,
                    &auth.provider.provider_type,
                    &auth.target.model,
                    streaming,
                    duration_seconds,
                    error_type,
                    status_code,
                );

                // Decrement active requests
                metrics::dec_active_requests(
                    &auth.api_key.organization_id,
                    &auth.api_key.workspace_id,
                    &auth.provider.provider_type,
                );

                // Log accumulated stream content for debugging (if any)
                if let Some(stream_content) = pipeline_ctx.get::<String>("stream_content") {
                    if !stream_content.is_empty() {
                        debug_!(
                            logid = %ctx.logid,
                            content_len = stream_content.len(),
                            "stream error: accumulated content before failure"
                        );
                    }
                }

                // Check RouteConfig logging configuration
                let log_enabled = auth.parsed_config.logging.as_ref().map_or(true, |l| l.enabled.unwrap_or(true));
                if log_enabled {
                    info_!(
                        logid = %ctx.logid,
                        route_id = %auth.route.id,
                        provider = %auth.provider.provider_type,
                        model = %auth.target.model,
                        error_code = %error_code,
                        error_type = error_type,
                        latency_ms = pipeline_ctx.elapsed_ms(),
                        "request failed"
                    );
                }
            }

            // Handle error: rollback quota and record failure via DAG pipeline
            self.processor.on_error(&pipeline_ctx, &error_code).await;
        }

        // Final warning log
        warn_!(
            logid = %ctx.logid,
            error = %error,
            error_type = error_type,
            "enterprise on_error: completed"
        );
    }

    /// Forward non-streaming requests using DynamicForwarder with optional retry.
    ///
    /// Retry logic is handled at the hooks layer for full visibility and control.
    /// If no retry config is present, only a single attempt is made.
    async fn forward_chat(
        &self,
        ctx: &HookContext,
        request: &ChatRequest,
    ) -> Option<Result<ChatResponse, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.logid)?;
        let auth = pipeline_ctx.auth()?;
        let provider = &auth.provider;

        // Decrypt provider API key if encrypted
        let decrypted_key = self.decrypt_provider_key(provider).await;
        let decrypted_key_ref = decrypted_key.as_deref();

        // Get retry config - None means single attempt only
        let retry_config = Self::get_retry_config(&pipeline_ctx);

        // Increment active requests
        metrics::inc_active_requests(
            &auth.api_key.organization_id,
            &auth.api_key.workspace_id,
            &provider.provider_type,
        );

        match retry_config {
            None => {
                // No retry config - single attempt
                debug_!(
                    logid = %ctx.logid,
                    model = %request.model,
                    "forward_chat: single attempt (no retry config)"
                );

                let result = self
                    .forwarder
                    .chat_once(provider, request, decrypted_key_ref)
                    .await;

                Some(result)
            }
            Some(retry_config) => {
                // Retry logic with backoff
                let max_attempts = retry_config.max_attempts;
                debug_!(
                    logid = %ctx.logid,
                    model = %request.model,
                    max_attempts = max_attempts,
                    "forward_chat: with retry"
                );

                let mut last_error: Option<ProviderError> = None;

                for attempt in 0..max_attempts {
                    // Check if we should retry (quota, error type)
                    if attempt > 0 && !self.should_retry(&pipeline_ctx, &last_error, attempt).await {
                        break;
                    }

                    // Apply backoff delay for retries
                    if attempt > 0 {
                        let delay = Self::calculate_delay(&retry_config, attempt - 1);
                        debug_!(
                            logid = %ctx.logid,
                            attempt = attempt,
                            delay_ms = delay.as_millis(),
                            "retrying after backoff"
                        );
                        tokio::time::sleep(delay).await;
                    }

                    let result = self
                        .forwarder
                        .chat_once(provider, request, decrypted_key_ref)
                        .await;

                    match result {
                        Ok(response) => {
                            if attempt > 0 {
                                info_!(
                                    logid = %ctx.logid,
                                    attempt = attempt + 1,
                                    "request succeeded after retry"
                                );
                            }
                            return Some(Ok(response));
                        }
                        Err(e) => {
                            warn_!(
                                logid = %ctx.logid,
                                attempt = attempt + 1,
                                max_attempts = max_attempts,
                                error = %e,
                                "request failed"
                            );

                            // Record retry metric
                            if attempt < max_attempts - 1 {
                                metrics::record_retry(
                                    &auth.api_key.organization_id,
                                    &auth.api_key.workspace_id,
                                    &auth.route.id,
                                    &provider.provider_type,
                                    attempt + 1,
                                    Self::error_type(&e),
                                );
                            }

                            // Check if error is retryable
                            if !DynamicForwarder::is_retryable_error(&e) {
                                return Some(Err(e));
                            }
                            last_error = Some(e);
                        }
                    }
                }

                // All retries exhausted
                Some(Err(last_error.unwrap_or(ProviderError::Request("max retries exceeded".into()))))
            }
        }
    }

    /// Forward streaming requests using DynamicForwarder with optional retry.
    ///
    /// Note: Retry only applies to initial connection establishment.
    /// If no retry config is present, only a single attempt is made.
    async fn forward_chat_stream(
        &self,
        ctx: &HookContext,
        request: &ChatRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.logid)?;
        let auth = pipeline_ctx.auth()?;
        let provider = &auth.provider;

        // Decrypt provider API key if encrypted
        let decrypted_key = self.decrypt_provider_key(provider).await;
        let decrypted_key_ref = decrypted_key.as_deref();

        // Get retry config - None means single attempt only
        let retry_config = Self::get_retry_config(&pipeline_ctx);

        // Increment active requests
        metrics::inc_active_requests(
            &auth.api_key.organization_id,
            &auth.api_key.workspace_id,
            &provider.provider_type,
        );

        match retry_config {
            None => {
                // No retry config - single attempt
                debug_!(
                    logid = %ctx.logid,
                    model = %request.model,
                    "forward_chat_stream: single attempt (no retry config)"
                );

                let result = self
                    .forwarder
                    .chat_stream(provider, request, decrypted_key_ref)
                    .await;

                Some(result)
            }
            Some(retry_config) => {
                // Retry logic with backoff (only for connection establishment)
                let max_attempts = retry_config.max_attempts;
                debug_!(
                    logid = %ctx.logid,
                    model = %request.model,
                    max_attempts = max_attempts,
                    "forward_chat_stream: with retry"
                );

                let mut last_error: Option<ProviderError> = None;

                for attempt in 0..max_attempts {
                    // Check if we should retry (quota, error type)
                    if attempt > 0 && !self.should_retry(&pipeline_ctx, &last_error, attempt).await {
                        break;
                    }

                    // Apply backoff delay for retries
                    if attempt > 0 {
                        let delay = Self::calculate_delay(&retry_config, attempt - 1);
                        debug_!(
                            logid = %ctx.logid,
                            attempt = attempt,
                            delay_ms = delay.as_millis(),
                            "stream retrying after backoff"
                        );
                        tokio::time::sleep(delay).await;
                    }

                    let result = self
                        .forwarder
                        .chat_stream(provider, request, decrypted_key_ref)
                        .await;

                    match result {
                        Ok(stream) => {
                            if attempt > 0 {
                                info_!(
                                    logid = %ctx.logid,
                                    attempt = attempt + 1,
                                    "stream connection established after retry"
                                );
                            }
                            return Some(Ok(stream));
                        }
                        Err(e) => {
                            warn_!(
                                logid = %ctx.logid,
                                attempt = attempt + 1,
                                max_attempts = max_attempts,
                                error = %e,
                                "stream connection failed"
                            );

                            // Record retry metric
                            if attempt < max_attempts - 1 {
                                metrics::record_retry(
                                    &auth.api_key.organization_id,
                                    &auth.api_key.workspace_id,
                                    &auth.route.id,
                                    &provider.provider_type,
                                    attempt + 1,
                                    Self::error_type(&e),
                                );
                            }

                            // Check if error is retryable
                            if !DynamicForwarder::is_retryable_error(&e) {
                                return Some(Err(e));
                            }
                            last_error = Some(e);
                        }
                    }
                }

                // All retries exhausted
                Some(Err(last_error.unwrap_or(ProviderError::Request("max retries exceeded".into()))))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ext_keys() {
        assert_eq!(ext_keys::API_KEY, "api_key");
        assert_eq!(ext_keys::ROUTE_ID, "route_id");
    }
}
