//! Provider management service.
//!
//! Provides business logic for LLM provider operations:
//! - Create BYOK providers (Bring Your Own Key)
//! - List providers (platform + BYOK)
//! - Update provider configuration
//! - Delete providers (with endpoint association checks)

use orthic_storage::{Provider, ProviderChangeset, Store};

use crate::error::{ConsoleError, ConsoleResult};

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
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
}

/// Paginated response for provider listing.
#[derive(Debug, Clone)]
pub struct PaginatedProviders {
    /// List of providers.
    pub items: Vec<Provider>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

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
    /// Owner ID (user or team).
    pub owner_id: String,
    /// Owner type ("user" or "team").
    pub owner_type: String,
    /// Organization ID.
    pub organization_id: Option<String>,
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
    /// Enable or disable the provider.
    pub enabled: Option<bool>,
}

/// Provider management service.
#[derive(Clone)]
pub struct ProviderService {
    store: Store,
}

impl ProviderService {
    /// Create a new Provider service.
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Create a new BYOK provider.
    ///
    /// # Errors
    ///
    /// Returns error if database operation fails.
    pub async fn create(&self, params: CreateProviderParams) -> ConsoleResult<Provider> {
        let changeset = ProviderChangeset::new()
            .name(&params.name)
            .provider_type(&params.provider_type)
            .mode(&params.mode)
            .base_url(&params.base_url)
            .api_key(params.api_key)
            .source("byok")
            .owner_id(Some(params.owner_id))
            .owner_type(&params.owner_type)
            .organization_id(params.organization_id)
            .metadata(params.metadata);

        self.store
            .create_provider(changeset)
            .await
            .map_err(ConsoleError::from)
    }

    /// List providers for an owner with optional filtering and pagination.
    ///
    /// Returns both platform providers and BYOK providers owned by the user.
    pub async fn list(
        &self,
        owner_id: &str,
        query: ListProvidersQuery,
    ) -> ConsoleResult<PaginatedProviders> {
        // Get all providers (platform + user's BYOK)
        let all_providers = self
            .store
            .list_providers(Some(owner_id))
            .await
            .map_err(ConsoleError::from)?;

        // Apply filters in memory
        let filtered: Vec<Provider> = all_providers
            .into_iter()
            .filter(|p| {
                // Filter by source
                if let Some(ref source) = query.source {
                    if &p.source != source {
                        return false;
                    }
                }
                // Filter by provider type
                if let Some(ref pt) = query.provider_type {
                    if &p.provider_type != pt {
                        return false;
                    }
                }
                // Filter by enabled status
                if let Some(enabled) = query.enabled {
                    if p.enabled != enabled {
                        return false;
                    }
                }
                true
            })
            .collect();

        let total = filtered.len();
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).min(100);
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

        // Apply pagination
        let start = ((page - 1) * per_page) as usize;
        let items: Vec<Provider> = filtered
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedProviders {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get a single provider by ID.
    ///
    /// Returns provider if it's a platform provider or owned by the user.
    pub async fn get(&self, owner_id: &str, provider_id: &str) -> ConsoleResult<Provider> {
        let provider = self
            .store
            .get_provider(provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(provider_id))?;

        // Allow access if platform provider or owned by user
        if provider.source == "platform" {
            return Ok(provider);
        }

        // For BYOK providers, verify ownership
        if provider.owner_id.as_deref() != Some(owner_id) {
            return Err(ConsoleError::provider_not_found(provider_id));
        }

        Ok(provider)
    }

    /// Update a provider.
    ///
    /// Only BYOK providers can be updated by their owner.
    pub async fn update(
        &self,
        owner_id: &str,
        provider_id: &str,
        params: UpdateProviderParams,
    ) -> ConsoleResult<Provider> {
        // Verify ownership and get provider
        let provider = self.get(owner_id, provider_id).await?;

        // Platform providers cannot be modified
        if provider.source == "platform" {
            return Err(ConsoleError::forbidden(
                "Platform providers cannot be modified",
            ));
        }

        // Update the provider
        self.store
            .update_provider(
                provider_id,
                params.name.as_deref(),
                params.api_key.as_deref(),
                params.enabled,
            )
            .await
            .map_err(ConsoleError::from)
    }

    /// Delete a provider.
    ///
    /// Verifies ownership and checks for endpoint associations before deleting.
    /// Only BYOK providers can be deleted.
    pub async fn delete(&self, owner_id: &str, provider_id: &str) -> ConsoleResult<()> {
        // Verify ownership and get provider
        let provider = self.get(owner_id, provider_id).await?;

        // Platform providers cannot be deleted
        if provider.source == "platform" {
            return Err(ConsoleError::forbidden(
                "Platform providers cannot be deleted",
            ));
        }

        // Check for endpoint associations
        let endpoints = self
            .store
            .list_endpoints(owner_id)
            .await
            .map_err(ConsoleError::from)?;

        let has_endpoints = endpoints.iter().any(|e| e.provider_id == provider_id);

        if has_endpoints {
            return Err(ConsoleError::provider_has_endpoints(provider_id));
        }

        self.store
            .delete_provider(provider_id)
            .await
            .map_err(ConsoleError::from)
    }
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
        assert!(params.enabled.is_none());
    }
}
