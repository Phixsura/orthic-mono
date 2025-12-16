//! Quota management with Redis-backed counters.
//!
//! Provides rate limiting and usage tracking for API Keys and Endpoints.
//!
//! # Architecture
//!
//! ```text
//! Request → QuotaChecker.check_request()
//!              ↓ (RPM check for API Key)
//!              ↓ (RPM check for Endpoint)
//!           Provider.chat()
//!              ↓
//!           QuotaChecker.record_usage()
//!              ↓ (TPM/RPD/TPD check for API Key)
//!              ↓ (TPM/RPD/TPD/Monthly check for Endpoint)
//!           UsageRecorder.record()
//!              ↓ (persist to database)
//!           Response
//! ```

mod checker;
mod counter;
mod recorder;

pub use checker::QuotaChecker;
pub use counter::{create_redis_connection, EntityType, QuotaCounter, QuotaError, QuotaLimits};
pub use recorder::UsageRecorder;
