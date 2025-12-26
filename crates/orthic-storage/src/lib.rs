//! Orthic Storage Layer.
//!
//! Provides PostgreSQL-backed storage for Airlock API gateway.
//!
//! # Architecture
//!
//! ```text
//! Provider (model source)
//!     ↓
//! Endpoint (model entry point with quota)
//!     ↓
//! API Key (access credential)
//! ```
//!
//! # Security
//!
//! Provider API keys use `SecretString` for memory protection:
//! - Auto-zeroized on drop
//! - Redacted in Debug/Display
//! - Use `provider.api_key_plaintext()` for brief exposure

mod audit;
mod billing;
mod cached;
pub mod encryption;
mod error;
mod id;
pub mod models;
mod organization;
mod pii_rule;
mod pool;
mod chat_log;
mod store;
mod webhook;

pub use audit::*;
pub use chat_log::{ChatLogQuery, ChatLogStats, ChatLogStore, StatsGroupBy};
pub use pii_rule::PiiRuleStore;
// Explicit exports from billing to avoid ambiguous glob re-exports with models
pub use billing::{
    BillingMode, BillingStore, EndpointUsage, NewCreditAccount, NewUsageCost, TransactionType,
    UsageSummary,
};
pub use cached::{CacheConfig, CacheMetrics, CachedStore};
pub use error::StorageError;
pub use id::{gen_id, hash_key, IdPrefix};
pub use models::*;
pub use organization::*;
pub use pool::{create_pool, health_check, DbPool};
pub use store::Store;
pub use webhook::*;
