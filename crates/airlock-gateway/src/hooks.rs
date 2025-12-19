//! Enterprise hooks implementation.
//!
//! Implements the `airlock_core::Hooks` trait with full enterprise features:
//! - API key authentication
//! - Quota checking (RPM, TPM, TPD)
//! - Credit checking (Platform mode)
//! - Billing and usage recording
//!
//! This bridges `airlock_core::ProxyService` with enterprise functionality.

use crate::context_store::ContextStore;
use crate::forwarder::DynamicForwarder;
use crate::pipeline::{PipelineContext, PipelineError, PipelineProcessor};
use crate::quota::QuotaChecker;
use airlock_core::{HookContext, HookError, Hooks, ProxyError, Usage};
use airlock_providers::{ChatRequest, ChatResponse, ChatStream, ProviderError};
use async_trait::async_trait;
use bytes::Bytes;
use orthic_storage::{BillingStore, Store};
use orthic_telemetry::{debug_, info_, warn_};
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
pub struct EnterpriseHooks {
    processor: PipelineProcessor,
    forwarder: Arc<DynamicForwarder>,
    /// Active request contexts with TTL-based expiration.
    contexts: Arc<ContextStore>,
}

impl EnterpriseHooks {
    /// Create new enterprise hooks.
    pub fn new(store: Store, quota: QuotaChecker, billing: BillingStore) -> Self {
        let contexts = Arc::new(ContextStore::new());
        contexts.start_cleanup_task();

        Self {
            processor: PipelineProcessor::new(store, quota, billing),
            forwarder: Arc::new(DynamicForwarder::new()),
            contexts,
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

    /// Get PipelineContext for a request.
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

    /// Convert PipelineError to HookError.
    fn pipeline_error_to_hook_error(e: &PipelineError) -> HookError {
        HookError::with_code(e.error_code(), e.to_string(), e.status_code())
    }
}

#[async_trait]
impl Hooks for EnterpriseHooks {
    /// Called when a request is received.
    ///
    /// Creates initial pipeline context with API key.
    /// Actual authentication happens in before_forward via unified DAG pipeline.
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), HookError> {
        // Extract API key from extensions (must be set by caller)
        let api_key = ctx
            .extensions
            .get(ext_keys::API_KEY)
            .ok_or_else(|| HookError::unauthorized("API key not provided"))?
            .to_string();

        debug_!(
            request_id = %ctx.request_id,
            model = %ctx.model,
            "enterprise on_request: initializing context"
        );

        // Create pipeline context with API key (auth happens in before_forward)
        let mut pipeline_ctx = PipelineContext::new(ctx.request_id.clone());
        pipeline_ctx.api_key = Some(api_key);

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
    ) -> Result<(), HookError> {
        let mut pipeline_ctx = self
            .get_context(&ctx.request_id)
            .ok_or_else(|| HookError::internal("request context not found"))?;

        // Set the request in context for AuthHandler to extract endpoint_id
        pipeline_ctx.request = Some(request.clone());

        debug_!(
            request_id = %ctx.request_id,
            model = %request.model,
            "enterprise before_forward: executing unified DAG pipeline"
        );

        // Execute unified DAG pipeline (auth + filter + quota + credit)
        self.processor
            .run(&mut pipeline_ctx)
            .await
            .map_err(|e| Self::pipeline_error_to_hook_error(&e))?;

        // Store additional context in HookContext extensions
        if let Some(auth) = &pipeline_ctx.auth {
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
        let actual_model = self.processor.model(&pipeline_ctx).to_string();
        request.model = actual_model;

        // Clear request from context to free memory (only needed for filtering)
        pipeline_ctx.clear_request();

        // Update stored context (may have changed due to fallback)
        self.store_context(&ctx.request_id, pipeline_ctx);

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
    async fn on_stream_chunk(&self, ctx: &HookContext, _chunk: &Bytes) -> Result<(), HookError> {
        // Refresh TTL for long-running streaming requests
        self.contexts.touch(&ctx.request_id);
        Ok(())
    }

    /// Called after the response completes successfully.
    ///
    /// Records usage and processes billing.
    async fn after_response(&self, ctx: &mut HookContext, usage: &Usage) -> Result<(), HookError> {
        let mut pipeline_ctx = match self.remove_context(&ctx.request_id) {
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
            .record(&mut pipeline_ctx, usage.input_tokens, usage.output_tokens)
            .await
        {
            warn_!(error = %e, "failed to record usage");
        }

        // Process billing and finalize
        if let Err(e) = self.processor.finalize(&mut pipeline_ctx, "success").await {
            warn_!(error = %e, "billing finalization failed");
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

        if let Some(mut pipeline_ctx) = self.remove_context(&ctx.request_id) {
            // Derive error code as string for logging
            let error_code = match error {
                ProxyError::Hook(e) => e.code.to_string(),
                ProxyError::Provider(_) => "8880004".to_string(), // ErrorCode::PROVIDER_ERROR
                ProxyError::Internal(_) => "8880001".to_string(), // ErrorCode::INTERNAL
            };

            // Handle error: rollback quota and record failure
            self.processor.on_error(&mut pipeline_ctx, &error_code).await;
        }

        warn_!(
            request_id = %ctx.request_id,
            error = %error,
            "enterprise on_error: completed"
        );
    }

    /// Forward non-streaming requests using DynamicForwarder.
    async fn forward_chat(
        &self,
        ctx: &HookContext,
        request: &ChatRequest,
    ) -> Option<Result<ChatResponse, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.request_id)?;

        debug_!(
            request_id = %ctx.request_id,
            model = %request.model,
            "enterprise forward_chat"
        );

        let provider = pipeline_ctx.auth.as_ref().map(|a| &a.provider)?;
        Some(self.forwarder.chat(provider, request).await)
    }

    /// Forward streaming requests using DynamicForwarder.
    async fn forward_chat_stream(
        &self,
        ctx: &HookContext,
        request: &ChatRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        let pipeline_ctx = self.get_context(&ctx.request_id)?;

        debug_!(
            request_id = %ctx.request_id,
            model = %request.model,
            "enterprise forward_chat_stream"
        );

        let provider = pipeline_ctx.auth.as_ref().map(|a| &a.provider)?;
        Some(self.forwarder.chat_stream(provider, request).await)
    }
}

/// Builder for creating EnterpriseHooks with all dependencies.
pub struct EnterpriseHooksBuilder {
    store: Option<Store>,
    quota: Option<QuotaChecker>,
    billing: Option<BillingStore>,
}

impl EnterpriseHooksBuilder {
    pub fn new() -> Self {
        Self {
            store: None,
            quota: None,
            billing: None,
        }
    }

    pub fn store(mut self, store: Store) -> Self {
        self.store = Some(store);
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
        let store = self.store.ok_or("store is required")?;
        let quota = self.quota.ok_or("quota is required")?;
        let billing = self.billing.ok_or("billing is required")?;

        Ok(EnterpriseHooks::new(store, quota, billing))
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
