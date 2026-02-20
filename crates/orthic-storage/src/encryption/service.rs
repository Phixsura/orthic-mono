//! Encryption service for Provider API keys.
//!
//! Manages DEKs (Data Encryption Keys) and provides encrypt/decrypt operations.

use super::config::DekStrategy;
use super::{
    master_key::{MasterKeyProvider, SecretBytes, KEY_LENGTH, NONCE_LENGTH},
    EncryptionError,
};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use orthic_telemetry::{debug_, info_};
use secrecy::{ExposeSecret, SecretBox, SecretString};
use sqlx::PgPool;
use std::sync::Arc;

/// Encrypted data with nonce.
#[derive(Debug, Clone)]
pub struct EncryptedData {
    /// AES-GCM ciphertext.
    pub ciphertext: Vec<u8>,
    /// AES-GCM nonce (12 bytes).
    pub nonce: [u8; NONCE_LENGTH],
}

/// DEK scope type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DekScope {
    /// Platform default DEK (for users without organization).
    Platform,
    /// Instance-wide DEK (single-tenant deployment).
    Instance,
    /// Organization-specific DEK.
    Organization,
}

impl DekScope {
    fn as_str(&self) -> &'static str {
        match self {
            DekScope::Platform => "platform",
            DekScope::Instance => "instance",
            DekScope::Organization => "organization",
        }
    }
}

/// Encryption service for Provider API keys.
///
/// Manages DEKs and provides high-level encrypt/decrypt operations.
pub struct EncryptionService {
    pool: PgPool,
    master_key: Arc<dyn MasterKeyProvider>,
    strategy: DekStrategy,
}

impl EncryptionService {
    /// Create a new encryption service.
    pub fn new(
        pool: PgPool,
        master_key: Arc<dyn MasterKeyProvider>,
        strategy: DekStrategy,
    ) -> Self {
        Self {
            pool,
            master_key,
            strategy,
        }
    }

    /// Encrypt a Provider API key.
    ///
    /// # Arguments
    /// * `org_id` - Organization ID (None for personal/platform scope)
    /// * `api_key` - The API key to encrypt
    pub async fn encrypt_api_key(
        &self,
        org_id: Option<&str>,
        api_key: &str,
    ) -> Result<EncryptedData, EncryptionError> {
        let dek = self.get_or_create_dek(org_id).await?;
        self.encrypt_with_dek(&dek, api_key.as_bytes())
    }

    /// Decrypt a Provider API key.
    ///
    /// # Arguments
    /// * `org_id` - Organization ID used during encryption
    /// * `encrypted` - The encrypted data
    pub async fn decrypt_api_key(
        &self,
        org_id: Option<&str>,
        encrypted: &EncryptedData,
    ) -> Result<SecretString, EncryptionError> {
        let dek = self.get_dek(org_id).await?;
        let plaintext = self.decrypt_with_dek(&dek, encrypted)?;

        // Convert bytes to string
        let api_key = String::from_utf8(plaintext.expose_secret().clone())
            .map_err(|e| EncryptionError::Decrypt(format!("invalid UTF-8: {}", e)))?;

        Ok(SecretString::from(api_key))
    }

    /// Get or create DEK based on strategy and org_id.
    async fn get_or_create_dek(
        &self,
        org_id: Option<&str>,
    ) -> Result<SecretBytes, EncryptionError> {
        let (scope, scope_id) = self.resolve_scope(org_id);

        // Try to get existing DEK
        if let Some(dek) = self.load_dek(scope, scope_id.as_deref()).await? {
            return Ok(dek);
        }

        // Create new DEK
        self.create_dek(scope, scope_id.as_deref()).await
    }

    /// Get existing DEK (fails if not found).
    async fn get_dek(&self, org_id: Option<&str>) -> Result<SecretBytes, EncryptionError> {
        let (scope, scope_id) = self.resolve_scope(org_id);

        self.load_dek_with_validation(scope, scope_id.as_deref())
            .await?
            .ok_or_else(|| {
                let scope_desc = match (scope, &scope_id) {
                    (DekScope::Organization, Some(id)) => format!("organization:{}", id),
                    (DekScope::Platform, _) => "platform".to_string(),
                    (DekScope::Instance, _) => "instance".to_string(),
                    _ => "unknown".to_string(),
                };
                EncryptionError::DekNotFound(scope_desc)
            })
    }

    /// Load DEK with integrity validation.
    /// Verifies that DEK metadata (version, scope) is consistent.
    async fn load_dek_with_validation(
        &self,
        scope: DekScope,
        scope_id: Option<&str>,
    ) -> Result<Option<SecretBytes>, EncryptionError> {
        let row: Option<(Vec<u8>, Vec<u8>, i32, String)> = sqlx::query_as(
            r#"
            SELECT encrypted_dek, dek_nonce, version, scope_type
            FROM encryption_keys
            WHERE scope_type = $1 AND (scope_id = $2 OR (scope_id IS NULL AND $2 IS NULL))
            "#,
        )
        .bind(scope.as_str())
        .bind(scope_id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some((encrypted_dek, nonce_vec, version, stored_scope)) => {
                // Validate scope type integrity
                if stored_scope != scope.as_str() {
                    return Err(EncryptionError::Decrypt(format!(
                        "DEK scope mismatch: expected {}, got {}",
                        scope.as_str(),
                        stored_scope
                    )));
                }

                // Validate version is positive
                if version <= 0 {
                    return Err(EncryptionError::Decrypt(format!(
                        "Invalid DEK version: {}",
                        version
                    )));
                }

                // Convert nonce
                let nonce: [u8; NONCE_LENGTH] = nonce_vec
                    .try_into()
                    .map_err(|_| EncryptionError::Decrypt("invalid nonce length".into()))?;

                // Decrypt DEK using master key
                let dek = self.master_key.decrypt(&encrypted_dek, &nonce).await?;

                // Validate DEK length
                if dek.expose_secret().len() != KEY_LENGTH {
                    return Err(EncryptionError::Decrypt(format!(
                        "Invalid DEK length: expected {}, got {}",
                        KEY_LENGTH,
                        dek.expose_secret().len()
                    )));
                }

                debug_!(scope = %scope.as_str(), scope_id = ?scope_id, version = version, "loaded and validated DEK");
                Ok(Some(dek))
            }
            None => Ok(None),
        }
    }

    /// Resolve DEK scope based on strategy and org_id.
    fn resolve_scope(&self, org_id: Option<&str>) -> (DekScope, Option<String>) {
        match self.strategy {
            DekStrategy::Single => (DekScope::Instance, None),
            DekStrategy::Organization => match org_id {
                Some(id) => (DekScope::Organization, Some(id.to_string())),
                None => (DekScope::Platform, None),
            },
        }
    }

    /// Load DEK from database.
    async fn load_dek(
        &self,
        scope: DekScope,
        scope_id: Option<&str>,
    ) -> Result<Option<SecretBytes>, EncryptionError> {
        let row: Option<(Vec<u8>, Vec<u8>)> = sqlx::query_as(
            r#"
            SELECT encrypted_dek, dek_nonce
            FROM encryption_keys
            WHERE scope_type = $1 AND (scope_id = $2 OR (scope_id IS NULL AND $2 IS NULL))
            "#,
        )
        .bind(scope.as_str())
        .bind(scope_id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some((encrypted_dek, nonce_vec)) => {
                // Convert nonce
                let nonce: [u8; NONCE_LENGTH] = nonce_vec
                    .try_into()
                    .map_err(|_| EncryptionError::Decrypt("invalid nonce length".into()))?;

                // Decrypt DEK using master key
                let dek = self.master_key.decrypt(&encrypted_dek, &nonce).await?;

                debug_!(scope = %scope.as_str(), scope_id = ?scope_id, "loaded DEK");
                Ok(Some(dek))
            }
            None => Ok(None),
        }
    }

    /// Create and store a new DEK.
    async fn create_dek(
        &self,
        scope: DekScope,
        scope_id: Option<&str>,
    ) -> Result<SecretBytes, EncryptionError> {
        use rand::rngs::OsRng;
        use rand::RngCore;

        // SECURITY (LOW-001 fix): Generate random DEK using CSPRNG
        // Required for SOC2, GDPR, and 等保 compliance
        let mut dek = [0u8; KEY_LENGTH];
        OsRng.fill_bytes(&mut dek);

        // Encrypt DEK with master key
        let (encrypted_dek, nonce) = self.master_key.encrypt(&dek).await?;

        // Generate ID
        let id = crate::gen_id(crate::IdPrefix::EncryptionKey);

        // Store in database
        sqlx::query(
            r#"
            INSERT INTO encryption_keys (id, scope_type, scope_id, encrypted_dek, dek_nonce, version)
            VALUES ($1, $2, $3, $4, $5, 1)
            ON CONFLICT (scope_type, scope_id) DO NOTHING
            "#,
        )
        .bind(&id)
        .bind(scope.as_str())
        .bind(scope_id)
        .bind(&encrypted_dek)
        .bind(&nonce[..])
        .execute(&self.pool)
        .await?;

        info_!(scope = %scope.as_str(), scope_id = ?scope_id, "created new DEK");

        // Handle race condition: if another process created it first, load theirs
        self.load_dek(scope, scope_id)
            .await?
            .ok_or_else(|| EncryptionError::DekNotFound(scope.as_str().into()))
    }

    /// Encrypt data using DEK.
    fn encrypt_with_dek(
        &self,
        dek: &SecretBytes,
        plaintext: &[u8],
    ) -> Result<EncryptedData, EncryptionError> {
        use rand::rngs::OsRng;
        use rand::RngCore;

        // SECURITY (LOW-001 fix): Generate random nonce using CSPRNG
        // Required for SOC2, GDPR, and 等保 compliance
        let mut nonce_bytes = [0u8; NONCE_LENGTH];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        // Create cipher
        let cipher = Aes256Gcm::new_from_slice(dek.expose_secret())
            .map_err(|e| EncryptionError::Encrypt(e.to_string()))?;

        // Encrypt
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| EncryptionError::Encrypt(e.to_string()))?;

        Ok(EncryptedData {
            ciphertext,
            nonce: nonce_bytes,
        })
    }

    /// Decrypt data using DEK.
    fn decrypt_with_dek(
        &self,
        dek: &SecretBytes,
        encrypted: &EncryptedData,
    ) -> Result<SecretBytes, EncryptionError> {
        let nonce = Nonce::from_slice(&encrypted.nonce);

        // Create cipher
        let cipher = Aes256Gcm::new_from_slice(dek.expose_secret())
            .map_err(|e| EncryptionError::Decrypt(e.to_string()))?;

        // Decrypt
        let plaintext = cipher
            .decrypt(nonce, encrypted.ciphertext.as_ref())
            .map_err(|e| EncryptionError::Decrypt(e.to_string()))?;

        Ok(SecretBox::new(Box::new(plaintext)))
    }

    /// Rotate DEK for an organization.
    ///
    /// This re-encrypts all Provider API keys in the organization with a new DEK.
    pub async fn rotate_org_dek(&self, org_id: &str) -> Result<(), EncryptionError> {
        use rand::rngs::OsRng;
        use rand::RngCore;

        // Load old DEK
        let old_dek = self.get_dek(Some(org_id)).await?;

        // SECURITY (LOW-001 fix): Generate new DEK using CSPRNG
        // Required for SOC2, GDPR, and 等保 compliance
        let mut new_dek = [0u8; KEY_LENGTH];
        OsRng.fill_bytes(&mut new_dek);

        // Encrypt new DEK with master key
        let (encrypted_new_dek, new_nonce) = self.master_key.encrypt(&new_dek).await?;

        // Start transaction
        let mut tx = self.pool.begin().await?;

        // Get all providers with encrypted keys in this org
        let providers: Vec<(String, Vec<u8>, Vec<u8>)> = sqlx::query_as(
            r#"
            SELECT id, api_key_encrypted, api_key_nonce
            FROM model_providers
            WHERE organization_id = $1
              AND api_key_encrypted IS NOT NULL
              AND api_key_nonce IS NOT NULL
            "#,
        )
        .bind(org_id)
        .fetch_all(&mut *tx)
        .await?;

        // Re-encrypt each provider's API key
        let providers_count = providers.len();
        let new_dek_secret = SecretBox::new(Box::new(new_dek.to_vec()));
        for (provider_id, old_ciphertext, old_nonce_vec) in providers {
            // Decrypt with old DEK
            let old_nonce: [u8; NONCE_LENGTH] = old_nonce_vec
                .try_into()
                .map_err(|_| EncryptionError::Decrypt("invalid nonce".into()))?;
            let old_encrypted = EncryptedData {
                ciphertext: old_ciphertext,
                nonce: old_nonce,
            };
            let plaintext = self.decrypt_with_dek(&old_dek, &old_encrypted)?;

            // Encrypt with new DEK
            let new_encrypted =
                self.encrypt_with_dek(&new_dek_secret, plaintext.expose_secret())?;

            // Update provider
            sqlx::query(
                r#"
                UPDATE model_providers
                SET api_key_encrypted = $1, api_key_nonce = $2
                WHERE id = $3
                "#,
            )
            .bind(&new_encrypted.ciphertext)
            .bind(&new_encrypted.nonce[..])
            .bind(&provider_id)
            .execute(&mut *tx)
            .await?;
        }

        // Update DEK
        sqlx::query(
            r#"
            UPDATE encryption_keys
            SET encrypted_dek = $1, dek_nonce = $2, version = version + 1, rotated_at = NOW()
            WHERE scope_type = 'organization' AND scope_id = $3
            "#,
        )
        .bind(&encrypted_new_dek)
        .bind(&new_nonce[..])
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        info_!(org_id = %org_id, providers_count = providers_count, "rotated organization DEK");

        Ok(())
    }
}

// Integration tests should be added in tests/ directory
// as they require database connection.
