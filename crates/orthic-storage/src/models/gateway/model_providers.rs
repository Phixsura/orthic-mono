//! Provider entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::provider_keys::KeySelectionMode;

/// Provider entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    /// Encrypted API key (AES-256-GCM ciphertext, base64 encoded in DB).
    /// Deprecated: Use provider_keys table for multi-key support.
    #[serde(skip_serializing)]
    pub api_key_encrypted: Option<String>,
    /// AES-GCM nonce for encrypted API key (base64 encoded in DB).
    #[serde(skip_serializing)]
    pub api_key_nonce: Option<String>,
    /// Encrypted custom headers JSON (for custom auth scenarios).
    #[serde(skip_serializing)]
    pub custom_headers_encrypted: Option<String>,
    /// AES-GCM nonce for custom headers.
    #[serde(skip_serializing)]
    pub custom_headers_nonce: Option<String>,
    pub source: String,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    /// How to select among multiple provider_keys.
    #[sqlx(default)]
    pub key_selection_mode: Option<String>,
    pub creator_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Provider {
    /// Get key selection mode as enum.
    pub fn key_selection(&self) -> KeySelectionMode {
        self.key_selection_mode
            .as_ref()
            .and_then(|s| s.parse().ok())
            .unwrap_or_default()
    }
}

/// Provider changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderChangeset {
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub provider_type: Option<String>,
    pub mode: Option<String>,
    pub base_url: Option<String>,
    /// Encrypted API key (AES-256-GCM ciphertext, base64 encoded).
    #[serde(skip)]
    pub api_key_encrypted: Option<Option<String>>,
    /// AES-GCM nonce for encrypted API key (base64 encoded).
    #[serde(skip)]
    pub api_key_nonce: Option<Option<String>>,
    /// Encrypted custom headers JSON.
    #[serde(skip)]
    pub custom_headers_encrypted: Option<Option<String>>,
    /// AES-GCM nonce for custom headers.
    #[serde(skip)]
    pub custom_headers_nonce: Option<Option<String>>,
    pub source: Option<String>,
    pub enabled: Option<bool>,
    pub metadata: Option<Option<serde_json::Value>>,
    pub key_selection_mode: Option<String>,
    pub creator_id: Option<String>,
}

impl ProviderChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn workspace_id(mut self, v: impl Into<String>) -> Self {
        self.workspace_id = Some(v.into());
        self
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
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

    pub fn api_key_encrypted(mut self, v: Option<String>) -> Self {
        self.api_key_encrypted = Some(v);
        self
    }

    pub fn api_key_nonce(mut self, v: Option<String>) -> Self {
        self.api_key_nonce = Some(v);
        self
    }

    pub fn custom_headers_encrypted(mut self, v: Option<String>) -> Self {
        self.custom_headers_encrypted = Some(v);
        self
    }

    pub fn custom_headers_nonce(mut self, v: Option<String>) -> Self {
        self.custom_headers_nonce = Some(v);
        self
    }

    pub fn source(mut self, v: impl Into<String>) -> Self {
        self.source = Some(v.into());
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

    pub fn key_selection_mode(mut self, v: KeySelectionMode) -> Self {
        self.key_selection_mode = Some(v.as_str().to_string());
        self
    }

    pub fn creator_id(mut self, v: impl Into<String>) -> Self {
        self.creator_id = Some(v.into());
        self
    }
}
