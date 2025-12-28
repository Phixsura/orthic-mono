//! API Key DTOs for request/response.

use chrono::{DateTime, Utc};
use orthic_storage::ApiKey;
use serde::{Deserialize, Serialize};

use crate::service::{CreateApiKeyParams, ListApiKeysQuery, PaginatedApiKeys, UpdateApiKeyParams};

/// Request to create a new API key.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKeyRequest {
    /// Display name for the key.
    pub name: Option<String>,
    /// Allowed endpoint IDs (None = all endpoints).
    #[serde(default)]
    pub allowed_endpoint_ids: Option<Vec<String>>,
    /// Requests per minute limit.
    #[serde(default)]
    pub rpm_limit: Option<i32>,
    /// Tokens per minute limit.
    #[serde(default)]
    pub tpm_limit: Option<i32>,
    /// Requests per day limit.
    #[serde(default)]
    pub rpd_limit: Option<i32>,
    /// Tokens per day limit.
    #[serde(default)]
    pub tpd_limit: Option<i64>,
    /// Expiration time (ISO 8601).
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

impl CreateApiKeyRequest {
    /// Convert to service params with owner info.
    pub fn into_params(
        self,
        owner_id: String,
        owner_type: String,
        organization_id: Option<String>,
    ) -> CreateApiKeyParams {
        CreateApiKeyParams {
            name: self.name,
            owner_id,
            owner_type,
            organization_id,
            allowed_endpoint_ids: self.allowed_endpoint_ids,
            rpm_limit: self.rpm_limit,
            tpm_limit: self.tpm_limit,
            rpd_limit: self.rpd_limit,
            tpd_limit: self.tpd_limit,
            expires_at: self.expires_at,
            metadata: self.metadata,
        }
    }
}

/// Request to update an API key.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateApiKeyRequest {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New allowed endpoint IDs.
    #[serde(default)]
    pub allowed_endpoint_ids: Option<Vec<String>>,
    /// New RPM limit.
    #[serde(default)]
    pub rpm_limit: Option<i32>,
    /// New TPM limit.
    #[serde(default)]
    pub tpm_limit: Option<i32>,
    /// Enable or disable the key.
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl From<UpdateApiKeyRequest> for UpdateApiKeyParams {
    fn from(req: UpdateApiKeyRequest) -> Self {
        UpdateApiKeyParams {
            name: req.name,
            allowed_endpoint_ids: req.allowed_endpoint_ids,
            rpm_limit: req.rpm_limit,
            tpm_limit: req.tpm_limit,
            enabled: req.enabled,
        }
    }
}

/// Query parameters for listing API keys.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListApiKeysParams {
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Filter by name (partial match).
    pub name: Option<String>,
    /// Page number (1-based).
    pub page: Option<u32>,
    /// Items per page.
    pub per_page: Option<u32>,
}

impl From<ListApiKeysParams> for ListApiKeysQuery {
    fn from(params: ListApiKeysParams) -> Self {
        ListApiKeysQuery {
            enabled: params.enabled,
            name_contains: params.name,
            page: params.page,
            per_page: params.per_page,
        }
    }
}

/// API Key response (without secret).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyResponse {
    pub id: String,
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

impl From<ApiKey> for ApiKeyResponse {
    fn from(key: ApiKey) -> Self {
        ApiKeyResponse {
            id: key.id,
            key_prefix: key.key_prefix,
            name: key.name,
            owner_id: key.owner_id,
            owner_type: key.owner_type,
            organization_id: key.organization_id,
            allowed_endpoint_ids: key.allowed_endpoint_ids,
            rpm_limit: key.rpm_limit,
            tpm_limit: key.tpm_limit,
            rpd_limit: key.rpd_limit,
            tpd_limit: key.tpd_limit,
            enabled: key.enabled,
            expires_at: key.expires_at,
            last_used_at: key.last_used_at,
            metadata: key.metadata,
            created_at: key.created_at,
            updated_at: key.updated_at,
        }
    }
}

/// API Key response with secret (only returned on creation).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyWithSecretResponse {
    #[serde(flatten)]
    pub key: ApiKeyResponse,
    /// The secret key value (only shown once).
    pub secret: String,
}

/// Paginated API keys response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyListResponse {
    pub keys: Vec<ApiKeyResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

impl From<PaginatedApiKeys> for ApiKeyListResponse {
    fn from(paginated: PaginatedApiKeys) -> Self {
        ApiKeyListResponse {
            keys: paginated
                .items
                .into_iter()
                .map(ApiKeyResponse::from)
                .collect(),
            total: paginated.total,
            page: paginated.page,
            per_page: paginated.per_page,
            total_pages: paginated.total_pages,
        }
    }
}
