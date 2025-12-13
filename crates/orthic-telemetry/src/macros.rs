//! Logging macros with automatic `where_` field injection.
//!
//! These macros wrap `tracing` macros and automatically add a `where_` field
//! containing the source location (file:line) for easier log tracing.
//!
//! # Example
//!
//! ```rust
//! use orthic_telemetry::{info_, warn_, error_};
//!
//! fn process_request() {
//!     info_!("processing request");
//!     // Output: where_="src/handler.rs:5" processing request
//!
//!     info_!(user_id = 123, "user logged in");
//!     // Output: where_="src/handler.rs:8" user_id=123 user logged in
//!
//!     warn_!("deprecated API called");
//!     error_!(code = "E001", "operation failed");
//! }
//! ```

/// Get the current source location as a compile-time string.
///
/// Format: `file:line`
/// In a workspace, `file!()` returns the full path from workspace root,
/// e.g., `crates/airlock-core/src/server/service.rs:42`
#[macro_export]
macro_rules! where_ {
    () => {
        concat!(file!(), ":", line!())
    };
}

/// Log at TRACE level with automatic `where_` field.
///
/// # Example
/// ```ignore
/// trace_!("entering function");
/// trace_!(key = "value", "message");
/// ```
#[macro_export]
macro_rules! trace_ {
    // No fields, just message
    ($($arg:tt)+) => {
        tracing::trace!(where_ = $crate::where_!(), $($arg)+)
    };
}

/// Log at DEBUG level with automatic `where_` field.
///
/// # Example
/// ```ignore
/// debug_!("variable state: {:?}", var);
/// debug_!(count = 42, "items processed");
/// ```
#[macro_export]
macro_rules! debug_ {
    ($($arg:tt)+) => {
        tracing::debug!(where_ = $crate::where_!(), $($arg)+)
    };
}

/// Log at INFO level with automatic `where_` field.
///
/// # Example
/// ```ignore
/// info_!("server started on port {}", port);
/// info_!(version = "1.0", "application initialized");
/// ```
#[macro_export]
macro_rules! info_ {
    ($($arg:tt)+) => {
        tracing::info!(where_ = $crate::where_!(), $($arg)+)
    };
}

/// Log at WARN level with automatic `where_` field.
///
/// # Example
/// ```ignore
/// warn_!("deprecated function called");
/// warn_!(retry = 3, "request failed, retrying");
/// ```
#[macro_export]
macro_rules! warn_ {
    ($($arg:tt)+) => {
        tracing::warn!(where_ = $crate::where_!(), $($arg)+)
    };
}

/// Log at ERROR level with automatic `where_` field.
///
/// # Example
/// ```ignore
/// error_!("connection failed: {}", err);
/// error_!(code = "E001", "critical failure");
/// ```
#[macro_export]
macro_rules! error_ {
    ($($arg:tt)+) => {
        tracing::error!(where_ = $crate::where_!(), $($arg)+)
    };
}

/// Create a span with automatic `where_` field.
///
/// # Example
/// ```ignore
/// let _guard = span_!(tracing::Level::INFO, "process_request", user_id = 123);
/// ```
#[macro_export]
macro_rules! span_ {
    ($level:expr, $name:expr) => {
        tracing::span!($level, $name, where_ = $crate::where_!())
    };
    ($level:expr, $name:expr, $($field:tt)+) => {
        tracing::span!($level, $name, where_ = $crate::where_!(), $($field)+)
    };
}

/// Create an INFO level span with automatic `where_` field.
///
/// # Example
/// ```ignore
/// let _guard = info_span_!("handle_request");
/// let _guard = info_span_!("process", request_id = %id);
/// ```
#[macro_export]
macro_rules! info_span_ {
    ($name:expr) => {
        tracing::info_span!($name, where_ = $crate::where_!())
    };
    ($name:expr, $($field:tt)+) => {
        tracing::info_span!($name, where_ = $crate::where_!(), $($field)+)
    };
}

/// Create a DEBUG level span with automatic `where_` field.
#[macro_export]
macro_rules! debug_span_ {
    ($name:expr) => {
        tracing::debug_span!($name, where_ = $crate::where_!())
    };
    ($name:expr, $($field:tt)+) => {
        tracing::debug_span!($name, where_ = $crate::where_!(), $($field)+)
    };
}

/// Create a TRACE level span with automatic `where_` field.
#[macro_export]
macro_rules! trace_span_ {
    ($name:expr) => {
        tracing::trace_span!($name, where_ = $crate::where_!())
    };
    ($name:expr, $($field:tt)+) => {
        tracing::trace_span!($name, where_ = $crate::where_!(), $($field)+)
    };
}

/// Create a WARN level span with automatic `where_` field.
#[macro_export]
macro_rules! warn_span_ {
    ($name:expr) => {
        tracing::warn_span!($name, where_ = $crate::where_!())
    };
    ($name:expr, $($field:tt)+) => {
        tracing::warn_span!($name, where_ = $crate::where_!(), $($field)+)
    };
}

/// Create an ERROR level span with automatic `where_` field.
#[macro_export]
macro_rules! error_span_ {
    ($name:expr) => {
        tracing::error_span!($name, where_ = $crate::where_!())
    };
    ($name:expr, $($field:tt)+) => {
        tracing::error_span!($name, where_ = $crate::where_!(), $($field)+)
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_where_macro() {
        let loc = where_!();
        assert!(loc.contains("macros.rs:"));
        assert!(loc.contains(":"));
    }

    #[test]
    fn test_logging_macros_compile() {
        // Just verify these compile - actual logging output tested in integration tests
        // Note: Don't call init() in tests as it may conflict with parallel test runs

        trace_!("trace message");
        debug_!("debug message");
        info_!("info message");
        warn_!("warn message");
        error_!("error message");

        trace_!(key = "value", "trace with field");
        debug_!(count = 42, "debug with field");
        info_!(user = "test", "info with field");
        warn_!(retry = 3, "warn with field");
        error_!(code = "E001", "error with field");
    }

    #[test]
    fn test_span_macros_compile() {
        // Note: Don't call init() in tests as it may conflict with parallel test runs

        let _span = info_span_!("test_span");
        let _span = info_span_!("test_span_with_field", request_id = 123);
        let _span = debug_span_!("debug_span");
        let _span = trace_span_!("trace_span", key = "value");
    }
}
