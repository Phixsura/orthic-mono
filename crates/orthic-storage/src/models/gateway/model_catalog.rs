//! Model Catalog entity.
//!
//! Read-only reference table of known LLM models with pricing and capabilities.
//! Seeded from LiteLLM's model_prices_and_context_window.json.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;

/// A model entry from the catalog.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ModelCatalogEntry {
    pub provider_type: String,
    pub model_id: String,
    pub mode: String,
    pub input_cost_per_million_tokens: Decimal,
    pub output_cost_per_million_tokens: Decimal,
    pub max_input_tokens: i32,
    pub max_output_tokens: i32,
    pub supports_vision: bool,
    pub supports_function_calling: bool,
    pub supports_streaming: bool,
    pub source: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
