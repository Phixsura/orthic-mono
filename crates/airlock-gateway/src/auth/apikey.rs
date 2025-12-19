//! API key authentication using database-backed storage.

use orthic_storage::{hash_key, ApiKey, Endpoint, Provider, StorageError, Store};
use thiserror::Error;

/// Resolved context from API key authentication.
#[derive(Debug, Clone)]
pub struct AuthContext {
    /// The API key record.
    pub api_key: ApiKey,
    /// The resolved endpoint.
    pub endpoint: Endpoint,
    /// The provider for this endpoint.
    pub provider: Provider,
}

/// API key authenticator using database store.
#[derive(Clone)]
pub struct ApiKeyAuth {
    store: Store,
}

impl ApiKeyAuth {
    pub fn new(store: Store) -> Self {
        Self { store }
    }

    /// Validate an API key and resolve the endpoint.
    ///
    /// # Arguments
    /// * `key` - The raw API key (e.g., "sk-air-...")
    /// * `endpoint_id` - The endpoint ID from the model field
    ///
    /// # Returns
    /// * `Ok(AuthContext)` - Valid key with resolved endpoint and provider
    /// * `Err(AuthError)` - Invalid key or unauthorized access
    pub async fn authenticate(
        &self,
        key: &str,
        endpoint_id: &str,
    ) -> Result<AuthContext, AuthError> {
        // Hash the key for lookup
        let key_hash = hash_key(key);

        // Look up the API key
        let api_key = self
            .store
            .get_api_key_by_hash(&key_hash)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => AuthError::InvalidKey,
                _ => AuthError::Internal(e.to_string()),
            })?;

        // Check if endpoint is allowed for this key
        if let Some(ref allowed) = api_key.allowed_endpoint_ids {
            if !allowed.contains(&endpoint_id.to_string()) {
                return Err(AuthError::EndpointNotAllowed);
            }
        }

        // Get the endpoint
        let endpoint = self
            .store
            .get_endpoint(endpoint_id)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => AuthError::EndpointNotFound,
                _ => AuthError::Internal(e.to_string()),
            })?;

        // Verify ownership: API key and endpoint must belong to same owner
        if api_key.owner_id != endpoint.owner_id {
            return Err(AuthError::EndpointNotAllowed);
        }

        // Get the provider
        let provider = self
            .store
            .get_provider(&endpoint.provider_id)
            .await
            .map_err(|e| match e {
                StorageError::NotFound(_) => AuthError::ProviderNotFound,
                _ => AuthError::Internal(e.to_string()),
            })?;

        // Update last used timestamp (fire and forget)
        let store = self.store.clone();
        let key_id = api_key.id.clone();
        tokio::spawn(async move {
            let _ = store.update_api_key_last_used(&key_id).await;
        });

        Ok(AuthContext {
            api_key,
            endpoint,
            provider,
        })
    }

    /// Get underlying store reference.
    pub fn store(&self) -> &Store {
        &self.store
    }
}

/// Authentication errors.
#[derive(Debug, Clone, Error)]
pub enum AuthError {
    /// API key not found or disabled/expired.
    #[error("invalid or expired API key")]
    InvalidKey,
    /// Endpoint not in allowed list for this key.
    #[error("endpoint not allowed for this key")]
    EndpointNotAllowed,
    /// Endpoint not found.
    #[error("endpoint not found")]
    EndpointNotFound,
    /// Provider not found.
    #[error("provider not found")]
    ProviderNotFound,
    /// Internal error.
    #[error("internal error: {0}")]
    Internal(String),
}

impl AuthError {
    /// HTTP status code for this error.
    pub fn status_code(&self) -> u16 {
        match self {
            Self::InvalidKey => 401,
            Self::EndpointNotAllowed => 403,
            Self::EndpointNotFound => 404,
            Self::ProviderNotFound => 503,
            Self::Internal(_) => 500,
        }
    }

    /// Error code for headers/logging.
    pub fn error_code(&self) -> &'static str {
        match self {
            Self::InvalidKey => "invalid_api_key",
            Self::EndpointNotAllowed => "endpoint_not_allowed",
            Self::EndpointNotFound => "endpoint_not_found",
            Self::ProviderNotFound => "provider_unavailable",
            Self::Internal(_) => "internal_error",
        }
    }

    /// Numeric error code.
    pub fn numeric_error_code(&self) -> i32 {
        use orthic_common::ErrorCode;
        match self {
            Self::InvalidKey => ErrorCode::UNAUTHORIZED.code(),
            Self::EndpointNotAllowed => ErrorCode::FORBIDDEN.code(),
            Self::EndpointNotFound => ErrorCode::ENDPOINT_NOT_FOUND.code(),
            Self::ProviderNotFound => ErrorCode::PROVIDER_NOT_FOUND.code(),
            Self::Internal(_) => ErrorCode::INTERNAL.code(),
        }
    }
}
