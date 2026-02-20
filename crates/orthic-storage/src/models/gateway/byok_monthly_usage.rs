//! ByokMonthlyUsage entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ByokMonthlyUsage entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ByokMonthlyUsage {
    pub workspace_id: String,
    pub month: chrono::NaiveDate,
    pub request_count: i64,
    pub free_limit: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ByokMonthlyUsage changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ByokMonthlyUsageChangeset {
    pub workspace_id: Option<String>,
    pub month: Option<chrono::NaiveDate>,
    pub request_count: Option<i64>,
    pub free_limit: Option<i64>,
}

impl ByokMonthlyUsageChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn month(mut self, v: chrono::NaiveDate) -> Self {
        self.month = Some(v);
        self
    }

    pub fn request_count(mut self, v: i64) -> Self {
        self.request_count = Some(v);
        self
    }

    pub fn free_limit(mut self, v: i64) -> Self {
        self.free_limit = Some(v);
        self
    }
}
