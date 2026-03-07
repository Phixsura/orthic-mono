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

use async_trait::async_trait;
use bytes::Bytes;
use orthic_common::OrthicError;
use orthic_providers::{ChatStream, ProviderError, UniversalRequest, UniversalResponse};
use thiserror::Error;

/// Minimal request context for hooks.
///
/// This contains only the information needed for open-source hooks.
/// Enterprise features extend this with their own context types.
#[derive(Debug, Clone)]
pub struct HookContext {
    /// Unique request identifier for tracing.
    pub logid: String,
    /// Target model name.
    pub model: String,
    /// Whether this is a streaming request.
    pub stream: bool,
    /// Custom data that hooks can attach (for passing data between hooks).
    pub extensions: Extensions,
}

impl HookContext {
    /// Create a new hook context.
    pub fn new(logid: String, model: String, stream: bool) -> Self {
        Self {
            logid,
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
    /// Tokens read from provider's prompt cache (Anthropic style)
    pub cached_input_tokens: Option<i32>,
    /// Tokens written to provider's prompt cache (Anthropic style)
    pub cache_write_tokens: Option<i32>,
}

/// Hook error type alias for OrthicError.
///
/// This provides backward compatibility while using the unified error type.
pub type HookError = OrthicError;

/// Proxy error for hook error handling.
#[derive(Debug, Error)]
pub enum ProxyError {
    /// Hook returned an error.
    #[error(transparent)]
    Hook(#[from] OrthicError),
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
    async fn on_request(&self, _ctx: &mut HookContext) -> Result<(), OrthicError> {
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
        _request: &mut UniversalRequest,
    ) -> Result<(), OrthicError> {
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
    async fn on_stream_chunk(&self, _ctx: &HookContext, _chunk: &Bytes) -> Result<(), OrthicError> {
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
    ) -> Result<(), OrthicError> {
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
        _request: &UniversalRequest,
    ) -> Option<Result<UniversalResponse, ProviderError>> {
        None
    }

    /// Optional hook to handle forwarding for streaming requests.
    ///
    /// Return `Some(result)` to handle forwarding, `None` to use default ProviderRegistry.
    /// Use this for dynamic provider resolution (e.g., enterprise mode with DynamicForwarder).
    async fn forward_chat_stream(
        &self,
        _ctx: &HookContext,
        _request: &UniversalRequest,
    ) -> Option<Result<ChatStream, ProviderError>> {
        None
    }

    // ── Session management ──

    /// Create a new session. Returns session JSON or error.
    async fn session_create(
        &self,
        _api_key: &str,
        _body: &[u8],
    ) -> Result<serde_json::Value, OrthicError> {
        Err(OrthicError::not_found("sessions not enabled"))
    }

    /// Get a session by ID. Returns session JSON or error.
    async fn session_get(
        &self,
        _api_key: &str,
        _session_id: &str,
    ) -> Result<serde_json::Value, OrthicError> {
        Err(OrthicError::not_found("sessions not enabled"))
    }

    /// Delete (archive) a session by ID. Returns success JSON or error.
    async fn session_delete(
        &self,
        _api_key: &str,
        _session_id: &str,
    ) -> Result<serde_json::Value, OrthicError> {
        Err(OrthicError::not_found("sessions not enabled"))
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

        let mut req = UniversalRequest {
            model: "gpt-4".into(),
            messages: vec![],
            stream: false,
            ..Default::default()
        };
        assert!(hooks.before_forward(&mut ctx, &mut req).await.is_ok());

        let chunk = Bytes::from("data: test\n\n");
        assert!(hooks.on_stream_chunk(&ctx, &chunk).await.is_ok());

        let usage = Usage {
            input_tokens: 10,
            output_tokens: 20,
            cached_input_tokens: None,
            cache_write_tokens: None,
        };
        assert!(hooks.after_response(&mut ctx, &usage).await.is_ok());

        // on_error doesn't return anything
        let error = ProxyError::Internal("test".into());
        hooks.on_error(&ctx, &error).await;
    }

    #[test]
    fn test_hook_error_constructors() {
        let err = OrthicError::unauthorized("invalid token");
        assert_eq!(err.status().as_u16(), 401);
        assert_eq!(err.error_code(), 1010001);

        let err = OrthicError::rate_limited("too many requests");
        assert_eq!(err.status().as_u16(), 429);
        assert_eq!(err.error_code(), 1030001);

        let err = OrthicError::forbidden("access denied");
        assert_eq!(err.status().as_u16(), 403);
        assert_eq!(err.error_code(), 1010002);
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

    #[tokio::test]
    async fn test_noop_session_create_returns_not_found() {
        let hooks = NoopHooks::new();
        let result = hooks.session_create("sk-test", b"{}").await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.status().as_u16(), 404);
    }

    #[tokio::test]
    async fn test_noop_session_get_returns_not_found() {
        let hooks = NoopHooks::new();
        let result = hooks.session_get("sk-test", "sess_123").await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().status().as_u16(), 404);
    }

    #[tokio::test]
    async fn test_noop_session_delete_returns_not_found() {
        let hooks = NoopHooks::new();
        let result = hooks.session_delete("sk-test", "sess_123").await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().status().as_u16(), 404);
    }
}
