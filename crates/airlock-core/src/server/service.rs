//! Proxy service with hook support.

use super::handler::{self, BoxBody};
use crate::hooks::{HookContext, Hooks, NoopHooks, ProxyError, Usage};
use airlock_providers::{ChatRequest, ProviderError, ProviderRegistry};
use bytes::Bytes;
use futures::StreamExt;
use http::{header::HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::BodyExt;
use hyper::body::Frame;
use orthic_common::{LogId, OrthicError};
use orthic_telemetry::{debug_, info_span_, warn_};
use sha2::{Digest, Sha256};
use std::convert::Infallible;
use std::marker::PhantomData;
use std::sync::Arc;
use tracing::Instrument;

/// Compute SHA256 hash of data.
fn sha2_hash(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

/// Proxy service with configurable hooks.
///
/// Generic over `H: Hooks` to allow custom request processing logic.
/// Use `ProxyService::new()` for the default no-op hooks implementation.
pub struct ProxyService<H: Hooks = NoopHooks> {
    providers: Arc<ProviderRegistry>,
    hooks: Arc<H>,
    _marker: PhantomData<H>,
}

impl ProxyService<NoopHooks> {
    /// Create a new proxy service with default no-op hooks.
    ///
    /// This maintains backward compatibility with existing code.
    pub fn new(providers: ProviderRegistry) -> Self {
        Self {
            providers: Arc::new(providers),
            hooks: Arc::new(NoopHooks),
            _marker: PhantomData,
        }
    }
}

impl<H: Hooks> ProxyService<H> {
    /// Create a new proxy service with custom hooks.
    pub fn with_hooks(providers: ProviderRegistry, hooks: H) -> Self {
        Self {
            providers: Arc::new(providers),
            hooks: Arc::new(hooks),
            _marker: PhantomData,
        }
    }

    /// Entry point for HTTP requests. Creates logid span that propagates
    /// to all downstream calls (provider requests, spawned tasks, etc.).
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, Infallible> {
        // Generate logid for this request chain
        let logid = LogId::new();
        let span = info_span_!("request", logid = %logid);

        let path = req.uri().path().to_string();
        let method = req.method().clone();

        debug_!(method = %method, path = %path, "incoming request");

        // Process request within trace span
        let mut response = async {
            match (method.clone(), path.as_str()) {
                (Method::GET, "/health") => handler::health(),
                (Method::POST, "/v1/chat/completions") => self.chat(req, &logid).await,
                _ => handler::not_found(),
            }
        }
            .instrument(span)
            .await;

        // Add logid header for request tracing
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }

        // Add CORS headers to expose X-Log-Id
        response
            .headers_mut()
            .insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
        response.headers_mut().insert(
            "Access-Control-Expose-Headers",
            HeaderValue::from_static("X-Log-Id"),
        );

        Ok(response)
    }

    async fn chat(&self, req: Request<hyper::body::Incoming>, logid: &LogId) -> Response<BoxBody> {
        // Extract headers before consuming body
        let api_key = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_string());

        // Extract signature headers for enterprise verification
        let sig_timestamp = req
            .headers()
            .get("x-signature-timestamp")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let sig_nonce = req
            .headers()
            .get("x-signature-nonce")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let sig_value = req
            .headers()
            .get("x-signature")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let method = req.method().to_string();
        let path = req.uri().path().to_string();

        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                warn_!(error = %e, "failed to read request body");
                return handler::error(StatusCode::BAD_REQUEST, "invalid request body");
            }
        };

        let mut chat_req: ChatRequest = match serde_json::from_slice(&body) {
            Ok(r) => r,
            Err(e) => {
                warn_!(error = %e, "invalid request body");
                return handler::error(StatusCode::BAD_REQUEST, &e.to_string());
            }
        };

        // Create hook context
        let mut ctx = HookContext::new(
            logid.as_str().to_string(),
            chat_req.model.clone(),
            chat_req.stream,
        );

        // Add API key to extensions for hooks to access
        if let Some(key) = api_key {
            ctx.extensions.insert("api_key", key);
        }

        // Add signature data to extensions for enterprise signature verification
        ctx.extensions.insert("http_method", method);
        ctx.extensions.insert("http_path", path);
        ctx.extensions
            .insert("body_hash", hex::encode(sha2_hash(&body)));
        if let Some(ts) = sig_timestamp {
            ctx.extensions.insert("sig_timestamp", ts);
        }
        if let Some(nonce) = sig_nonce {
            ctx.extensions.insert("sig_nonce", nonce);
        }
        if let Some(sig) = sig_value {
            ctx.extensions.insert("sig_value", sig);
        }

        debug_!(model = %chat_req.model, stream = chat_req.stream, "chat request");

        // Hook: on_request (authentication, validation)
        if let Err(e) = self.hooks.on_request(&mut ctx).await {
            warn_!(error = %e, "on_request hook rejected");
            return Self::hook_error_response(&e);
        }

        // Hook: before_forward (request modification)
        if let Err(e) = self.hooks.before_forward(&mut ctx, &mut chat_req).await {
            warn_!(error = %e, "before_forward hook rejected");
            return Self::hook_error_response(&e);
        }

        // For streaming requests, ensure stream_options.include_usage is enabled
        // so providers return token counts in the final SSE chunk
        if chat_req.stream {
            chat_req.stream_options = Some(airlock_providers::StreamOptions { include_usage: true });
        }

        if chat_req.stream {
            self.chat_stream(chat_req, ctx).await
        } else {
            self.chat_non_stream(chat_req, ctx).await
        }
    }

    async fn chat_non_stream(
        &self,
        chat_req: ChatRequest,
        mut ctx: HookContext,
    ) -> Response<BoxBody> {
        // Try hook-based forwarding first (for enterprise mode with DynamicForwarder)
        let result = if let Some(hook_result) = self.hooks.forward_chat(&ctx, &chat_req).await {
            hook_result
        } else {
            // Fall back to ProviderRegistry
            self.providers.chat(&chat_req).await
        };

        match result {
            Ok(resp) => {
                // Extract usage for hooks
                let usage = resp
                    .usage
                    .as_ref()
                    .map(|u| Usage {
                        input_tokens: u.prompt_tokens as i32,
                        output_tokens: u.completion_tokens as i32,
                    })
                    .unwrap_or_default();

                // Hook: after_response (billing, logging)
                if let Err(e) = self.hooks.after_response(&mut ctx, &usage).await {
                    warn_!(error = %e, "after_response hook failed");
                    // Don't fail the response, just log
                }

                let body = serde_json::to_vec(&resp).unwrap_or_default();
                Response::builder()
                    .status(200)
                    .header("content-type", "application/json")
                    .body(handler::full(body))
                    .unwrap()
            }
            Err(e) => {
                let proxy_error = ProxyError::Provider(e.to_string());
                self.hooks.on_error(&ctx, &proxy_error).await;
                Self::provider_error_response(&e)
            }
        }
    }

    async fn chat_stream(&self, chat_req: ChatRequest, ctx: HookContext) -> Response<BoxBody> {
        // Try hook-based forwarding first (for enterprise mode with DynamicForwarder)
        let result =
            if let Some(hook_result) = self.hooks.forward_chat_stream(&ctx, &chat_req).await {
                hook_result
            } else {
                // Fall back to ProviderRegistry
                self.providers.chat_stream(&chat_req).await
            };

        match result {
            Ok(upstream) => {
                let hooks = self.hooks.clone();
                let tracker = super::stream::StreamTracker::new();
                let tracker_for_stream = tracker.clone();

                // Transform provider stream to infallible stream with usage tracking
                let stream = upstream.map(move |result| {
                    let frame: Result<Frame<Bytes>, Infallible> = match result {
                        Ok(bytes) => {
                            // Track usage from SSE data
                            tracker_for_stream.process_chunk(&bytes);
                            Ok(Frame::data(bytes))
                        }
                        Err(e) => {
                            warn_!(error = %e, "stream error");
                            let err_data = format!("data: {{\"error\":\"{}\"}}\n\n", e);
                            Ok(Frame::data(Bytes::from(err_data)))
                        }
                    };
                    frame
                });

                // Spawn task to call after_response when stream completes
                let hooks_for_completion = hooks.clone();
                let mut ctx_for_completion = ctx.clone();
                let tracker_for_completion = tracker;
                tokio::spawn(async move {
                    // Wait for stream to complete (30s timeout for long responses like deep research)
                    let completed = tracker_for_completion
                        .wait_for_completion(std::time::Duration::from_secs(30))
                        .await;

                    if !completed {
                        warn_!("stream completion timeout, using partial usage");
                    }

                    // Get actual usage from tracker
                    let usage = tracker_for_completion.get_usage();
                    debug_!(
                        input_tokens = usage.input_tokens,
                        output_tokens = usage.output_tokens,
                        completed = completed,
                        "stream completed with usage"
                    );

                    if let Err(e) = hooks_for_completion
                        .after_response(&mut ctx_for_completion, &usage)
                        .await
                    {
                        warn_!(error = %e, "stream after_response hook failed");
                    }
                });

                Response::builder()
                    .status(200)
                    .header("content-type", "text/event-stream")
                    .header("cache-control", "no-cache")
                    .header("connection", "keep-alive")
                    .body(handler::stream(stream))
                    .unwrap()
            }
            Err(e) => {
                let proxy_error = ProxyError::Provider(e.to_string());
                self.hooks.on_error(&ctx, &proxy_error).await;
                Self::provider_error_response(&e)
            }
        }
    }

    fn hook_error_response(e: &OrthicError) -> Response<BoxBody> {
        Response::builder()
            .status(e.status())
            .header("content-type", "application/json")
            .body(handler::full(e.to_json()))
            .unwrap()
    }

    fn provider_error_response(e: &ProviderError) -> Response<BoxBody> {
        let (status, msg) = match e {
            ProviderError::Auth(s) => (StatusCode::UNAUTHORIZED, s.as_str()),
            ProviderError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate limited"),
            ProviderError::Timeout => (StatusCode::GATEWAY_TIMEOUT, "timeout"),
            ProviderError::Unavailable(s) => (StatusCode::SERVICE_UNAVAILABLE, s.as_str()),
            ProviderError::Request(s) => (StatusCode::BAD_GATEWAY, s.as_str()),
        };
        warn_!(error = %e, "provider error");
        handler::error(status, msg)
    }
}
