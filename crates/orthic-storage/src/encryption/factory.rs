//! Factory for creating MasterKeyProvider based on configuration.

use super::{
    EncryptionConfig, EncryptionError, EnvMasterKeyProvider, MasterKeyProvider, MasterKeySource,
};
use orthic_telemetry::info_;
use std::sync::Arc;

/// Create a MasterKeyProvider based on configuration.
///
/// Supports two sources:
/// - `config`: Direct base64-encoded key in config file
/// - `file`: Read key from file path (recommended for K8s)
pub async fn create_master_key_provider(
    config: &EncryptionConfig,
) -> Result<Arc<dyn MasterKeyProvider>, EncryptionError> {
    // Validate configuration first
    config.is_valid().map_err(EncryptionError::MasterKey)?;

    match config.master_key_source {
        MasterKeySource::Config => {
            info_!("creating MasterKeyProvider from config");
            let key = config
                .master_key
                .as_ref()
                .ok_or_else(|| EncryptionError::MasterKey("master_key not configured".into()))?;
            let provider = EnvMasterKeyProvider::from_base64(key)?;
            Ok(Arc::new(provider))
        }

        MasterKeySource::File => {
            let path = config.master_key_file.as_ref().ok_or_else(|| {
                EncryptionError::MasterKey("master_key_file not configured".into())
            })?;
            info_!(path = %path, "creating MasterKeyProvider from file");
            let provider = EnvMasterKeyProvider::from_file(path)?;
            Ok(Arc::new(provider))
        }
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
    Ok(super::EncryptionService::new(
        pool,
        master_key,
        config.dek_strategy,
    ))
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
    async fn test_config_source_missing_key() {
        let config = EncryptionConfig {
            enabled: true,
            master_key_source: MasterKeySource::Config,
            master_key: None,
            ..Default::default()
        };

        let result = config.is_valid();
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_file_source_missing_path() {
        let config = EncryptionConfig {
            enabled: true,
            master_key_source: MasterKeySource::File,
            master_key_file: None,
            ..Default::default()
        };

        let result = config.is_valid();
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_config_source_valid() {
        use base64::{engine::general_purpose::STANDARD, Engine};

        // Generate a valid 32-byte key
        let key = [42u8; 32];
        let encoded = STANDARD.encode(key);

        let config = EncryptionConfig {
            enabled: true,
            master_key_source: MasterKeySource::Config,
            master_key: Some(encoded),
            ..Default::default()
        };

        assert!(config.is_valid().is_ok());
        let result = create_master_key_provider(&config).await;
        assert!(result.is_ok());
    }
}
