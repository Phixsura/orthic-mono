//! Response headers for API gateway.

use super::context::RequestContext;
use super::dag::PipelineContext;

/// Standard response header names per design document.
pub mod header_names {
    pub const ENDPOINT_ID: &str = "X-Endpoint-Id";
    pub const PROVIDER_ID: &str = "X-Provider-Id";
    pub const FALLBACK_FROM: &str = "X-Fallback-From";
    pub const TOKENS_USED: &str = "X-Tokens-Used";
    pub const RATE_LIMIT_REMAINING: &str = "X-Rate-Limit-Remaining";
    pub const CREDITS_REMAINING: &str = "X-Credits-Remaining";
    pub const REQUEST_ID: &str = "X-Request-Id";
}

/// Response headers to add to API responses.
#[derive(Debug, Clone, Default)]
pub struct ResponseHeaders {
    pub endpoint_id: Option<String>,
    pub provider_id: Option<String>,
    pub fallback_from: Option<String>,
    pub tokens_used: Option<i32>,
    pub rate_limit_remaining: Option<i64>,
    pub credits_remaining: Option<i64>,
    pub request_id: Option<String>,
}

impl ResponseHeaders {
    /// Create response headers from request context.
    pub fn from_context(ctx: &RequestContext) -> Self {
        Self {
            endpoint_id: Some(ctx.metadata.endpoint_id.clone()),
            provider_id: Some(ctx.metadata.provider_id.clone()),
            fallback_from: ctx.metadata.fallback_from.clone(),
            tokens_used: Some(ctx.metadata.input_tokens + ctx.metadata.output_tokens),
            rate_limit_remaining: None,
            credits_remaining: None,
            request_id: None,
        }
    }

    /// Create response headers from pipeline context.
    pub fn from_pipeline_context(ctx: &PipelineContext) -> Self {
        let auth = ctx.auth.as_ref();
        Self {
            endpoint_id: auth.map(|a| a.endpoint.id.clone()),
            provider_id: auth.map(|a| a.provider.id.clone()),
            fallback_from: ctx.original_endpoint_id.clone(),
            tokens_used: Some(ctx.input_tokens + ctx.output_tokens),
            rate_limit_remaining: None,
            credits_remaining: None,
            request_id: Some(ctx.request_id.clone()),
        }
    }

    /// Set rate limit remaining.
    pub fn with_rate_limit_remaining(mut self, remaining: i64) -> Self {
        self.rate_limit_remaining = Some(remaining);
        self
    }

    /// Set credits remaining (Platform mode only).
    pub fn with_credits_remaining(mut self, remaining: i64) -> Self {
        self.credits_remaining = Some(remaining);
        self
    }

    /// Set request ID.
    pub fn with_request_id(mut self, request_id: String) -> Self {
        self.request_id = Some(request_id);
        self
    }

    /// Convert to header pairs for HTTP response.
    pub fn to_header_pairs(&self) -> Vec<(&'static str, String)> {
        let mut headers = Vec::new();

        if let Some(ref id) = self.endpoint_id {
            headers.push((header_names::ENDPOINT_ID, id.clone()));
        }
        if let Some(ref id) = self.provider_id {
            headers.push((header_names::PROVIDER_ID, id.clone()));
        }
        if let Some(ref from) = self.fallback_from {
            headers.push((header_names::FALLBACK_FROM, from.clone()));
        }
        if let Some(tokens) = self.tokens_used {
            headers.push((header_names::TOKENS_USED, tokens.to_string()));
        }
        if let Some(remaining) = self.rate_limit_remaining {
            headers.push((header_names::RATE_LIMIT_REMAINING, remaining.to_string()));
        }
        if let Some(remaining) = self.credits_remaining {
            headers.push((header_names::CREDITS_REMAINING, remaining.to_string()));
        }
        if let Some(ref id) = self.request_id {
            headers.push((header_names::REQUEST_ID, id.clone()));
        }

        headers
    }
}
