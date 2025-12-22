//! Telemetry: logging, metrics, tracing.
//!
//! This crate provides:
//! - Logging initialization with `init()` and `init_json()`
//! - Logging macros with automatic `where_` field: `trace_!`, `debug_!`, `info_!`, `warn_!`, `error_!`
//! - Span macros with automatic `where_` field: `info_span_!`, `debug_span_!`, etc.
//! - Prometheus metrics via `metrics` module
//! - OpenTelemetry distributed tracing via `otel` module (requires `otel` feature)
//!
//! # Example
//!
//! ```rust,ignore
//! use orthic_telemetry::{info_, warn_, info_span_};
//!
//! orthic_telemetry::init();
//! info_!("application started");
//!
//! let _span = info_span_!("process_request", request_id = 123);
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
//! // Record metrics
//! metrics::record_request("openai", "gpt-4", 150, true);
//! metrics::record_tokens("openai", "gpt-4", 100, 50);
//! ```

mod macros;
pub mod metrics;
pub mod otel;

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
