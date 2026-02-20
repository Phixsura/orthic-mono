//! CreditAccount entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// CreditAccount entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct CreditAccount {
    pub id: String,
    pub workspace_id: String,
    pub balance: i64,
    pub currency: String,
    pub credit_limit: Option<i64>,
    pub status: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// CreditAccount changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreditAccountChangeset {
    pub workspace_id: Option<String>,
    pub balance: Option<i64>,
    pub currency: Option<String>,
    pub credit_limit: Option<Option<i64>>,
    pub status: Option<String>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl CreditAccountChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn balance(mut self, v: i64) -> Self {
        self.balance = Some(v);
        self
    }

    pub fn currency(mut self, v: impl Into<String>) -> Self {
        self.currency = Some(v.into());
        self
    }

    pub fn credit_limit(mut self, v: Option<i64>) -> Self {
        self.credit_limit = Some(v);
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }
}
