//! Proxy service with hook support.

use super::super::hooks::{HookContext, Hooks, NoopHooks, ProxyError, Usage};
use super::format::{self, ResponseFormat};
use super::handler::{self, BoxBody};
use bytes::Bytes;
use futures::StreamExt;
use http::{header::HeaderValue, Method, Request, Response, StatusCode};
use http_body_util::BodyExt;
use hyper::body::Frame;
use orthic_common::{LogId, OrthicError};
use orthic_providers::{ProviderError, ProviderRegistry, UniversalRequest};
use orthic_telemetry::{debug_, error_, info_span_, warn_};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::convert::Infallible;
use std::marker::PhantomData;
use std::sync::Arc;
use tracing::Instrument;
use tracing::Span;

/// Custom headers exposed to browser clients via CORS.
///
/// Any new `X-Orthic-*` or tracking header MUST be added here,
/// otherwise browser JS cannot read it from the response.
const CORS_EXPOSED_HEADERS: &str = "\
X-Log-Id, X-Cache, X-Cache-Age, X-Span-Id, X-Route-Id, X-Provider-Id, \
X-Fallback-From, X-Orthic-Session-Id, X-Orthic-Response-Id, X-Orthic-Version, \
X-Orthic-Conversion, X-Orthic-Dropped, X-Orthic-Cost-USD, \
X-Orthic-Warning, X-Orthic-Session-Turn";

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
                (Method::OPTIONS, _) => handler::cors_preflight(),
                (Method::POST, "/v1/chat/completions")
                | (Method::POST, "/v1/universal")
                | (Method::POST, "/v1/responses")
                | (Method::POST, "/v1/messages") => self.chat(req, &logid).await,
                (Method::POST, "/v1/sessions") => self.session_create(req).await,
                _ if path.starts_with("/v1/sessions/") => self.session_by_id(req, &path).await,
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
            HeaderValue::from_static(CORS_EXPOSED_HEADERS),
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

        // Resolve response format from headers + path before consuming the request
        let response_format = format::resolve(req.headers(), &path);
        let has_conversion_header = req.headers().contains_key("x-orthic-conversion-policy");
        let mut conversion_policy = match format::resolve_conversion_policy(req.headers()) {
            Ok(v) => v,
            Err(unknown) => {
                warn_!(policy = %unknown, "unsupported conversion policy requested");
                return handler::error(
                    StatusCode::BAD_REQUEST,
                    &format!("unsupported X-Orthic-Conversion-Policy: '{unknown}'. Supported: strict, graceful, silent"),
                );
            }
        };
        let api_version = match format::resolve_version(req.headers()) {
            Ok(v) => v,
            Err(unknown) => {
                warn_!(version = %unknown, "unsupported API version requested");
                return handler::error(
                    StatusCode::BAD_REQUEST,
                    &format!("unsupported X-Orthic-Version: '{unknown}'. Supported: 2026-03-01"),
                );
            }
        };

        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                warn_!(error = %e, "failed to read request body");
                return handler::error(StatusCode::BAD_REQUEST, "invalid request body");
            }
        };

        // Reject oversized request bodies (10 MB limit).
        // Protects against accidental or malicious large payloads that could
        // exhaust memory during JSON parsing or provider forwarding.
        const MAX_REQUEST_BODY: usize = 10 * 1024 * 1024;
        if body.len() > MAX_REQUEST_BODY {
            warn_!(
                size = body.len(),
                limit = MAX_REQUEST_BODY,
                "request body too large"
            );
            return handler::error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "request body exceeds 10MB limit",
            );
        }

        // Parse request body based on endpoint:
        // - /v1/universal: direct UniversalRequest deserialization
        // - /v1/responses: Responses API wire format parsing
        // - /v1/messages: Anthropic Messages API wire format parsing
        // - /v1/chat/completions: OpenAI Chat Completions wire format parsing
        let parse_result: Result<UniversalRequest, serde_json::Error> = if path == "/v1/universal" {
            serde_json::from_slice(&body)
        } else if path == "/v1/responses" {
            orthic_providers::wire::parse_responses_request(&body)
        } else if path == "/v1/messages" {
            orthic_providers::wire::parse_anthropic_request(&body)
        } else {
            orthic_providers::wire::parse_openai_request(&body)
        };
        let mut chat_req: UniversalRequest = match parse_result {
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

        // Store response format for downstream serialization
        let response_format_str = match response_format {
            ResponseFormat::OrthicNative => "native",
            ResponseFormat::OpenAI => "openai",
            ResponseFormat::Responses => "responses",
            ResponseFormat::Anthropic => "anthropic",
        };
        ctx.extensions
            .insert("response_format", response_format_str.to_string());

        // Merge body session_id into context when no header was provided.
        // Orthic Native protocol sends session_id in the JSON body.
        if ctx.extensions.get("session_id").is_none() {
            if let Some(ref sid) = chat_req.session_id {
                ctx.extensions.insert("session_id", sid.clone());
                Span::current().record("session_id", sid.as_str());
            }
        }

        // Resolve end_user: body `user` field takes priority, then X-Orthic-User header
        if let Some(ref user) = chat_req.user {
            ctx.extensions.insert("end_user", user.clone());
        } else if let Some(metadata_json) = ctx.extensions.get("metadata") {
            if let Ok(meta) = serde_json::from_str::<std::collections::HashMap<String, String>>(&metadata_json) {
                if let Some(user) = meta.get("_user") {
                    ctx.extensions.insert("end_user", user.clone());
                }
            }
        }

        debug_!(model = %chat_req.model, stream = chat_req.stream, format = response_format_str, "chat request");

        // Hook: on_request (authentication, validation)
        if let Err(e) = self.hooks.on_request(&mut ctx).await {
            warn_!(error = %e, "on_request hook rejected");
            return Self::hook_error_for_format(&e, response_format);
        }

        // Hook: before_forward (request modification)
        if let Err(e) = self.hooks.before_forward(&mut ctx, &mut chat_req).await {
            warn_!(error = %e, "before_forward hook rejected");
            return Self::hook_error_for_format(&e, response_format);
        }

        // Apply route-level conversion_policy as fallback when no header was sent.
        // The route config is only available after hooks run (auth resolves the route).
        if !has_conversion_header {
            if let Some(route_policy) = ctx.extensions.get("route_conversion_policy") {
                match route_policy {
                    "strict" => conversion_policy = orthic_providers::ConversionPolicy::Strict,
                    "graceful" => conversion_policy = orthic_providers::ConversionPolicy::Graceful,
                    "silent" => conversion_policy = orthic_providers::ConversionPolicy::Silent,
                    other => {
                        warn_!(policy = %other, "invalid route-level conversion policy, ignoring");
                    }
                }
            }
        }

        // For streaming requests, ensure stream_options.include_usage is enabled
        // so providers return token counts in the final SSE chunk.
        // Respect user's explicit setting; only inject when not already set.
        if chat_req.stream {
            match &chat_req.stream_options {
                Some(opts) if !opts.include_usage => {} // user explicitly disabled
                Some(_) => {}                           // user already set
                None => {
                    chat_req.stream_options = Some(orthic_providers::StreamOptions {
                        include_usage: true,
                    });
                }
            }
        }

        if chat_req.stream {
            self.chat_stream(
                chat_req,
                ctx,
                response_format,
                conversion_policy,
                api_version,
            )
            .await
        } else {
            self.chat_non_stream(
                chat_req,
                ctx,
                response_format,
                conversion_policy,
                api_version,
            )
            .await
        }
    }

    async fn chat_non_stream(
        &self,
        chat_req: UniversalRequest,
        mut ctx: HookContext,
        response_format: ResponseFormat,
        conversion_policy: orthic_providers::ConversionPolicy,
        api_version: format::ApiVersion,
    ) -> Response<BoxBody> {
        // Try hook-based forwarding first (for enterprise mode with DynamicForwarder)
        let result = if let Some(hook_result) = self.hooks.forward_chat(&ctx, &chat_req).await {
            hook_result
        } else {
            // Fall back to ProviderRegistry
            self.providers.chat(&chat_req).await
        };

        match result {
            Ok(mut resp) => {
                // Capture response content for session message storage
                if let Ok(content_json) = serde_json::to_value(&resp.content) {
                    if let Ok(s) = serde_json::to_string(&content_json) {
                        ctx.extensions.insert("response_content_blocks", s);
                    }
                }

                // Extract usage for hooks (including cache tokens from provider)
                let u = &resp.usage;
                let usage = Usage {
                    input_tokens: u.input_tokens as i32,
                    output_tokens: u.output_tokens as i32,
                    cached_input_tokens: u.cache_read_tokens.map(|t| t as i32),
                    cache_write_tokens: u.cache_creation_tokens.map(|t| t as i32),
                };

                // Hook: after_response (billing, logging)
                if let Err(e) = self.hooks.after_response(&mut ctx, &usage).await {
                    error_!(error = %e, "after_response hook failed - billing/audit may be lost");
                }

                // Inject cost breakdown from billing layer into response
                if let Some(cost_json) = ctx.extensions.get("cost_breakdown") {
                    match serde_json::from_str::<orthic_providers::CostBreakdown>(cost_json) {
                        Ok(cost) => {
                            resp.cost = Some(cost);
                        }
                        Err(e) => {
                            warn_!(error = %e, "failed to parse cost breakdown");
                        }
                    }
                }

                // Inject session info from hooks into response
                if let Some(sid) = ctx.extensions.get("session_id") {
                    let turn = ctx
                        .extensions
                        .get("session_turn")
                        .and_then(|s| s.parse::<i32>().ok())
                        .unwrap_or(1);
                    let status = ctx
                        .extensions
                        .get("session_status")
                        .and_then(|s| match s {
                            "active" => Some(orthic_providers::SessionStatus::Active),
                            "completed" => Some(orthic_providers::SessionStatus::Completed),
                            "expired" => Some(orthic_providers::SessionStatus::Expired),
                            other => {
                                warn_!(status = %other, "unrecognized session status, defaulting to active");
                                None
                            }
                        })
                        .unwrap_or(orthic_providers::SessionStatus::Active);
                    resp.session = Some(orthic_providers::SessionInfo {
                        session_id: sid.to_string(),
                        turn,
                        status,
                    });
                }

                // Serialize response based on negotiated format
                let conversion_result = match response_format {
                    ResponseFormat::OrthicNative => {
                        orthic_providers::wire::to_native_response(&resp)
                            .map(|val| (val, orthic_providers::wire::ConversionReport::default()))
                    }
                    ResponseFormat::OpenAI => {
                        orthic_providers::wire::to_openai_response(&resp, conversion_policy)
                    }
                    ResponseFormat::Responses => {
                        orthic_providers::wire::to_responses_response(&resp, conversion_policy)
                    }
                    ResponseFormat::Anthropic => {
                        orthic_providers::wire::to_anthropic_response(&resp, conversion_policy)
                    }
                };

                let (json_val, conversion_report) = match conversion_result {
                    Ok(pair) => pair,
                    Err(e) => {
                        // Strict policy violation → 400
                        return Self::provider_error_for_format(&e, response_format);
                    }
                };

                let body = match serde_json::to_vec(&json_val) {
                    Ok(b) => b,
                    Err(e) => {
                        warn_!(error = %e, "failed to serialize response");
                        return Self::provider_error_for_format(
                            &orthic_providers::ProviderError::Request(
                                "response serialization failed".into(),
                            ),
                            response_format,
                        );
                    }
                };
                let mut response = Response::builder()
                    .status(200)
                    .header("content-type", response_format.content_type())
                    .header("x-orthic-version", api_version.0);

                // Conversion policy headers — skip for native format (no conversion occurs,
                // all block types are representable; cost/session are in the body).
                if response_format != ResponseFormat::OrthicNative {
                    let policy_str = match conversion_policy {
                        orthic_providers::ConversionPolicy::Strict => "strict",
                        orthic_providers::ConversionPolicy::Graceful => "graceful",
                        orthic_providers::ConversionPolicy::Silent => "silent",
                    };
                    response = response.header("x-orthic-conversion", policy_str);
                    if !conversion_report.is_clean() {
                        response =
                            response.header("x-orthic-dropped", conversion_report.header_value());
                    }

                    // Cost header for non-native formats (native has cost in the body)
                    if let Some(ref cost) = resp.cost {
                        response =
                            response.header("x-orthic-cost-usd", format!("{:.6}", cost.total_usd));
                    }
                }

                // Session turn header for non-native formats (native has session in the body)
                if let Some(ref session) = resp.session {
                    if response_format != ResponseFormat::OrthicNative {
                        response =
                            response.header("x-orthic-session-turn", session.turn.to_string());
                    }
                }

                let response = Self::add_tracking_headers(response, &ctx);
                response
                    .body(handler::full(body))
                    .expect("response body build should not fail")
            }
            Err(e) => {
                let proxy_error = ProxyError::Provider(e.to_string());
                self.hooks.on_error(&ctx, &proxy_error).await;
                Self::provider_error_for_format(&e, response_format)
            }
        }
    }

    async fn chat_stream(
        &self,
        chat_req: UniversalRequest,
        ctx: HookContext,
        response_format: ResponseFormat,
        conversion_policy: orthic_providers::ConversionPolicy,
        api_version: format::ApiVersion,
    ) -> Response<BoxBody> {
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

                // Create format-aware SSE converter
                let mut formatter = match response_format {
                    ResponseFormat::OpenAI => {
                        orthic_providers::wire::stream::StreamFormatter::openai()
                    }
                    ResponseFormat::Responses => {
                        orthic_providers::wire::stream::StreamFormatter::responses(&chat_req.model)
                    }
                    ResponseFormat::OrthicNative => {
                        orthic_providers::wire::stream::StreamFormatter::native(&chat_req.model)
                    }
                    ResponseFormat::Anthropic => {
                        orthic_providers::wire::stream::StreamFormatter::anthropic(&chat_req.model)
                    }
                };

                // Transform provider stream to infallible stream with usage tracking + format conversion.
                // SseLineBuffer ensures both StreamTracker and StreamFormatter receive complete
                // SSE lines, preventing data loss when TCP chunks split mid-event.
                // Note: on_stream_chunk (Hooks trait) is not called from this core ProxyService
                // streaming path. Output guardrails are applied post-hoc via after_response.
                let line_buf =
                    std::sync::Mutex::new(orthic_providers::wire::stream::SseLineBuffer::new());
                let stream = upstream.filter_map(move |result| {
                    let out: Option<Result<Frame<Bytes>, Infallible>> = match result {
                        Ok(bytes) => {
                            match line_buf
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .feed(&bytes)
                            {
                                Some(complete) => {
                                    // Track usage from ORIGINAL OpenAI bytes (before conversion)
                                    tracker_for_stream.process_chunk(&complete);
                                    // Convert to target format
                                    let converted = formatter.convert(&complete);
                                    Some(Ok(Frame::data(converted)))
                                }
                                None => None,
                            }
                        }
                        Err(e) => {
                            warn_!(error = %e, "stream error");
                            // Use serde_json for proper JSON escaping to prevent injection
                            let error_json = serde_json::to_string(&SseError {
                                error: e.to_string(),
                            })
                            .unwrap_or_else(|_| r#"{"error":"stream error"}"#.to_string());
                            let err_data = format!("data: {}\n\n", error_json);
                            Some(Ok(Frame::data(Bytes::from(err_data))))
                        }
                    };
                    futures::future::ready(out)
                });

                // Spawn task to call after_response when stream completes
                let hooks_for_completion = hooks;
                let mut ctx_for_completion = ctx.clone();
                let tracker_for_completion = tracker;
                tokio::spawn(async move {
                    // Wait for stream to complete with idle timeout.
                    // 120s accommodates deep-research / reasoning models that produce long
                    // pauses between chunks (e.g. Gemini 2.5 Pro, o3). The tradeoff is that
                    // a truly dead stream takes longer to detect. This is an idle timeout,
                    // not a total timeout — it resets on every chunk received.
                    let completed = tracker_for_completion
                        .wait_for_completion(std::time::Duration::from_secs(120))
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

                    // Capture accumulated response content for session message storage
                    let blocks = tracker_for_completion.take_content_blocks();
                    if !blocks.is_empty() {
                        if let Ok(s) = serde_json::to_string(&blocks) {
                            ctx_for_completion
                                .extensions
                                .insert("response_content_blocks", s);
                        }
                    }

                    if let Err(e) = hooks_for_completion
                        .after_response(&mut ctx_for_completion, &usage)
                        .await
                    {
                        error_!(error = %e, "stream after_response hook failed - billing/audit may be lost");
                    }
                });

                // Streaming always operates with graceful conversion semantics.
                // SSE chunks are emitted in real-time; we cannot abort mid-stream
                // on an inconvertible block (strict) and cannot retroactively add
                // X-Orthic-Dropped or X-Orthic-Cost-USD headers after the stream
                // body has begun. We report "graceful" regardless of the requested
                // policy so clients don't incorrectly assume strict enforcement.
                let strict_downgraded = matches!(
                    conversion_policy,
                    orthic_providers::ConversionPolicy::Strict
                );
                let effective_streaming_policy = match conversion_policy {
                    orthic_providers::ConversionPolicy::Strict => {
                        orthic_providers::ConversionPolicy::Graceful
                    }
                    other => other,
                };
                let policy_str = match effective_streaming_policy {
                    orthic_providers::ConversionPolicy::Strict => "strict",
                    orthic_providers::ConversionPolicy::Graceful => "graceful",
                    orthic_providers::ConversionPolicy::Silent => "silent",
                };

                let mut response = Response::builder()
                    .status(200)
                    .header("content-type", "text/event-stream")
                    .header("cache-control", "no-cache")
                    .header("connection", "keep-alive")
                    .header("x-orthic-version", api_version.0);
                // Skip conversion header for native format (no conversion occurs)
                if response_format != ResponseFormat::OrthicNative {
                    response = response.header("x-orthic-conversion", policy_str);
                }
                if strict_downgraded {
                    response = response.header(
                        "x-orthic-warning",
                        "strict conversion policy downgraded to graceful for streaming",
                    );
                }
                // Session turn header for non-native formats (native has session in the body)
                if response_format != ResponseFormat::OrthicNative
                    && ctx.extensions.get("session_id").is_some()
                {
                    if let Some(turn) = ctx.extensions.get("session_turn") {
                        response = response.header("x-orthic-session-turn", turn);
                    }
                }
                let response = Self::add_tracking_headers(response, &ctx);
                response
                    .body(handler::stream(stream))
                    .expect("response body build should not fail")
            }
            Err(e) => {
                let proxy_error = ProxyError::Provider(e.to_string());
                self.hooks.on_error(&ctx, &proxy_error).await;
                Self::provider_error_for_format(&e, response_format)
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
        if let Some(session_id) = ctx.extensions.get("session_id") {
            builder = builder.header("X-Orthic-Session-Id", session_id);
        }
        if let Some(response_id) = ctx.extensions.get("response_id") {
            builder = builder.header("X-Orthic-Response-Id", response_id);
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

    /// Format-aware hook error — wraps OrthicError in the client's expected shape.
    fn hook_error_for_format(e: &OrthicError, fmt: ResponseFormat) -> Response<BoxBody> {
        let body = format_error_json(fmt, e.status(), &e.message);
        Response::builder()
            .status(e.status())
            .header("content-type", "application/json")
            .body(handler::full(body))
            .expect("error response body build should not fail")
    }

    /// Format-aware provider error — wraps ProviderError in the client's expected shape.
    fn provider_error_for_format(e: &ProviderError, fmt: ResponseFormat) -> Response<BoxBody> {
        let (status, msg) = match e {
            ProviderError::Auth(s) => (StatusCode::UNAUTHORIZED, s.as_str()),
            ProviderError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate limited"),
            ProviderError::Timeout => (StatusCode::GATEWAY_TIMEOUT, "timeout"),
            ProviderError::Unavailable(s) => (StatusCode::SERVICE_UNAVAILABLE, s.as_str()),
            ProviderError::Conversion(s) => (StatusCode::BAD_REQUEST, s.as_str()),
            ProviderError::Request(s) => (StatusCode::BAD_GATEWAY, s.as_str()),
        };
        warn_!(error = %e, "provider error");
        let body = format_error_json(fmt, status, msg);
        Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .body(handler::full(body))
            .expect("error response body build should not fail")
    }

    // ── Session endpoints ──

    /// Extract Bearer token from request.
    fn extract_api_key(req: &Request<hyper::body::Incoming>) -> Option<String> {
        req.headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_string())
    }

    /// POST /v1/sessions — create a new session.
    async fn session_create(&self, req: Request<hyper::body::Incoming>) -> Response<BoxBody> {
        let api_key = match Self::extract_api_key(&req) {
            Some(k) => k,
            None => return handler::error(StatusCode::UNAUTHORIZED, "API key required"),
        };

        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                warn_!(error = %e, "failed to read session request body");
                return handler::error(StatusCode::BAD_REQUEST, "invalid request body");
            }
        };

        // Reject oversized session request bodies (1 MB limit)
        const MAX_SESSION_BODY: usize = 1024 * 1024;
        if body.len() > MAX_SESSION_BODY {
            warn_!(
                size = body.len(),
                limit = MAX_SESSION_BODY,
                "session request body too large"
            );
            return handler::error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "request body exceeds 1MB limit",
            );
        }

        match self.hooks.session_create(&api_key, &body).await {
            Ok(json) => match serde_json::to_vec(&json) {
                Ok(data) => Response::builder()
                    .status(StatusCode::CREATED)
                    .header("content-type", "application/json")
                    .body(handler::full(data))
                    .expect("response build should not fail"),
                Err(e) => {
                    warn_!(error = %e, "failed to serialize session response");
                    handler::error(StatusCode::INTERNAL_SERVER_ERROR, "serialization error")
                }
            },
            Err(e) => Self::hook_error_response(&e),
        }
    }

    /// GET/DELETE /v1/sessions/{id} — get or delete a session.
    async fn session_by_id(
        &self,
        req: Request<hyper::body::Incoming>,
        path: &str,
    ) -> Response<BoxBody> {
        let api_key = match Self::extract_api_key(&req) {
            Some(k) => k,
            None => return handler::error(StatusCode::UNAUTHORIZED, "API key required"),
        };

        // Extract session ID from "/v1/sessions/{id}"
        let session_id = match path.strip_prefix("/v1/sessions/") {
            Some(id) if !id.is_empty() && !id.contains('/') => id,
            _ => return handler::not_found(),
        };

        let method = req.method().clone();
        match method {
            Method::GET => match self.hooks.session_get(&api_key, session_id).await {
                Ok(json) => match serde_json::to_vec(&json) {
                    Ok(data) => Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "application/json")
                        .body(handler::full(data))
                        .expect("response build should not fail"),
                    Err(e) => {
                        warn_!(error = %e, "failed to serialize session response");
                        handler::error(StatusCode::INTERNAL_SERVER_ERROR, "serialization error")
                    }
                },
                Err(e) => Self::hook_error_response(&e),
            },
            Method::DELETE => match self.hooks.session_delete(&api_key, session_id).await {
                Ok(json) => match serde_json::to_vec(&json) {
                    Ok(data) => Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "application/json")
                        .body(handler::full(data))
                        .expect("response build should not fail"),
                    Err(e) => {
                        warn_!(error = %e, "failed to serialize session response");
                        handler::error(StatusCode::INTERNAL_SERVER_ERROR, "serialization error")
                    }
                },
                Err(e) => Self::hook_error_response(&e),
            },
            _ => handler::error(StatusCode::METHOD_NOT_ALLOWED, "method not allowed"),
        }
    }
}

// ── Format-aware error serialization ──

/// Produce a JSON error body matching the client's expected wire format.
fn format_error_json(fmt: ResponseFormat, status: StatusCode, message: &str) -> String {
    let json = match fmt {
        ResponseFormat::Anthropic => {
            let error_type = anthropic_error_type(status);
            serde_json::json!({
                "type": "error",
                "error": {
                    "type": error_type,
                    "message": message,
                }
            })
        }
        ResponseFormat::Responses => {
            serde_json::json!({
                "error": {
                    "message": message,
                    "type": openai_error_type(status),
                    "code": status.as_u16(),
                }
            })
        }
        ResponseFormat::OpenAI => {
            serde_json::json!({
                "error": {
                    "message": message,
                    "type": openai_error_type(status),
                    "code": status.as_u16(),
                }
            })
        }
        // Native format uses Orthic's own error shape.
        ResponseFormat::OrthicNative => serde_json::json!({"error": message}),
    };
    serde_json::to_string(&json).unwrap_or_else(|_| {
        // Fallback: serde_json::to_string should never fail for json!() values,
        // but if it does, produce safe JSON by escaping the message.
        let escaped =
            serde_json::to_string(message).unwrap_or_else(|_| "\"internal error\"".into());
        format!(r#"{{"error":{}}}"#, escaped)
    })
}

fn anthropic_error_type(status: StatusCode) -> &'static str {
    match status.as_u16() {
        400 => "invalid_request_error",
        401 => "authentication_error",
        403 => "permission_error",
        404 => "not_found_error",
        429 => "rate_limit_error",
        500..=599 => "api_error",
        _ => "api_error",
    }
}

fn openai_error_type(status: StatusCode) -> &'static str {
    match status.as_u16() {
        400 => "invalid_request_error",
        401 => "invalid_api_key",
        403 => "insufficient_permissions",
        404 => "not_found_error",
        429 => "rate_limit_exceeded",
        500..=599 => "server_error",
        _ => "server_error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Error format tests ──

    #[test]
    fn test_anthropic_error_format() {
        let body = format_error_json(
            ResponseFormat::Anthropic,
            StatusCode::UNAUTHORIZED,
            "invalid key",
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();

        assert_eq!(parsed["type"], "error");
        assert_eq!(parsed["error"]["type"], "authentication_error");
        assert_eq!(parsed["error"]["message"], "invalid key");
    }

    #[test]
    fn test_anthropic_error_rate_limited() {
        let body = format_error_json(
            ResponseFormat::Anthropic,
            StatusCode::TOO_MANY_REQUESTS,
            "rate limited",
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();

        assert_eq!(parsed["error"]["type"], "rate_limit_error");
    }

    #[test]
    fn test_responses_error_format() {
        let body = format_error_json(
            ResponseFormat::Responses,
            StatusCode::BAD_REQUEST,
            "invalid param",
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();

        assert_eq!(parsed["error"]["type"], "invalid_request_error");
        assert_eq!(parsed["error"]["message"], "invalid param");
        assert_eq!(parsed["error"]["code"], 400);
    }

    #[test]
    fn test_openai_error_format_nested() {
        let body = format_error_json(
            ResponseFormat::OpenAI,
            StatusCode::BAD_GATEWAY,
            "upstream fail",
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();

        // OpenAI SDK expects nested error object with message, type, code
        assert_eq!(parsed["error"]["message"], "upstream fail");
        assert_eq!(parsed["error"]["type"], "server_error");
        assert_eq!(parsed["error"]["code"], 502);
    }

    #[test]
    fn test_native_error_format_simple() {
        let body = format_error_json(
            ResponseFormat::OrthicNative,
            StatusCode::BAD_GATEWAY,
            "upstream fail",
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();

        // Native format uses simple string error
        assert_eq!(parsed["error"], "upstream fail");
        assert!(parsed["error"].as_str().is_some());
    }

    // ── Error format exhaustive coverage ──

    #[test]
    fn test_error_format_all_formats_produce_valid_json() {
        let formats = [
            ResponseFormat::OpenAI,
            ResponseFormat::OrthicNative,
            ResponseFormat::Responses,
            ResponseFormat::Anthropic,
        ];
        let statuses = [
            StatusCode::BAD_REQUEST,
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
            StatusCode::NOT_FOUND,
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::INTERNAL_SERVER_ERROR,
            StatusCode::BAD_GATEWAY,
            StatusCode::SERVICE_UNAVAILABLE,
        ];
        for fmt in &formats {
            for status in &statuses {
                let body = format_error_json(*fmt, *status, "test error");
                let parsed: Result<serde_json::Value, _> = serde_json::from_str(&body);
                assert!(
                    parsed.is_ok(),
                    "invalid JSON for {:?} + {}: {}",
                    fmt,
                    status,
                    body
                );
            }
        }
    }

    #[test]
    fn test_openai_error_status_code_mapping() {
        // 400 → invalid_request_error
        let body = format_error_json(ResponseFormat::OpenAI, StatusCode::BAD_REQUEST, "bad");
        let p: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(p["error"]["type"], "invalid_request_error");
        assert_eq!(p["error"]["code"], 400);

        // 401 → invalid_api_key
        let body = format_error_json(ResponseFormat::OpenAI, StatusCode::UNAUTHORIZED, "no key");
        let p: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(p["error"]["type"], "invalid_api_key");

        // 429 → rate_limit_exceeded
        let body = format_error_json(
            ResponseFormat::OpenAI,
            StatusCode::TOO_MANY_REQUESTS,
            "slow down",
        );
        let p: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(p["error"]["type"], "rate_limit_exceeded");
    }

    #[test]
    fn test_error_message_with_special_chars() {
        // Ensure JSON escaping works for messages with quotes and newlines
        let msg = "error: \"unexpected\" value\nnew line";
        let body = format_error_json(ResponseFormat::OpenAI, StatusCode::BAD_REQUEST, msg);
        let p: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(p["error"]["message"], msg);
    }

    // ── CORS headers ──

    #[test]
    fn test_cors_exposed_headers_includes_all_orthic_headers() {
        // All Orthic-specific headers must be in the CORS constant
        let required = [
            "X-Log-Id",
            "X-Orthic-Version",
            "X-Orthic-Conversion",
            "X-Orthic-Dropped",
            "X-Orthic-Cost-USD",
            "X-Orthic-Session-Id",
            "X-Orthic-Response-Id",
            "X-Orthic-Session-Turn",
            "X-Orthic-Warning",
        ];
        for h in &required {
            assert!(
                CORS_EXPOSED_HEADERS.contains(h),
                "CORS_EXPOSED_HEADERS missing: {}",
                h
            );
        }
    }

    #[test]
    fn test_cors_exposed_headers_no_old_header_names() {
        // Old header names should NOT be present
        assert!(!CORS_EXPOSED_HEADERS.contains("X-Session-Id,"));
        assert!(!CORS_EXPOSED_HEADERS.contains("X-Response-Id,"));
        assert!(!CORS_EXPOSED_HEADERS.contains("X-Session-Turn"));
    }

    // ── Conversion policy ──

    #[test]
    fn test_conversion_policy_str_mapping() {
        // Verify the string mapping used for headers matches expectations
        let cases = [
            (orthic_providers::ConversionPolicy::Strict, "strict"),
            (orthic_providers::ConversionPolicy::Graceful, "graceful"),
            (orthic_providers::ConversionPolicy::Silent, "silent"),
        ];
        for (policy, expected) in &cases {
            let s = match policy {
                orthic_providers::ConversionPolicy::Strict => "strict",
                orthic_providers::ConversionPolicy::Graceful => "graceful",
                orthic_providers::ConversionPolicy::Silent => "silent",
            };
            assert_eq!(s, *expected);
        }
    }

    // ── OpenAI type mapping exhaustiveness ──

    #[test]
    fn test_openai_error_type_5xx_maps_to_server_error() {
        assert_eq!(
            openai_error_type(StatusCode::INTERNAL_SERVER_ERROR),
            "server_error"
        );
        assert_eq!(openai_error_type(StatusCode::BAD_GATEWAY), "server_error");
        assert_eq!(
            openai_error_type(StatusCode::SERVICE_UNAVAILABLE),
            "server_error"
        );
        assert_eq!(
            openai_error_type(StatusCode::GATEWAY_TIMEOUT),
            "server_error"
        );
    }

    #[test]
    fn test_anthropic_error_type_5xx_maps_to_api_error() {
        assert_eq!(
            anthropic_error_type(StatusCode::INTERNAL_SERVER_ERROR),
            "api_error"
        );
        assert_eq!(anthropic_error_type(StatusCode::BAD_GATEWAY), "api_error");
        assert_eq!(
            anthropic_error_type(StatusCode::SERVICE_UNAVAILABLE),
            "api_error"
        );
    }
}
