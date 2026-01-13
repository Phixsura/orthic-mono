//! Telemetry: logging, metrics, tracing.
//!
//! This crate provides:
//! - Logging initialization with `init()` and `init_json()`
//! - Logging macros with automatic `where_` field: `trace_!`, `debug_!`, `info_!`, `warn_!`, `error_!`
//! - Span macros with automatic `where_` field: `info_span_!`, `debug_span_!`, etc.
//! - Prometheus metrics via `metrics` module
//! - OpenTelemetry distributed tracing via `otel` module (requires `otel` feature)
//! - GenAI semantic convention spans via `spans` module
//!
//! # Example
//!
//! ```rust,ignore
//! use orthic_telemetry::{info_, warn_, info_span_};
//!
//! orthic_telemetry::init();
//! info_!("application started");
//!
//! let _span = info_span_!("process_request", logid = 123);
//! warn_!(retry = 3, "connection unstable");
//! ```
//!
//! # Metrics Example
//!
//! ```rust,ignore
//! use orthic_telemetry::metrics;
//!
//! // Initialize Prometheus metrics server
//! metrics::init_metrics("0.0.0.0:9090")?;
//!
//! // TODO: Metrics recording functions to be implemented
//! // See docs/design/metrics-dashboard-v2.md for naming conventions:
//! // - Counter: orthic_gateway_*_total
//! // - Histogram: orthic_gateway_*_histogram
//! // - Gauge: orthic_gateway_*_gauge
//! ```
//!
//! # Spans Example (GenAI Semantic Conventions)
//!
//! ```rust,ignore
//! use orthic_telemetry::spans::{RequestSpan, SpanContext};
//!
//! let ctx = SpanContext::new("openai", "gpt-4")
//!     .with_route("rt_123", Some("my-route"))
//!     .with_synthetic(false);
//!
//! let mut span = RequestSpan::start(&ctx);
//! // ... process request ...
//! span.set_tokens(100, 200);
//! span.set_finish_reason("stop");
//! span.end();
//! ```

mod macros;
pub mod metrics;
pub mod otel;
pub mod spans;

use tracing_subscriber::{fmt, prelude::*, EnvFilter};

/// Initialize logging.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(fmt::layer().with_target(true))
        .with(filter)
        .init();
}

/// Initialize with JSON output.
pub fn init_json() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(fmt::layer().json())
        .with(filter)
        .init();
}
