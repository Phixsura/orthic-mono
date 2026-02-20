//! AlertHistoryEntry entity.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Alert history entry.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AlertHistoryEntry {
    pub id: String,
    pub workspace_id: String,
    pub rule_id: String,
    pub rule_name: String,
    pub metric: String,
    pub value: f64,
    pub threshold: f64,
    pub status: String,
    pub triggered_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}
