//! Configuration loading for open-source airlock-core.
//!
//! This module provides YAML-based configuration for the open-source version.
//! Enterprise deployments can use database-driven configuration instead.

use airlock_providers::{CompatibleAdapter, ProviderConfig as ProviderCfg, ProviderRegistry};
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;

/// Configuration error type.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse config: {0}")]
    Parse(#[from] serde_yaml::Error),
    #[error("configuration error: {0}")]
    Config(String),
}

/// Root configuration structure.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AirlockConfig {
    /// Server configuration.
    #[serde(default)]
    pub server: ServerConfig,

    /// Provider configurations.
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,

    /// Routing configuration.
    #[serde(default)]
    pub routing: RoutingConfig,

    /// Logging configuration.
    #[serde(default)]
    pub logging: LoggingConfig,
}

/// Server configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    /// Host to bind to.
    #[serde(default = "default_host")]
    pub host: String,

    /// Port to listen on.
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    8080
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
        }
    }
}

impl ServerConfig {
    /// Get the socket address.
    pub fn socket_addr(&self) -> Result<SocketAddr, ConfigError> {
        let addr = format!("{}:{}", self.host, self.port);
        addr.parse()
            .map_err(|e| ConfigError::Config(format!("invalid address '{}': {}", addr, e)))
    }
}

/// Provider configuration from YAML.
#[derive(Debug, Clone, Deserialize)]
pub struct ProviderConfig {
    /// Base URL for the provider API.
    pub base_url: String,

    /// API key (supports ${ENV_VAR} syntax).
    #[serde(default)]
    pub api_key: Option<String>,

    /// Request timeout in milliseconds.
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,

    /// Maximum retry attempts.
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
}

fn default_timeout() -> u64 {
    30000
}

fn default_max_retries() -> u32 {
    3
}

/// Routing configuration.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RoutingConfig {
    /// Default provider name.
    #[serde(default)]
    pub default_provider: Option<String>,

    /// Model to provider mapping.
    #[serde(default)]
    pub models: HashMap<String, String>,
}

/// Logging configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct LoggingConfig {
    /// Log level.
    #[serde(default = "default_log_level")]
    pub level: String,

    /// Log format.
    #[serde(default = "default_log_format")]
    pub format: String,
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_log_format() -> String {
    "json".to_string()
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            format: default_log_format(),
        }
    }
}

impl AirlockConfig {
    /// Load configuration from a YAML file.
    pub fn from_file(path: &str) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path)?;
        Self::parse(&content)
    }

    /// Load configuration from a YAML string.
    pub fn parse(content: &str) -> Result<Self, ConfigError> {
        let mut config: AirlockConfig = serde_yaml::from_str(content)?;

        // Expand environment variables in api_key fields
        for (name, provider) in config.providers.iter_mut() {
            if let Some(ref key) = provider.api_key {
                provider.api_key = Some(
                    expand_env_var(key)
                        .map_err(|e| ConfigError::Config(format!("provider '{}': {}", name, e)))?,
                );
            }
        }

        Ok(config)
    }

    /// Build a ProviderRegistry from configuration.
    pub fn build_registry(&self) -> Result<ProviderRegistry, ConfigError> {
        let mut registry = ProviderRegistry::new();

        for (name, provider_cfg) in &self.providers {
            let cfg = ProviderCfg {
                name: name.clone(),
                base_url: provider_cfg.base_url.clone(),
                api_key: provider_cfg.api_key.clone(),
                timeout_ms: provider_cfg.timeout_ms,
                max_retries: provider_cfg.max_retries,
                ..Default::default()
            };

            let adapter = CompatibleAdapter::new(cfg);
            registry.register(adapter);
        }

        // Set default provider
        if let Some(ref default) = self.routing.default_provider {
            registry.set_default(default);
        }

        Ok(registry)
    }
}

/// Expand environment variables in a string.
///
/// Supports ${VAR_NAME} syntax.
///
/// # Returns
/// - `Ok(value)` if the env var exists or if `s` is not an env var reference
/// - `Err(ConfigError)` if the env var reference exists but the variable is not set
fn expand_env_var(s: &str) -> Result<String, ConfigError> {
    if s.starts_with("${") && s.ends_with('}') {
        let var_name = &s[2..s.len() - 1];
        std::env::var(var_name).map_err(|_| {
            ConfigError::Config(format!(
                "environment variable '{}' is not set (required by config)",
                var_name
            ))
        })
    } else {
        Ok(s.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = AirlockConfig::default();
        assert_eq!(config.server.host, "0.0.0.0");
        assert_eq!(config.server.port, 8080);
    }

    #[test]
    fn test_parse_config() {
        let yaml = r#"
server:
  host: "127.0.0.1"
  port: 9090

providers:
  openai:
    base_url: "https://api.openai.com/v1"
    api_key: "sk-test"
    timeout_ms: 60000

routing:
  default_provider: openai
"#;

        let config = AirlockConfig::parse(yaml).unwrap();
        assert_eq!(config.server.host, "127.0.0.1");
        assert_eq!(config.server.port, 9090);
        assert!(config.providers.contains_key("openai"));
        assert_eq!(config.routing.default_provider, Some("openai".to_string()));
    }

    #[test]
    fn test_expand_env_var() {
        std::env::set_var("TEST_API_KEY", "test-key-123");
        assert_eq!(expand_env_var("${TEST_API_KEY}").unwrap(), "test-key-123");
        assert_eq!(expand_env_var("plain-key").unwrap(), "plain-key");
        std::env::remove_var("TEST_API_KEY");
    }

    #[test]
    fn test_expand_env_var_missing() {
        let result = expand_env_var("${DEFINITELY_NOT_SET_VAR_12345}");
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("DEFINITELY_NOT_SET_VAR_12345"));
        assert!(err.contains("not set"));
    }

    #[test]
    fn test_provider_config_parsing() {
        let yaml = r#"
providers:
  test:
    base_url: "http://localhost:8000"
    timeout_ms: 5000
  openai:
    base_url: "https://api.openai.com/v1"
    api_key: "sk-test"

routing:
  default_provider: test
"#;

        let config = AirlockConfig::parse(yaml).unwrap();
        assert!(config.providers.contains_key("test"));
        assert!(config.providers.contains_key("openai"));

        let test_provider = &config.providers["test"];
        assert_eq!(test_provider.base_url, "http://localhost:8000");
        assert_eq!(test_provider.timeout_ms, 5000);
        assert!(test_provider.api_key.is_none());

        let openai_provider = &config.providers["openai"];
        assert_eq!(openai_provider.api_key, Some("sk-test".to_string()));
    }
}
