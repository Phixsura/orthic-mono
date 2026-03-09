//! Encryption configuration types.
//!
//! Provider API keys are encrypted using AES-256-GCM.
//! Similar to Portkey's Virtual Key approach:
//! - Master key stored in config file or separate key file
//! - DEK (Data Encryption Key) per organization for multi-tenant isolation
//! - Decryption only happens at request time

use serde::Deserialize;
use std::fmt;

/// DEK (Data Encryption Key) strategy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DekStrategy {
    /// Single DEK for entire instance (private deployment).
    #[default]
    Single,
    /// Per-organization DEK (SaaS multi-tenant).
    Organization,
}

/// Master key source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasterKeySource {
    /// Direct in config file (base64-encoded 32-byte key).
    /// Simplest for private deployment.
    #[default]
    Config,
    /// Read from file path (base64-encoded key).
    /// Recommended for K8s with Secret mount.
    File,
}

/// Encryption configuration for Provider API keys.
///
/// Uses AES-256-GCM encryption with:
/// - Master key from config or file
/// - Optional DEK per organization for multi-tenant isolation
#[derive(Clone, Deserialize, Default)]
pub struct EncryptionConfig {
    /// Enable API key encryption.
    #[serde(default)]
    pub enabled: bool,
    /// DEK strategy: single (private) or organization (SaaS).
    #[serde(default)]
    pub dek_strategy: DekStrategy,
    /// Master key source: config or file.
    #[serde(default)]
    pub master_key_source: MasterKeySource,
    /// Master key value (base64-encoded 32-byte key).
    /// Used when master_key_source = config.
    /// Generate with: openssl rand -base64 32
    #[serde(default)]
    pub master_key: Option<String>,
    /// File path containing master key (base64-encoded).
    /// Used when master_key_source = file.
    #[serde(default)]
    pub master_key_file: Option<String>,
}

impl fmt::Debug for EncryptionConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncryptionConfig")
            .field("enabled", &self.enabled)
            .field("dek_strategy", &self.dek_strategy)
            .field("master_key_source", &self.master_key_source)
            .field(
                "master_key",
                &self.master_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("master_key_file", &self.master_key_file)
            .finish()
    }
}

impl EncryptionConfig {
    /// Check if encryption is enabled and properly configured.
    pub fn is_valid(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }

        match self.master_key_source {
            MasterKeySource::Config => {
                if self.master_key.is_none() {
                    Err("master_key is required when master_key_source = config".into())
                } else {
                    Ok(())
                }
            }
            MasterKeySource::File => {
                if self.master_key_file.is_none() {
                    Err("master_key_file is required when master_key_source = file".into())
                } else {
                    Ok(())
                }
            }
        }
    }
}
