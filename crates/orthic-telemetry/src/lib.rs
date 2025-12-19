//! Telemetry: logging, metrics, tracing.
//!
//! This crate provides:
//! - Logging initialization with `init()` and `init_json()`
//! - Logging macros with automatic `where_` field: `trace_!`, `debug_!`, `info_!`, `warn_!`, `error_!`
//! - Span macros with automatic `where_` field: `info_span_!`, `debug_span_!`, etc.
//! - `FromBizError` derive macro for unified error handling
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

mod macros;

pub use orthic_telemetry_macros::FromBizError;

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
