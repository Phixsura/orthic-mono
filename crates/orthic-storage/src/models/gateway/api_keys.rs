//! ApiKey entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// ApiKey entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: String,
    pub key_hash: String,
    pub key_prefix: String,
    pub name: Option<String>,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub enabled: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ApiKey changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApiKeyChangeset {
    pub key_hash: Option<String>,
    pub key_prefix: Option<String>,
    pub name: Option<Option<String>>,
    pub owner_id: Option<String>,
    pub owner_type: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub allowed_endpoint_ids: Option<Option<Vec<String>>>,
    pub rpm_limit: Option<Option<i32>>,
    pub tpm_limit: Option<Option<i32>>,
    pub rpd_limit: Option<Option<i32>>,
    pub tpd_limit: Option<Option<i64>>,
    pub enabled: Option<bool>,
    pub expires_at: Option<Option<DateTime<Utc>>>,
    pub last_used_at: Option<Option<DateTime<Utc>>>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl ApiKeyChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn key_hash(mut self, v: impl Into<String>) -> Self {
        self.key_hash = Some(v.into());
        self
    }

    pub fn key_prefix(mut self, v: impl Into<String>) -> Self {
        self.key_prefix = Some(v.into());
        self
    }

    pub fn name(mut self, v: Option<String>) -> Self {
        self.name = Some(v);
        self
    }

    pub fn owner_id(mut self, v: impl Into<String>) -> Self {
        self.owner_id = Some(v.into());
        self
    }

    pub fn owner_type(mut self, v: impl Into<String>) -> Self {
        self.owner_type = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: Option<String>) -> Self {
        self.organization_id = Some(v);
        self
    }

    pub fn allowed_endpoint_ids(mut self, v: Option<Vec<String>>) -> Self {
        self.allowed_endpoint_ids = Some(v);
        self
    }

    pub fn rpm_limit(mut self, v: Option<i32>) -> Self {
        self.rpm_limit = Some(v);
        self
    }

    pub fn tpm_limit(mut self, v: Option<i32>) -> Self {
        self.tpm_limit = Some(v);
        self
    }

    pub fn rpd_limit(mut self, v: Option<i32>) -> Self {
        self.rpd_limit = Some(v);
        self
    }

    pub fn tpd_limit(mut self, v: Option<i64>) -> Self {
        self.tpd_limit = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn expires_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.expires_at = Some(v);
        self
    }

    pub fn last_used_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_used_at = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

