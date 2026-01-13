//! Internal endpoints for metrics validation and health checks.
//!
//! These endpoints are for operators to validate metrics are working correctly
//! in production environments without relying on real traffic.
//!
//! ## Endpoints
//!
//! - `GET /internal/metrics/health` - Check which metrics are being recorded
//! - `POST /internal/metrics/test` - Run synthetic test and return metrics delta
//! - `GET /internal/metrics/snapshot` - Get current metrics snapshot
//!
//! ## Security
//!
//! These endpoints should be protected by network policy (only accessible from
//! internal networks) or authenticated with a separate admin token.

pub mod metrics_health;
pub mod synthetic_runner;
pub mod synthetic_test;

pub use metrics_health::*;
pub use synthetic_runner::*;
pub use synthetic_test::*;
