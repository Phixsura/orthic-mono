//! Endpoint management service.
//!
//! Provides business logic for LLM endpoint operations:
//! - Create endpoints with provider reference
//! - List endpoints with pagination and filtering
//! - Update endpoint configuration (limits, PII action)
//! - Delete endpoints (with association checks)

use orthic_storage::{Endpoint, EndpointChangeset, Store};

use crate::error::{ConsoleError, ConsoleResult};

/// Query parameters for listing endpoints.
#[derive(Debug, Clone, Default)]
pub struct ListEndpointsQuery {
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Filter by provider ID.
    pub provider_id: Option<String>,
    /// Filter by model name (partial match).
    pub model_contains: Option<String>,
    /// Pagination: page number (1-based).
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
}

/// Paginated response for endpoint listing.
#[derive(Debug, Clone)]
pub struct PaginatedEndpoints {
    /// List of endpoints.
    pub items: Vec<Endpoint>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

/// Parameters for creating an endpoint.
#[derive(Debug, Clone)]
pub struct CreateEndpointParams {
    /// Display name.
    pub name: String,
    /// Model identifier (e.g., "gpt-4", "claude-3-opus").
    pub model: String,
    /// Provider ID.
    pub provider_id: String,
    /// Owner ID (user or team).
    pub owner_id: String,
    /// Owner type ("user" or "team").
    pub owner_type: String,
    /// Organization ID.
    pub organization_id: Option<String>,
    /// Requests per minute limit.
    pub rpm_limit: Option<i32>,
    /// Tokens per minute limit.
    pub tpm_limit: Option<i32>,
    /// Requests per day limit.
    pub rpd_limit: Option<i32>,
    /// Tokens per day limit.
    pub tpd_limit: Option<i64>,
    /// Monthly token limit.
    pub tpm_limit_monthly: Option<i64>,
    /// Monthly request limit.
    pub rpm_limit_monthly: Option<i32>,
    /// Fallback endpoint ID.
    pub fallback_endpoint_id: Option<String>,
    /// PII action ("mask", "block", "allow").
    pub pii_action: Option<String>,
    /// Custom metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Parameters for updating an endpoint.
#[derive(Debug, Clone, Default)]
pub struct UpdateEndpointParams {
    /// New display name.
    pub name: Option<String>,
    /// New RPM limit.
    pub rpm_limit: Option<i32>,
    /// New TPM limit.
    pub tpm_limit: Option<i32>,
    /// New PII action.
    pub pii_action: Option<String>,
    /// Enable or disable the endpoint.
    pub enabled: Option<bool>,
}

/// Endpoint management service.
#[derive(Clone)]
pub struct EndpointService {
    store: Store,
}

impl EndpointService {
    /// Create a new Endpoint service.
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Create a new endpoint.
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - Provider does not exist
    /// - Database operation fails
    pub async fn create(&self, params: CreateEndpointParams) -> ConsoleResult<Endpoint> {
        // Verify provider exists
        self.store
            .get_provider(&params.provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(&params.provider_id))?;

        let changeset = EndpointChangeset::new()
            .name(&params.name)
            .model(&params.model)
            .provider_id(&params.provider_id)
            .owner_id(&params.owner_id)
            .owner_type(&params.owner_type)
            .organization_id(params.organization_id)
            .rpm_limit(params.rpm_limit)
            .tpm_limit(params.tpm_limit)
            .rpd_limit(params.rpd_limit)
            .tpd_limit(params.tpd_limit)
            .tpm_limit_monthly(params.tpm_limit_monthly)
            .rpm_limit_monthly(params.rpm_limit_monthly)
            .fallback_endpoint_id(params.fallback_endpoint_id)
            .pii_action(params.pii_action)
            .metadata(params.metadata);

        self.store
            .create_endpoint(changeset)
            .await
            .map_err(ConsoleError::from)
    }

    /// List endpoints for an owner with optional filtering and pagination.
    pub async fn list(
        &self,
        owner_id: &str,
        query: ListEndpointsQuery,
    ) -> ConsoleResult<PaginatedEndpoints> {
        // Get all endpoints for owner
        let all_endpoints = self
            .store
            .list_endpoints(owner_id)
            .await
            .map_err(ConsoleError::from)?;

        // Apply filters in memory
        let filtered: Vec<Endpoint> = all_endpoints
            .into_iter()
            .filter(|e| {
                // Filter by enabled status
                if let Some(enabled) = query.enabled {
                    if e.enabled != enabled {
                        return false;
                    }
                }
                // Filter by provider ID
                if let Some(ref pid) = query.provider_id {
                    if &e.provider_id != pid {
                        return false;
                    }
                }
                // Filter by model contains
                if let Some(ref model_filter) = query.model_contains {
                    if !e
                        .model
                        .to_lowercase()
                        .contains(&model_filter.to_lowercase())
                    {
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
        let items: Vec<Endpoint> = filtered
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        Ok(PaginatedEndpoints {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get a single endpoint by ID.
    ///
    /// Also verifies the endpoint belongs to the specified owner.
    pub async fn get(&self, owner_id: &str, endpoint_id: &str) -> ConsoleResult<Endpoint> {
        let endpoint = self
            .store
            .get_endpoint(endpoint_id)
            .await
            .map_err(|_| ConsoleError::endpoint_not_found(endpoint_id))?;

        // Verify ownership
        if endpoint.owner_id != owner_id {
            return Err(ConsoleError::endpoint_not_found(endpoint_id));
        }

        Ok(endpoint)
    }

    /// Update an endpoint.
    ///
    /// Verifies ownership before updating.
    pub async fn update(
        &self,
        owner_id: &str,
        endpoint_id: &str,
        params: UpdateEndpointParams,
    ) -> ConsoleResult<Endpoint> {
        // Verify ownership first
        self.get(owner_id, endpoint_id).await?;

        // Update using existing store method
        // Note: The store only supports partial update (rpm_limit, tpm_limit, enabled)
        // For full update we might need to enhance the store
        let updated = self
            .store
            .update_endpoint(
                endpoint_id,
                params.rpm_limit,
                params.tpm_limit,
                params.enabled,
            )
            .await
            .map_err(ConsoleError::from)?;

        // If PII action is provided, update it separately
        if params.pii_action.is_some() {
            return self
                .store
                .update_endpoint_pii_action(endpoint_id, params.pii_action)
                .await
                .map_err(ConsoleError::from);
        }

        Ok(updated)
    }

    /// Delete an endpoint.
    ///
    /// Verifies ownership and checks for API key associations before deleting.
    pub async fn delete(&self, owner_id: &str, endpoint_id: &str) -> ConsoleResult<()> {
        // Verify ownership first
        self.get(owner_id, endpoint_id).await?;

        // Check for API key associations
        let api_keys = self
            .store
            .list_api_keys(owner_id)
            .await
            .map_err(ConsoleError::from)?;

        let has_association = api_keys.iter().any(|k| {
            if let Some(ref allowed_ids) = k.allowed_endpoint_ids {
                allowed_ids.contains(&endpoint_id.to_string())
            } else {
                false
            }
        });

        if has_association {
            return Err(ConsoleError::endpoint_has_associations(endpoint_id));
        }

        self.store
            .delete_endpoint(endpoint_id)
            .await
            .map_err(ConsoleError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_query_defaults() {
        let query = ListEndpointsQuery::default();
        assert!(query.enabled.is_none());
        assert!(query.provider_id.is_none());
        assert!(query.model_contains.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_update_params_defaults() {
        let params = UpdateEndpointParams::default();
        assert!(params.name.is_none());
        assert!(params.rpm_limit.is_none());
        assert!(params.tpm_limit.is_none());
        assert!(params.pii_action.is_none());
        assert!(params.enabled.is_none());
    }
}
