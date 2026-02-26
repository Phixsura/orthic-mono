//! Proxy service with hook support.

use super::super::hooks::{HookContext, Hooks, NoopHooks, ProxyError, Usage};
use super::handler::{self, BoxBody};
use bytes::Bytes;
use futures::StreamExt;
use http::{header::HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::BodyExt;
use hyper::body::Frame;
use orthic_common::{LogId, OrthicError};
use orthic_providers::{ChatRequest, ProviderError, ProviderRegistry};
use orthic_telemetry::{debug_, info_span_, warn_};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::convert::Infallible;
use std::marker::PhantomData;
use std::sync::Arc;
use tracing::Instrument;
use tracing::Span;

/// Compute SHA256 hash of data.
fn sha2_hash(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

/// SSE error response structure for proper JSON escaping.
#[derive(Serialize)]
struct SseError {
    error: String,
}

/// Extract header value as String.
fn header_str<B>(req: &Request<B>, name: &str) -> Option<String> {
    req.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

/// Extract header value as lowercase bool check.
fn header_bool<B>(req: &Request<B>, name: &str, default_true: bool) -> Option<bool> {
    req.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| {
            if default_true {
                s.to_lowercase() != "false"
            } else {
                s.to_lowercase() == "true"
            }
        })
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
        let span = info_span_!(
            "request",
            logid = %logid,
            session_id = tracing::field::Empty,
            trace_id = tracing::field::Empty,
            parent_span_id = tracing::field::Empty,
            span_id = tracing::field::Empty
        );

        let path = req.uri().path().to_string();
        let method = req.method().clone();

        debug_!(method = %method, path = %path, "incoming request");

        // Process request within trace span
        let mut response = async {
            match (method, path.as_str()) {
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

        // Add CORS headers to expose custom headers
        response
            .headers_mut()
            .insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
        response.headers_mut().insert(
            "Access-Control-Expose-Headers",
            HeaderValue::from_static(
                "X-Log-Id, X-Cache, X-Cache-Age, X-Span-Id, X-Route-Id, X-Provider-Id, X-Fallback-From",
            ),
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
        let sig_timestamp = header_str(&req, "x-signature-timestamp");
        let sig_nonce = header_str(&req, "x-signature-nonce");
        let sig_value = header_str(&req, "x-signature");

        // Extract client IP for rate limiting (priority: X-Forwarded-For > X-Real-IP)
        let client_ip = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(|s| s.trim().to_string())
            .or_else(|| {
                req.headers()
                    .get("x-real-ip")
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.to_string())
            });

        // Extract cache control headers (Helicone style)
        let cache_enabled = header_bool(&req, "x-cache-enabled", false);
        let cache_read = header_bool(&req, "x-cache-read", true);
        let cache_save = header_bool(&req, "x-cache-save", true);
        let cache_seed = header_str(&req, "x-cache-seed");

        // Extract session tracking headers
        let session_id = header_str(&req, "x-session-id");
        let trace_id = header_str(&req, "x-trace-id");
        let parent_span_id = header_str(&req, "x-parent-span-id");

        // Extract W3C traceparent for distributed tracing
        // Format: {version}-{trace_id}-{parent_span_id}-{flags}
        let traceparent = header_str(&req, "traceparent");

        // Extract custom metadata headers (X-Orthic-Meta-*)
        // Limits: max 16 keys, key max 64 chars, value max 256 chars (DoS prevention)
        const MAX_METADATA_KEYS: usize = 16;
        const MAX_KEY_LEN: usize = 64;
        const MAX_VALUE_LEN: usize = 256;

        // Helper to safely truncate UTF-8 string at char boundary
        fn truncate_utf8(s: &str, max_len: usize) -> &str {
            if s.len() <= max_len {
                return s;
            }
            // Find the last char boundary at or before max_len
            let mut end = max_len;
            while end > 0 && !s.is_char_boundary(end) {
                end -= 1;
            }
            &s[..end]
        }

        // Helper to validate metadata key contains only safe characters (alphanumeric, hyphen, underscore)
        fn is_valid_key(key: &str) -> bool {
            !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }

        let mut metadata: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for (name, value) in req.headers() {
            if metadata.len() >= MAX_METADATA_KEYS {
                break; // Stop collecting after limit reached
            }
            let name_str = name.as_str().to_lowercase();
            if let Some(key) = name_str.strip_prefix("x-orthic-meta-") {
                // Validate key: length and characters (alphanumeric, hyphen, underscore only)
                if key.len() > MAX_KEY_LEN || !is_valid_key(key) {
                    continue;
                }
                if let Ok(v) = value.to_str() {
                    // Truncate value safely at UTF-8 char boundary
                    let truncated = truncate_utf8(v, MAX_VALUE_LEN);
                    metadata.insert(key.to_string(), truncated.to_string());
                }
            }
        }
        // Extract special _user field (within limits)
        if metadata.len() < MAX_METADATA_KEYS {
            if let Some(user) = header_str(&req, "x-orthic-user") {
                let truncated = truncate_utf8(&user, MAX_VALUE_LEN);
                metadata.insert("_user".to_string(), truncated.to_string());
            }
        }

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
        // Only compute body_hash when signature verification is requested (lazy computation)
        if sig_value.is_some() {
            ctx.extensions.insert("sig_method", method);
            ctx.extensions.insert("sig_path", path);
            // Body hash only computed when signature headers present
            // Stored as hex string, will be decoded in hooks.rs
            ctx.extensions
                .insert("sig_body_hash", hex::encode(sha2_hash(&body)));
            if let Some(ts) = sig_timestamp {
                ctx.extensions.insert("sig_timestamp", ts);
            }
            if let Some(nonce) = sig_nonce {
                ctx.extensions.insert("sig_nonce", nonce);
            }
            if let Some(sig) = sig_value {
                ctx.extensions.insert("sig_signature", sig);
            }
        }

        // Add client IP to extensions for rate limiting
        if let Some(ip) = client_ip {
            ctx.extensions.insert("client_ip", ip);
        }

        // Add cache control headers to extensions
        if let Some(enabled) = cache_enabled {
            ctx.extensions.insert("cache_enabled", enabled.to_string());
        }
        if let Some(read) = cache_read {
            ctx.extensions.insert("cache_read", read.to_string());
        }
        if let Some(save) = cache_save {
            ctx.extensions.insert("cache_save", save.to_string());
        }
        if let Some(seed) = cache_seed {
            ctx.extensions.insert("cache_seed", seed);
        }

        // Add session tracking headers to extensions and record on current span
        if let Some(sid) = session_id {
            ctx.extensions.insert("session_id", sid.clone());
            Span::current().record("session_id", &sid);
        }
        if let Some(tid) = trace_id {
            ctx.extensions.insert("trace_id", tid.clone());
            Span::current().record("trace_id", &tid);
        }
        if let Some(psid) = parent_span_id {
            ctx.extensions.insert("parent_span_id", psid.clone());
            Span::current().record("parent_span_id", &psid);
        }

        // Add W3C traceparent to extensions
        if let Some(tp) = traceparent {
            // Parse traceparent: 00-{trace_id}-{parent_span_id}-{flags}
            let parts: Vec<&str> = tp.split('-').collect();
            if parts.len() >= 3 {
                ctx.extensions.insert("w3c_trace_id", parts[1].to_string());
                ctx.extensions
                    .insert("w3c_parent_span_id", parts[2].to_string());
            }
            ctx.extensions.insert("traceparent", tp);
        }

        // Add custom metadata to extensions
        if !metadata.is_empty() {
            if let Ok(metadata_json) = serde_json::to_string(&metadata) {
                ctx.extensions.insert("metadata", metadata_json);
            }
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
            chat_req.stream_options = Some(orthic_providers::StreamOptions {
                include_usage: true,
            });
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
                // Extract usage for hooks (including cache tokens from provider)
                let usage = resp
                    .usage
                    .as_ref()
                    .map(|u| Usage {
                        input_tokens: u.prompt_tokens as i32,
                        output_tokens: u.completion_tokens as i32,
                        cached_input_tokens: u.cached_input_tokens.map(|t| t as i32),
                        cache_write_tokens: u.cache_creation_input_tokens.map(|t| t as i32),
                    })
                    .unwrap_or_default();

                // Hook: after_response (billing, logging)
                if let Err(e) = self.hooks.after_response(&mut ctx, &usage).await {
                    warn_!(error = %e, "after_response hook failed");
                    // Don't fail the response, just log
                }

                let body = serde_json::to_vec(&resp).unwrap_or_default();
                let response = Response::builder()
                    .status(200)
                    .header("content-type", "application/json");
                let response = Self::add_tracking_headers(response, &ctx);
                response
                    .body(handler::full(body))
                    .expect("response body build should not fail")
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
                            // Use serde_json for proper JSON escaping to prevent injection
                            let error_json = serde_json::to_string(&SseError {
                                error: e.to_string(),
                            })
                            .unwrap_or_else(|_| r#"{"error":"stream error"}"#.to_string());
                            let err_data = format!("data: {}\n\n", error_json);
                            Ok(Frame::data(Bytes::from(err_data)))
                        }
                    };
                    frame
                });

                // Spawn task to call after_response when stream completes
                let hooks_for_completion = hooks;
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

                let response = Response::builder()
                    .status(200)
                    .header("content-type", "text/event-stream")
                    .header("cache-control", "no-cache")
                    .header("connection", "keep-alive");
                let response = Self::add_tracking_headers(response, &ctx);
                response
                    .body(handler::stream(stream))
                    .expect("response body build should not fail")
            }
            Err(e) => {
                let proxy_error = ProxyError::Provider(e.to_string());
                self.hooks.on_error(&ctx, &proxy_error).await;
                Self::provider_error_response(&e)
            }
        }
    }

    /// Add tracking headers to response.
    ///
    /// Includes:
    /// - Cache status (X-Cache, X-Cache-Age)
    /// - Session tracking (X-Span-Id)
    /// - Route attribution (X-Route-Id, X-Provider-Id, X-Fallback-From)
    fn add_tracking_headers(
        mut builder: http::response::Builder,
        ctx: &HookContext,
    ) -> http::response::Builder {
        // Cache headers
        if ctx
            .extensions
            .get("cache_hit")
            .map(|v| v == "true")
            .unwrap_or(false)
        {
            builder = builder.header("X-Cache", "HIT");
            if let Some(age) = ctx.extensions.get("cache_age") {
                builder = builder.header("X-Cache-Age", age);
            }
        } else {
            builder = builder.header("X-Cache", "MISS");
        }

        // Session tracking
        if let Some(span_id) = ctx.extensions.get("span_id") {
            builder = builder.header("X-Span-Id", span_id);
        }

        // Route/provider attribution headers
        if let Some(route_id) = ctx.extensions.get("route_id") {
            builder = builder.header("X-Route-Id", route_id);
        }
        if let Some(provider_id) = ctx.extensions.get("provider_id") {
            builder = builder.header("X-Provider-Id", provider_id);
        }
        // Fallback attribution: indicates the original provider ID before fallback
        // (route stays the same, only provider changes during fallback)
        if let Some(fallback_from) = ctx.extensions.get("fallback_from") {
            builder = builder.header("X-Fallback-From", fallback_from);
        }

        builder
    }

    fn hook_error_response(e: &OrthicError) -> Response<BoxBody> {
        Response::builder()
            .status(e.status())
            .header("content-type", "application/json")
            .body(handler::full(e.to_json()))
            .expect("error response body build should not fail")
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
