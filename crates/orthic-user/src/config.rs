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
    /// Optional gRPC port (defaults to 50051 if not specified)
    #[serde(default)]
    pub grpc_port: Option<u16>,
}

fn default_host() -> String {
    "0.0.0.0".into()
}

fn default_port() -> u16 {
    3100
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
            grpc_port: None,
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
#[derive(Clone, Deserialize)]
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

impl std::fmt::Debug for JwtConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JwtConfig")
            .field("algorithm", &self.algorithm)
            .field("secret", &self.secret.as_ref().map(|_| "[REDACTED]"))
            .field("private_key_path", &self.private_key_path)
            .field("public_key_path", &self.public_key_path)
            .field("issuer", &self.issuer)
            .field("audience", &self.audience)
            .field("access_token_ttl_secs", &self.access_token_ttl_secs)
            .field("refresh_token_ttl_secs", &self.refresh_token_ttl_secs)
            .finish()
    }
}

impl JwtConfig {
    /// Minimum length for HS256 JWT secrets (256 bits).
    const MIN_SECRET_LENGTH: usize = 32;

    /// Validate JWT configuration.
    pub fn validate(&self) -> Result<(), String> {
        match self.algorithm {
            JwtAlgorithm::Hs256 => {
                if self.secret.is_none() {
                    return Err("jwt.secret is required for HS256 algorithm".into());
                }
                if let Some(ref secret) = self.secret {
                    if secret.len() < Self::MIN_SECRET_LENGTH {
                        return Err(format!(
                            "jwt.secret must be at least {} bytes",
                            Self::MIN_SECRET_LENGTH,
                        ));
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

        // Validate token TTLs
        if self.access_token_ttl_secs == 0 {
            return Err("jwt.access_token_ttl_secs must be greater than 0".into());
        }
        if self.refresh_token_ttl_secs == 0 {
            return Err("jwt.refresh_token_ttl_secs must be greater than 0".into());
        }
        if self.access_token_ttl_secs >= self.refresh_token_ttl_secs {
            return Err(
                "jwt.access_token_ttl_secs must be less than refresh_token_ttl_secs".into(),
            );
        }

        Ok(())
    }
}

impl DatabaseConfig {
    /// Validate database configuration.
    pub fn validate(&self) -> Result<(), String> {
        if self.url.is_empty() {
            return Err("database.url is required".into());
        }

        // Basic URL format validation
        if !self.url.starts_with("postgres://") && !self.url.starts_with("postgresql://") {
            return Err("database.url must start with postgres:// or postgresql://".into());
        }

        if self.max_connections == 0 {
            return Err("database.max_connections must be greater than 0".into());
        }

        if self.min_connections > self.max_connections {
            return Err("database.min_connections cannot exceed max_connections".into());
        }

        Ok(())
    }
}

impl SessionConfig {
    /// Validate session configuration.
    pub fn validate(&self) -> Result<(), String> {
        if self.max_sessions_per_user == 0 {
            return Err("session.max_sessions_per_user must be greater than 0".into());
        }

        if self.ttl_secs == 0 {
            return Err("session.ttl_secs must be greater than 0".into());
        }

        // Session TTL should be at least as long as refresh token TTL for consistency
        // (This is a soft recommendation, not enforced here)

        Ok(())
    }
}

impl ServerConfig {
    /// Validate server configuration.
    pub fn validate(&self) -> Result<(), String> {
        if self.port == 0 {
            return Err("server.port must be greater than 0".into());
        }

        if self.host.is_empty() {
            return Err("server.host is required".into());
        }

        Ok(())
    }
}

impl Config {
    /// Validate all configuration sections.
    ///
    /// This should be called at startup to catch configuration errors early.
    pub fn validate(&self) -> Result<(), String> {
        // Collect all validation errors
        let mut errors = Vec::new();

        if let Err(e) = self.server.validate() {
            errors.push(format!("server: {}", e));
        }

        if let Err(e) = self.database.validate() {
            errors.push(format!("database: {}", e));
        }

        if let Err(e) = self.jwt.validate() {
            errors.push(format!("jwt: {}", e));
        }

        if let Err(e) = self.session.validate() {
            errors.push(format!("session: {}", e));
        }

        // Environment-specific validations
        if self.env == "production" {
            // Production-specific checks
            if self.jwt.algorithm == JwtAlgorithm::Hs256 {
                if let Some(ref secret) = self.jwt.secret {
                    // Check for weak/default secrets in production
                    let weak_secrets = [
                        "changeme",
                        "change-me",
                        "secret",
                        "password",
                        "your-secret-here",
                        "your-jwt-secret",
                        "development",
                        "dev-secret",
                        "dev-only",
                        "localdevelopment",
                    ];
                    let secret_lower = secret.to_lowercase();
                    for weak in &weak_secrets {
                        if secret_lower.contains(weak) {
                            errors.push("jwt: secret appears to be a default/weak value - change it for production".into());
                            break;
                        }
                    }
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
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
    let mut figment = Figment::new().merge(Yaml::string(EMBEDDED_CONFIG));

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
    #[allow(clippy::field_reassign_with_default)]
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
    #[allow(clippy::field_reassign_with_default)]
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

    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn test_jwt_validation_ttl() {
        let mut jwt = JwtConfig::default();
        jwt.algorithm = JwtAlgorithm::Hs256;
        jwt.secret = Some("this-is-a-valid-secret-at-least-32-bytes".into());

        // access_token_ttl must be less than refresh_token_ttl
        jwt.access_token_ttl_secs = 7200;
        jwt.refresh_token_ttl_secs = 3600;
        assert!(jwt.validate().is_err());

        jwt.access_token_ttl_secs = 3600;
        jwt.refresh_token_ttl_secs = 7200;
        assert!(jwt.validate().is_ok());
    }

    #[test]
    fn test_database_validation() {
        let mut db = DatabaseConfig::default();
        assert!(db.validate().is_err()); // empty url

        db.url = "invalid-url".into();
        assert!(db.validate().is_err()); // invalid format

        db.url = "postgres://localhost:5432/test".into();
        assert!(db.validate().is_ok());

        db.max_connections = 0;
        assert!(db.validate().is_err());

        db.max_connections = 10;
        db.min_connections = 20;
        assert!(db.validate().is_err()); // min > max
    }

    #[test]
    fn test_session_validation() {
        let mut session = SessionConfig::default();
        assert!(session.validate().is_ok());

        session.max_sessions_per_user = 0;
        assert!(session.validate().is_err());

        session.max_sessions_per_user = 10;
        session.ttl_secs = 0;
        assert!(session.validate().is_err());
    }

    #[test]
    fn test_server_validation() {
        let mut server = ServerConfig::default();
        assert!(server.validate().is_ok());

        server.port = 0;
        assert!(server.validate().is_err());

        server.port = 3100;
        server.host = "".into();
        assert!(server.validate().is_err());
    }

    #[test]
    fn test_full_config_validation() {
        let mut config = Config::default();
        config.database.url = "postgres://localhost:5432/test".into();
        config.jwt.secret = Some("this-is-a-valid-secret-at-least-32-bytes".into());

        assert!(config.validate().is_ok());
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn test_production_weak_secret_detection() {
        let mut config = Config::default();
        config.env = "production".into();
        config.database.url = "postgres://localhost:5432/test".into();
        config.jwt.secret = Some("changeme-this-is-still-32-bytes-long!".into());

        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("weak value"));
    }
}
