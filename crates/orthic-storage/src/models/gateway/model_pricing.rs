//! ModelPricing entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ModelPricing entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ModelPricing {
    pub id: String,
    pub provider_type: String,
    pub model_pattern: String,
    pub input_price_per_million: i64,
    pub output_price_per_million: i64,
    pub effective_from: DateTime<Utc>,
    pub effective_to: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ModelPricing changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelPricingChangeset {
    pub provider_type: Option<String>,
    pub model_pattern: Option<String>,
    pub input_price_per_million: Option<i64>,
    pub output_price_per_million: Option<i64>,
    pub effective_from: Option<DateTime<Utc>>,
    pub effective_to: Option<Option<DateTime<Utc>>>,
}

impl ModelPricingChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn model_pattern(mut self, v: impl Into<String>) -> Self {
        self.model_pattern = Some(v.into());
        self
    }

    pub fn input_price_per_million(mut self, v: i64) -> Self {
        self.input_price_per_million = Some(v);
        self
    }

    pub fn output_price_per_million(mut self, v: i64) -> Self {
        self.output_price_per_million = Some(v);
        self
    }

    pub fn effective_from(mut self, v: DateTime<Utc>) -> Self {
        self.effective_from = Some(v);
        self
    }

    pub fn effective_to(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.effective_to = Some(v);
        self
    }

}

