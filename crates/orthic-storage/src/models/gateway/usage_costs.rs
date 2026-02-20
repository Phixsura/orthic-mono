//! UsageCost entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// UsageCost entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct UsageCost {
    pub id: i64,
    pub usage_record_id: i64,
    pub workspace_id: String,
    pub route_id: String,
    pub provider_type: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub input_cost: i64,
    pub output_cost: i64,
    pub total_cost: i64,
    pub service_fee: i64,
    pub billing_mode: String,
    pub created_at: DateTime<Utc>,
}

/// UsageCost changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageCostChangeset {
    pub usage_record_id: Option<i64>,
    pub workspace_id: Option<String>,
    pub route_id: Option<String>,
    pub provider_type: Option<String>,
    pub model: Option<String>,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub input_cost: Option<i64>,
    pub output_cost: Option<i64>,
    pub total_cost: Option<i64>,
    pub service_fee: Option<i64>,
    pub billing_mode: Option<String>,
}

impl UsageCostChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn usage_record_id(mut self, v: i64) -> Self {
        self.usage_record_id = Some(v);
        self
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn route_id(mut self, v: impl Into<String>) -> Self {
        self.route_id = Some(v.into());
        self
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn input_tokens(mut self, v: i32) -> Self {
        self.input_tokens = Some(v);
        self
    }

    pub fn output_tokens(mut self, v: i32) -> Self {
        self.output_tokens = Some(v);
        self
    }

    pub fn input_cost(mut self, v: i64) -> Self {
        self.input_cost = Some(v);
        self
    }

    pub fn output_cost(mut self, v: i64) -> Self {
        self.output_cost = Some(v);
        self
    }

    pub fn total_cost(mut self, v: i64) -> Self {
        self.total_cost = Some(v);
        self
    }

    pub fn service_fee(mut self, v: i64) -> Self {
        self.service_fee = Some(v);
        self
    }

    pub fn billing_mode(mut self, v: impl Into<String>) -> Self {
        self.billing_mode = Some(v.into());
        self
    }
}
