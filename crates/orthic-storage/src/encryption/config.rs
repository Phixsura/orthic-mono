//! Encryption configuration types.
//!
//! These types define how API key encryption is configured.

use serde::Deserialize;

/// DEK (Data Encryption Key) strategy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DekStrategy {
    /// Single DEK for entire instance (simple private deployment).
    #[default]
    Single,
    /// Per-organization DEK (SaaS multi-tenant).
    Organization,
}

/// Master key source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasterKeySource {
    /// Environment variable (simple, for dev/private deployment).
    #[default]
    Env,
    /// AWS KMS (recommended for production SaaS).
    AwsKms,
    /// GCP KMS.
    GcpKms,
    /// HashiCorp Vault.
    Vault,
}

/// Encryption configuration for Provider API keys.
#[derive(Debug, Clone, Deserialize)]
pub struct EncryptionConfig {
    /// Enable API key encryption.
    #[serde(default)]
    pub enabled: bool,
    /// DEK strategy: single (private) or organization (SaaS).
    #[serde(default)]
    pub dek_strategy: DekStrategy,
    /// Master key source.
    #[serde(default)]
    pub master_key_source: MasterKeySource,
    /// Environment variable name for master key (when source = env).
    #[serde(default = "default_master_key_env")]
    pub master_key_env: String,
    /// AWS KMS key ID, ARN, or alias (when source = aws_kms).
    /// Example: "alias/airlock-master-key" or "arn:aws:kms:us-east-1:..."
    #[serde(default)]
    pub aws_kms_key_id: Option<String>,
    /// AWS region for KMS (optional, uses default credential chain if not set).
    #[serde(default)]
    pub aws_region: Option<String>,
    /// Custom endpoint URL for AWS KMS (for LocalStack testing).
    #[serde(default)]
    pub aws_endpoint_url: Option<String>,
    /// GCP Cloud KMS key resource name (when source = gcp_kms).
    /// Format: "projects/{project}/locations/{location}/keyRings/{ring}/cryptoKeys/{key}"
    #[serde(default)]
    pub gcp_kms_key_name: Option<String>,
}

fn default_master_key_env() -> String {
    "ENCRYPTION_MASTER_KEY".into()
}

impl Default for EncryptionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            dek_strategy: DekStrategy::default(),
            master_key_source: MasterKeySource::default(),
            master_key_env: default_master_key_env(),
            aws_kms_key_id: None,
            aws_region: None,
            aws_endpoint_url: None,
            gcp_kms_key_name: None,
        }
    }
}

impl EncryptionConfig {
    /// Check if encryption is enabled and properly configured.
    pub fn is_valid(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }

        match self.master_key_source {
            MasterKeySource::Env => {
                // Env source just needs the env var name (checked at runtime)
                Ok(())
            }
            MasterKeySource::AwsKms => {
                if self.aws_kms_key_id.is_none() {
                    Err("aws_kms_key_id is required when master_key_source = aws_kms".into())
                } else {
                    Ok(())
                }
            }
            MasterKeySource::GcpKms => {
                if self.gcp_kms_key_name.is_none() {
                    Err("gcp_kms_key_name is required when master_key_source = gcp_kms".into())
                } else {
                    Ok(())
                }
            }
            MasterKeySource::Vault => {
                Err(format!("{:?} not yet implemented", self.master_key_source))
            }
        }
    }
}
