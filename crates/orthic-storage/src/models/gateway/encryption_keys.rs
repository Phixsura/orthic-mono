//! EncryptionKey entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// EncryptionKey entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct EncryptionKey {
    pub id: String,
    pub key_type: String,
    pub encrypted_key: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub rotated_at: Option<DateTime<Utc>>,
}

/// EncryptionKey changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EncryptionKeyChangeset {
    pub key_type: Option<String>,
    pub encrypted_key: Option<String>,
    pub is_active: Option<bool>,
    pub expires_at: Option<Option<DateTime<Utc>>>,
    pub rotated_at: Option<Option<DateTime<Utc>>>,
}

impl EncryptionKeyChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key_type(mut self, v: impl Into<String>) -> Self {
        self.key_type = Some(v.into());
        self
    }

    pub fn encrypted_key(mut self, v: impl Into<String>) -> Self {
        self.encrypted_key = Some(v.into());
        self
    }

    pub fn is_active(mut self, v: bool) -> Self {
        self.is_active = Some(v);
        self
    }

    pub fn expires_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn rotated_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.rotated_at = Some(v);
        self
    }

}

