//! Provider DTOs for request/response.

use chrono::{DateTime, Utc};
use orthic_storage::{Provider, ProviderModel};
use serde::{Deserialize, Serialize};

use crate::service::{
    CreateProviderParams, ListProvidersQuery, PaginatedProviders, UpdateProviderParams,
};

/// Custom header for provider authentication.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct CustomHeader {
    /// Header name (e.g., "Authorization", "X-Api-Key").
    pub name: String,
    /// Header value.
    pub value: String,
}

/// Request to create a new BYOK provider.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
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
    /// Custom HTTP headers for authentication (for Azure, enterprise gateways, etc.).
    #[serde(default)]
    pub custom_headers: Option<Vec<CustomHeader>>,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

fn default_mode() -> String {
    "compatible".to_string()
}

impl CreateProviderRequest {
    /// Convert to service params with workspace info.
    ///
    /// If `base_url` is empty, uses a default based on `provider_type`.
    pub fn into_params(
        self,
        workspace_id: String,
        organization_id: String,
        creator_id: String,
        provider_type: &str,
    ) -> CreateProviderParams {
        // Use provided base_url or default based on provider type
        let base_url = if self.base_url.is_empty() {
            default_base_url(provider_type)
        } else {
            self.base_url
        };

        CreateProviderParams {
            name: self.name,
            provider_type: self.provider_type,
            mode: self.mode,
            base_url,
            api_key: self.api_key,
            custom_headers: self.custom_headers,
            workspace_id,
            organization_id,
            creator_id,
            metadata: self.metadata,
        }
    }
}

/// Get default base URL for a provider type.
fn default_base_url(provider_type: &str) -> String {
    match provider_type {
        "openai" => "https://api.openai.com/v1".to_string(),
        "anthropic" => "https://api.anthropic.com".to_string(),
        "deepseek" => "https://api.deepseek.com".to_string(),
        "groq" => "https://api.groq.com/openai/v1".to_string(),
        "mistral" => "https://api.mistral.ai/v1".to_string(),
        "cohere" => "https://api.cohere.ai/v1".to_string(),
        "together_ai" => "https://api.together.xyz/v1".to_string(),
        "fireworks_ai" => "https://api.fireworks.ai/inference/v1".to_string(),
        "openrouter" => "https://openrouter.ai/api/v1".to_string(),
        "dashscope" => "https://dashscope.aliyuncs.com/compatible-mode/v1".to_string(),
        "zhipu" => "https://open.bigmodel.cn/api/paas/v4".to_string(),
        "moonshot" => "https://api.moonshot.cn/v1".to_string(),
        _ => String::new(), // Unknown provider type - require explicit base_url
    }
}

/// Request to update a provider.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateProviderRequest {
    /// New display name.
    #[serde(default)]
    pub name: Option<String>,
    /// New API key.
    #[serde(default)]
    pub api_key: Option<String>,
    /// New custom HTTP headers (replaces existing headers if provided).
    #[serde(default)]
    pub custom_headers: Option<Vec<CustomHeader>>,
    /// Enable or disable the provider.
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl From<UpdateProviderRequest> for UpdateProviderParams {
    fn from(req: UpdateProviderRequest) -> Self {
        UpdateProviderParams {
            name: req.name,
            api_key: req.api_key,
            custom_headers: req.custom_headers,
            enabled: req.enabled,
        }
    }
}

/// Query parameters for listing providers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListProvidersParams {
    /// Filter by source ("platform" or "byok").
    pub source: Option<String>,
    /// Filter by provider type (e.g., "openai", "anthropic").
    pub provider_type: Option<String>,
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Page number (1-based).
    pub page: Option<i64>,
    /// Items per page.
    pub per_page: Option<i64>,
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
/// Note: API key and custom headers are never exposed in responses.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ProviderResponse {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    /// Indicates if an API key is configured (never exposes the actual key).
    pub has_api_key: bool,
    /// Indicates if custom headers are configured (never exposes actual values).
    pub has_custom_headers: bool,
    pub source: String,
    pub workspace_id: Option<String>,
    pub organization_id: Option<String>,
    pub creator_id: Option<String>,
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
            has_api_key: p.api_key_encrypted.is_some(),
            has_custom_headers: p.custom_headers_encrypted.is_some(),
            source: p.source,
            workspace_id: p.workspace_id,
            organization_id: p.organization_id,
            creator_id: p.creator_id,
            enabled: p.enabled,
            metadata: p.metadata,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }
    }
}

/// Paginated providers response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ProviderListResponse {
    pub providers: Vec<ProviderResponse>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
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

/// Request to test provider connection.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct TestConnectionRequest {
    /// Provider type (e.g., "openai", "anthropic", "deepseek").
    pub provider_type: String,
    /// Mode ("openai" for OpenAI-compatible, "anthropic" for native Anthropic).
    #[serde(default = "default_mode")]
    pub mode: String,
    /// Base URL for API calls.
    #[serde(default)]
    pub base_url: String,
    /// API key to test.
    pub api_key: String,
}

impl TestConnectionRequest {
    /// Get the resolved base URL.
    pub fn resolved_base_url(&self) -> String {
        if self.base_url.is_empty() {
            default_base_url(&self.provider_type)
        } else {
            self.base_url.clone()
        }
    }
}

/// Response for test connection.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct TestConnectionResponse {
    /// Whether the connection was successful.
    pub success: bool,
    /// Error message if connection failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Available models from this provider (if connection succeeded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<ModelInfo>>,
}

/// Model information from provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ModelInfo {
    /// Model ID.
    pub id: String,
    /// Model name (display name).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Model owner/organization.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owned_by: Option<String>,
}

/// Response for list models.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ListModelsResponse {
    /// List of available models.
    pub models: Vec<ModelInfo>,
}

// ========================================================
// Persisted Provider Model DTOs
// ========================================================

/// Query parameters for listing persisted models.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ListPersistedModelsParams {
    /// Only return enabled models.
    pub enabled_only: Option<bool>,
}

/// Provider model response (persisted model from database).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ProviderModelResponse {
    pub id: String,
    pub provider_id: String,
    pub model_id: String,
    pub display_name: Option<String>,
    pub owned_by: Option<String>,
    pub enabled: bool,
    pub capabilities: Option<serde_json::Value>,
    pub context_length: Option<i32>,
    pub metadata: Option<serde_json::Value>,
    pub discovered_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProviderModel> for ProviderModelResponse {
    fn from(m: ProviderModel) -> Self {
        ProviderModelResponse {
            id: m.id,
            provider_id: m.provider_id,
            model_id: m.model_id,
            display_name: m.display_name,
            owned_by: m.owned_by,
            enabled: m.enabled,
            capabilities: m.capabilities,
            context_length: m.context_length,
            metadata: m.metadata,
            discovered_at: m.discovered_at,
            updated_at: m.updated_at,
        }
    }
}

/// Response for listing persisted models.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct ListPersistedModelsResponse {
    pub models: Vec<ProviderModelResponse>,
}

/// Response for refresh models.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct RefreshModelsResponse {
    pub models: Vec<ProviderModelResponse>,
    pub refreshed_at: DateTime<Utc>,
}

/// Request to update a model's enabled status.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct UpdateModelRequest {
    pub enabled: bool,
}

/// Request to batch update models' enabled status.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub struct BatchUpdateModelsRequest {
    pub model_ids: Vec<String>,
    pub enabled: bool,
}
