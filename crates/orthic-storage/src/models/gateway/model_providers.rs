//! Provider entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Provider entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub api_key_encrypted: Option<String>,
    pub api_key_nonce: Option<String>,
    pub source: String,
    pub owner_id: Option<String>,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Provider changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderChangeset {
    pub name: Option<String>,
    pub provider_type: Option<String>,
    pub mode: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<Option<String>>,
    pub api_key_encrypted: Option<Option<String>>,
    pub api_key_nonce: Option<Option<String>>,
    pub source: Option<String>,
    pub owner_id: Option<Option<String>>,
    pub owner_type: Option<String>,
    pub organization_id: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
}

impl ProviderChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn mode(mut self, v: impl Into<String>) -> Self {
        self.mode = Some(v.into());
        self
    }

    pub fn base_url(mut self, v: impl Into<String>) -> Self {
        self.base_url = Some(v.into());
        self
    }

    pub fn api_key(mut self, v: Option<String>) -> Self {
        self.api_key = Some(v);
        self
    }

    pub fn api_key_encrypted(mut self, v: Option<String>) -> Self {
        self.api_key_encrypted = Some(v);
        self
    }

    pub fn api_key_nonce(mut self, v: Option<String>) -> Self {
        self.api_key_nonce = Some(v);
        self
    }

    pub fn source(mut self, v: impl Into<String>) -> Self {
        self.source = Some(v.into());
        self
    }

    pub fn owner_id(mut self, v: Option<String>) -> Self {
        self.owner_id = Some(v);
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

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

}

