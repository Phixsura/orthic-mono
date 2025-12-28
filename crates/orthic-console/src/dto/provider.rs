//! Provider DTOs for request/response.

use chrono::{DateTime, Utc};
use orthic_storage::Provider;
use serde::{Deserialize, Serialize};

use crate::service::{
    CreateProviderParams, ListProvidersQuery, PaginatedProviders, UpdateProviderParams,
};

/// Request to create a new BYOK provider.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProviderRequest {
    /// Display name.
    pub name: String,
    /// Provider type (e.g., "openai", "anthropic", "deepseek").
    pub provider_type: String,
    /// Mode ("openai" for OpenAI-compatible, "anthropic" for native Anthropic).
    #[serde(default = "default_mode")]
    pub mode: String,
    /// Base URL for API calls.
    pub base_url: String,
    /// API key (plain text).
    #[serde(default)]
    pub api_key: Option<String>,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

fn default_mode() -> String {
    "openai".to_string()
}

impl CreateProviderRequest {
    /// Convert to service params with owner info.
    pub fn into_params(
        self,
        owner_id: String,
        owner_type: String,
        organization_id: Option<String>,
    ) -> CreateProviderParams {
        CreateProviderParams {
            name: self.name,
            provider_type: self.provider_type,
            mode: self.mode,
            base_url: self.base_url,
            api_key: self.api_key,
            owner_id,
            owner_type,
            organization_id,
            metadata: self.metadata,
        }
    }
}

/// Request to update a provider.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProviderRequest {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New API key.
    #[serde(default)]
    pub api_key: Option<String>,
    /// Enable or disable the provider.
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl From<UpdateProviderRequest> for UpdateProviderParams {
    fn from(req: UpdateProviderRequest) -> Self {
        UpdateProviderParams {
            name: req.name,
            api_key: req.api_key,
            enabled: req.enabled,
        }
    }
}

/// Query parameters for listing providers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListProvidersParams {
    /// Filter by source ("platform" or "byok").
    pub source: Option<String>,
    /// Filter by provider type (e.g., "openai", "anthropic").
    pub provider_type: Option<String>,
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Page number (1-based).
    pub page: Option<u32>,
    /// Items per page.
    pub per_page: Option<u32>,
}

impl From<ListProvidersParams> for ListProvidersQuery {
    fn from(params: ListProvidersParams) -> Self {
        ListProvidersQuery {
            source: params.source,
            provider_type: params.provider_type,
            enabled: params.enabled,
            page: params.page,
            per_page: params.per_page,
        }
    }
}

/// Provider response.
///
/// Note: API key is never exposed in responses.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderResponse {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    /// Indicates if an API key is configured (never exposes the actual key).
    pub has_api_key: bool,
    pub source: String,
    pub owner_id: Option<String>,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Provider> for ProviderResponse {
    fn from(p: Provider) -> Self {
        ProviderResponse {
            id: p.id,
            name: p.name,
            provider_type: p.provider_type,
            mode: p.mode,
            base_url: p.base_url,
            has_api_key: p.api_key.is_some() || p.api_key_encrypted.is_some(),
            source: p.source,
            owner_id: p.owner_id,
            owner_type: p.owner_type,
            organization_id: p.organization_id,
            enabled: p.enabled,
            metadata: p.metadata,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

/// Paginated providers response (matches airlock-gateway format).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderListResponse {
    pub providers: Vec<ProviderResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

impl From<PaginatedProviders> for ProviderListResponse {
    fn from(paginated: PaginatedProviders) -> Self {
        ProviderListResponse {
            providers: paginated
                .items
                .into_iter()
                .map(ProviderResponse::from)
                .collect(),
            total: paginated.total,
            page: paginated.page,
            per_page: paginated.per_page,
            total_pages: paginated.total_pages,
        }
    }
}
