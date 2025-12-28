//! AWS KMS Master Key Provider.
//!
//! Uses AWS KMS to encrypt/decrypt DEKs. The KMS key never leaves AWS,
//! providing envelope encryption with hardware security.
//!
//! # Authentication
//!
//! Uses the default AWS credential chain:
//! 1. Environment variables (AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY)
//! 2. Web identity token (for EKS/IRSA)
//! 3. ECS container credentials
//! 4. EC2 instance metadata
//! 5. Shared credentials file (~/.aws/credentials)
//!
//! # Configuration
//!
//! - `key_id`: KMS key ID, ARN, or alias (e.g., "alias/airlock-master-key")
//! - `region`: Optional AWS region (defaults to SDK default chain)

#[cfg(feature = "aws-kms")]
use super::{EncryptionError, MasterKeyProvider, SecretBytes, NONCE_LENGTH};
#[cfg(feature = "aws-kms")]
use async_trait::async_trait;
#[cfg(feature = "aws-kms")]
use aws_sdk_kms::{primitives::Blob, Client as KmsClient};
#[cfg(feature = "aws-kms")]
use orthic_telemetry::debug_;
#[cfg(feature = "aws-kms")]
use secrecy::SecretBox;

/// AWS KMS configuration.
#[cfg(feature = "aws-kms")]
#[derive(Debug, Clone)]
pub struct AwsKmsConfig {
    /// KMS key ID, ARN, or alias.
    pub key_id: String,
    /// Optional AWS region override.
    pub region: Option<String>,
    /// Optional endpoint URL override (for LocalStack testing).
    pub endpoint_url: Option<String>,
}

#[cfg(feature = "aws-kms")]
impl AwsKmsConfig {
    /// Create config with key ID only (uses default region).
    pub fn new(key_id: impl Into<String>) -> Self {
        Self {
            key_id: key_id.into(),
            region: None,
            endpoint_url: None,
        }
    }

    /// Set AWS region.
    pub fn with_region(mut self, region: impl Into<String>) -> Self {
        self.region = Some(region.into());
        self
    }

    /// Set custom endpoint URL (for LocalStack).
    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint_url = Some(endpoint.into());
        self
    }
}

/// AWS KMS Master Key Provider.
///
/// Uses AWS KMS GenerateDataKey for encryption and Decrypt for decryption.
/// The master key (CMK) never leaves AWS KMS.
#[cfg(feature = "aws-kms")]
pub struct AwsKmsMasterKeyProvider {
    client: KmsClient,
    key_id: String,
}

#[cfg(feature = "aws-kms")]
impl AwsKmsMasterKeyProvider {
    /// Create a new AWS KMS provider.
    ///
    /// Initializes the AWS SDK with default credential chain.
    pub async fn new(config: AwsKmsConfig) -> Result<Self, EncryptionError> {
        let sdk_config = Self::build_sdk_config(&config).await?;
        let client = KmsClient::new(&sdk_config);

        debug_!(key_id = %config.key_id, "initialized AWS KMS provider");

        Ok(Self {
            client,
            key_id: config.key_id,
        })
    }

    /// Build AWS SDK config with optional overrides.
    async fn build_sdk_config(
        config: &AwsKmsConfig,
    ) -> Result<aws_config::SdkConfig, EncryptionError> {
        use aws_config::BehaviorVersion;
        let mut loader = aws_config::defaults(BehaviorVersion::latest());

        // Override region if specified
        if let Some(ref region) = config.region {
            loader = loader.region(aws_config::Region::new(region.clone()));
        }

        // Override endpoint for LocalStack testing
        if let Some(ref endpoint) = config.endpoint_url {
            loader = loader.endpoint_url(endpoint);
        }

        let sdk_config = loader.load().await;

        // Verify credentials are available
        if sdk_config.credentials_provider().is_none() {
            return Err(EncryptionError::MasterKey(
                "no AWS credentials found in credential chain".into(),
            ));
        }

        Ok(sdk_config)
    }

    /// Validate that the KMS key exists and we have access.
    pub async fn validate(&self) -> Result<(), EncryptionError> {
        self.client
            .describe_key()
            .key_id(&self.key_id)
            .send()
            .await
            .map_err(|e| {
                EncryptionError::MasterKey(format!(
                    "KMS key validation failed for {}: {}",
                    self.key_id, e
                ))
            })?;

        debug_!(key_id = %self.key_id, "KMS key validated");
        Ok(())
    }
}

#[cfg(feature = "aws-kms")]
#[async_trait]
impl MasterKeyProvider for AwsKmsMasterKeyProvider {
    /// Encrypt data using KMS.
    ///
    /// Uses KMS Encrypt API to encrypt the plaintext directly.
    /// For small payloads (< 4KB), this is efficient.
    async fn encrypt(
        &self,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, [u8; NONCE_LENGTH]), EncryptionError> {
        // KMS Encrypt for small payloads (DEKs are 32 bytes)
        let response = self
            .client
            .encrypt()
            .key_id(&self.key_id)
            .plaintext(Blob::new(plaintext))
            .send()
            .await
            .map_err(|e| EncryptionError::Encrypt(format!("KMS encrypt failed: {}", e)))?;

        let ciphertext = response
            .ciphertext_blob()
            .ok_or_else(|| EncryptionError::Encrypt("KMS returned no ciphertext".into()))?
            .as_ref()
            .to_vec();

        // KMS doesn't use a nonce (it's managed internally), but our interface requires one.
        // We use a zero nonce as a marker for KMS-encrypted data.
        let nonce = [0u8; NONCE_LENGTH];

        debug_!(
            key_id = %self.key_id,
            ciphertext_len = ciphertext.len(),
            "encrypted data with KMS"
        );

        Ok((ciphertext, nonce))
    }

    /// Decrypt data using KMS.
    async fn decrypt(
        &self,
        ciphertext: &[u8],
        _nonce: &[u8; NONCE_LENGTH],
    ) -> Result<SecretBytes, EncryptionError> {
        // Note: nonce is ignored for KMS (it's embedded in the ciphertext)
        let response = self
            .client
            .decrypt()
            .key_id(&self.key_id)
            .ciphertext_blob(Blob::new(ciphertext))
            .send()
            .await
            .map_err(|e| EncryptionError::Decrypt(format!("KMS decrypt failed: {}", e)))?;

        let plaintext = response
            .plaintext()
            .ok_or_else(|| EncryptionError::Decrypt("KMS returned no plaintext".into()))?
            .as_ref()
            .to_vec();

        debug_!(key_id = %self.key_id, "decrypted data with KMS");

        Ok(SecretBox::new(Box::new(plaintext)))
    }
}

#[cfg(all(test, feature = "aws-kms"))]
mod tests {
    use super::*;

    // Integration tests require AWS credentials and a KMS key.
    // Run with: cargo test --features aws-kms -- --ignored

    #[tokio::test]
    #[ignore = "requires AWS credentials and KMS key"]
    async fn test_kms_roundtrip() {
        let key_id = std::env::var("TEST_KMS_KEY_ID").expect("TEST_KMS_KEY_ID not set");
        let config = AwsKmsConfig::new(key_id);
        let provider = AwsKmsMasterKeyProvider::new(config).await.unwrap();

        provider.validate().await.unwrap();

        let plaintext = b"test secret data";
        let (ciphertext, nonce) = provider.encrypt(plaintext).await.unwrap();

        assert_ne!(ciphertext, plaintext);

        let decrypted = provider.decrypt(&ciphertext, &nonce).await.unwrap();
        use secrecy::ExposeSecret;
        assert_eq!(decrypted.expose_secret(), plaintext);
    }
}
