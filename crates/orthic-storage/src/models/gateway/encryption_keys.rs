//! EncryptionKey entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// EncryptionKey entity — scoped DEK storage.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct EncryptionKey {
    pub id: String,
    pub scope_type: String,
    pub scope_id: Option<String>,
    pub encrypted_dek: Vec<u8>,
    pub dek_nonce: Vec<u8>,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub rotated_at: Option<DateTime<Utc>>,
}
