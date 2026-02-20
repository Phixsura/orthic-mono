//! OpenTelemetry GenAI Semantic Conventions Spans.
//!
//! Provides span recording following the OpenTelemetry GenAI semantic conventions (v1.37+).
//! See: https://opentelemetry.io/docs/specs/semconv/gen-ai/
//!
//! # Example
//!
//! ```rust,ignore
//! use orthic_telemetry::spans::RequestSpan;
//!
//! let mut span = RequestSpan::start(&ctx);
//! // ... process request ...
//! span.set_tokens(100, 200);
//! span.set_finish_reason("stop");
//! span.end();
//! ```

#[cfg(feature = "otel")]
use opentelemetry::{
    global,
    trace::{Span, SpanKind, Status, Tracer},
    KeyValue,
};

/// GenAI semantic convention attribute names.
pub mod attr {
    // GenAI standard attributes (required)
    pub const GEN_AI_SYSTEM: &str = "gen_ai.system";
    pub const GEN_AI_REQUEST_MODEL: &str = "gen_ai.request.model";
    pub const GEN_AI_PROVIDER_NAME: &str = "gen_ai.provider.name";
    pub const GEN_AI_OPERATION_NAME: &str = "gen_ai.operation.name";
    pub const GEN_AI_REQUEST_TEMPERATURE: &str = "gen_ai.request.temperature";
    pub const GEN_AI_REQUEST_MAX_TOKENS: &str = "gen_ai.request.max_tokens";
    pub const GEN_AI_USAGE_INPUT_TOKENS: &str = "gen_ai.usage.input_tokens";
    pub const GEN_AI_USAGE_OUTPUT_TOKENS: &str = "gen_ai.usage.output_tokens";
    pub const GEN_AI_USAGE_TOTAL_TOKENS: &str = "gen_ai.usage.total_tokens";
    pub const GEN_AI_RESPONSE_FINISH_REASON: &str = "gen_ai.response.finish_reason";

    // Orthic Gateway custom attributes
    pub const ORTHIC_ROUTE_ID: &str = "orthic.route_id";
    pub const ORTHIC_ROUTE_NAME: &str = "orthic.route_name";
    pub const ORTHIC_API_KEY_ID: &str = "orthic.api_key_id";
    pub const ORTHIC_WORKSPACE_ID: &str = "orthic.workspace_id";
    pub const ORTHIC_ORGANIZATION_ID: &str = "orthic.organization_id";
    pub const ORTHIC_PROVIDER_ID: &str = "orthic.provider_id";
    pub const ORTHIC_SYNTHETIC: &str = "orthic.synthetic";
    pub const ORTHIC_STREAMING: &str = "orthic.streaming";
    pub const ORTHIC_FALLBACK_USED: &str = "orthic.fallback_used";
    pub const ORTHIC_COST_USD: &str = "orthic.cost_usd";

    // Session tracking attributes
    pub const ORTHIC_SESSION_ID: &str = "orthic.session_id";
    pub const ORTHIC_TRACE_ID: &str = "orthic.trace_id";
    pub const ORTHIC_PARENT_SPAN_ID: &str = "orthic.parent_span_id";
    pub const ORTHIC_SPAN_ID: &str = "orthic.span_id";
    pub const ORTHIC_SPAN_INDEX: &str = "orthic.span_index";

    // Error attributes
    pub const ERROR: &str = "error";
    pub const ERROR_TYPE: &str = "error.type";
    pub const ERROR_MESSAGE: &str = "error.message";
    pub const HTTP_STATUS_CODE: &str = "http.status_code";
}

/// Context for creating a request span.
#[derive(Debug, Clone, Default)]
pub struct SpanContext {
    // GenAI attributes
    pub model: String,
    pub provider: String,
    pub operation: String,
    pub temperature: Option<f64>,
    pub max_tokens: Option<i32>,

    // Orthic Gateway attributes
    pub route_id: Option<String>,
    pub route_name: Option<String>,
    pub api_key_id: Option<String>,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub provider_id: Option<String>,
    pub synthetic: bool,
    pub streaming: bool,

    // Session tracking attributes
    pub session_id: Option<String>,
    pub trace_id: Option<String>,
    pub parent_span_id: Option<String>,
    pub span_id: Option<String>,
    pub span_index: Option<u64>,
}

impl SpanContext {
    pub fn new(provider: &str, model: &str) -> Self {
        Self {
            provider: provider.to_string(),
            model: model.to_string(),
            operation: "chat".to_string(),
            ..Default::default()
        }
    }

    pub fn with_route(mut self, route_id: &str, route_name: Option<&str>) -> Self {
        self.route_id = Some(route_id.to_string());
        self.route_name = route_name.map(|s| s.to_string());
        self
    }

    pub fn with_api_key(mut self, api_key_id: &str) -> Self {
        self.api_key_id = Some(api_key_id.to_string());
        self
    }

    pub fn with_workspace(mut self, workspace_id: &str, organization_id: Option<&str>) -> Self {
        self.workspace_id = Some(workspace_id.to_string());
        self.organization_id = organization_id.map(|s| s.to_string());
        self
    }

    pub fn with_synthetic(mut self, synthetic: bool) -> Self {
        self.synthetic = synthetic;
        self
    }

    pub fn with_streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// Set session tracking information.
    pub fn with_session(
        mut self,
        session_id: Option<&str>,
        trace_id: Option<&str>,
        parent_span_id: Option<&str>,
    ) -> Self {
        self.session_id = session_id.map(|s| s.to_string());
        self.trace_id = trace_id.map(|s| s.to_string());
        self.parent_span_id = parent_span_id.map(|s| s.to_string());
        self
    }

    /// Set the current span ID and index.
    pub fn with_span(mut self, span_id: &str, span_index: u64) -> Self {
        self.span_id = Some(span_id.to_string());
        self.span_index = Some(span_index);
        self
    }
}

/// A wrapper around an OpenTelemetry span for LLM requests.
///
/// Follows the OpenTelemetry GenAI semantic conventions.
#[cfg(feature = "otel")]
pub struct RequestSpan {
    span: opentelemetry::global::BoxedSpan,
}

#[cfg(feature = "otel")]
impl RequestSpan {
    /// Start a new request span with the given context.
    pub fn start(ctx: &SpanContext) -> Self {
        let tracer = global::tracer("orthic-gateway");

        let mut attributes = vec![
            // GenAI standard attributes
            KeyValue::new(attr::GEN_AI_SYSTEM, "orthic"),
            KeyValue::new(attr::GEN_AI_REQUEST_MODEL, ctx.model.clone()),
            KeyValue::new(attr::GEN_AI_PROVIDER_NAME, ctx.provider.clone()),
            KeyValue::new(attr::GEN_AI_OPERATION_NAME, ctx.operation.clone()),
            // Orthic Gateway custom attributes
            KeyValue::new(attr::ORTHIC_SYNTHETIC, ctx.synthetic),
            KeyValue::new(attr::ORTHIC_STREAMING, ctx.streaming),
        ];

        // Optional GenAI attributes
        if let Some(temp) = ctx.temperature {
            attributes.push(KeyValue::new(attr::GEN_AI_REQUEST_TEMPERATURE, temp));
        }
        if let Some(max_tokens) = ctx.max_tokens {
            attributes.push(KeyValue::new(
                attr::GEN_AI_REQUEST_MAX_TOKENS,
                max_tokens as i64,
            ));
        }

        // Optional Orthic Gateway attributes
        if let Some(ref route_id) = ctx.route_id {
            attributes.push(KeyValue::new(attr::ORTHIC_ROUTE_ID, route_id.clone()));
        }
        if let Some(ref route_name) = ctx.route_name {
            attributes.push(KeyValue::new(attr::ORTHIC_ROUTE_NAME, route_name.clone()));
        }
        if let Some(ref api_key_id) = ctx.api_key_id {
            attributes.push(KeyValue::new(attr::ORTHIC_API_KEY_ID, api_key_id.clone()));
        }
        if let Some(ref workspace_id) = ctx.workspace_id {
            attributes.push(KeyValue::new(
                attr::ORTHIC_WORKSPACE_ID,
                workspace_id.clone(),
            ));
        }
        if let Some(ref org_id) = ctx.organization_id {
            attributes.push(KeyValue::new(attr::ORTHIC_ORGANIZATION_ID, org_id.clone()));
        }
        if let Some(ref provider_id) = ctx.provider_id {
            attributes.push(KeyValue::new(
                attr::ORTHIC_PROVIDER_ID,
                provider_id.clone(),
            ));
        }

        // Session tracking attributes
        if let Some(ref session_id) = ctx.session_id {
            attributes.push(KeyValue::new(attr::ORTHIC_SESSION_ID, session_id.clone()));
        }
        if let Some(ref trace_id) = ctx.trace_id {
            attributes.push(KeyValue::new(attr::ORTHIC_TRACE_ID, trace_id.clone()));
        }
        if let Some(ref parent_span_id) = ctx.parent_span_id {
            attributes.push(KeyValue::new(
                attr::ORTHIC_PARENT_SPAN_ID,
                parent_span_id.clone(),
            ));
        }
        if let Some(ref span_id) = ctx.span_id {
            attributes.push(KeyValue::new(attr::ORTHIC_SPAN_ID, span_id.clone()));
        }
        if let Some(span_index) = ctx.span_index {
            attributes.push(KeyValue::new(attr::ORTHIC_SPAN_INDEX, span_index as i64));
        }

        let span = tracer
            .span_builder("gen_ai.chat")
            .with_kind(SpanKind::Server)
            .with_attributes(attributes)
            .start(&tracer);

        Self { span }
    }

    /// Set token usage on the span.
    pub fn set_tokens(&mut self, input: i32, output: i32) {
        self.span
            .set_attribute(KeyValue::new(attr::GEN_AI_USAGE_INPUT_TOKENS, input as i64));
        self.span.set_attribute(KeyValue::new(
            attr::GEN_AI_USAGE_OUTPUT_TOKENS,
            output as i64,
        ));
        // Use saturating_add to prevent overflow when input + output exceeds i32::MAX
        self.span.set_attribute(KeyValue::new(
            attr::GEN_AI_USAGE_TOTAL_TOKENS,
            input.saturating_add(output) as i64,
        ));
    }

    /// Set the finish reason (e.g., "stop", "length", "tool_calls").
    pub fn set_finish_reason(&mut self, reason: &str) {
        self.span.set_attribute(KeyValue::new(
            attr::GEN_AI_RESPONSE_FINISH_REASON,
            reason.to_string(),
        ));
    }

    /// Set the cost in USD.
    pub fn set_cost(&mut self, cost_usd: f64) {
        self.span
            .set_attribute(KeyValue::new(attr::ORTHIC_COST_USD, cost_usd));
    }

    /// Set whether fallback was used.
    pub fn set_fallback_used(&mut self, used: bool) {
        self.span
            .set_attribute(KeyValue::new(attr::ORTHIC_FALLBACK_USED, used));
    }

    /// Mark the span as an error with type and message.
    pub fn set_error(&mut self, error_type: &str, message: &str, status_code: Option<i32>) {
        self.span.set_status(Status::error(message.to_string()));
        self.span.set_attribute(KeyValue::new(attr::ERROR, true));
        self.span
            .set_attribute(KeyValue::new(attr::ERROR_TYPE, error_type.to_string()));
        self.span
            .set_attribute(KeyValue::new(attr::ERROR_MESSAGE, message.to_string()));

        if let Some(code) = status_code {
            self.span
                .set_attribute(KeyValue::new(attr::HTTP_STATUS_CODE, code as i64));
        }
    }

    /// End the span.
    pub fn end(mut self) {
        self.span.end();
    }
}

/// Stub implementation when otel feature is disabled.
#[cfg(not(feature = "otel"))]
pub struct RequestSpan;

#[cfg(not(feature = "otel"))]
impl RequestSpan {
    pub fn start(_ctx: &SpanContext) -> Self {
        Self
    }

    pub fn set_tokens(&mut self, _input: i32, _output: i32) {}

    pub fn set_finish_reason(&mut self, _reason: &str) {}

    pub fn set_cost(&mut self, _cost_usd: f64) {}

    pub fn set_fallback_used(&mut self, _used: bool) {}

    pub fn set_error(&mut self, _error_type: &str, _message: &str, _status_code: Option<i32>) {}

    pub fn end(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_span_context_builder() {
        let ctx = SpanContext::new("openai", "gpt-4")
            .with_route("rt_123", Some("my-route"))
            .with_api_key("key_456")
            .with_workspace("ws_789", Some("org_abc"))
            .with_synthetic(false)
            .with_streaming(true);

        assert_eq!(ctx.provider, "openai");
        assert_eq!(ctx.model, "gpt-4");
        assert_eq!(ctx.route_id, Some("rt_123".to_string()));
        assert_eq!(ctx.route_name, Some("my-route".to_string()));
        assert_eq!(ctx.api_key_id, Some("key_456".to_string()));
        assert_eq!(ctx.workspace_id, Some("ws_789".to_string()));
        assert_eq!(ctx.organization_id, Some("org_abc".to_string()));
        assert!(!ctx.synthetic);
        assert!(ctx.streaming);
    }

    #[test]
    fn test_request_span_no_otel() {
        // Without otel feature, this should be a no-op
        let ctx = SpanContext::new("openai", "gpt-4");
        let mut span = RequestSpan::start(&ctx);
        span.set_tokens(100, 200);
        span.set_finish_reason("stop");
        span.set_cost(0.01);
        span.end();
    }
}
