//! Provider management service.
//!
//! Provides business logic for LLM provider operations:
//! - Create BYOK providers (Bring Your Own Key)
//! - List providers (platform + BYOK)
//! - Update provider configuration
//! - Delete providers (with endpoint association checks)
//! - Test provider connection
//! - List available models from provider

use orthic_common::OrthicError;
use orthic_storage::{
    EncryptionService, Provider, ProviderChangeset, ProviderModel, ProviderModelChangeset, Store,
};
use orthic_telemetry::{debug_, info_, warn_};
use reqwest::Client;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;

use super::cache_invalidator::CacheInvalidator;
use crate::dto::{normalize_pagination, ModelInfo, TestConnectionResponse};
use crate::error::{ConsoleError, ConsoleResult};
use crate::pagination::Paginated;

/// Query parameters for listing providers.
#[derive(Debug, Clone, Default)]
pub struct ListProvidersQuery {
    /// Filter by source ("platform" or "byok").
    pub source: Option<String>,
    /// Filter by provider type (e.g., "openai", "anthropic").
    pub provider_type: Option<String>,
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Pagination: page number (1-based).
    pub page: Option<i64>,
    /// Pagination: items per page.
    pub per_page: Option<i64>,
}

/// Paginated response for provider listing.
pub type PaginatedProviders = Paginated<Provider>;

use crate::dto::CustomHeader;

/// Parameters for creating a BYOK provider.
#[derive(Debug, Clone)]
pub struct CreateProviderParams {
    /// Display name.
    pub name: String,
    /// Provider type (e.g., "openai", "anthropic", "deepseek").
    pub provider_type: String,
    /// Mode ("openai" for OpenAI-compatible, "anthropic" for native Anthropic).
    pub mode: String,
    /// Base URL for API calls.
    pub base_url: String,
    /// API key (plain text, will be stored as-is for now).
    pub api_key: Option<String>,
    /// Custom HTTP headers for authentication (Azure, enterprise gateways, etc.).
    pub custom_headers: Option<Vec<CustomHeader>>,
    /// Workspace ID the provider belongs to.
    pub workspace_id: String,
    /// Organization ID.
    pub organization_id: String,
    /// User who created this provider.
    pub creator_id: String,
    /// Custom metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Parameters for updating a provider.
#[derive(Debug, Clone, Default)]
pub struct UpdateProviderParams {
    /// New display name.
    pub name: Option<String>,
    /// New API key.
    pub api_key: Option<String>,
    /// New custom HTTP headers (replaces existing if provided).
    pub custom_headers: Option<Vec<CustomHeader>>,
    /// Enable or disable the provider.
    pub enabled: Option<bool>,
}

/// Provider management service.
#[derive(Clone)]
pub struct ProviderService {
    store: Store,
    encryption: Option<Arc<EncryptionService>>,
    cache: CacheInvalidator,
}

impl ProviderService {
    /// Create a new Provider service.
    pub fn new(
        store: Store,
        encryption: Option<Arc<EncryptionService>>,
        cache: CacheInvalidator,
    ) -> Self {
        Self {
            store,
            encryption,
            cache,
        }
    }

    // Encryption/decryption delegated to encryption_helper module.

    /// Create a new BYOK provider.
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - A provider with the same name already exists in the workspace
    /// - Database operation fails
    pub async fn create(&self, params: CreateProviderParams) -> ConsoleResult<Provider> {
        debug_!(workspace_id = %params.workspace_id, name = %params.name, provider_type = %params.provider_type, "Creating BYOK provider");

        // Check if a provider with the same name already exists in the workspace
        let exists = self
            .store
            .provider_exists_by_name(&params.workspace_id, &params.name)
            .await
            .map_err(ConsoleError::from)?;

        if exists {
            warn_!(workspace_id = %params.workspace_id, name = %params.name, "Provider name already exists");
            return Err(OrthicError::provider_name_exists(&params.name).into());
        }

        let (api_key_encrypted, api_key_nonce) = match params.api_key.as_ref() {
            Some(key) => {
                let (encrypted, nonce) = super::encryption_helper::encrypt_api_key(
                    &self.encryption,
                    Some(&params.organization_id),
                    key,
                )
                .await?;
                (Some(encrypted), nonce)
            }
            None => (None, None),
        };

        // Encode custom headers as JSON and then base64
        let custom_headers_encrypted = params.custom_headers.as_ref().map(|headers| {
            use base64::{engine::general_purpose::STANDARD, Engine};
            let json = serde_json::to_string(headers).unwrap_or_default();
            STANDARD.encode(json.as_bytes())
        });

        let mut changeset = ProviderChangeset::new()
            .name(&params.name)
            .provider_type(&params.provider_type)
            .mode(&params.mode)
            .base_url(&params.base_url)
            .api_key_encrypted(api_key_encrypted)
            .custom_headers_encrypted(custom_headers_encrypted)
            .source("byok")
            .workspace_id(&params.workspace_id)
            .organization_id(&params.organization_id)
            .creator_id(&params.creator_id)
            .metadata(params.metadata);

        // Set nonce if encryption was used
        if let Some(nonce) = api_key_nonce {
            changeset = changeset.api_key_nonce(Some(nonce));
        }

        let provider = self
            .store
            .create_provider(changeset)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_provider(&provider.id).await;

        info_!(provider_id = %provider.id, name = %provider.name, "Provider created successfully");
        Ok(provider)
    }

    /// List providers for a workspace with optional filtering and pagination.
    ///
    /// Returns both platform providers and BYOK providers for the workspace.
    /// Filtering and pagination are done at the SQL level for better performance.
    pub async fn list(
        &self,
        workspace_id: &str,
        query: ListProvidersQuery,
    ) -> ConsoleResult<PaginatedProviders> {
        debug_!(workspace_id = %workspace_id, source = ?query.source, provider_type = ?query.provider_type, "Listing providers");

        let (page, per_page) = normalize_pagination(query.page, query.per_page);

        // Use SQL-level filtering and pagination
        let (items, total) = self
            .store
            .list_providers_filtered(
                workspace_id,
                query.source.as_deref(),
                query.provider_type.as_deref(),
                query.enabled,
                page,
                per_page,
            )
            .await
            .map_err(ConsoleError::from)?;

        debug_!(workspace_id = %workspace_id, count = items.len(), total = total, "Providers listed");
        Ok(Paginated::new(items, total, page, per_page))
    }

    /// Get a single provider by ID.
    ///
    /// Returns provider if it's a platform provider or belongs to the workspace.
    pub async fn get(&self, workspace_id: &str, provider_id: &str) -> ConsoleResult<Provider> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, "Getting provider");

        let provider = self
            .store
            .get_provider(provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(provider_id))?;

        // Allow access if platform provider or belongs to workspace
        if provider.source == "platform" {
            return Ok(provider);
        }

        // For BYOK providers, verify workspace membership
        if provider.workspace_id.as_deref() != Some(workspace_id) {
            warn_!(workspace_id = %workspace_id, provider_id = %provider_id, "Provider access denied - workspace mismatch");
            return Err(ConsoleError::provider_not_found(provider_id));
        }

        Ok(provider)
    }

    /// Update a provider.
    ///
    /// Only BYOK providers can be updated by workspace members.
    pub async fn update(
        &self,
        workspace_id: &str,
        provider_id: &str,
        params: UpdateProviderParams,
    ) -> ConsoleResult<Provider> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, "Updating provider");

        // Verify workspace membership and get provider
        let provider = self.get(workspace_id, provider_id).await?;

        // Platform providers cannot be modified
        if provider.source == "platform" {
            warn_!(provider_id = %provider_id, "Cannot modify platform provider");
            return Err(ConsoleError::forbidden(
                "Platform providers cannot be modified",
            ));
        }

        let (api_key_encrypted, api_key_nonce) = match params.api_key.as_ref() {
            Some(key) => {
                let org_id = provider.organization_id.as_deref();
                let (encrypted, nonce) =
                    super::encryption_helper::encrypt_api_key(&self.encryption, org_id, key)
                        .await?;
                (Some(encrypted), nonce)
            }
            None => (None, None),
        };

        // Encode custom headers as JSON and then base64
        let custom_headers_encrypted = params.custom_headers.as_ref().map(|headers| {
            use base64::{engine::general_purpose::STANDARD, Engine};
            let json = serde_json::to_string(headers).unwrap_or_default();
            STANDARD.encode(json.as_bytes())
        });

        // Update the provider
        let updated = self
            .store
            .update_provider(
                provider_id,
                params.name.as_deref(),
                api_key_encrypted.as_deref(),
                api_key_nonce.as_deref(),
                custom_headers_encrypted.as_deref(),
                None, // custom_headers_nonce not used yet
                params.enabled,
            )
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_provider(provider_id).await;

        info_!(provider_id = %provider_id, "Provider updated successfully");
        Ok(updated)
    }

    /// Delete a provider.
    ///
    /// Verifies workspace membership and checks for endpoint associations before deleting.
    /// Only BYOK providers can be deleted.
    pub async fn delete(&self, workspace_id: &str, provider_id: &str) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, "Deleting provider");

        // Verify workspace membership and get provider
        let provider = self.get(workspace_id, provider_id).await?;

        // Platform providers cannot be deleted
        if provider.source == "platform" {
            warn_!(provider_id = %provider_id, "Cannot delete platform provider");
            return Err(ConsoleError::forbidden(
                "Platform providers cannot be deleted",
            ));
        }

        // Check for route config associations
        let route_configs = self
            .store
            .list_route_configs_by_provider(provider_id)
            .await
            .map_err(ConsoleError::from)?;

        if !route_configs.is_empty() {
            warn_!(provider_id = %provider_id, "Cannot delete provider with associated route configs");
            return Err(OrthicError::provider_has_routes(provider_id).into());
        }

        self.store
            .delete_provider(provider_id)
            .await
            .map_err(ConsoleError::from)?;

        // Invalidate cache
        self.cache.invalidate_provider(provider_id).await;

        info_!(provider_id = %provider_id, "Provider deleted successfully");
        Ok(())
    }

    /// Test connection to a provider by fetching available models.
    ///
    /// This is used to validate provider credentials before saving.
    pub async fn test_connection(
        &self,
        provider_type: &str,
        base_url: &str,
        api_key: &str,
    ) -> TestConnectionResponse {
        debug_!(base_url = %base_url, provider_type = %provider_type, "Testing provider connection");

        let client = match Client::builder().timeout(Duration::from_secs(10)).build() {
            Ok(c) => c,
            Err(e) => {
                warn_!(error = %e, "Failed to build HTTP client for provider test");
                return TestConnectionResponse {
                    success: false,
                    models: None,
                    error: Some(format!("http client error: {e}")),
                };
            }
        };

        let response = self
            .test_openai_connection(&client, base_url, api_key, provider_type)
            .await;

        if response.success {
            info_!(base_url = %base_url, model_count = ?response.models.as_ref().map(|m| m.len()), "Provider connection test successful");
        } else {
            warn_!(base_url = %base_url, error = ?response.error, "Provider connection test failed");
        }

        response
    }

    /// Test connection to an OpenAI-compatible provider.
    ///
    /// First tries GET /models. If the endpoint returns 404/405 (some providers
    /// like DashScope coding don't support it), falls back to a minimal
    /// chat completion request to verify credentials.
    async fn test_openai_connection(
        &self,
        client: &Client,
        base_url: &str,
        api_key: &str,
        provider_type: &str,
    ) -> TestConnectionResponse {
        let base = base_url.trim_end_matches('/');
        let url = format!("{}/models", base);

        let result = client
            .get(&url)
            .header("Authorization", format!("Bearer {}", api_key))
            .send()
            .await;

        match result {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    match response.json::<OpenAIModelsResponse>().await {
                        Ok(data) => TestConnectionResponse {
                            success: true,
                            error: None,
                            models: Some(
                                data.data
                                    .into_iter()
                                    .map(|m| ModelInfo {
                                        id: m.id,
                                        name: None,
                                        owned_by: m.owned_by,
                                    })
                                    .collect(),
                            ),
                        },
                        Err(e) => TestConnectionResponse {
                            success: false,
                            error: Some(format!("Failed to parse models response: {}", e)),
                            models: None,
                        },
                    }
                } else if status.as_u16() == 404 || status.as_u16() == 405 {
                    // /models not supported — probe credentials, then return catalog models
                    debug_!(base_url = %base, "GET /models returned {}; probing credentials", status);
                    let mut probe = self.test_chat_completion_probe(client, base, api_key).await;
                    if probe.success {
                        probe.models = self.catalog_models(provider_type).await;
                    }
                    probe
                } else {
                    let body = response.text().await.unwrap_or_default();
                    TestConnectionResponse {
                        success: false,
                        error: Some(format!("Provider returned error {}: {}", status, body)),
                        models: None,
                    }
                }
            }
            Err(e) => TestConnectionResponse {
                success: false,
                error: Some(format!("Failed to connect to provider: {}", e)),
                models: None,
            },
        }
    }

    /// Lightweight probe: send a minimal chat completion request to verify credentials.
    async fn test_chat_completion_probe(
        &self,
        client: &Client,
        base_url: &str,
        api_key: &str,
    ) -> TestConnectionResponse {
        let url = format!("{}/chat/completions", base_url);
        let body = serde_json::json!({
            "model": "no-op",
            "messages": [{"role": "user", "content": "hi"}],
            "max_tokens": 1,
        });

        let result = client
            .post(&url)
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await;

        match result {
            Ok(resp) => {
                let status = resp.status();
                // 401/403 = bad credentials; anything else means the endpoint is reachable
                if status.as_u16() == 401 || status.as_u16() == 403 {
                    let body = resp.text().await.unwrap_or_default();
                    TestConnectionResponse {
                        success: false,
                        error: Some(format!("Authentication failed ({}): {}", status, body)),
                        models: None,
                    }
                } else {
                    // 200 or even 400/404 (wrong model name) proves credentials are valid
                    TestConnectionResponse {
                        success: true,
                        error: None,
                        models: None,
                    }
                }
            }
            Err(e) => TestConnectionResponse {
                success: false,
                error: Some(format!("Failed to connect to provider: {}", e)),
                models: None,
            },
        }
    }

    /// Query model_catalog for known models of a provider type.
    async fn catalog_models(&self, provider_type: &str) -> Option<Vec<ModelInfo>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT model_id FROM model_catalog WHERE provider_type = $1 AND mode = 'chat' ORDER BY model_id",
        )
        .bind(provider_type)
        .fetch_all(self.store.pool())
        .await
        .ok()?;

        if rows.is_empty() {
            return None;
        }

        Some(
            rows.into_iter()
                .map(|(id,)| ModelInfo {
                    id,
                    name: None,
                    owned_by: Some(provider_type.to_string()),
                })
                .collect(),
        )
    }

    /// List models from an existing provider.
    ///
    /// Fetches available models from the provider's API.
    pub async fn list_models(
        &self,
        workspace_id: &str,
        provider_id: &str,
    ) -> ConsoleResult<Vec<ModelInfo>> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, "Listing provider models");

        let provider = self.get(workspace_id, provider_id).await?;

        let encrypted_key = provider.api_key_encrypted.as_ref().ok_or_else(|| {
            warn_!(provider_id = %provider_id, "Provider has no API key configured");
            ConsoleError::from(OrthicError::provider_connection_failed(
                "Provider has no API key configured",
            ))
        })?;

        let api_key = super::encryption_helper::decrypt_api_key(
            &self.encryption,
            provider.organization_id.as_deref(),
            encrypted_key,
            provider.api_key_nonce.as_deref(),
        )
        .await?;

        let response = self
            .test_connection(&provider.provider_type, &provider.base_url, &api_key)
            .await;

        if response.success {
            let models = response.models.unwrap_or_default();
            debug_!(provider_id = %provider_id, model_count = models.len(), "Models listed successfully");
            Ok(models)
        } else {
            Err(OrthicError::provider_connection_failed(
                response
                    .error
                    .unwrap_or_else(|| "Unknown error".to_string()),
            )
            .into())
        }
    }

    // ========================================================
    // Persisted Provider Models (provider_models table)
    // ========================================================

    /// List persisted models for a provider.
    ///
    /// Returns models stored in the database (not fetched from provider API).
    pub async fn list_persisted_models(
        &self,
        workspace_id: &str,
        provider_id: &str,
        enabled_only: bool,
    ) -> ConsoleResult<Vec<ProviderModel>> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, enabled_only = enabled_only, "Listing persisted models");

        // Verify workspace membership
        let _provider = self.get(workspace_id, provider_id).await?;

        self.store
            .list_provider_models(provider_id, enabled_only)
            .await
            .map_err(ConsoleError::from)
    }

    /// Refresh models from provider API and persist them.
    ///
    /// Fetches models from the provider's API and stores them in the database.
    /// Preserves existing enabled status for models that already exist.
    /// New models are enabled by default.
    pub async fn refresh_models(
        &self,
        workspace_id: &str,
        provider_id: &str,
    ) -> ConsoleResult<Vec<ProviderModel>> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, "Refreshing provider models");

        // Get provider and verify access
        let _provider = self.get(workspace_id, provider_id).await?;

        // Fetch models from provider API
        let api_models = self.list_models(workspace_id, provider_id).await?;

        // Get existing models to preserve enabled state
        let existing_models = self
            .store
            .list_provider_models(provider_id, false)
            .await
            .map_err(ConsoleError::from)?;

        let existing_map: std::collections::HashMap<String, ProviderModel> = existing_models
            .into_iter()
            .map(|m| (m.model_id.clone(), m))
            .collect();

        let mut result = Vec::new();

        // Upsert each discovered model
        for model in api_models {
            // Preserve existing enabled state if model already exists
            let enabled = existing_map
                .get(&model.id)
                .map(|m| m.enabled)
                .unwrap_or(true);

            let changeset = ProviderModelChangeset::new()
                .provider_id(provider_id)
                .model_id(&model.id)
                .display_name(model.name)
                .owned_by(model.owned_by)
                .enabled(enabled);

            let persisted = self
                .store
                .upsert_provider_model(changeset)
                .await
                .map_err(ConsoleError::from)?;

            result.push(persisted);
        }

        info_!(provider_id = %provider_id, model_count = result.len(), "Provider models refreshed");
        Ok(result)
    }

    /// Update a model's enabled status.
    pub async fn update_model_enabled(
        &self,
        workspace_id: &str,
        provider_id: &str,
        model_id: &str,
        enabled: bool,
    ) -> ConsoleResult<ProviderModel> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, model_id = %model_id, enabled = enabled, "Updating model enabled status");

        // Verify workspace membership
        let _provider = self.get(workspace_id, provider_id).await?;

        // Verify model belongs to this provider
        let model = self
            .store
            .get_provider_model(model_id)
            .await
            .map_err(|_| ConsoleError::not_found("model"))?;

        if model.provider_id != provider_id {
            return Err(ConsoleError::forbidden(
                "Model does not belong to this provider",
            ));
        }

        self.store
            .update_provider_model_enabled(model_id, enabled)
            .await
            .map_err(ConsoleError::from)
    }

    /// Batch update models' enabled status.
    pub async fn batch_update_models_enabled(
        &self,
        workspace_id: &str,
        provider_id: &str,
        model_ids: &[String],
        enabled: bool,
    ) -> ConsoleResult<u64> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, model_count = model_ids.len(), enabled = enabled, "Batch updating models enabled status");

        // Verify workspace membership
        let _provider = self.get(workspace_id, provider_id).await?;

        self.store
            .batch_update_provider_models_enabled(provider_id, model_ids, enabled)
            .await
            .map_err(ConsoleError::from)
    }
}

/// OpenAI /models response format.
#[derive(Debug, Deserialize)]
struct OpenAIModelsResponse {
    data: Vec<OpenAIModel>,
}

#[derive(Debug, Deserialize)]
struct OpenAIModel {
    id: String,
    owned_by: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_query_defaults() {
        let query = ListProvidersQuery::default();
        assert!(query.source.is_none());
        assert!(query.provider_type.is_none());
        assert!(query.enabled.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_update_params_defaults() {
        let params = UpdateProviderParams::default();
        assert!(params.name.is_none());
        assert!(params.api_key.is_none());
        assert!(params.custom_headers.is_none());
        assert!(params.enabled.is_none());
    }
}
