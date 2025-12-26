//! Configuration loading for orthic-user.
//!
//! # Configuration Priority (highest to lowest)
//!
//! 1. Environment variables (USER__*)
//! 2. Config file specified via --config or USER_CONFIG
//! 3. Compile-time embedded config (debug=development, release=release)

use figment::{
    providers::{Env, Format, Yaml},
    Figment,
};
use serde::Deserialize;

// Embed config at compile time based on build profile
#[cfg(debug_assertions)]
pub const EMBEDDED_CONFIG: &str = include_str!("../config/user.development.yaml");

#[cfg(not(debug_assertions))]
pub const EMBEDDED_CONFIG: &str = include_str!("../config/user.release.yaml");

/// Full user service configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_env")]
    pub env: String,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub database: DatabaseConfig,
    #[serde(default)]
    pub jwt: JwtConfig,
    #[serde(default)]
    pub session: SessionConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
}

fn default_env() -> String {
    if cfg!(debug_assertions) {
        "development".into()
    } else {
        "production".into()
    }
}

impl Default for Config {
    fn default() -> Self {
        serde_yaml::from_str(EMBEDDED_CONFIG).unwrap_or_else(|_| Self {
            env: default_env(),
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
            jwt: JwtConfig::default(),
            session: SessionConfig::default(),
            logging: LoggingConfig::default(),
        })
    }
}

/// Server configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_host() -> String {
    "0.0.0.0".into()
}

fn default_port() -> u16 {
    3000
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
    pub fn addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Database configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
    #[serde(default = "default_min_connections")]
    pub min_connections: u32,
}

fn default_max_connections() -> u32 {
    10
}

fn default_min_connections() -> u32 {
    2
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            max_connections: default_max_connections(),
            min_connections: default_min_connections(),
        }
    }
}

/// JWT algorithm for token signing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JwtAlgorithm {
    /// HMAC-SHA256 (symmetric, simpler for single-instance).
    #[default]
    Hs256,
    /// RSA-SHA256 (asymmetric, better for multi-instance).
    Rs256,
}

/// JWT configuration for user authentication.
#[derive(Debug, Clone, Deserialize)]
pub struct JwtConfig {
    /// Signing algorithm: hs256 or rs256.
    #[serde(default)]
    pub algorithm: JwtAlgorithm,
    /// Secret for HS256 (required for hs256 algorithm).
    /// Must be at least 32 bytes for security.
    #[serde(default)]
    pub secret: Option<String>,
    /// Private key path for RS256 (PEM format).
    #[serde(default)]
    pub private_key_path: Option<String>,
    /// Public key path for RS256 (PEM format).
    #[serde(default)]
    pub public_key_path: Option<String>,
    /// Token issuer (iss claim).
    #[serde(default = "default_jwt_issuer")]
    pub issuer: String,
    /// Token audience (aud claim).
    #[serde(default = "default_jwt_audience")]
    pub audience: Option<String>,
    /// Access token TTL in seconds.
    #[serde(default = "default_access_token_ttl")]
    pub access_token_ttl_secs: u64,
    /// Refresh token TTL in seconds.
    #[serde(default = "default_refresh_token_ttl")]
    pub refresh_token_ttl_secs: u64,
}

fn default_jwt_issuer() -> String {
    "orthic-user".into()
}

fn default_jwt_audience() -> Option<String> {
    Some("orthic".into())
}

fn default_access_token_ttl() -> u64 {
    3600 // 1 hour
}

fn default_refresh_token_ttl() -> u64 {
    604800 // 7 days
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            algorithm: JwtAlgorithm::default(),
            secret: None,
            private_key_path: None,
            public_key_path: None,
            issuer: default_jwt_issuer(),
            audience: default_jwt_audience(),
            access_token_ttl_secs: default_access_token_ttl(),
            refresh_token_ttl_secs: default_refresh_token_ttl(),
        }
    }
}

impl JwtConfig {
    /// Validate JWT configuration.
    pub fn validate(&self) -> Result<(), String> {
        match self.algorithm {
            JwtAlgorithm::Hs256 => {
                if self.secret.is_none() {
                    return Err("jwt.secret is required for HS256 algorithm".into());
                }
                if let Some(ref secret) = self.secret {
                    if secret.len() < 32 {
                        return Err("jwt.secret must be at least 32 bytes".into());
                    }
                }
            }
            JwtAlgorithm::Rs256 => {
                if self.private_key_path.is_none() {
                    return Err("jwt.private_key_path is required for RS256 algorithm".into());
                }
                if self.public_key_path.is_none() {
                    return Err("jwt.public_key_path is required for RS256 algorithm".into());
                }
            }
        }
        Ok(())
    }
}

/// Session configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionConfig {
    /// Maximum sessions per user.
    #[serde(default = "default_max_sessions")]
    pub max_sessions_per_user: usize,
    /// Session TTL in seconds.
    #[serde(default = "default_session_ttl")]
    pub ttl_secs: u64,
}

fn default_max_sessions() -> usize {
    10
}

fn default_session_ttl() -> u64 {
    2592000 // 30 days
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            max_sessions_per_user: default_max_sessions(),
            ttl_secs: default_session_ttl(),
        }
    }
}

/// Logging configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct LoggingConfig {
    #[serde(default = "default_log_level")]
    pub level: String,
}

fn default_log_level() -> String {
    if cfg!(debug_assertions) {
        "debug".into()
    } else {
        "info".into()
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
        }
    }
}

/// Configuration error type.
pub type ConfigError = Box<dyn std::error::Error + Send + Sync>;

/// Load configuration with the following priority:
///
/// 1. Environment variables (USER__*)
/// 2. Config file (if provided)
/// 3. Embedded compile-time config
pub fn load(config_path: Option<&str>) -> Result<Config, ConfigError> {
    let mut figment = Figment::new()
        .merge(Yaml::string(EMBEDDED_CONFIG));

    if let Some(path) = config_path {
        figment = figment.merge(Yaml::file(path));
    }

    // Env vars: USER_<key> or USER_<section>__<key>
    figment = figment.merge(Env::prefixed("USER_").split("__"));

    figment.extract().map_err(|e| e.into())
}

/// Load configuration from command line args or environment.
///
/// Checks for:
/// 1. `--config <path>` argument
/// 2. `USER_CONFIG` environment variable
/// 3. Falls back to embedded config
pub fn load_from_args() -> Result<Config, ConfigError> {
    let args: Vec<String> = std::env::args().collect();

    // Check for --config argument first
    let config_path = args
        .iter()
        .position(|arg| arg == "--config" || arg == "-c")
        .and_then(|i| args.get(i + 1))
        .cloned();

    // Fall back to USER_CONFIG env var
    let path = config_path.or_else(|| std::env::var("USER_CONFIG").ok());

    load(path.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert!(!config.env.is_empty());
    }

    #[test]
    fn test_jwt_validation_hs256() {
        let mut jwt = JwtConfig::default();
        jwt.algorithm = JwtAlgorithm::Hs256;
        jwt.secret = None;
        assert!(jwt.validate().is_err());

        jwt.secret = Some("short".into());
        assert!(jwt.validate().is_err());

        jwt.secret = Some("this-is-a-valid-secret-at-least-32-bytes".into());
        assert!(jwt.validate().is_ok());
    }

    #[test]
    fn test_jwt_validation_rs256() {
        let mut jwt = JwtConfig::default();
        jwt.algorithm = JwtAlgorithm::Rs256;
        jwt.private_key_path = None;
        jwt.public_key_path = None;
        assert!(jwt.validate().is_err());

        jwt.private_key_path = Some("/path/to/private.pem".into());
        assert!(jwt.validate().is_err());

        jwt.public_key_path = Some("/path/to/public.pem".into());
        assert!(jwt.validate().is_ok());
    }
}
