//! Response headers for API gateway.

use super::context::RequestContext;
use super::dag::PipelineContext;

/// Standard response header names per design document.
pub mod header_names {
    /// Route ID that handled this request
    pub const ROUTE_ID: &str = "X-Route-Id";
    /// Current provider ID (may be fallback provider)
    pub const PROVIDER_ID: &str = "X-Provider-Id";
    /// Original provider ID if fallback occurred (route stays same, provider changes)
    pub const FALLBACK_FROM: &str = "X-Fallback-From";
    pub const TOKENS_USED: &str = "X-Tokens-Used";
    pub const RATE_LIMIT_REMAINING: &str = "X-Rate-Limit-Remaining";
    pub const CREDITS_REMAINING: &str = "X-Credits-Remaining";
    pub const LOGID: &str = "X-Logid";
}

/// Response headers to add to API responses.
#[derive(Debug, Clone, Default)]
pub struct ResponseHeaders {
    pub route_id: Option<String>,
    pub provider_id: Option<String>,
    pub fallback_from: Option<String>,
    pub tokens_used: Option<i32>,
    pub rate_limit_remaining: Option<i64>,
    pub credits_remaining: Option<i64>,
    pub logid: Option<String>,
}

impl ResponseHeaders {
    /// Create response headers from request context.
    pub fn from_context(ctx: &RequestContext) -> Self {
        Self {
            route_id: Some(ctx.metadata.route_id.clone()),
            provider_id: Some(ctx.metadata.provider_id.clone()),
            fallback_from: ctx.metadata.fallback_from.clone(),
            tokens_used: Some(ctx.metadata.input_tokens + ctx.metadata.output_tokens),
            rate_limit_remaining: None,
            credits_remaining: None,
            logid: None,
        }
    }

    /// Create response headers from pipeline context.
    pub fn from_pipeline_context(ctx: &PipelineContext) -> Self {
        let auth = ctx.auth();

        // Use actual provider_id if fallback occurred
        let provider_id = ctx
            .get::<String>("actual_provider_id")
            .or_else(|| auth.map(|a| a.provider.id.clone()));

        Self {
            route_id: auth.map(|a| a.route.id.clone()),
            provider_id,
            // Use original_provider_id (set during fallback) for X-Fallback-From header
            // This indicates the original provider before quota-triggered fallback
            fallback_from: ctx.get::<String>("original_provider_id"),
            tokens_used: Some(ctx.input_tokens() + ctx.output_tokens()),
            rate_limit_remaining: None,
            credits_remaining: None,
            logid: Some(ctx.logid.clone()),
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

    /// Set logid.
    pub fn with_logid(mut self, logid: String) -> Self {
        self.logid = Some(logid);
        self
    }

    /// Convert to header pairs for HTTP response.
    pub fn to_header_pairs(&self) -> Vec<(&'static str, String)> {
        let mut headers = Vec::new();

        if let Some(ref id) = self.route_id {
            headers.push((header_names::ROUTE_ID, id.clone()));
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
        if let Some(ref id) = self.logid {
            headers.push((header_names::LOGID, id.clone()));
        }

        headers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_response_headers_default() {
        let headers = ResponseHeaders::default();
        assert!(headers.route_id.is_none());
        assert!(headers.provider_id.is_none());
        assert!(headers.fallback_from.is_none());
        assert!(headers.tokens_used.is_none());
        assert!(headers.rate_limit_remaining.is_none());
        assert!(headers.credits_remaining.is_none());
        assert!(headers.logid.is_none());
    }

    #[test]
    fn test_response_headers_to_header_pairs_empty() {
        let headers = ResponseHeaders::default();
        let pairs = headers.to_header_pairs();
        assert!(pairs.is_empty());
    }

    #[test]
    fn test_response_headers_to_header_pairs_full() {
        let headers = ResponseHeaders {
            route_id: Some("route-123".to_string()),
            provider_id: Some("prv-456".to_string()),
            fallback_from: Some("prv-789".to_string()),
            tokens_used: Some(150),
            rate_limit_remaining: Some(50),
            credits_remaining: Some(10000),
            logid: Some("logid-abc".to_string()),
        };
        let pairs = headers.to_header_pairs();
        assert_eq!(pairs.len(), 7);

        // Verify header names
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::ROUTE_ID && v == "route-123"));
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::PROVIDER_ID && v == "prv-456"));
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::FALLBACK_FROM && v == "prv-789"));
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::TOKENS_USED && v == "150"));
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::RATE_LIMIT_REMAINING && v == "50"));
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::CREDITS_REMAINING && v == "10000"));
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::LOGID && v == "logid-abc"));
    }

    #[test]
    fn test_response_headers_partial() {
        let headers = ResponseHeaders {
            route_id: Some("route-123".to_string()),
            tokens_used: Some(42),
            ..Default::default()
        };
        let pairs = headers.to_header_pairs();
        assert_eq!(pairs.len(), 2);
    }

    #[test]
    fn test_with_rate_limit_remaining() {
        let headers = ResponseHeaders::default().with_rate_limit_remaining(99);
        assert_eq!(headers.rate_limit_remaining, Some(99));
    }

    #[test]
    fn test_with_credits_remaining() {
        let headers = ResponseHeaders::default().with_credits_remaining(50000);
        assert_eq!(headers.credits_remaining, Some(50000));
    }

    #[test]
    fn test_with_logid() {
        let headers = ResponseHeaders::default().with_logid("log-xyz".to_string());
        assert_eq!(headers.logid, Some("log-xyz".to_string()));
    }

    #[test]
    fn test_builder_chain() {
        let headers = ResponseHeaders::default()
            .with_rate_limit_remaining(10)
            .with_credits_remaining(5000)
            .with_logid("chain-test".to_string());
        assert_eq!(headers.rate_limit_remaining, Some(10));
        assert_eq!(headers.credits_remaining, Some(5000));
        assert_eq!(headers.logid, Some("chain-test".to_string()));
    }

    #[test]
    fn test_header_names_constants() {
        assert_eq!(header_names::ROUTE_ID, "X-Route-Id");
        assert_eq!(header_names::PROVIDER_ID, "X-Provider-Id");
        assert_eq!(header_names::FALLBACK_FROM, "X-Fallback-From");
        assert_eq!(header_names::TOKENS_USED, "X-Tokens-Used");
        assert_eq!(header_names::RATE_LIMIT_REMAINING, "X-Rate-Limit-Remaining");
        assert_eq!(header_names::CREDITS_REMAINING, "X-Credits-Remaining");
        assert_eq!(header_names::LOGID, "X-Logid");
    }

    #[test]
    fn test_from_pipeline_context() {
        let ctx = PipelineContext::new("test-logid");
        ctx.set_tokens(100, 200);

        let headers = ResponseHeaders::from_pipeline_context(&ctx);
        assert!(headers.route_id.is_none()); // No auth set
        assert_eq!(headers.tokens_used, Some(300)); // 100 + 200
        assert_eq!(headers.logid, Some("test-logid".to_string()));
    }

    #[test]
    fn test_tokens_used_zero() {
        let headers = ResponseHeaders {
            tokens_used: Some(0),
            ..Default::default()
        };
        let pairs = headers.to_header_pairs();
        assert!(pairs
            .iter()
            .any(|(k, v)| *k == header_names::TOKENS_USED && v == "0"));
    }
}
