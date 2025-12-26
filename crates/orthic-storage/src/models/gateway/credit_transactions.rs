//! CreditTransaction entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// CreditTransaction entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CreditTransaction {
    pub id: i64,
    pub account_id: String,
    pub r#type: String,
    pub amount: i64,
    pub balance_after: i64,
    pub reference_id: Option<String>,
    pub description: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// CreditTransaction changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreditTransactionChangeset {
    pub account_id: Option<String>,
    pub r#type: Option<String>,
    pub amount: Option<i64>,
    pub balance_after: Option<i64>,
    pub reference_id: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl CreditTransactionChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn account_id(mut self, v: impl Into<String>) -> Self {
        self.account_id = Some(v.into());
        self
    }

    pub fn r#type(mut self, v: impl Into<String>) -> Self {
        self.r#type = Some(v.into());
        self
    }

    pub fn amount(mut self, v: i64) -> Self {
        self.amount = Some(v);
        self
    }

    pub fn balance_after(mut self, v: i64) -> Self {
        self.balance_after = Some(v);
        self
    }

    pub fn reference_id(mut self, v: Option<String>) -> Self {
        self.reference_id = Some(v);
        self
    }

    pub fn description(mut self, v: Option<String>) -> Self {
        self.description = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

