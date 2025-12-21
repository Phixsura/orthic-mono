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

mod audit;
mod billing;
mod cached;
mod error;
mod id;
mod models;
mod organization;
mod pool;
mod store;
mod webhook;

pub use audit::*;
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
