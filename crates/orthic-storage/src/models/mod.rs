//! Database models - Auto-generated from schema.
//!
//! Regenerate: ./scripts/gen-model.sh --schema crates/orthic-storage/schema --modular crates/orthic-storage/src/models
//!
//! Pattern: Entity + Changeset
//! - Entity: Complete database row (FromRow, for queries)
//! - Changeset: Mutation parameters (all Option, for insert/update)

pub mod gateway;
pub mod shared;
pub mod user;

// Re-exports from all modules
pub use gateway::*;
pub use shared::*;
pub use user::*;

#[path = "_gateway_types.rs"]
pub mod gateway_types;
pub use gateway_types::*;

#[path = "_user_types.rs"]
pub mod user_types;
pub use user_types::*;
