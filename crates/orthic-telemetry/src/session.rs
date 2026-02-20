//! Session tracking for request correlation.
//!
//! Provides session context for correlating multiple requests within a conversation
//! or workflow. Integrates with OpenTelemetry spans for distributed tracing.
//!
//! # Headers
//!
//! - `X-Session-Id`: Unique session identifier (e.g., `sess_abc123`)
//! - `X-Trace-Id`: Optional trace identifier for external correlation
//! - `X-Parent-Span-Id`: Optional parent span for distributed tracing
//!
//! # Example
//!
//! ```rust,ignore
//! use orthic_telemetry::session::SessionContext;
//!
//! let session = SessionContext::new()
//!     .with_session_id("sess_abc123")
//!     .with_trace_id("trace_xyz789")
//!     .with_parent_span_id("span_parent");
//!
//! // Get current span ID for response header
//! let span_id = session.generate_span_id();
//! ```

use std::sync::atomic::{AtomicU64, Ordering};

/// Global counter for generating unique span IDs within a session.
static SPAN_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Session context for request correlation.
///
/// Tracks session, trace, and span information for distributed tracing.
#[derive(Debug, Clone, Default)]
pub struct SessionContext {
    /// Session ID from X-Session-Id header.
    /// Used to correlate multiple requests in a conversation.
    pub session_id: Option<String>,

    /// Trace ID from X-Trace-Id header.
    /// Used for external correlation with other tracing systems.
    pub trace_id: Option<String>,

    /// Parent span ID from X-Parent-Span-Id header.
    /// Used to establish parent-child relationships in distributed tracing.
    pub parent_span_id: Option<String>,

    /// Current span ID generated for this request.
    /// Returned in X-Span-Id response header.
    pub span_id: Option<String>,

    /// Request index within the session (auto-incremented).
    pub span_index: u64,
}

impl SessionContext {
    /// Create a new empty session context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the session ID.
    pub fn with_session_id(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = Some(session_id.into());
        self
    }

    /// Set the trace ID.
    pub fn with_trace_id(mut self, trace_id: impl Into<String>) -> Self {
        self.trace_id = Some(trace_id.into());
        self
    }

    /// Set the parent span ID.
    pub fn with_parent_span_id(mut self, parent_span_id: impl Into<String>) -> Self {
        self.parent_span_id = Some(parent_span_id.into());
        self
    }

    /// Generate a unique span ID for this request.
    ///
    /// The span ID format is: `span_{timestamp_hex}_{counter_hex}`
    /// This ensures uniqueness across restarts and concurrent requests.
    pub fn generate_span_id(&mut self) -> String {
        let counter = SPAN_COUNTER.fetch_add(1, Ordering::Relaxed);
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros() as u64)
            .unwrap_or(0);

        let span_id = format!("span_{:x}_{:x}", timestamp, counter);
        self.span_id = Some(span_id.clone());
        self.span_index = counter;
        span_id
    }

    /// Check if this context has any session information.
    pub fn has_session(&self) -> bool {
        self.session_id.is_some()
    }

    /// Check if this context has trace information.
    pub fn has_trace(&self) -> bool {
        self.trace_id.is_some() || self.parent_span_id.is_some()
    }

    /// Get session ID reference.
    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    /// Get trace ID reference.
    pub fn trace_id(&self) -> Option<&str> {
        self.trace_id.as_deref()
    }

    /// Get parent span ID reference.
    pub fn parent_span_id(&self) -> Option<&str> {
        self.parent_span_id.as_deref()
    }

    /// Get current span ID reference.
    pub fn span_id(&self) -> Option<&str> {
        self.span_id.as_deref()
    }
}

/// Header names for session tracking.
pub mod headers {
    /// Session ID header name.
    pub const X_SESSION_ID: &str = "x-session-id";

    /// Trace ID header name.
    pub const X_TRACE_ID: &str = "x-trace-id";

    /// Parent span ID header name.
    pub const X_PARENT_SPAN_ID: &str = "x-parent-span-id";

    /// Response span ID header name.
    pub const X_SPAN_ID: &str = "x-span-id";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_context_builder() {
        let session = SessionContext::new()
            .with_session_id("sess_abc123")
            .with_trace_id("trace_xyz789")
            .with_parent_span_id("span_parent");

        assert_eq!(session.session_id(), Some("sess_abc123"));
        assert_eq!(session.trace_id(), Some("trace_xyz789"));
        assert_eq!(session.parent_span_id(), Some("span_parent"));
        assert!(session.has_session());
        assert!(session.has_trace());
    }

    #[test]
    fn test_generate_span_id() {
        let mut session = SessionContext::new();
        let span1 = session.generate_span_id();
        let mut session2 = SessionContext::new();
        let span2 = session2.generate_span_id();

        // Span IDs should be unique
        assert_ne!(span1, span2);
        assert!(span1.starts_with("span_"));
        assert!(span2.starts_with("span_"));

        // Should be stored in context
        assert_eq!(session.span_id(), Some(span1.as_str()));
    }

    #[test]
    fn test_empty_session() {
        let session = SessionContext::new();
        assert!(!session.has_session());
        assert!(!session.has_trace());
        assert!(session.session_id().is_none());
    }
}
