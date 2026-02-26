//! OpenTelemetry GenAI Semantic Conventions Spans.
//!
//! Provides span recording following the OpenTelemetry GenAI semantic conventions (v1.37+).
//! See: <https://opentelemetry.io/docs/specs/semconv/gen-ai/>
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
    trace::{Span, SpanKind, Status, TraceContextExt, Tracer},
    Context as OtelContext, KeyValue,
};

use std::time::SystemTime;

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

    // Pipeline handler attributes
    pub const ORTHIC_HANDLER_PHASE: &str = "orthic.handler.phase";
    pub const ORTHIC_HANDLER_STEP: &str = "orthic.handler.step";
    pub const ORTHIC_HANDLER_NAME: &str = "orthic.handler.name";
    pub const ORTHIC_HANDLER_DURATION_US: &str = "orthic.handler.duration_us";
    pub const ORTHIC_HANDLER_STATUS: &str = "orthic.handler.status";
    pub const ORTHIC_HANDLER_PARALLEL: &str = "orthic.handler.parallel";

    // Lifecycle phase attributes
    pub const ORTHIC_LIFECYCLE_DURATION_MS: &str = "orthic.lifecycle.duration_ms";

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

/// Handler timing data for OTLP span export.
///
/// Mirrors the gateway's `HandlerTiming` struct without coupling the telemetry
/// crate to the gateway crate.
#[derive(Debug, Clone)]
pub struct PipelineSpanData {
    pub phase: String,
    pub step: String,
    pub handler: String,
    pub duration_us: u64,
    pub status: String,
    pub parallel: bool,
}

/// Lifecycle timing data for OTLP span export.
#[derive(Debug, Clone, Default)]
pub struct LifecycleSpanData {
    pub pipeline_ms: Option<u64>,
    pub provider_request_ms: Option<u64>,
    pub post_response_ms: Option<u64>,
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
            attributes.push(KeyValue::new(attr::ORTHIC_PROVIDER_ID, provider_id.clone()));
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

    /// Emit child spans for each pipeline handler timing.
    ///
    /// Creates OTel child spans linked to this request span, allowing
    /// Jaeger/Tempo users to see per-handler latency breakdown. Each span
    /// gets proper start/end timestamps so they render with visual width.
    ///
    /// Sequential handlers are laid out end-to-end. Parallel handlers
    /// (same step) share the same start time; the offset advances by the
    /// max duration in the parallel group.
    pub fn emit_handler_spans(&self, handlers: &[PipelineSpanData], request_start: SystemTime) {
        use std::time::Duration;

        let tracer = global::tracer("orthic-gateway");
        // We use with_remote_span_context because we cannot move `self.span` into
        // a Context (OTel's current_with_span takes ownership). This marks children
        // as "remote" which is semantically imprecise for in-process spans, but
        // functionally correct — the parent-child link and trace_id propagation
        // work properly in Jaeger/Tempo.
        let parent_cx =
            OtelContext::new().with_remote_span_context(self.span.span_context().clone());

        let mut offset_us: u64 = 0;
        let mut i = 0;

        while i < handlers.len() {
            let h = &handlers[i];

            if h.parallel {
                // Collect consecutive parallel handlers in the same step
                let group_start = i;
                let step = &h.step;
                let mut max_dur: u64 = 0;
                while i < handlers.len() && handlers[i].parallel && handlers[i].step == *step {
                    max_dur = max_dur.max(handlers[i].duration_us);
                    i += 1;
                }
                // Emit all handlers in this parallel group with the same start
                for h in &handlers[group_start..i] {
                    let start = request_start + Duration::from_micros(offset_us);
                    let end = start + Duration::from_micros(h.duration_us);
                    self.emit_single_handler_span(&tracer, &parent_cx, h, start, end);
                }
                offset_us += max_dur;
            } else {
                let start = request_start + Duration::from_micros(offset_us);
                let end = start + Duration::from_micros(h.duration_us);
                self.emit_single_handler_span(&tracer, &parent_cx, h, start, end);
                offset_us += h.duration_us;
                i += 1;
            }
        }
    }

    fn emit_single_handler_span(
        &self,
        tracer: &global::BoxedTracer,
        parent_cx: &OtelContext,
        h: &PipelineSpanData,
        start: SystemTime,
        end: SystemTime,
    ) {
        let attributes = vec![
            KeyValue::new(attr::ORTHIC_HANDLER_PHASE, h.phase.clone()),
            KeyValue::new(attr::ORTHIC_HANDLER_STEP, h.step.clone()),
            KeyValue::new(attr::ORTHIC_HANDLER_NAME, h.handler.clone()),
            KeyValue::new(attr::ORTHIC_HANDLER_DURATION_US, h.duration_us as i64),
            KeyValue::new(attr::ORTHIC_HANDLER_STATUS, h.status.clone()),
            KeyValue::new(attr::ORTHIC_HANDLER_PARALLEL, h.parallel),
        ];

        let builder = tracer
            .span_builder(format!("orthic.handler.{}", h.handler))
            .with_kind(SpanKind::Internal)
            .with_attributes(attributes)
            .with_start_time(start);

        let mut span = tracer.build_with_context(builder, parent_cx);

        if h.status == "error" {
            span.set_status(Status::error(format!("{} failed", h.handler)));
        }

        span.end_with_timestamp(end);
    }

    /// Emit child spans for lifecycle phases (pipeline, provider, post-response).
    ///
    /// Phases are laid out sequentially from `request_start`, each with
    /// proper start/end timestamps for visual width in trace UIs.
    pub fn emit_lifecycle_spans(&self, lifecycle: &LifecycleSpanData, request_start: SystemTime) {
        use std::time::Duration;

        let tracer = global::tracer("orthic-gateway");
        let parent_cx =
            OtelContext::new().with_remote_span_context(self.span.span_context().clone());

        let phases: &[(&str, Option<u64>)] = &[
            ("orthic.lifecycle.pipeline", lifecycle.pipeline_ms),
            ("orthic.lifecycle.provider", lifecycle.provider_request_ms),
            (
                "orthic.lifecycle.post_response",
                lifecycle.post_response_ms,
            ),
        ];

        let mut offset_ms: u64 = 0;
        for &(name, duration_ms) in phases {
            if let Some(ms) = duration_ms {
                let start = request_start + Duration::from_millis(offset_ms);
                let end = start + Duration::from_millis(ms);
                let attributes = vec![KeyValue::new(attr::ORTHIC_LIFECYCLE_DURATION_MS, ms as i64)];

                let builder = tracer
                    .span_builder(name)
                    .with_kind(SpanKind::Internal)
                    .with_attributes(attributes)
                    .with_start_time(start);

                let mut span = tracer.build_with_context(builder, &parent_cx);
                span.end_with_timestamp(end);
                offset_ms += ms;
            }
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

    pub fn emit_handler_spans(&self, _handlers: &[PipelineSpanData], _request_start: SystemTime) {}

    pub fn emit_lifecycle_spans(&self, _lifecycle: &LifecycleSpanData, _request_start: SystemTime) {}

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

    #[test]
    fn test_pipeline_span_data() {
        let data = PipelineSpanData {
            phase: "pre_request_auth".into(),
            step: "auth".into(),
            handler: "auth_handler".into(),
            duration_us: 5000,
            status: "ok".into(),
            parallel: false,
        };
        assert_eq!(data.handler, "auth_handler");
        assert_eq!(data.duration_us, 5000);
    }

    #[test]
    fn test_lifecycle_span_data() {
        let data = LifecycleSpanData {
            pipeline_ms: Some(25),
            provider_request_ms: Some(180),
            post_response_ms: Some(8),
        };
        assert_eq!(data.pipeline_ms, Some(25));
        assert_eq!(data.provider_request_ms, Some(180));
    }

    #[test]
    fn test_emit_handler_spans_no_otel() {
        let ctx = SpanContext::new("openai", "gpt-4");
        let span = RequestSpan::start(&ctx);
        let now = SystemTime::now();
        let handlers = vec![PipelineSpanData {
            phase: "pre_request".into(),
            step: "auth".into(),
            handler: "auth_handler".into(),
            duration_us: 5000,
            status: "ok".into(),
            parallel: false,
        }];
        span.emit_handler_spans(&handlers, now);

        let lifecycle = LifecycleSpanData {
            pipeline_ms: Some(25),
            provider_request_ms: Some(180),
            ..Default::default()
        };
        span.emit_lifecycle_spans(&lifecycle, now);
        span.end();
    }
}

/// Integration tests that verify actual OTel span emission using InMemorySpanExporter.
///
/// These tests must run serially because they share the global OTel tracer provider.
#[cfg(test)]
#[cfg(feature = "otel")]
mod otel_tests {
    use super::*;
    use opentelemetry_sdk::{
        testing::trace::InMemorySpanExporterBuilder,
        trace::{SimpleSpanProcessor, TracerProvider as SdkTracerProvider},
    };
    use std::sync::Mutex;
    use std::time::Duration;

    // Serialize OTel tests — global::set_tracer_provider is process-wide.
    static OTEL_LOCK: Mutex<()> = Mutex::new(());

    /// Set up an in-memory tracer provider and return the exporter for assertions.
    /// Caller must hold OTEL_LOCK.
    fn setup_otel() -> (SdkTracerProvider, opentelemetry_sdk::testing::trace::InMemorySpanExporter)
    {
        let exporter = InMemorySpanExporterBuilder::new().build();
        let provider = SdkTracerProvider::builder()
            .with_span_processor(SimpleSpanProcessor::new(Box::new(exporter.clone())))
            .build();
        opentelemetry::global::set_tracer_provider(provider.clone());
        (provider, exporter)
    }

    fn find_attr<'a>(
        attrs: &'a [opentelemetry::KeyValue],
        key: &str,
    ) -> Option<&'a opentelemetry::Value> {
        attrs
            .iter()
            .find(|kv| kv.key.as_str() == key)
            .map(|kv| &kv.value)
    }

    #[test]
    fn test_parent_span_emitted_with_correct_attributes() {
        let _guard = OTEL_LOCK.lock().unwrap();
        let (_provider, exporter) = setup_otel();

        let ctx = SpanContext::new("openai", "gpt-4")
            .with_route("rt_123", Some("my-route"))
            .with_api_key("key_456")
            .with_workspace("ws_789", Some("org_abc"))
            .with_streaming(true);

        let mut span = RequestSpan::start(&ctx);
        span.set_tokens(100, 200);
        span.set_cost(0.015);
        span.set_fallback_used(false);
        span.end();

        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 1, "expected 1 parent span");

        let s = &spans[0];
        assert_eq!(s.name, "gen_ai.chat");
        assert_eq!(
            find_attr(&s.attributes, attr::GEN_AI_REQUEST_MODEL),
            Some(&opentelemetry::Value::String("gpt-4".into()))
        );
        assert_eq!(
            find_attr(&s.attributes, attr::GEN_AI_USAGE_INPUT_TOKENS),
            Some(&opentelemetry::Value::I64(100))
        );
        assert_eq!(
            find_attr(&s.attributes, attr::GEN_AI_USAGE_OUTPUT_TOKENS),
            Some(&opentelemetry::Value::I64(200))
        );
        assert_eq!(
            find_attr(&s.attributes, attr::GEN_AI_USAGE_TOTAL_TOKENS),
            Some(&opentelemetry::Value::I64(300))
        );
        assert_eq!(
            find_attr(&s.attributes, attr::ORTHIC_STREAMING),
            Some(&opentelemetry::Value::Bool(true))
        );
    }

    #[test]
    fn test_handler_spans_have_correct_timestamps_and_parent() {
        let _guard = OTEL_LOCK.lock().unwrap();
        let (_provider, exporter) = setup_otel();

        let ctx = SpanContext::new("openai", "gpt-4");
        let span = RequestSpan::start(&ctx);
        let parent_trace_id = span.span.span_context().trace_id();
        let parent_span_id = span.span.span_context().span_id();

        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let handlers = vec![
            PipelineSpanData {
                phase: "pre_request_auth".into(),
                step: "auth".into(),
                handler: "auth_handler".into(),
                duration_us: 5_000, // 5ms
                status: "ok".into(),
                parallel: false,
            },
            PipelineSpanData {
                phase: "pre_request_security".into(),
                step: "security".into(),
                handler: "signature_handler".into(),
                duration_us: 2_000, // 2ms
                status: "ok".into(),
                parallel: false,
            },
        ];

        span.emit_handler_spans(&handlers, base);
        span.end();

        let spans = exporter.get_finished_spans().unwrap();
        // 1 parent + 2 handler child spans
        assert_eq!(spans.len(), 3, "expected 3 spans (1 parent + 2 handlers)");

        // Find handler spans by name
        let auth_span = spans
            .iter()
            .find(|s| s.name.contains("auth_handler"))
            .expect("auth_handler span missing");
        let sig_span = spans
            .iter()
            .find(|s| s.name.contains("signature_handler"))
            .expect("signature_handler span missing");

        // Verify parent-child: same trace_id, parent_span_id matches parent
        assert_eq!(auth_span.span_context.trace_id(), parent_trace_id);
        assert_eq!(auth_span.parent_span_id, parent_span_id);
        assert_eq!(sig_span.span_context.trace_id(), parent_trace_id);
        assert_eq!(sig_span.parent_span_id, parent_span_id);

        // Verify non-zero duration (start != end)
        assert_ne!(
            auth_span.start_time, auth_span.end_time,
            "auth span should have non-zero duration"
        );
        assert_ne!(
            sig_span.start_time, sig_span.end_time,
            "sig span should have non-zero duration"
        );

        // Verify sequential layout: auth starts at base, sig starts at base+5ms
        assert_eq!(auth_span.start_time, base);
        assert_eq!(auth_span.end_time, base + Duration::from_micros(5_000));
        assert_eq!(sig_span.start_time, base + Duration::from_micros(5_000));
        assert_eq!(
            sig_span.end_time,
            base + Duration::from_micros(5_000 + 2_000)
        );

        // Verify attributes
        assert_eq!(
            find_attr(&auth_span.attributes, attr::ORTHIC_HANDLER_NAME),
            Some(&opentelemetry::Value::String("auth_handler".into()))
        );
        assert_eq!(
            find_attr(&auth_span.attributes, attr::ORTHIC_HANDLER_DURATION_US),
            Some(&opentelemetry::Value::I64(5_000))
        );
    }

    #[test]
    fn test_parallel_handlers_share_start_time() {
        let _guard = OTEL_LOCK.lock().unwrap();
        let (_provider, exporter) = setup_otel();

        let ctx = SpanContext::new("anthropic", "claude-3");
        let span = RequestSpan::start(&ctx);

        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let handlers = vec![
            // Sequential handler first
            PipelineSpanData {
                phase: "pre_request_auth".into(),
                step: "auth".into(),
                handler: "auth_handler".into(),
                duration_us: 3_000,
                status: "ok".into(),
                parallel: false,
            },
            // Parallel group
            PipelineSpanData {
                phase: "pre_request_security".into(),
                step: "security".into(),
                handler: "signature_handler".into(),
                duration_us: 8_000,
                status: "ok".into(),
                parallel: true,
            },
            PipelineSpanData {
                phase: "pre_request_security".into(),
                step: "security".into(),
                handler: "injection_handler".into(),
                duration_us: 4_000,
                status: "ok".into(),
                parallel: true,
            },
            // Sequential after parallel
            PipelineSpanData {
                phase: "pre_request_billing".into(),
                step: "billing".into(),
                handler: "billing_handler".into(),
                duration_us: 2_000,
                status: "ok".into(),
                parallel: false,
            },
        ];

        span.emit_handler_spans(&handlers, base);
        span.end();

        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 5, "1 parent + 4 handlers");

        let sig = spans.iter().find(|s| s.name.contains("signature")).unwrap();
        let inj = spans.iter().find(|s| s.name.contains("injection")).unwrap();
        let billing = spans.iter().find(|s| s.name.contains("billing")).unwrap();

        // Parallel handlers share same start (offset = 3000us after auth)
        let parallel_start = base + Duration::from_micros(3_000);
        assert_eq!(sig.start_time, parallel_start);
        assert_eq!(inj.start_time, parallel_start);

        // But end times differ based on their own durations
        assert_eq!(sig.end_time, parallel_start + Duration::from_micros(8_000));
        assert_eq!(inj.end_time, parallel_start + Duration::from_micros(4_000));

        // Next sequential handler starts after max(8000, 4000) = 8000us
        let billing_start = parallel_start + Duration::from_micros(8_000);
        assert_eq!(billing.start_time, billing_start);
        assert_eq!(
            billing.end_time,
            billing_start + Duration::from_micros(2_000)
        );
    }

    #[test]
    fn test_lifecycle_spans_sequential_layout() {
        let _guard = OTEL_LOCK.lock().unwrap();
        let (_provider, exporter) = setup_otel();

        let ctx = SpanContext::new("openai", "gpt-4");
        let span = RequestSpan::start(&ctx);
        let parent_trace_id = span.span.span_context().trace_id();

        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let lifecycle = LifecycleSpanData {
            pipeline_ms: Some(25),
            provider_request_ms: Some(180),
            post_response_ms: Some(8),
        };

        span.emit_lifecycle_spans(&lifecycle, base);
        span.end();

        let spans = exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 4, "1 parent + 3 lifecycle phases");

        let pipeline = spans
            .iter()
            .find(|s| s.name == "orthic.lifecycle.pipeline")
            .unwrap();
        let provider = spans
            .iter()
            .find(|s| s.name == "orthic.lifecycle.provider")
            .unwrap();
        let post = spans
            .iter()
            .find(|s| s.name == "orthic.lifecycle.post_response")
            .unwrap();

        // All share same trace_id
        assert_eq!(pipeline.span_context.trace_id(), parent_trace_id);
        assert_eq!(provider.span_context.trace_id(), parent_trace_id);
        assert_eq!(post.span_context.trace_id(), parent_trace_id);

        // Sequential layout: pipeline[0..25ms], provider[25..205ms], post[205..213ms]
        assert_eq!(pipeline.start_time, base);
        assert_eq!(pipeline.end_time, base + Duration::from_millis(25));

        assert_eq!(provider.start_time, base + Duration::from_millis(25));
        assert_eq!(provider.end_time, base + Duration::from_millis(25 + 180));

        assert_eq!(post.start_time, base + Duration::from_millis(25 + 180));
        assert_eq!(
            post.end_time,
            base + Duration::from_millis(25 + 180 + 8)
        );

        // Verify duration attribute
        assert_eq!(
            find_attr(&pipeline.attributes, attr::ORTHIC_LIFECYCLE_DURATION_MS),
            Some(&opentelemetry::Value::I64(25))
        );
    }

    #[test]
    fn test_error_handler_span_has_error_status() {
        let _guard = OTEL_LOCK.lock().unwrap();
        let (_provider, exporter) = setup_otel();

        let ctx = SpanContext::new("openai", "gpt-4");
        let span = RequestSpan::start(&ctx);

        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let handlers = vec![PipelineSpanData {
            phase: "pre_request_security".into(),
            step: "security".into(),
            handler: "guardrail_handler".into(),
            duration_us: 10_000,
            status: "error".into(),
            parallel: false,
        }];

        span.emit_handler_spans(&handlers, base);
        span.end();

        let spans = exporter.get_finished_spans().unwrap();
        let guardrail = spans
            .iter()
            .find(|s| s.name.contains("guardrail"))
            .unwrap();

        // Verify error status
        match &guardrail.status {
            opentelemetry::trace::Status::Error { description } => {
                assert!(description.contains("guardrail_handler"));
            }
            other => panic!("expected error status, got {:?}", other),
        }
    }

    #[test]
    fn test_lifecycle_skips_none_phases() {
        let _guard = OTEL_LOCK.lock().unwrap();
        let (_provider, exporter) = setup_otel();

        let ctx = SpanContext::new("openai", "gpt-4");
        let span = RequestSpan::start(&ctx);

        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let lifecycle = LifecycleSpanData {
            pipeline_ms: Some(25),
            provider_request_ms: None, // provider timing not available
            post_response_ms: Some(8),
        };

        span.emit_lifecycle_spans(&lifecycle, base);
        span.end();

        let spans = exporter.get_finished_spans().unwrap();
        // 1 parent + 2 lifecycle (provider skipped)
        assert_eq!(spans.len(), 3);

        assert!(spans.iter().any(|s| s.name == "orthic.lifecycle.pipeline"));
        assert!(!spans.iter().any(|s| s.name == "orthic.lifecycle.provider"));
        assert!(spans
            .iter()
            .any(|s| s.name == "orthic.lifecycle.post_response"));

        // post_response starts at 25ms (skipping the missing provider)
        let post = spans
            .iter()
            .find(|s| s.name == "orthic.lifecycle.post_response")
            .unwrap();
        assert_eq!(post.start_time, base + Duration::from_millis(25));
    }
}
