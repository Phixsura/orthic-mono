//! Provider Key management service.
//!
//! Provides business logic for provider key operations:
//! - Create/update/delete provider keys
//! - Rotate keys
//! - Update key selection mode

use orthic_storage::{
    EncryptedData, EncryptionService, KeySelectionMode, ProviderChangeset, ProviderKey,
    ProviderKeyChangeset, Store,
};
use orthic_telemetry::{debug_, info_, warn_};
use rust_decimal::Decimal;
use secrecy::ExposeSecret;
use std::sync::Arc;

use crate::error::{ConsoleError, ConsoleResult};

/// Parameters for creating a provider key.
#[derive(Debug, Clone)]
pub struct CreateProviderKeyParams {
    pub name: String,
    pub description: Option<String>,
    pub api_key: String,
    pub enabled: bool,
    pub weight: i32,
    pub priority: i32,
    pub rate_limit_rpm: Option<i32>,
    pub rate_limit_tpm: Option<i32>,
    pub rate_limit_rpd: Option<i32>,
    pub rate_limit_tpd: Option<i64>,
    pub max_cost_usd: Option<Decimal>,
}

/// Parameters for updating a provider key.
#[derive(Debug, Clone, Default)]
pub struct UpdateProviderKeyParams {
    pub name: Option<String>,
    pub description: Option<Option<String>>,
    pub enabled: Option<bool>,
    pub weight: Option<i32>,
    pub priority: Option<i32>,
    pub rate_limit_rpm: Option<Option<i32>>,
    pub rate_limit_tpm: Option<Option<i32>>,
    pub rate_limit_rpd: Option<Option<i32>>,
    pub rate_limit_tpd: Option<Option<i64>>,
    pub max_cost_usd: Option<Option<Decimal>>,
}

/// Provider Key management service.
#[derive(Clone)]
pub struct ProviderKeyService {
    store: Store,
    encryption: Option<Arc<EncryptionService>>,
}

impl ProviderKeyService {
    /// Create a new Provider Key service.
    pub fn new(store: Store, encryption: Option<Arc<EncryptionService>>) -> Self {
        Self { store, encryption }
    }

    /// Encrypt API key if encryption is enabled, otherwise base64 encode.
    async fn encrypt_api_key(
        &self,
        org_id: Option<&str>,
        api_key: &str,
    ) -> ConsoleResult<(String, String)> {
        if let Some(ref encryption) = self.encryption {
            let encrypted = encryption
                .encrypt_api_key(org_id, api_key)
                .await
                .map_err(|e| ConsoleError::internal(format!("encryption error: {}", e)))?;
            // Store ciphertext as hex, nonce as base64
            let ciphertext_hex = hex::encode(&encrypted.ciphertext);
            let nonce_b64 = {
                use base64::{engine::general_purpose::STANDARD, Engine};
                STANDARD.encode(encrypted.nonce)
            };
            Ok((ciphertext_hex, nonce_b64))
        } else {
            // Fallback to base64 encoding (no encryption)
            use base64::{engine::general_purpose::STANDARD, Engine};
            let encoded = STANDARD.encode(api_key.as_bytes());
            // Generate a dummy nonce for compatibility
            let nonce = nanoid::nanoid!(12);
            Ok((encoded, nonce))
        }
    }

    /// Decrypt API key if encryption is enabled, otherwise base64 decode.
    #[allow(dead_code)]
    async fn decrypt_api_key(
        &self,
        org_id: Option<&str>,
        encrypted_key: &str,
        nonce: &str,
    ) -> ConsoleResult<String> {
        if let Some(ref encryption) = self.encryption {
            // Decrypt using EncryptionService
            use base64::{engine::general_purpose::STANDARD, Engine};
            let ciphertext = hex::decode(encrypted_key)
                .map_err(|e| ConsoleError::internal(format!("invalid ciphertext: {}", e)))?;
            let nonce_vec = STANDARD
                .decode(nonce)
                .map_err(|e| ConsoleError::internal(format!("invalid nonce: {}", e)))?;
            let nonce: [u8; 12] = nonce_vec
                .try_into()
                .map_err(|_| ConsoleError::internal("invalid nonce length"))?;

            let encrypted_data = EncryptedData { ciphertext, nonce };
            let decrypted = encryption
                .decrypt_api_key(org_id, &encrypted_data)
                .await
                .map_err(|e| ConsoleError::internal(format!("decryption error: {}", e)))?;
            Ok(decrypted.expose_secret().to_string())
        } else {
            // Fallback to base64 decoding
            use base64::{engine::general_purpose::STANDARD, Engine};
            let decoded = STANDARD
                .decode(encrypted_key)
                .map_err(|e| ConsoleError::internal(format!("invalid base64: {}", e)))?;
            String::from_utf8(decoded)
                .map_err(|e| ConsoleError::internal(format!("invalid UTF-8: {}", e)))
        }
    }

    /// Extract key prefix for display (e.g., "sk-proj-abc..." -> "sk-proj-abc...")
    fn extract_key_prefix(api_key: &str) -> String {
        if api_key.len() > 12 {
            format!("{}...", &api_key[..12])
        } else {
            api_key.to_string()
        }
    }

    /// List all keys for a provider.
    pub async fn list(
        &self,
        workspace_id: &str,
        provider_id: &str,
    ) -> ConsoleResult<(Vec<ProviderKey>, KeySelectionMode)> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, "Listing provider keys");

        // Verify provider access
        let provider = self
            .store
            .get_provider(provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(provider_id))?;

        // For BYOK providers, verify workspace membership
        if provider.source != "platform" && provider.workspace_id.as_deref() != Some(workspace_id) {
            warn_!(workspace_id = %workspace_id, provider_id = %provider_id, "Provider access denied");
            return Err(ConsoleError::provider_not_found(provider_id));
        }

        let keys = self
            .store
            .list_provider_keys(provider_id)
            .await
            .map_err(ConsoleError::from)?;

        let selection_mode = provider.key_selection();

        debug_!(provider_id = %provider_id, key_count = keys.len(), "Provider keys listed");
        Ok((keys, selection_mode))
    }

    /// Create a new provider key.
    pub async fn create(
        &self,
        workspace_id: &str,
        organization_id: &str,
        provider_id: &str,
        creator_id: &str,
        params: CreateProviderKeyParams,
    ) -> ConsoleResult<ProviderKey> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, name = %params.name, "Creating provider key");

        // Verify provider access
        let provider = self
            .store
            .get_provider(provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(provider_id))?;

        // Only BYOK providers can have keys added
        if provider.source == "platform" {
            warn_!(provider_id = %provider_id, "Cannot add keys to platform provider");
            return Err(ConsoleError::forbidden(
                "Cannot add keys to platform providers",
            ));
        }

        // Verify workspace membership
        if provider.workspace_id.as_deref() != Some(workspace_id) {
            warn_!(workspace_id = %workspace_id, provider_id = %provider_id, "Provider access denied");
            return Err(ConsoleError::provider_not_found(provider_id));
        }

        // Encrypt the API key
        let (encrypted_key, key_nonce) = self
            .encrypt_api_key(Some(organization_id), &params.api_key)
            .await?;

        let key_prefix = Self::extract_key_prefix(&params.api_key);

        let changeset = ProviderKeyChangeset::new()
            .provider_id(provider_id)
            .workspace_id(workspace_id)
            .organization_id(organization_id)
            .name(&params.name)
            .description(params.description)
            .encrypted_key(encrypted_key)
            .key_nonce(key_nonce)
            .key_prefix(Some(key_prefix))
            .enabled(params.enabled)
            .weight(params.weight)
            .priority(params.priority)
            .rate_limit_rpm(params.rate_limit_rpm)
            .rate_limit_tpm(params.rate_limit_tpm)
            .max_cost_usd(params.max_cost_usd)
            .creator_id(creator_id);

        // Add rate limits if provided
        let mut changeset = changeset;
        if params.rate_limit_rpd.is_some() {
            changeset.rate_limit_rpd = Some(params.rate_limit_rpd);
        }
        if params.rate_limit_tpd.is_some() {
            changeset.rate_limit_tpd = Some(params.rate_limit_tpd);
        }

        let key = self
            .store
            .create_provider_key(changeset)
            .await
            .map_err(ConsoleError::from)?;

        info_!(provider_id = %provider_id, key_id = %key.id, "Provider key created");
        Ok(key)
    }

    /// Get a single provider key.
    pub async fn get(
        &self,
        workspace_id: &str,
        provider_id: &str,
        key_id: &str,
    ) -> ConsoleResult<ProviderKey> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, key_id = %key_id, "Getting provider key");

        // Verify provider access first
        let provider = self
            .store
            .get_provider(provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(provider_id))?;

        if provider.source != "platform" && provider.workspace_id.as_deref() != Some(workspace_id) {
            return Err(ConsoleError::provider_not_found(provider_id));
        }

        let key = self
            .store
            .get_provider_key(key_id)
            .await
            .map_err(|_| ConsoleError::not_found("provider_key"))?;

        // Verify key belongs to this provider
        if key.provider_id != provider_id {
            return Err(ConsoleError::not_found("provider_key"));
        }

        Ok(key)
    }

    /// Update a provider key.
    pub async fn update(
        &self,
        workspace_id: &str,
        provider_id: &str,
        key_id: &str,
        params: UpdateProviderKeyParams,
    ) -> ConsoleResult<ProviderKey> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, key_id = %key_id, "Updating provider key");

        // Verify access
        let key = self.get(workspace_id, provider_id, key_id).await?;

        // Build changeset
        let mut changeset = ProviderKeyChangeset::new();

        if let Some(name) = params.name {
            changeset.name = Some(name);
        }
        if let Some(desc) = params.description {
            changeset.description = Some(desc);
        }
        if let Some(enabled) = params.enabled {
            changeset.enabled = Some(enabled);
        }
        if let Some(weight) = params.weight {
            changeset.weight = Some(weight);
        }
        if let Some(priority) = params.priority {
            changeset.priority = Some(priority);
        }
        if let Some(rpm) = params.rate_limit_rpm {
            changeset.rate_limit_rpm = Some(rpm);
        }
        if let Some(tpm) = params.rate_limit_tpm {
            changeset.rate_limit_tpm = Some(tpm);
        }
        if let Some(rpd) = params.rate_limit_rpd {
            changeset.rate_limit_rpd = Some(rpd);
        }
        if let Some(tpd) = params.rate_limit_tpd {
            changeset.rate_limit_tpd = Some(tpd);
        }
        if let Some(max_cost) = params.max_cost_usd {
            changeset.max_cost_usd = Some(max_cost);
        }

        let updated = self
            .store
            .update_provider_key(&key.id, changeset)
            .await
            .map_err(ConsoleError::from)?;

        info_!(provider_id = %provider_id, key_id = %key_id, "Provider key updated");
        Ok(updated)
    }

    /// Rotate a provider key (replace the API key).
    pub async fn rotate(
        &self,
        workspace_id: &str,
        organization_id: &str,
        provider_id: &str,
        key_id: &str,
        new_api_key: &str,
    ) -> ConsoleResult<ProviderKey> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, key_id = %key_id, "Rotating provider key");

        // Verify access
        let key = self.get(workspace_id, provider_id, key_id).await?;

        // Encrypt the new API key
        let (encrypted_key, key_nonce) = self
            .encrypt_api_key(Some(organization_id), new_api_key)
            .await?;

        let key_prefix = Self::extract_key_prefix(new_api_key);

        let rotated = self
            .store
            .rotate_provider_key(&key.id, &encrypted_key, &key_nonce, Some(&key_prefix))
            .await
            .map_err(ConsoleError::from)?;

        info_!(provider_id = %provider_id, key_id = %key_id, "Provider key rotated");
        Ok(rotated)
    }

    /// Delete a provider key.
    pub async fn delete(
        &self,
        workspace_id: &str,
        provider_id: &str,
        key_id: &str,
    ) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, key_id = %key_id, "Deleting provider key");

        // Verify access
        let key = self.get(workspace_id, provider_id, key_id).await?;

        self.store
            .delete_provider_key(&key.id)
            .await
            .map_err(ConsoleError::from)?;

        info_!(provider_id = %provider_id, key_id = %key_id, "Provider key deleted");
        Ok(())
    }

    /// Update provider's key selection mode.
    pub async fn update_selection_mode(
        &self,
        workspace_id: &str,
        provider_id: &str,
        mode: KeySelectionMode,
    ) -> ConsoleResult<()> {
        debug_!(workspace_id = %workspace_id, provider_id = %provider_id, mode = ?mode, "Updating key selection mode");

        // Verify provider access
        let provider = self
            .store
            .get_provider(provider_id)
            .await
            .map_err(|_| ConsoleError::provider_not_found(provider_id))?;

        if provider.source == "platform" {
            return Err(ConsoleError::forbidden(
                "Cannot modify platform providers",
            ));
        }

        if provider.workspace_id.as_deref() != Some(workspace_id) {
            return Err(ConsoleError::provider_not_found(provider_id));
        }

        // Update selection mode using changeset
        let changeset = ProviderChangeset::new().key_selection_mode(mode);

        self.store
            .update_provider_with_changeset(provider_id, changeset)
            .await
            .map_err(ConsoleError::from)?;

        info_!(provider_id = %provider_id, mode = ?mode, "Key selection mode updated");
        Ok(())
    }
}
