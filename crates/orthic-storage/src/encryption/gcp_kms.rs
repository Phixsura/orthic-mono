//! GCP Cloud KMS Master Key Provider.
//!
//! Uses Google Cloud KMS to encrypt/decrypt DEKs. The KMS key never leaves GCP,
//! providing envelope encryption with hardware security.
//!
//! # Authentication
//!
//! Uses the default GCP credential chain:
//! 1. Environment variable `GOOGLE_APPLICATION_CREDENTIALS` (service account JSON)
//! 2. Application Default Credentials (ADC)
//! 3. GCE/GKE metadata server
//! 4. Workload Identity (for GKE)
//!
//! # Configuration
//!
//! - `key_name`: Full resource name of the KMS key
//!   Format: `projects/{project}/locations/{location}/keyRings/{ring}/cryptoKeys/{key}`
//! - `project_id`: Optional project ID (uses default if not set)
//! - `location`: KMS location (e.g., "global", "us-central1")

#[cfg(feature = "gcp-kms")]
use super::{EncryptionError, MasterKeyProvider, SecretBytes, NONCE_LENGTH};
#[cfg(feature = "gcp-kms")]
use async_trait::async_trait;
#[cfg(feature = "gcp-kms")]
use google_cloud_kms::client::{Client, ClientConfig};
#[cfg(feature = "gcp-kms")]
use google_cloud_kms::grpc::kms::v1::{DecryptRequest, EncryptRequest};
#[cfg(feature = "gcp-kms")]
use orthic_telemetry::debug_;
#[cfg(feature = "gcp-kms")]
use secrecy::SecretBox;

/// GCP Cloud KMS configuration.
#[cfg(feature = "gcp-kms")]
#[derive(Debug, Clone)]
pub struct GcpKmsConfig {
    /// Full resource name of the crypto key.
    /// Format: projects/{project}/locations/{location}/keyRings/{ring}/cryptoKeys/{key}
    pub key_name: String,
}

#[cfg(feature = "gcp-kms")]
impl GcpKmsConfig {
    /// Create config with key name.
    pub fn new(key_name: impl Into<String>) -> Self {
        Self {
            key_name: key_name.into(),
        }
    }

    /// Build the key name from components.
    pub fn from_parts(project: &str, location: &str, key_ring: &str, key: &str) -> Self {
        Self {
            key_name: format!(
                "projects/{}/locations/{}/keyRings/{}/cryptoKeys/{}",
                project, location, key_ring, key
            ),
        }
    }
}

/// GCP Cloud KMS Master Key Provider.
///
/// Uses GCP KMS Encrypt/Decrypt APIs for envelope encryption.
/// The master key (CryptoKey) never leaves GCP KMS.
#[cfg(feature = "gcp-kms")]
pub struct GcpKmsMasterKeyProvider {
    client: Client,
    key_name: String,
}

#[cfg(feature = "gcp-kms")]
impl GcpKmsMasterKeyProvider {
    /// Create a new GCP KMS provider.
    ///
    /// Initializes the GCP SDK with default credential chain.
    pub async fn new(config: GcpKmsConfig) -> Result<Self, EncryptionError> {
        let client_config = ClientConfig::default().with_auth().await.map_err(|e| {
            EncryptionError::MasterKey(format!("failed to initialize GCP credentials: {}", e))
        })?;

        let client = Client::new(client_config).await.map_err(|e| {
            EncryptionError::MasterKey(format!("failed to create GCP KMS client: {}", e))
        })?;

        debug_!(key_name = %config.key_name, "initialized GCP KMS provider");

        Ok(Self {
            client,
            key_name: config.key_name,
        })
    }

    /// Validate that the KMS key exists and we have access.
    pub async fn validate(&self) -> Result<(), EncryptionError> {
        // Try to encrypt a small test payload
        let test_data = b"validation_test";
        let req = EncryptRequest {
            name: self.key_name.clone(),
            plaintext: test_data.to_vec(),
            ..Default::default()
        };

        self.client.encrypt(req, None).await.map_err(|e| {
            EncryptionError::MasterKey(format!(
                "KMS key validation failed for {}: {}",
                self.key_name, e
            ))
        })?;

        debug_!(key_name = %self.key_name, "GCP KMS key validated");
        Ok(())
    }
}

#[cfg(feature = "gcp-kms")]
#[async_trait]
impl MasterKeyProvider for GcpKmsMasterKeyProvider {
    /// Encrypt data using GCP KMS.
    ///
    /// Uses KMS Encrypt API to encrypt the plaintext directly.
    /// For small payloads (< 64KB), this is efficient.
    async fn encrypt(
        &self,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, [u8; NONCE_LENGTH]), EncryptionError> {
        let req = EncryptRequest {
            name: self.key_name.clone(),
            plaintext: plaintext.to_vec(),
            ..Default::default()
        };

        let response = self
            .client
            .encrypt(req, None)
            .await
            .map_err(|e| EncryptionError::Encrypt(format!("GCP KMS encrypt failed: {}", e)))?;

        let ciphertext = response.ciphertext;

        // GCP KMS doesn't use an external nonce (it's managed internally).
        // We use a zero nonce as a marker for KMS-encrypted data.
        let nonce = [0u8; NONCE_LENGTH];

        debug_!(
            key_name = %self.key_name,
            ciphertext_len = ciphertext.len(),
            "encrypted data with GCP KMS"
        );

        Ok((ciphertext, nonce))
    }

    /// Decrypt data using GCP KMS.
    async fn decrypt(
        &self,
        ciphertext: &[u8],
        _nonce: &[u8; NONCE_LENGTH],
    ) -> Result<SecretBytes, EncryptionError> {
        // Note: nonce is ignored for KMS (it's embedded in the ciphertext)
        let req = DecryptRequest {
            name: self.key_name.clone(),
            ciphertext: ciphertext.to_vec(),
            ..Default::default()
        };

        let response = self
            .client
            .decrypt(req, None)
            .await
            .map_err(|e| EncryptionError::Decrypt(format!("GCP KMS decrypt failed: {}", e)))?;

        debug_!(key_name = %self.key_name, "decrypted data with GCP KMS");

        Ok(SecretBox::new(Box::new(response.plaintext)))
    }
}

#[cfg(all(test, feature = "gcp-kms"))]
mod tests {
    use super::*;

    // Integration tests require GCP credentials and a KMS key.
    // Run with: cargo test --features gcp-kms -- --ignored

    #[tokio::test]
    #[ignore = "requires GCP credentials and KMS key"]
    async fn test_gcp_kms_roundtrip() {
        // Set these environment variables:
        // - GOOGLE_APPLICATION_CREDENTIALS: path to service account JSON
        // - TEST_GCP_KMS_KEY_NAME: full resource name of the key
        let key_name =
            std::env::var("TEST_GCP_KMS_KEY_NAME").expect("TEST_GCP_KMS_KEY_NAME not set");
        let config = GcpKmsConfig::new(key_name);
        let provider = GcpKmsMasterKeyProvider::new(config).await.unwrap();

        provider.validate().await.unwrap();

        let plaintext = b"test secret data";
        let (ciphertext, nonce) = provider.encrypt(plaintext).await.unwrap();

        assert_ne!(ciphertext, plaintext);

        let decrypted = provider.decrypt(&ciphertext, &nonce).await.unwrap();
        use secrecy::ExposeSecret;
        assert_eq!(decrypted.expose_secret(), plaintext);
    }

    #[tokio::test]
    #[ignore = "requires GCP credentials and KMS key"]
    async fn test_from_parts() {
        let config = GcpKmsConfig::from_parts("my-project", "global", "airlock-ring", "master-key");
        assert_eq!(
            config.key_name,
            "projects/my-project/locations/global/keyRings/airlock-ring/cryptoKeys/master-key"
        );
    }
}
