//! Provider forwarding with retry logic.
//!
//! Handles forwarding requests to providers with:
//! - Exponential/linear/fixed backoff retry
//! - Quota-aware retry decisions
//! - Cache hit detection and response
//! - Sidecar proxy mode for secure API key handling

use crate::forwarder::DynamicForwarder;
use crate::pipeline::handlers::provider_key::get_selected_provider_key;
use crate::pipeline::handlers::CachedResponse;
use crate::pipeline::PipelineContext;
use crate::quota::QuotaChecker;
use crate::sidecar::{ForwardResponse, OptionalSidecar};
use bytes::Bytes;
use futures::StreamExt;
use http::StatusCode;
use orthic_providers::{ChatStream, ProviderError, UniversalRequest, UniversalResponse};
use orthic_route_protocol::{BackoffStrategy, RetryConfig};
use orthic_storage::{
    encryption::{EncryptedData, EncryptionService},
    Provider, ProviderKey,
};
use orthic_telemetry::{debug_, info_, metrics, warn_};
use secrecy::{zeroize::Zeroizing, ExposeSecret};
use std::collections::HashMap;
use std::sync::Arc;
use tokio_stream::wrappers::ReceiverStream;

/// Forwarding service with retry support.
pub struct ForwardService {
    forwarder: Arc<DynamicForwarder>,
    quota: QuotaChecker,
    encryption: Arc<EncryptionService>,
    /// Optional Sidecar for secure decryption.
    sidecar: OptionalSidecar,
}

impl ForwardService {
    /// Create a new forward service.
    pub fn new(
        forwarder: Arc<DynamicForwarder>,
        quota: QuotaChecker,
        encryption: Arc<EncryptionService>,
        sidecar: OptionalSidecar,
    ) -> Self {
        Self {
            forwarder,
            quota,
            encryption,
            sidecar,
        }
    }

    /// Get the forwarder reference.
    pub fn forwarder(&self) -> Arc<DynamicForwarder> {
        self.forwarder.clone()
    }

    /// Forward a non-streaming chat request with optional retry.
    ///
    /// Security: When Sidecar is available and healthy, uses proxy mode where
    /// plaintext API keys never leave the Sidecar process.
    pub async fn forward_chat(
        &self,
        logid: &str,
        pipeline_ctx: &PipelineContext,
        request: &UniversalRequest,
    ) -> Option<Result<UniversalResponse, ProviderError>> {
        // Check for cache hit - return cached response without forwarding
        if pipeline_ctx.get::<bool>("cache_hit").unwrap_or(false) {
            if let Some(cached) = pipeline_ctx.get::<CachedResponse>("cached_response") {
                debug_!(
                    logid = %logid,
                    model = %cached.model,
                    "returning cached response (cache hit)"
                );
                match orthic_providers::wire::parse_openai_response_str(&cached.body) {
                    Ok(response) => return Some(Ok(response)),
                    Err(e) => {
                        warn_!(
                            logid = %logid,
                            error = %e,
                            "failed to parse cached response, falling through to provider"
                        );
                    }
                }
            }
        }

        let auth = pipeline_ctx.auth()?;
        let provider = &auth.provider;

        // Increment active requests
        metrics::inc_active_requests(
            &auth.api_key.organization_id,
            &auth.api_key.workspace_id,
            &provider.provider_type,
        );

        // Try Sidecar proxy mode first (most secure - plaintext keys never leave Sidecar)
        if self.sidecar.is_enabled() && self.sidecar.is_healthy() {
            debug_!(
                logid = %logid,
                model = %request.model,
                "forward_chat: using sidecar proxy mode (secure)"
            );

            // Get selected provider key (from extension or auth context)
            let selected_key = get_selected_provider_key(pipeline_ctx);
            if let Some(result) = self
                .forward_via_sidecar(provider, selected_key.as_ref(), request)
                .await
            {
                return Some(result);
            }
            // Fall through to legacy mode if Sidecar proxy failed
            warn_!(
                logid = %logid,
                "sidecar proxy unavailable, falling back to legacy mode"
            );
        }

        // Legacy mode: decrypt key and pass to forwarder
        // Get selected provider key (from extension or auth context)
        let selected_key = get_selected_provider_key(pipeline_ctx);
        let decrypted_key = match &selected_key {
            Some(provider_key) => self.decrypt_key_from_provider_key(provider_key).await,
            None => self.decrypt_provider_key(provider).await,
        };
        let decrypted_key_ref = decrypted_key.as_ref().map(|k| k.as_str());

        // Get retry config - None means single attempt only
        let retry_config = Self::get_retry_config(pipeline_ctx);

        match retry_config {
            None => {
                debug_!(
                    logid = %logid,
                    model = %request.model,
                    "forward_chat: single attempt (legacy mode)"
                );
                let t0 = std::time::Instant::now();
                let result = self
                    .forwarder
                    .chat_once(provider, request, decrypted_key_ref)
                    .await;
                pipeline_ctx.insert("provider_request_ms", t0.elapsed().as_millis() as u64);
                Some(result)
            }
            Some(retry_config) => {
                self.forward_chat_with_retry(
                    logid,
                    pipeline_ctx,
                    provider,
                    request,
                    decrypted_key_ref,
                    &retry_config,
                )
                .await
            }
        }
    }

    /// Forward a streaming chat request with optional retry.
    ///
    /// Security: When Sidecar is available and healthy, uses proxy mode where
    /// plaintext API keys never leave the Sidecar process.
    pub async fn forward_chat_stream(
        &self,
        logid: &str,
        pipeline_ctx: &PipelineContext,
        request: &UniversalRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        // Check for cache hit - return cached response as a stream
        if pipeline_ctx.get::<bool>("cache_hit").unwrap_or(false) {
            if let Some(cached) = pipeline_ctx.get::<CachedResponse>("cached_response") {
                debug_!(
                    logid = %logid,
                    model = %cached.model,
                    "returning cached response as stream (cache hit)"
                );
                let sse_data = format!("data: {}\n\ndata: [DONE]\n\n", cached.body);
                let stream = futures::stream::once(async move { Ok(Bytes::from(sse_data)) });
                return Some(Ok(Box::pin(stream)));
            }
        }

        let auth = pipeline_ctx.auth()?;
        let provider = &auth.provider;

        // Increment active requests
        metrics::inc_active_requests(
            &auth.api_key.organization_id,
            &auth.api_key.workspace_id,
            &provider.provider_type,
        );

        // Try Sidecar proxy mode first (most secure - plaintext keys never leave Sidecar)
        if self.sidecar.is_enabled() && self.sidecar.is_healthy() {
            debug_!(
                logid = %logid,
                model = %request.model,
                "forward_chat_stream: using sidecar proxy mode (secure)"
            );

            // Get selected provider key (from extension or auth context)
            let selected_key = get_selected_provider_key(pipeline_ctx);
            if let Some(result) = self
                .forward_stream_via_sidecar(provider, selected_key.as_ref(), request)
                .await
            {
                return Some(result);
            }
            // Fall through to legacy mode if Sidecar proxy failed
            warn_!(
                logid = %logid,
                "sidecar stream proxy unavailable, falling back to legacy mode"
            );
        }

        // Legacy mode: decrypt key and pass to forwarder
        // Get selected provider key (from extension or auth context)
        let selected_key = get_selected_provider_key(pipeline_ctx);
        let decrypted_key = match &selected_key {
            Some(provider_key) => self.decrypt_key_from_provider_key(provider_key).await,
            None => self.decrypt_provider_key(provider).await,
        };
        let decrypted_key_ref = decrypted_key.as_ref().map(|k| k.as_str());

        // Get retry config - None means single attempt only
        let retry_config = Self::get_retry_config(pipeline_ctx);

        match retry_config {
            None => {
                debug_!(
                    logid = %logid,
                    model = %request.model,
                    "forward_chat_stream: single attempt (legacy mode)"
                );
                let t0 = std::time::Instant::now();
                let result = self
                    .forwarder
                    .chat_stream(provider, request, decrypted_key_ref)
                    .await;
                pipeline_ctx.insert("provider_request_ms", t0.elapsed().as_millis() as u64);
                Some(result)
            }
            Some(retry_config) => {
                self.forward_stream_with_retry(
                    logid,
                    pipeline_ctx,
                    provider,
                    request,
                    decrypted_key_ref,
                    &retry_config,
                )
                .await
            }
        }
    }

    // ========================================================================
    // Sidecar Proxy Mode (Most Secure)
    // ========================================================================

    /// Forward a non-streaming request via Sidecar proxy.
    ///
    /// Returns Some(Ok(response)) on success, or None if Sidecar is not available
    /// or encountered an error (caller should fallback to legacy mode).
    ///
    /// This method is designed to minimize user impact during sidecar state transitions:
    /// - On sidecar infrastructure errors → returns None to trigger fallback
    /// - On provider errors (401, 429, etc.) → returns Some(Ok/Err) with provider response
    async fn forward_via_sidecar(
        &self,
        provider: &Provider,
        provider_key: Option<&ProviderKey>,
        request: &UniversalRequest,
    ) -> Option<Result<UniversalResponse, ProviderError>> {
        // Get encrypted key info
        let (key_id, org_id, encrypted_key, key_nonce) = if let Some(pk) = provider_key {
            (
                pk.id.as_str(),
                Some(pk.organization_id.as_str()),
                pk.encrypted_key.as_str(),
                pk.key_nonce.as_str(),
            )
        } else {
            let enc_key = provider.api_key_encrypted.as_ref()?;
            let nonce = provider.api_key_nonce.as_ref()?;
            (
                provider.id.as_str(),
                provider.organization_id.as_deref(),
                enc_key.as_str(),
                nonce.as_str(),
            )
        };

        // Determine provider format
        let is_responses = DynamicForwarder::is_responses_provider(provider);
        let is_gemini = DynamicForwarder::is_gemini_provider(provider);
        let is_anthropic = DynamicForwarder::is_anthropic_provider(provider);

        // Build endpoint URL
        // Sanitize model name for Gemini URL path to prevent path injection.
        let sanitized_model = sanitize_path_segment(&request.model);
        let endpoint_url = if is_responses {
            format!("{}/v1/responses", provider.base_url.trim_end_matches('/'))
        } else if is_gemini {
            format!(
                "{}/v1beta/models/{}:generateContent",
                provider.base_url.trim_end_matches('/'),
                sanitized_model
            )
        } else if is_anthropic {
            format!("{}/v1/messages", provider.base_url.trim_end_matches('/'))
        } else {
            format!(
                "{}/chat/completions",
                provider.base_url.trim_end_matches('/')
            )
        };

        // Build headers (auth will be added by Sidecar)
        let mut headers = HashMap::new();
        headers.insert("content-type".to_string(), "application/json".to_string());
        // Gemini uses x-goog-api-key (Sidecar must set it via auth_header_name)
        if is_gemini {
            headers.insert("x-goog-api-key-mode".to_string(), "true".to_string());
        }
        // Anthropic uses x-api-key + anthropic-version
        if is_anthropic {
            headers.insert("x-api-key-mode".to_string(), "true".to_string());
            headers.insert("anthropic-version".to_string(), "2023-06-01".to_string());
        }

        // Serialize request body via wire layer
        let body = if is_responses {
            match orthic_providers::wire::to_responses_request_body(request) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize responses request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        } else if is_gemini {
            match orthic_providers::wire::to_gemini_request_body(request) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize gemini request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        } else if is_anthropic {
            match orthic_providers::wire::to_anthropic_request_body(request) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize anthropic request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        } else {
            match orthic_providers::wire::to_openai_request_body(request) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        };

        // Forward via Sidecar
        let result = self
            .sidecar
            .forward_request(
                key_id,
                org_id,
                encrypted_key,
                key_nonce,
                &endpoint_url,
                headers,
                body,
                Some(30000), // 30 second timeout
            )
            .await?;

        let model_for_parse = request.model.clone();
        match result {
            Ok(response) => {
                // Sidecar request succeeded - reset failure counter
                self.sidecar.report_request_success();
                Some(Self::parse_sidecar_response(
                    response,
                    is_responses,
                    is_gemini,
                    is_anthropic,
                    &model_for_parse,
                ))
            }
            Err(e) => {
                // Sidecar infrastructure error - report failure and fallback to legacy mode
                // This minimizes user impact: they won't see "sidecar: connection failed"
                // errors, instead the request will be retried via legacy mode
                warn_!(
                    error = %e,
                    "sidecar proxy request failed, falling back to legacy mode"
                );
                self.sidecar.report_request_failure(&e.to_string());
                None // Return None to trigger fallback
            }
        }
    }

    /// Forward a streaming request via Sidecar proxy.
    ///
    /// Returns Some(Ok(stream)) on success, or None if Sidecar is not available
    /// or encountered an error establishing the stream (caller should fallback).
    ///
    /// Note: Once streaming starts, mid-stream errors cannot trigger fallback
    /// and will be propagated to the client. This design prioritizes minimizing
    /// user impact for connection/setup errors while maintaining stream integrity.
    async fn forward_stream_via_sidecar(
        &self,
        provider: &Provider,
        provider_key: Option<&ProviderKey>,
        request: &UniversalRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        // Get encrypted key info
        let (key_id, org_id, encrypted_key, key_nonce) = if let Some(pk) = provider_key {
            (
                pk.id.as_str(),
                Some(pk.organization_id.as_str()),
                pk.encrypted_key.as_str(),
                pk.key_nonce.as_str(),
            )
        } else {
            let enc_key = provider.api_key_encrypted.as_ref()?;
            let nonce = provider.api_key_nonce.as_ref()?;
            (
                provider.id.as_str(),
                provider.organization_id.as_deref(),
                enc_key.as_str(),
                nonce.as_str(),
            )
        };

        // Determine provider format
        let is_responses = DynamicForwarder::is_responses_provider(provider);
        let is_gemini = DynamicForwarder::is_gemini_provider(provider);
        let is_anthropic = DynamicForwarder::is_anthropic_provider(provider);

        // Build endpoint URL
        let sanitized_model = sanitize_path_segment(&request.model);
        let endpoint_url = if is_responses {
            format!("{}/v1/responses", provider.base_url.trim_end_matches('/'))
        } else if is_gemini {
            format!(
                "{}/v1beta/models/{}:streamGenerateContent?alt=sse",
                provider.base_url.trim_end_matches('/'),
                sanitized_model
            )
        } else if is_anthropic {
            format!("{}/v1/messages", provider.base_url.trim_end_matches('/'))
        } else {
            format!(
                "{}/chat/completions",
                provider.base_url.trim_end_matches('/')
            )
        };

        // Build headers
        let mut headers = HashMap::new();
        headers.insert("content-type".to_string(), "application/json".to_string());
        if is_gemini {
            headers.insert("x-goog-api-key-mode".to_string(), "true".to_string());
        }
        if is_anthropic {
            headers.insert("x-api-key-mode".to_string(), "true".to_string());
            headers.insert("anthropic-version".to_string(), "2023-06-01".to_string());
        }

        // Serialize request body with stream=true
        let body = if is_responses {
            // For Responses API: serialize then inject stream=true
            let base_body = match orthic_providers::wire::to_responses_request_body(request) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize responses stream request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            };
            let mut val: serde_json::Value = match serde_json::from_slice(&base_body) {
                Ok(v) => v,
                Err(e) => {
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            };
            val["stream"] = serde_json::Value::Bool(true);
            match serde_json::to_vec(&val) {
                Ok(b) => b,
                Err(e) => {
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        } else if is_gemini {
            // Gemini streaming uses same body (streaming is in the URL)
            match orthic_providers::wire::to_gemini_request_body(request) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize gemini stream request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        } else if is_anthropic {
            // Anthropic: stream=true is in the body
            let mut stream_req = request.clone();
            stream_req.stream = true;
            match orthic_providers::wire::to_anthropic_request_body(&stream_req) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize anthropic stream request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        } else {
            let mut stream_req = request.clone();
            stream_req.stream = true;
            match orthic_providers::wire::to_openai_request_body(&stream_req) {
                Ok(b) => b,
                Err(e) => {
                    warn_!(error = %e, "failed to serialize stream request for sidecar proxy");
                    return Some(Err(ProviderError::Request(e.to_string())));
                }
            }
        };

        // Forward via Sidecar
        let result = self
            .sidecar
            .forward_stream_request(
                key_id,
                org_id,
                encrypted_key,
                key_nonce,
                &endpoint_url,
                headers,
                body,
                Some(60000), // 60 second timeout for streaming
            )
            .await?;

        // Capture model for potential Responses SSE conversion
        let model_for_stream = request.model.clone();

        match result {
            Ok(sidecar_stream) => {
                // Sidecar stream established - reset failure counter
                self.sidecar.report_request_success();

                // Convert SidecarError stream to ProviderError stream
                // Use a channel to ensure the stream is Send + Sync
                let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, ProviderError>>(64);
                let key_id_for_task = key_id.to_string();
                let sidecar = self.sidecar.clone();

                // SseLineBuffer prevents data loss from TCP chunk splitting
                // for non-OpenAI formats that need line-based SSE parsing.
                let needs_conversion = is_responses || is_gemini || is_anthropic;
                tokio::spawn(async move {
                    let mut sidecar_stream = sidecar_stream;
                    let mut line_buf = orthic_providers::wire::stream::SseLineBuffer::new();
                    while let Some(result) = sidecar_stream.next().await {
                        match result {
                            Ok(bytes) => {
                                // Buffer raw TCP chunks into complete SSE lines
                                // before converting, to prevent split-line data loss.
                                // OpenAI passthrough skips buffering (handled downstream).
                                let chunk = if needs_conversion {
                                    match line_buf.feed(&bytes) {
                                        Some(complete) => complete,
                                        None => continue,
                                    }
                                } else {
                                    bytes.to_vec()
                                };

                                let converted = if is_responses {
                                    orthic_providers::wire::stream::convert_responses_sse_to_openai(
                                        &chunk,
                                        &model_for_stream,
                                    )
                                } else if is_gemini {
                                    orthic_providers::wire::stream::convert_gemini_sse_to_openai(
                                        &chunk,
                                        &model_for_stream,
                                    )
                                } else if is_anthropic {
                                    orthic_providers::wire::stream::convert_anthropic_sse_to_openai(
                                        &chunk,
                                        &model_for_stream,
                                    )
                                } else {
                                    Bytes::from(chunk)
                                };

                                if tx.send(Ok(converted)).await.is_err() {
                                    break;
                                }
                            }
                            Err(e) => {
                                // Mid-stream error - report failure but can't fallback
                                // (we've already started streaming to client)
                                warn_!(
                                    key_id = %key_id_for_task,
                                    error = %e,
                                    "sidecar stream error (mid-stream, cannot fallback)"
                                );
                                sidecar.report_request_failure(&e.to_string());
                                let err = ProviderError::Request(format!("sidecar stream: {}", e));
                                if tx.send(Err(err)).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                });

                let stream = ReceiverStream::new(rx);
                Some(Ok(Box::pin(stream) as ChatStream))
            }
            Err(e) => {
                // Sidecar infrastructure error - report failure and fallback to legacy mode
                warn_!(
                    error = %e,
                    "sidecar proxy stream request failed, falling back to legacy mode"
                );
                self.sidecar.report_request_failure(&e.to_string());
                None // Return None to trigger fallback
            }
        }
    }

    /// Parse Sidecar forward response into UniversalResponse.
    fn parse_sidecar_response(
        response: ForwardResponse,
        is_responses: bool,
        is_gemini: bool,
        is_anthropic: bool,
        model: &str,
    ) -> Result<UniversalResponse, ProviderError> {
        let status =
            StatusCode::from_u16(response.status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(ProviderError::Auth(
                String::from_utf8_lossy(&response.body).to_string(),
            ));
        }

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::RateLimited);
        }

        if !status.is_success() {
            return Err(ProviderError::Request(format!(
                "status {}: {}",
                status,
                String::from_utf8_lossy(&response.body)
            )));
        }

        if is_gemini {
            let mut resp =
                orthic_providers::wire::parse_gemini_response(&response.body).map_err(|e| {
                    ProviderError::Request(format!(
                        "parse error: {} body: {}",
                        e,
                        String::from_utf8_lossy(&response.body)
                    ))
                })?;
            if resp.model.is_empty() {
                resp.model = model.to_string();
            }
            return Ok(resp);
        }

        if is_anthropic {
            return orthic_providers::wire::parse_anthropic_response(&response.body).map_err(|e| {
                ProviderError::Request(format!(
                    "parse error: {} body: {}",
                    e,
                    String::from_utf8_lossy(&response.body)
                ))
            });
        }

        let parse_fn = if is_responses {
            orthic_providers::wire::parse_responses_response
        } else {
            orthic_providers::wire::parse_openai_response
        };

        parse_fn(&response.body).map_err(|e| {
            ProviderError::Request(format!(
                "parse error: {} body: {}",
                e,
                String::from_utf8_lossy(&response.body)
            ))
        })
    }

    // ========================================================================
    // Private helpers (Legacy mode)
    // ========================================================================

    async fn forward_chat_with_retry(
        &self,
        logid: &str,
        pipeline_ctx: &PipelineContext,
        provider: &Provider,
        request: &UniversalRequest,
        decrypted_key: Option<&str>,
        retry_config: &RetryConfig,
    ) -> Option<Result<UniversalResponse, ProviderError>> {
        let max_attempts = retry_config.max_attempts;
        let auth = pipeline_ctx.auth()?;

        debug_!(
            logid = %logid,
            model = %request.model,
            max_attempts = max_attempts,
            "forward_chat: with retry"
        );

        let mut last_error: Option<ProviderError> = None;
        let mut retry_attempts: Vec<serde_json::Value> = Vec::new();
        let provider_t0 = std::time::Instant::now();

        for attempt in 0..max_attempts {
            if attempt > 0 && !self.should_retry(pipeline_ctx, &last_error, attempt).await {
                break;
            }

            if attempt > 0 {
                let delay = Self::calculate_delay(retry_config, attempt - 1);
                debug_!(
                    logid = %logid,
                    attempt = attempt,
                    delay_ms = delay.as_millis(),
                    "retrying after backoff"
                );
                tokio::time::sleep(delay).await;
            }

            let attempt_t0 = std::time::Instant::now();
            let result = self
                .forwarder
                .chat_once(provider, request, decrypted_key)
                .await;
            let attempt_ms = attempt_t0.elapsed().as_millis() as u64;

            match result {
                Ok(response) => {
                    retry_attempts.push(serde_json::json!({
                        "attempt": attempt + 1,
                        "duration_ms": attempt_ms,
                        "status": "ok"
                    }));
                    pipeline_ctx.insert(
                        "provider_request_ms",
                        provider_t0.elapsed().as_millis() as u64,
                    );
                    if retry_attempts.len() > 1 {
                        pipeline_ctx
                            .insert("retry_attempts", serde_json::Value::Array(retry_attempts));
                    }
                    if attempt > 0 {
                        info_!(
                            logid = %logid,
                            attempt = attempt + 1,
                            "request succeeded after retry"
                        );
                    }
                    return Some(Ok(response));
                }
                Err(e) => {
                    retry_attempts.push(serde_json::json!({
                        "attempt": attempt + 1,
                        "duration_ms": attempt_ms,
                        "status": "error",
                        "error": e.to_string()
                    }));

                    warn_!(
                        logid = %logid,
                        attempt = attempt + 1,
                        max_attempts = max_attempts,
                        error = %e,
                        "request failed"
                    );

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

                    if !DynamicForwarder::is_retryable_error(&e) {
                        pipeline_ctx.insert(
                            "provider_request_ms",
                            provider_t0.elapsed().as_millis() as u64,
                        );
                        pipeline_ctx
                            .insert("retry_attempts", serde_json::Value::Array(retry_attempts));
                        return Some(Err(e));
                    }
                    last_error = Some(e);
                }
            }
        }

        pipeline_ctx.insert(
            "provider_request_ms",
            provider_t0.elapsed().as_millis() as u64,
        );
        if !retry_attempts.is_empty() {
            pipeline_ctx.insert("retry_attempts", serde_json::Value::Array(retry_attempts));
        }
        Some(Err(last_error.unwrap_or(ProviderError::Request(
            "max retries exceeded".into(),
        ))))
    }

    async fn forward_stream_with_retry(
        &self,
        logid: &str,
        pipeline_ctx: &PipelineContext,
        provider: &Provider,
        request: &UniversalRequest,
        decrypted_key: Option<&str>,
        retry_config: &RetryConfig,
    ) -> Option<Result<ChatStream, ProviderError>> {
        let max_attempts = retry_config.max_attempts;
        let auth = pipeline_ctx.auth()?;

        debug_!(
            logid = %logid,
            model = %request.model,
            max_attempts = max_attempts,
            "forward_chat_stream: with retry"
        );

        let mut last_error: Option<ProviderError> = None;
        let mut retry_attempts: Vec<serde_json::Value> = Vec::new();
        let provider_t0 = std::time::Instant::now();

        for attempt in 0..max_attempts {
            if attempt > 0 && !self.should_retry(pipeline_ctx, &last_error, attempt).await {
                break;
            }

            if attempt > 0 {
                let delay = Self::calculate_delay(retry_config, attempt - 1);
                debug_!(
                    logid = %logid,
                    attempt = attempt,
                    delay_ms = delay.as_millis(),
                    "stream retrying after backoff"
                );
                tokio::time::sleep(delay).await;
            }

            let attempt_t0 = std::time::Instant::now();
            let result = self
                .forwarder
                .chat_stream(provider, request, decrypted_key)
                .await;
            let attempt_ms = attempt_t0.elapsed().as_millis() as u64;

            match result {
                Ok(stream) => {
                    retry_attempts.push(serde_json::json!({
                        "attempt": attempt + 1,
                        "duration_ms": attempt_ms,
                        "status": "ok"
                    }));
                    pipeline_ctx.insert(
                        "provider_request_ms",
                        provider_t0.elapsed().as_millis() as u64,
                    );
                    if retry_attempts.len() > 1 {
                        pipeline_ctx
                            .insert("retry_attempts", serde_json::Value::Array(retry_attempts));
                    }
                    if attempt > 0 {
                        info_!(
                            logid = %logid,
                            attempt = attempt + 1,
                            "stream connection established after retry"
                        );
                    }
                    return Some(Ok(stream));
                }
                Err(e) => {
                    retry_attempts.push(serde_json::json!({
                        "attempt": attempt + 1,
                        "duration_ms": attempt_ms,
                        "status": "error",
                        "error": e.to_string()
                    }));

                    warn_!(
                        logid = %logid,
                        attempt = attempt + 1,
                        max_attempts = max_attempts,
                        error = %e,
                        "stream connection failed"
                    );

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

                    if !DynamicForwarder::is_retryable_error(&e) {
                        pipeline_ctx.insert(
                            "provider_request_ms",
                            provider_t0.elapsed().as_millis() as u64,
                        );
                        pipeline_ctx
                            .insert("retry_attempts", serde_json::Value::Array(retry_attempts));
                        return Some(Err(e));
                    }
                    last_error = Some(e);
                }
            }
        }

        pipeline_ctx.insert(
            "provider_request_ms",
            provider_t0.elapsed().as_millis() as u64,
        );
        if !retry_attempts.is_empty() {
            pipeline_ctx.insert("retry_attempts", serde_json::Value::Array(retry_attempts));
        }
        Some(Err(last_error.unwrap_or(ProviderError::Request(
            "max retries exceeded".into(),
        ))))
    }

    /// Calculate retry delay based on backoff strategy.
    ///
    /// Exponential backoff includes ±30% jitter to prevent thundering herd.
    fn calculate_delay(retry_config: &RetryConfig, attempt: u32) -> std::time::Duration {
        let base_ms = match retry_config.backoff {
            BackoffStrategy::Fixed => retry_config.initial_backoff_ms,
            BackoffStrategy::Linear => retry_config.initial_backoff_ms * (attempt as u64 + 1),
            BackoffStrategy::Exponential => {
                let base = retry_config.initial_backoff_ms * 2u64.pow(attempt);
                // Add ±30% jitter to avoid thundering herd
                let jitter_factor = 0.7 + rand::random::<f64>() * 0.6; // [0.7, 1.3)
                (base as f64 * jitter_factor) as u64
            }
        };
        std::time::Duration::from_millis(base_ms.min(retry_config.max_backoff_ms))
    }

    /// Get retry config from auth context.
    fn get_retry_config(pipeline_ctx: &PipelineContext) -> Option<RetryConfig> {
        pipeline_ctx.auth().and_then(|auth| {
            auth.parsed_config
                .routing
                .as_ref()
                .and_then(|r| r.retry.clone())
        })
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

    /// Decrypt provider API key if encrypted.
    ///
    /// Uses Sidecar if available and healthy, otherwise falls back to in-process decryption.
    /// Returns a `Zeroizing<String>` that will be securely zeroed when dropped.
    async fn decrypt_provider_key(&self, provider: &Provider) -> Option<Zeroizing<String>> {
        let ciphertext_hex = provider.api_key_encrypted.as_ref()?;
        let nonce_b64 = provider.api_key_nonce.as_ref()?;
        let org_id = provider.organization_id.as_deref();

        // Try Sidecar first if available
        if self.sidecar.is_enabled() {
            if let Some(result) = self
                .sidecar
                .decrypt_provider_key(&provider.id, org_id, ciphertext_hex, nonce_b64)
                .await
            {
                match result {
                    Ok(secret) => {
                        debug_!(
                            provider_id = %provider.id,
                            method = "sidecar",
                            "decrypted provider API key"
                        );
                        // Wrap in Zeroizing for secure cleanup
                        return Some(Zeroizing::new(secret.expose_secret().to_string()));
                    }
                    Err(e) => {
                        warn_!(
                            provider_id = %provider.id,
                            error = %e,
                            "sidecar decryption failed, falling back to in-process"
                        );
                        // Fall through to in-process decryption
                    }
                }
            }
        }

        // Fall back to in-process decryption
        let ciphertext = hex::decode(ciphertext_hex).ok()?;
        let nonce_vec =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, nonce_b64).ok()?;
        let nonce: [u8; 12] = nonce_vec.try_into().ok()?;

        let encrypted = EncryptedData { ciphertext, nonce };

        match self.encryption.decrypt_api_key(org_id, &encrypted).await {
            Ok(secret) => {
                debug_!(
                    provider_id = %provider.id,
                    method = "in-process",
                    "decrypted provider API key"
                );
                // Wrap in Zeroizing for secure cleanup
                Some(Zeroizing::new(secret.expose_secret().to_string()))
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

    /// Decrypt API key from a ProviderKey (multi-key rotation).
    ///
    /// Uses Sidecar if available and healthy, otherwise falls back to in-process decryption.
    /// Returns a `Zeroizing<String>` that will be securely zeroed when dropped.
    async fn decrypt_key_from_provider_key(
        &self,
        provider_key: &ProviderKey,
    ) -> Option<Zeroizing<String>> {
        let ciphertext_hex = &provider_key.encrypted_key;
        let nonce_b64 = &provider_key.key_nonce;
        let org_id = Some(provider_key.organization_id.as_str());

        // Try Sidecar first if available
        if self.sidecar.is_enabled() {
            if let Some(result) = self
                .sidecar
                .decrypt_provider_key(&provider_key.id, org_id, ciphertext_hex, nonce_b64)
                .await
            {
                match result {
                    Ok(secret) => {
                        debug_!(
                            provider_key_id = %provider_key.id,
                            provider_key_name = %provider_key.name,
                            method = "sidecar",
                            "decrypted provider key"
                        );
                        // Wrap in Zeroizing for secure cleanup
                        return Some(Zeroizing::new(secret.expose_secret().to_string()));
                    }
                    Err(e) => {
                        warn_!(
                            provider_key_id = %provider_key.id,
                            error = %e,
                            "sidecar decryption failed for provider key, falling back to in-process"
                        );
                        // Fall through to in-process decryption
                    }
                }
            }
        }

        // Fall back to in-process decryption
        let ciphertext = hex::decode(ciphertext_hex).ok()?;
        let nonce_vec =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, nonce_b64).ok()?;
        let nonce: [u8; 12] = nonce_vec.try_into().ok()?;

        let encrypted = EncryptedData { ciphertext, nonce };

        match self.encryption.decrypt_api_key(org_id, &encrypted).await {
            Ok(secret) => {
                debug_!(
                    provider_key_id = %provider_key.id,
                    provider_key_name = %provider_key.name,
                    method = "in-process",
                    "decrypted provider key"
                );
                // Wrap in Zeroizing for secure cleanup
                Some(Zeroizing::new(secret.expose_secret().to_string()))
            }
            Err(e) => {
                warn_!(
                    provider_key_id = %provider_key.id,
                    error = %e,
                    "failed to decrypt provider key"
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
            ProviderError::Conversion(_) => "conversion",
            ProviderError::Request(_) => "request",
        }
    }
}

/// Strip path-unsafe characters from a model name used in URL path segments.
///
/// Gemini URLs embed the model name directly in the path:
///   `/v1beta/models/{model}:generateContent`
/// Without sanitization, a crafted model name could inject path separators
/// or query strings (e.g., `../../admin` or `foo?key=stolen`).
fn sanitize_path_segment(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::sanitize_path_segment;

    #[test]
    fn test_sanitize_preserves_valid_model_names() {
        assert_eq!(
            sanitize_path_segment("gemini-2.0-flash"),
            "gemini-2.0-flash"
        );
        assert_eq!(
            sanitize_path_segment("gemini-2.5-pro-preview-05-06"),
            "gemini-2.5-pro-preview-05-06"
        );
        assert_eq!(sanitize_path_segment("claude_3"), "claude_3");
    }

    #[test]
    fn test_sanitize_strips_path_traversal() {
        // Slashes stripped → path traversal impossible (dots kept, slashes removed)
        assert_eq!(sanitize_path_segment("../../admin"), "....admin");
        assert_eq!(sanitize_path_segment("a/b/../c"), "ab..c");
    }

    #[test]
    fn test_sanitize_strips_query_injection() {
        assert_eq!(sanitize_path_segment("model?key=stolen"), "modelkeystolen");
        assert_eq!(sanitize_path_segment("model#fragment"), "modelfragment");
    }

    #[test]
    fn test_sanitize_strips_spaces_and_special() {
        assert_eq!(sanitize_path_segment("model name"), "modelname");
        assert_eq!(sanitize_path_segment("model%20name"), "model20name");
    }

    #[test]
    fn test_sanitize_empty() {
        assert_eq!(sanitize_path_segment(""), "");
    }
}
