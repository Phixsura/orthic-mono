//! Hook system for extending proxy behavior.
//!
//! Hooks provide extension points at various stages of request processing:
//! - `on_request`: Called when a request is received (authentication, validation)
//! - `before_forward`: Called before forwarding to provider (request modification)
//! - `forward_chat`: Optional hook to handle forwarding (for dynamic providers)
//! - `on_stream_chunk`: Called for each streaming response chunk
//! - `after_response`: Called after response completes (billing, logging)
//! - `on_error`: Called when an error occurs
//!
//! All hook methods have default empty implementations, so implementations
//! only need to override the hooks they care about.

use airlock_providers::{ChatRequest, ChatResponse, ChatStream, ProviderError};
use async_trait::async_trait;
use bytes::Bytes;
use std::fmt;
use thiserror::Error;

/// Minimal request context for hooks.
///
/// This contains only the information needed for open-source hooks.
/// Enterprise features extend this with their own context types.
#[derive(Debug, Clone)]
pub struct HookContext {
    /// Unique request identifier for tracing.
    pub request_id: String,
    /// Target model name.
    pub model: String,
    /// Whether this is a streaming request.
    pub stream: bool,
    /// Custom data that hooks can attach (for passing data between hooks).
    pub extensions: Extensions,
}

impl HookContext {
    /// Create a new hook context.
    pub fn new(request_id: String, model: String, stream: bool) -> Self {
        Self {
            request_id,
            model,
            stream,
            extensions: Extensions::new(),
        }
    }
}

/// Simple type-erased extension map for hook data.
///
/// Allows hooks to store and retrieve custom data by string key.
#[derive(Debug, Clone, Default)]
pub struct Extensions {
    data: std::collections::HashMap<String, String>,
}

impl Extensions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.data.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.data.get(key).map(|s| s.as_str())
    }
}

/// Token usage information from response.
#[derive(Debug, Clone, Default)]
pub struct Usage {
    pub input_tokens: i32,
    pub output_tokens: i32,
}

/// Hook error type.
#[derive(Debug, Clone)]
pub struct HookError {
    /// Numeric error code for API response.
    pub code: i32,
    /// Human-readable error message.
    pub message: String,
    /// HTTP status code.
    pub status: u16,
}

impl HookError {
    #[deprecated(note = "Use HookError::with_code instead")]
    pub fn new(_code: impl Into<String>, message: impl Into<String>, status: u16) -> Self {
        // Legacy constructor - ignores string code, use with_code for numeric codes
        Self {
            code: 0,
            message: message.into(),
            status,
        }
    }

    /// Create a new hook error with numeric code.
    pub fn with_code(code: i32, message: impl Into<String>, status: u16) -> Self {
        Self {
            code,
            message: message.into(),
            status,
        }
    }

    /// Unauthorized error (401).
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::with_code(1010001, message, 401) // ErrorCode::UNAUTHORIZED
    }

    /// Forbidden error (403).
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::with_code(1010002, message, 403) // ErrorCode::FORBIDDEN
    }

    /// Rate limited error (429).
    pub fn rate_limited(message: impl Into<String>) -> Self {
        Self::with_code(1030001, message, 429) // ErrorCode::RATE_LIMITED
    }

    /// Bad request error (400).
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::with_code(1000001, message, 400) // ErrorCode::INVALID_PARAM
    }

    /// Internal error (500).
    pub fn internal(message: impl Into<String>) -> Self {
        Self::with_code(8880001, message, 500) // ErrorCode::INTERNAL
    }
}

impl fmt::Display for HookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for HookError {}

/// Proxy error for hook error handling.
#[derive(Debug, Error)]
pub enum ProxyError {
    /// Hook returned an error.
    #[error(transparent)]
    Hook(#[from] HookError),
    /// Provider error.
    #[error("provider error: {0}")]
    Provider(String),
    /// Internal error.
    #[error("internal error: {0}")]
    Internal(String),
}

/// Hook trait for extending proxy behavior.
///
/// All methods have default empty implementations, allowing implementations
/// to only override the hooks they need.
#[async_trait]
pub trait Hooks: Send + Sync + 'static {
    /// Called when a request is received.
    ///
    /// Use this for:
    /// - Authentication / authorization
    /// - Request validation
    /// - Rate limiting checks
    ///
    /// Return `Err` to reject the request.
    async fn on_request(&self, _ctx: &mut HookContext) -> Result<(), HookError> {
        Ok(())
    }

    /// Called before forwarding the request to the provider.
    ///
    /// Use this for:
    /// - Modifying the request (adding system prompts, etc.)
    /// - Request transformation
    /// - Caching checks
    ///
    /// Return `Err` to reject the request.
    async fn before_forward(
        &self,
        _ctx: &mut HookContext,
        _request: &mut ChatRequest,
    ) -> Result<(), HookError> {
        Ok(())
    }

    /// Called for each chunk in a streaming response.
    ///
    /// Use this for:
    /// - Real-time content filtering
    /// - Streaming metrics
    /// - Progress tracking
    ///
    /// Return `Err` to abort the stream.
    async fn on_stream_chunk(&self, _ctx: &HookContext, _chunk: &Bytes) -> Result<(), HookError> {
        Ok(())
    }

    /// Called after the response completes successfully.
    ///
    /// Use this for:
    /// - Billing / metering
    /// - Usage logging
    /// - Analytics
    async fn after_response(
        &self,
        _ctx: &mut HookContext,
        _usage: &Usage,
    ) -> Result<(), HookError> {
        Ok(())
    }

    /// Called when an error occurs during request processing.
    ///
    /// Use this for:
    /// - Error logging
    /// - Rollback operations
    /// - Alerting
    async fn on_error(&self, _ctx: &HookContext, _error: &ProxyError) {
        // Default: do nothing
    }

    /// Optional hook to handle forwarding for non-streaming requests.
    ///
    /// Return `Some(result)` to handle forwarding, `None` to use default ProviderRegistry.
    /// Use this for dynamic provider resolution (e.g., enterprise mode with DynamicForwarder).
    async fn forward_chat(
        &self,
        _ctx: &HookContext,
        _request: &ChatRequest,
    ) -> Option<Result<ChatResponse, ProviderError>> {
        None
    }

    /// Optional hook to handle forwarding for streaming requests.
    ///
    /// Return `Some(result)` to handle forwarding, `None` to use default ProviderRegistry.
    /// Use this for dynamic provider resolution (e.g., enterprise mode with DynamicForwarder).
    async fn forward_chat_stream(
        &self,
        _ctx: &HookContext,
        _request: &ChatRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        None
    }
}

/// No-op hooks implementation.
///
/// This is the default when no hooks are configured.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopHooks;

impl NoopHooks {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Hooks for NoopHooks {
    // All methods use default implementations (do nothing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_noop_hooks() {
        let hooks = NoopHooks::new();
        let mut ctx = HookContext::new("req-1".into(), "gpt-4".into(), false);

        // All hooks should succeed with no-op
        assert!(hooks.on_request(&mut ctx).await.is_ok());

        let mut req = ChatRequest {
            model: "gpt-4".into(),
            messages: vec![],
            stream: false,
            max_tokens: None,
            temperature: None,
        };
        assert!(hooks.before_forward(&mut ctx, &mut req).await.is_ok());

        let chunk = Bytes::from("data: test\n\n");
        assert!(hooks.on_stream_chunk(&ctx, &chunk).await.is_ok());

        let usage = Usage {
            input_tokens: 10,
            output_tokens: 20,
        };
        assert!(hooks.after_response(&mut ctx, &usage).await.is_ok());

        // on_error doesn't return anything
        let error = ProxyError::Internal("test".into());
        hooks.on_error(&ctx, &error).await;
    }

    #[test]
    fn test_hook_error_constructors() {
        let err = HookError::unauthorized("invalid token");
        assert_eq!(err.status, 401);
        assert_eq!(err.code, 1010001);

        let err = HookError::rate_limited("too many requests");
        assert_eq!(err.status, 429);
        assert_eq!(err.code, 1030001);

        let err = HookError::forbidden("access denied");
        assert_eq!(err.status, 403);
        assert_eq!(err.code, 1010002);
    }

    #[test]
    fn test_extensions() {
        let mut ext = Extensions::new();
        ext.insert("user_id", "123");
        ext.insert("tenant", "acme");

        assert_eq!(ext.get("user_id"), Some("123"));
        assert_eq!(ext.get("tenant"), Some("acme"));
        assert_eq!(ext.get("missing"), None);
    }
}
