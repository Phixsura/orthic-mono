//! API Key management service.
//!
//! Provides business logic for API key operations:
//! - Create new API keys with configurable limits
//! - List API keys with pagination and filtering
//! - Update API key properties (name, limits, endpoints)
//! - Revoke API keys (soft delete by disabling)
//! - Rotate API keys (create new secret, keep config)

use chrono::{DateTime, Utc};
use orthic_storage::{ApiKey, ApiKeyChangeset, ApiKeyWithSecret, StorageError, Store};
use orthic_telemetry::{debug_, info_, warn_};

use crate::error::{ConsoleError, ConsoleResult};

/// Query parameters for listing API keys.
#[derive(Debug, Clone, Default)]
pub struct ListApiKeysQuery {
    /// Filter by enabled status.
    pub enabled: Option<bool>,
    /// Filter by name (partial match).
    pub name_contains: Option<String>,
    /// Pagination: page number (1-based).
    pub page: Option<u32>,
    /// Pagination: items per page.
    pub per_page: Option<u32>,
}

/// Paginated response for API key listing.
#[derive(Debug, Clone)]
pub struct PaginatedApiKeys {
    /// List of API keys.
    pub items: Vec<ApiKey>,
    /// Total number of items.
    pub total: usize,
    /// Current page (1-based).
    pub page: u32,
    /// Items per page.
    pub per_page: u32,
    /// Total number of pages.
    pub total_pages: u32,
}

/// Parameters for creating an API key.
#[derive(Debug, Clone)]
pub struct CreateApiKeyParams {
    /// Optional display name.
    pub name: Option<String>,
    /// Workspace ID the key belongs to.
    pub workspace_id: String,
    /// Organization ID.
    pub organization_id: String,
    /// User who created this key.
    pub creator_id: String,
    /// Allowed route IDs (None = all routes).
    pub allowed_route_ids: Option<Vec<String>>,
    /// Requests per minute limit.
    pub rpm_limit: Option<i32>,
    /// Tokens per minute limit.
    pub tpm_limit: Option<i32>,
    /// Requests per day limit.
    pub rpd_limit: Option<i32>,
    /// Tokens per day limit.
    pub tpd_limit: Option<i64>,
    /// Expiration time.
    pub expires_at: Option<DateTime<Utc>>,
    /// Custom metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Parameters for updating an API key.
#[derive(Debug, Clone, Default)]
pub struct UpdateApiKeyParams {
    /// New display name.
    pub name: Option<String>,
    /// New allowed route IDs.
    pub allowed_route_ids: Option<Vec<String>>,
    /// New RPM limit.
    pub rpm_limit: Option<i32>,
    /// New TPM limit.
    pub tpm_limit: Option<i32>,
    /// Enable or disable the key.
    pub enabled: Option<bool>,
}

/// API Key management service.
#[derive(Clone)]
pub struct ApiKeyService {
    store: Store,
}

impl ApiKeyService {
    /// Create a new API Key service.
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Create a new API key.
    ///
    /// Returns the created key with the secret (only returned once).
    ///
    /// # Errors
    ///
    /// Returns error if database operation fails.
    pub async fn create(&self, params: CreateApiKeyParams) -> ConsoleResult<ApiKeyWithSecret> {
        debug_!(workspace_id = %params.workspace_id, name = ?params.name, "Creating API key");

        let changeset = ApiKeyChangeset::new()
            .name(params.name)
            .workspace_id(params.workspace_id)
            .organization_id(params.organization_id)
            .creator_id(params.creator_id)
            .allowed_route_ids(params.allowed_route_ids)
            .rpm_limit(params.rpm_limit)
            .tpm_limit(params.tpm_limit)
            .rpd_limit(params.rpd_limit)
            .tpd_limit(params.tpd_limit)
            .expires_at(params.expires_at)
            .metadata(params.metadata);

        let key = self.store
            .create_api_key(changeset)
            .await
            .map_err(ConsoleError::from)?;

        info_!(key_id = %key.key.id, "API key created successfully");
        Ok(key)
    }

    /// List API keys for a workspace with optional filtering and pagination.
    pub async fn list(
        &self,
        workspace_id: &str,
        query: ListApiKeysQuery,
    ) -> ConsoleResult<PaginatedApiKeys> {
        debug_!(workspace_id = %workspace_id, enabled = ?query.enabled, "Listing API keys");

        // Get all keys for workspace (storage layer doesn't support filtering)
        let all_keys = self
            .store
            .list_api_keys(workspace_id)
            .await
            .map_err(ConsoleError::from)?;

        // Apply filters in memory
        let filtered: Vec<ApiKey> = all_keys
            .into_iter()
            .filter(|k| {
                // Filter by enabled status
                if let Some(enabled) = query.enabled {
                    if k.enabled != enabled {
                        return false;
                    }
                }
                // Filter by name contains
                if let Some(ref name_filter) = query.name_contains {
                    if let Some(ref name) = k.name {
                        if !name.to_lowercase().contains(&name_filter.to_lowercase()) {
                            return false;
                        }
                    } else {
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
        let items: Vec<ApiKey> = filtered
            .into_iter()
            .skip(start)
            .take(per_page as usize)
            .collect();

        debug_!(workspace_id = %workspace_id, count = items.len(), total = total, "API keys listed");
        Ok(PaginatedApiKeys {
            items,
            total,
            page,
            per_page,
            total_pages,
        })
    }

    /// Get a single API key by ID.
    ///
    /// Also verifies the key belongs to the specified workspace.
    pub async fn get(&self, workspace_id: &str, key_id: &str) -> ConsoleResult<ApiKey> {
        debug_!(workspace_id = %workspace_id, key_id = %key_id, "Getting API key");

        // List all keys and find by ID (no direct get by ID in storage layer)
        let keys = self
            .store
            .list_api_keys(workspace_id)
            .await
            .map_err(ConsoleError::from)?;

        keys.into_iter()
            .find(|k| k.id == key_id)
            .ok_or_else(|| {
                warn_!(workspace_id = %workspace_id, key_id = %key_id, "API key not found");
                ConsoleError::api_key_not_found(key_id)
            })
    }

    /// Update an API key.
    ///
    /// Verifies workspace membership before updating.
    pub async fn update(
        &self,
        workspace_id: &str,
        key_id: &str,
        params: UpdateApiKeyParams,
    ) -> ConsoleResult<ApiKey> {
        debug_!(workspace_id = %workspace_id, key_id = %key_id, "Updating API key");

        // Verify workspace membership first
        let existing = self.get(workspace_id, key_id).await?;

        // Check if key is already revoked
        if !existing.enabled && params.enabled != Some(true) {
            warn_!(key_id = %key_id, "Cannot update revoked API key");
            return Err(ConsoleError::api_key_revoked(key_id));
        }

        let updated = self
            .store
            .update_api_key(
                key_id,
                params.name.as_deref(),
                params.allowed_route_ids,
                params.rpm_limit,
                params.tpm_limit,
                params.enabled,
            )
            .await
            .map_err(ConsoleError::from)?;

        info_!(key_id = %key_id, "API key updated successfully");
        Ok(updated)
    }

    /// Revoke an API key (disable it).
    ///
    /// Verifies workspace membership before revoking.
    pub async fn revoke(&self, workspace_id: &str, key_id: &str) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, key_id = %key_id, "Revoking API key");

        // Verify workspace membership first
        self.get(workspace_id, key_id).await?;

        self.store
            .revoke_api_key(key_id)
            .await
            .map_err(ConsoleError::from)?;

        info_!(key_id = %key_id, "API key revoked successfully");
        Ok(())
    }

    /// Delete an API key permanently.
    ///
    /// Use revoke() for soft delete. This is a hard delete.
    pub async fn delete(&self, workspace_id: &str, key_id: &str) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, key_id = %key_id, "Deleting API key");

        // Verify workspace membership first
        self.get(workspace_id, key_id).await?;

        self.store
            .delete_api_key(key_id)
            .await
            .map_err(ConsoleError::from)?;

        info_!(key_id = %key_id, "API key deleted successfully");
        Ok(())
    }

    /// Rotate an API key (create new secret, keep configuration).
    ///
    /// This creates a new API key with the same configuration as the old one,
    /// then revokes the old key.
    ///
    /// Returns the new key with its secret (only returned once).
    pub async fn rotate(&self, workspace_id: &str, key_id: &str) -> ConsoleResult<ApiKeyWithSecret> {
        debug_!(workspace_id = %workspace_id, key_id = %key_id, "Rotating API key");

        // Get existing key
        let existing = self.get(workspace_id, key_id).await?;

        // Create new key with same configuration
        let changeset = ApiKeyChangeset::new()
            .name(existing.name)
            .workspace_id(existing.workspace_id)
            .organization_id(existing.organization_id)
            .creator_id(existing.creator_id)
            .allowed_route_ids(existing.allowed_route_ids)
            .rpm_limit(existing.rpm_limit)
            .tpm_limit(existing.tpm_limit)
            .rpd_limit(existing.rpd_limit)
            .tpd_limit(existing.tpd_limit)
            .expires_at(existing.expires_at)
            .metadata(existing.metadata);

        let new_key = self
            .store
            .create_api_key(changeset)
            .await
            .map_err(ConsoleError::from)?;

        // Revoke old key
        self.store
            .revoke_api_key(key_id)
            .await
            .map_err(ConsoleError::from)?;

        info_!(old_key_id = %key_id, new_key_id = %new_key.key.id, "API key rotated successfully");
        Ok(new_key)
    }
}

impl From<StorageError> for ConsoleError {
    fn from(err: StorageError) -> Self {
        match &err {
            StorageError::NotFound(entity) => {
                if entity.starts_with("api_key") {
                    ConsoleError::api_key_not_found(entity)
                } else {
                    ConsoleError::not_found(entity)
                }
            }
            StorageError::Database(_) => ConsoleError::database_error(err.to_string()),
            StorageError::Invalid(msg) => ConsoleError::validation_error(msg),
            StorageError::InvalidOperation(msg) => ConsoleError::validation_error(msg),
            StorageError::Serialization(_) => ConsoleError::database_error(err.to_string()),
            StorageError::Pool(msg) => ConsoleError::database_error(msg),
            StorageError::Config(msg) => ConsoleError::database_error(msg),
            StorageError::Redis(msg) => ConsoleError::database_error(msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_query_defaults() {
        let query = ListApiKeysQuery::default();
        assert!(query.enabled.is_none());
        assert!(query.name_contains.is_none());
        assert!(query.page.is_none());
        assert!(query.per_page.is_none());
    }

    #[test]
    fn test_update_params_defaults() {
        let params = UpdateApiKeyParams::default();
        assert!(params.name.is_none());
        assert!(params.allowed_route_ids.is_none());
        assert!(params.rpm_limit.is_none());
        assert!(params.tpm_limit.is_none());
        assert!(params.enabled.is_none());
    }
}
