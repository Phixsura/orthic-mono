//! Sidecar configuration.

use figment::{
    providers::{Env, Format, Serialized, Toml},
    Figment,
};
use serde::{Deserialize, Serialize};

/// Sidecar configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SidecarConfig {
    /// Server configuration.
    pub server: ServerConfig,
    /// Encryption configuration.
    pub encryption: EncryptionConfig,
    /// Telemetry configuration.
    #[serde(default)]
    pub telemetry: TelemetryConfig,
}

/// Server configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Listen address (e.g., "unix:///var/run/sidecar.sock" or "0.0.0.0:50051").
    #[serde(default = "default_listen_addr")]
    pub listen_addr: String,
    /// Maximum concurrent requests.
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent: usize,
}

fn default_listen_addr() -> String {
    "unix:///var/run/decryption-sidecar.sock".to_string()
}

fn default_max_concurrent() -> usize {
    1000
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen_addr: default_listen_addr(),
            max_concurrent: default_max_concurrent(),
        }
    }
}

/// Encryption configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionConfig {
    /// Master key source: "env", "file", or "aws_kms".
    #[serde(default = "default_key_source")]
    pub key_source: String,
    /// Environment variable name for master key (if key_source = "env").
    #[serde(default = "default_key_env_var")]
    pub key_env_var: String,
    /// File path for master key (if key_source = "file").
    pub key_file_path: Option<String>,
    /// AWS KMS key ARN (if key_source = "aws_kms").
    pub kms_key_arn: Option<String>,
    /// DEK strategy: "single" or "per_org".
    #[serde(default = "default_dek_strategy")]
    pub dek_strategy: String,
}

fn default_key_source() -> String {
    "env".to_string()
}

fn default_key_env_var() -> String {
    "ENCRYPTION_KEY".to_string()
}

fn default_dek_strategy() -> String {
    "single".to_string()
}

impl Default for EncryptionConfig {
    fn default() -> Self {
        Self {
            key_source: default_key_source(),
            key_env_var: default_key_env_var(),
            key_file_path: None,
            kms_key_arn: None,
            dek_strategy: default_dek_strategy(),
        }
    }
}

/// Telemetry configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryConfig {
    /// Enable metrics endpoint.
    #[serde(default)]
    pub metrics_enabled: bool,
    /// Metrics endpoint address.
    #[serde(default = "default_metrics_addr")]
    pub metrics_addr: String,
    /// Log level.
    #[serde(default = "default_log_level")]
    pub log_level: String,
}

fn default_metrics_addr() -> String {
    "127.0.0.1:9091".to_string()
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            metrics_enabled: false,
            metrics_addr: default_metrics_addr(),
            log_level: default_log_level(),
        }
    }
}

impl SidecarConfig {
    /// Load configuration from file and environment.
    #[allow(clippy::result_large_err)]
    pub fn load() -> Result<Self, figment::Error> {
        Figment::new()
            .merge(Serialized::defaults(Self::default()))
            .merge(Toml::file("sidecar.toml").nested())
            .merge(Env::prefixed("SIDECAR_").split("_"))
            .extract()
    }

    /// Validate configuration at startup.
    pub fn validate(&self) -> Result<(), String> {
        let mut errors = Vec::new();

        if self.server.listen_addr.is_empty() {
            errors.push("server.listen_addr is required".into());
        }
        if self.server.max_concurrent == 0 {
            errors.push("server.max_concurrent must be greater than 0".into());
        }

        // Validate encryption key is available when using env source
        if self.encryption.key_source == "env" {
            if std::env::var(&self.encryption.key_env_var).is_err() {
                errors.push(format!(
                    "encryption.key_source is 'env' but {} is not set",
                    self.encryption.key_env_var
                ));
            }
        } else if self.encryption.key_source == "file" {
            if self.encryption.key_file_path.is_none() {
                errors.push(
                    "encryption.key_source is 'file' but key_file_path is not set".into(),
                );
            }
        } else if self.encryption.key_source == "aws_kms" {
            if self.encryption.kms_key_arn.is_none() {
                errors.push(
                    "encryption.key_source is 'aws_kms' but kms_key_arn is not set".into(),
                );
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}
