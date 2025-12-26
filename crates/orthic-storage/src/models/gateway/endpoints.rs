//! Endpoint entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Endpoint entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub rpm_limit_monthly: Option<i32>,
    pub fallback_endpoint_id: Option<String>,
    pub pii_action: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Endpoint changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EndpointChangeset {
    pub name: Option<String>,
    pub model: Option<String>,
    pub provider_id: Option<String>,
    pub owner_id: Option<String>,
    pub owner_type: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub rpm_limit: Option<Option<i32>>,
    pub tpm_limit: Option<Option<i32>>,
    pub rpd_limit: Option<Option<i32>>,
    pub tpd_limit: Option<Option<i64>>,
    pub tpm_limit_monthly: Option<Option<i64>>,
    pub rpm_limit_monthly: Option<Option<i32>>,
    pub fallback_endpoint_id: Option<Option<String>>,
    pub pii_action: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl EndpointChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn model(mut self, v: impl Into<String>) -> Self {
        self.model = Some(v.into());
        self
    }

    pub fn provider_id(mut self, v: impl Into<String>) -> Self {
        self.provider_id = Some(v.into());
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

    pub fn tpm_limit_monthly(mut self, v: Option<i64>) -> Self {
        self.tpm_limit_monthly = Some(v);
        self
    }

    pub fn rpm_limit_monthly(mut self, v: Option<i32>) -> Self {
        self.rpm_limit_monthly = Some(v);
        self
    }

    pub fn fallback_endpoint_id(mut self, v: Option<String>) -> Self {
        self.fallback_endpoint_id = Some(v);
        self
    }

    pub fn pii_action(mut self, v: Option<String>) -> Self {
        self.pii_action = Some(v);
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

