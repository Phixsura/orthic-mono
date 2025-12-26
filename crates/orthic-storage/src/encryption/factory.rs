//! Factory for creating MasterKeyProvider based on configuration.

use super::{EnvMasterKeyProvider, EncryptionError, MasterKeyProvider};
use orthic_config::{EncryptionConfig, MasterKeySource};
use orthic_telemetry::info_;
use std::sync::Arc;

/// Create a MasterKeyProvider based on configuration.
///
/// # Arguments
/// * `config` - Encryption configuration
///
/// # Returns
/// `Arc<dyn MasterKeyProvider>` or error if configuration is invalid
pub async fn create_master_key_provider(
    config: &EncryptionConfig,
) -> Result<Arc<dyn MasterKeyProvider>, EncryptionError> {
    // Validate configuration first
    config.is_valid().map_err(EncryptionError::MasterKey)?;

    match config.master_key_source {
        MasterKeySource::Env => {
            info_!(
                env_var = %config.master_key_env,
                "creating EnvMasterKeyProvider"
            );
            let provider = EnvMasterKeyProvider::from_env(&config.master_key_env)?;
            Ok(Arc::new(provider))
        }

        #[cfg(feature = "aws-kms")]
        MasterKeySource::AwsKms => {
            use super::{AwsKmsConfig, AwsKmsMasterKeyProvider};

            let key_id = config
                .aws_kms_key_id
                .as_ref()
                .ok_or_else(|| EncryptionError::MasterKey("aws_kms_key_id not configured".into()))?;

            info_!(
                key_id = %key_id,
                region = ?config.aws_region,
                "creating AwsKmsMasterKeyProvider"
            );

            let mut kms_config = AwsKmsConfig::new(key_id);

            if let Some(ref region) = config.aws_region {
                kms_config = kms_config.with_region(region);
            }

            if let Some(ref endpoint) = config.aws_endpoint_url {
                kms_config = kms_config.with_endpoint(endpoint);
            }

            let provider = AwsKmsMasterKeyProvider::new(kms_config).await?;

            // Validate the KMS key is accessible
            provider.validate().await?;

            Ok(Arc::new(provider))
        }

        #[cfg(not(feature = "aws-kms"))]
        MasterKeySource::AwsKms => Err(EncryptionError::MasterKey(
            "AWS KMS support not enabled. Rebuild with --features aws-kms".into(),
        )),

        #[cfg(feature = "gcp-kms")]
        MasterKeySource::GcpKms => {
            use super::{GcpKmsConfig, GcpKmsMasterKeyProvider};

            let key_name = config
                .gcp_kms_key_name
                .as_ref()
                .ok_or_else(|| EncryptionError::MasterKey("gcp_kms_key_name not configured".into()))?;

            info_!(
                key_name = %key_name,
                "creating GcpKmsMasterKeyProvider"
            );

            let kms_config = GcpKmsConfig::new(key_name);
            let provider = GcpKmsMasterKeyProvider::new(kms_config).await?;

            // Validate the KMS key is accessible
            provider.validate().await?;

            Ok(Arc::new(provider))
        }

        #[cfg(not(feature = "gcp-kms"))]
        MasterKeySource::GcpKms => Err(EncryptionError::MasterKey(
            "GCP KMS support not enabled. Rebuild with --features gcp-kms".into(),
        )),

        MasterKeySource::Vault => Err(EncryptionError::MasterKey(
            "HashiCorp Vault not yet implemented".into(),
        )),
    }
}

/// Create EncryptionService from configuration.
///
/// Convenience function that creates both MasterKeyProvider and EncryptionService.
pub async fn create_encryption_service(
    config: &EncryptionConfig,
    pool: sqlx::PgPool,
) -> Result<super::EncryptionService, EncryptionError> {
    let master_key = create_master_key_provider(config).await?;
    Ok(super::EncryptionService::new(pool, master_key, config.dek_strategy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_disabled_config() {
        let config = EncryptionConfig::default();
        assert!(!config.enabled);
        // Disabled config should pass validation
        assert!(config.is_valid().is_ok());
    }

    #[tokio::test]
    async fn test_env_provider_missing_var() {
        let config = EncryptionConfig {
            enabled: true,
            master_key_source: MasterKeySource::Env,
            master_key_env: "NONEXISTENT_VAR_12345".into(),
            ..Default::default()
        };

        let result = create_master_key_provider(&config).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_aws_kms_missing_key_id() {
        let config = EncryptionConfig {
            enabled: true,
            master_key_source: MasterKeySource::AwsKms,
            aws_kms_key_id: None,
            ..Default::default()
        };

        let result = config.is_valid();
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_gcp_kms_missing_key_name() {
        let config = EncryptionConfig {
            enabled: true,
            master_key_source: MasterKeySource::GcpKms,
            gcp_kms_key_name: None,
            ..Default::default()
        };

        let result = config.is_valid();
        assert!(result.is_err());
    }
}
