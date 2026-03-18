//! Configuration loading for orthic-console.
//!
//! # Configuration Priority (highest to lowest)
//!
//! 1. Environment variables (CONSOLE__*)
//! 2. Config file specified via --config or CONSOLE_CONFIG
//! 3. Compile-time embedded config (debug=development, release=release)

use figment::{
    providers::{Env, Format, Yaml},
    Figment,
};
use orthic_storage::EncryptionConfig;
use serde::Deserialize;

// Embed config at compile time based on build profile
#[cfg(debug_assertions)]
pub const EMBEDDED_CONFIG: &str = include_str!("../config/console.development.yaml");

#[cfg(not(debug_assertions))]
pub const EMBEDDED_CONFIG: &str = include_str!("../config/console.release.yaml");

/// Full console service configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_env")]
    pub env: String,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub database: DatabaseConfig,
    #[serde(default)]
    pub redis: RedisConfig,
    #[serde(default)]
    pub jwt: JwtConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
    #[serde(default)]
    pub cors: CorsConfig,
    #[serde(default)]
    pub worker: WorkerConfig,
    #[serde(default)]
    pub victoriametrics: VictoriaMetricsConfig,
    /// Encryption configuration for Provider API keys.
    #[serde(default)]
    pub encryption: EncryptionConfig,
    /// Standalone auth bridge (no orthic-user needed).
    #[serde(default)]
    pub standalone_auth: StandaloneAuthConfig,
    /// Playground proxy configuration.
    #[serde(default)]
    pub playground: PlaygroundConfig,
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
            redis: RedisConfig::default(),
            jwt: JwtConfig::default(),
            logging: LoggingConfig::default(),
            cors: CorsConfig::default(),
            worker: WorkerConfig::default(),
            victoriametrics: VictoriaMetricsConfig::default(),
            encryption: EncryptionConfig::default(),
            standalone_auth: StandaloneAuthConfig::default(),
            playground: PlaygroundConfig::default(),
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
    3200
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
    20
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

impl DatabaseConfig {
    /// Validate database configuration.
    pub fn validate(&self) -> Result<(), String> {
        if self.url.is_empty() {
            return Err("database.url is required".into());
        }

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

/// Redis configuration for cache invalidation.
///
/// Console uses Redis Pub/Sub to notify Gateway instances
/// when configuration changes (routes, providers, API keys).
///
/// **REQUIRED in production** - Redis is mandatory for Console → Gateway
/// cache invalidation to work properly.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RedisConfig {
    /// Redis connection URL.
    /// Required for cache invalidation to work.
    #[serde(default)]
    pub url: Option<String>,
}

impl RedisConfig {
    /// Validate Redis configuration.
    ///
    /// In production environments, Redis URL is required.
    /// In development, it's optional but logs a warning.
    pub fn validate(&self, env: &str) -> Result<(), String> {
        if let Some(ref url) = self.url {
            if !url.starts_with("redis://") && !url.starts_with("rediss://") {
                return Err("redis.url must start with redis:// or rediss://".into());
            }
        } else if env == "production" {
            return Err("redis.url is required in production for cache invalidation".into());
        }
        Ok(())
    }

    /// Check if Redis is configured.
    pub fn is_configured(&self) -> bool {
        self.url.is_some()
    }
}

/// JWT algorithm for token validation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JwtAlgorithm {
    /// HMAC-SHA256 (symmetric, simpler for single-instance).
    #[default]
    Hs256,
    /// RSA-SHA256 (asymmetric, better for multi-instance).
    Rs256,
}

/// JWT configuration for token validation.
///
/// Note: orthic-console only verifies tokens, it does not issue them.
/// Token issuance is handled by orthic-user.
#[derive(Clone, Deserialize)]
pub struct JwtConfig {
    /// Validation algorithm: hs256 or rs256.
    #[serde(default)]
    pub algorithm: JwtAlgorithm,
    /// Secret for HS256 (required for hs256 algorithm).
    /// Must match the secret used by orthic-user.
    #[serde(default)]
    pub secret: Option<String>,
    /// Public key path for RS256 (PEM format).
    /// Only public key is needed for verification.
    #[serde(default)]
    pub public_key_path: Option<String>,
    /// Token issuer (iss claim) - must match orthic-user issuer.
    #[serde(default = "default_jwt_issuer")]
    pub issuer: String,
    /// Token audience (aud claim).
    #[serde(default = "default_jwt_audience")]
    pub audience: Option<String>,
}

fn default_jwt_issuer() -> String {
    "orthic-user".into()
}

fn default_jwt_audience() -> Option<String> {
    Some("orthic".into())
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            algorithm: JwtAlgorithm::default(),
            secret: None,
            public_key_path: None,
            issuer: default_jwt_issuer(),
            audience: default_jwt_audience(),
        }
    }
}

impl std::fmt::Debug for JwtConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JwtConfig")
            .field("algorithm", &self.algorithm)
            .field("secret", &self.secret.as_ref().map(|_| "[REDACTED]"))
            .field("public_key_path", &self.public_key_path)
            .field("issuer", &self.issuer)
            .field("audience", &self.audience)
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
                if self.public_key_path.is_none() {
                    return Err("jwt.public_key_path is required for RS256 algorithm".into());
                }
            }
        }

        Ok(())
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

/// CORS configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct CorsConfig {
    /// Enable CORS.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Allowed origins.
    #[serde(default)]
    pub origins: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            origins: vec!["http://localhost:3000".into()],
        }
    }
}

/// Worker mode for synthetic traffic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkerMode {
    /// Automatically detect: use cronjob in K8s, embedded otherwise.
    #[default]
    Auto,
    /// Always use embedded worker (runs in console process).
    Embedded,
    /// Always use external worker (K8s CronJob or separate process).
    External,
    /// Disable synthetic traffic worker entirely.
    Disabled,
}

/// Worker configuration for background tasks.
#[derive(Debug, Clone, Deserialize)]
pub struct WorkerConfig {
    /// Worker mode: auto, embedded, external, or disabled.
    #[serde(default)]
    pub mode: WorkerMode,
    /// Interval in seconds for checking running configs (embedded mode).
    #[serde(default = "default_worker_interval")]
    pub interval_secs: u64,
}

fn default_worker_interval() -> u64 {
    5
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            mode: WorkerMode::Auto,
            interval_secs: default_worker_interval(),
        }
    }
}

impl WorkerConfig {
    /// Determine if embedded worker should run.
    /// In auto mode, runs embedded unless KUBERNETES_SERVICE_HOST is set.
    pub fn should_run_embedded(&self) -> bool {
        match self.mode {
            WorkerMode::Auto => !is_running_in_kubernetes(),
            WorkerMode::Embedded => true,
            WorkerMode::External | WorkerMode::Disabled => false,
        }
    }
}

/// VictoriaMetrics configuration for metrics queries.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct VictoriaMetricsConfig {
    /// VictoriaMetrics server URL (e.g., "http://victoriametrics:8428").
    /// If not set, metrics queries will return empty results.
    #[serde(default)]
    pub url: Option<String>,
}

impl VictoriaMetricsConfig {
    /// Get the VictoriaMetrics URL if configured.
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// Standalone auth bridge configuration.
///
/// When enabled, console serves `/api/iam` endpoints (login, refresh, user info)
/// so the dashboard works without orthic-user. For enterprise/POC deployments.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StandaloneAuthConfig {
    /// Enable standalone auth bridge.
    #[serde(default)]
    pub enabled: bool,
    /// Admin email for login.
    #[serde(default)]
    pub admin_email: Option<String>,
    /// Admin password for login.
    #[serde(default)]
    pub admin_password: Option<String>,
}

impl StandaloneAuthConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        if self.admin_email.as_ref().is_none_or(|e| e.is_empty()) {
            return Err("standalone_auth.admin_email is required when enabled".into());
        }
        if let Some(ref pw) = self.admin_password {
            if pw.len() < 8 {
                return Err("standalone_auth.admin_password must be at least 8 characters".into());
            }
        } else {
            return Err("standalone_auth.admin_password is required when enabled".into());
        }
        Ok(())
    }
}

/// Playground proxy configuration.
///
/// When configured, console can proxy chat requests to the gateway
/// on behalf of dashboard users, eliminating the need for manual API key entry.
#[derive(Debug, Clone, Deserialize)]
pub struct PlaygroundConfig {
    /// Gateway URL for proxying chat requests.
    #[serde(default = "default_gateway_url")]
    pub gateway_url: String,
}

fn default_gateway_url() -> String {
    "http://gateway:8080".into()
}

impl Default for PlaygroundConfig {
    fn default() -> Self {
        Self {
            gateway_url: default_gateway_url(),
        }
    }
}

/// Check if running inside Kubernetes by looking for service account.
pub fn is_running_in_kubernetes() -> bool {
    std::env::var("KUBERNETES_SERVICE_HOST").is_ok()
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
        let mut errors = Vec::new();

        if let Err(e) = self.server.validate() {
            errors.push(format!("server: {}", e));
        }

        if let Err(e) = self.database.validate() {
            errors.push(format!("database: {}", e));
        }

        if let Err(e) = self.redis.validate(&self.env) {
            errors.push(format!("redis: {}", e));
        }

        if let Err(e) = self.jwt.validate() {
            errors.push(format!("jwt: {}", e));
        }

        if let Err(e) = self.encryption.is_valid() {
            errors.push(format!("encryption: {}", e));
        }

        if let Err(e) = self.standalone_auth.validate() {
            errors.push(format!("standalone_auth: {}", e));
        }

        // Environment-specific validations
        if self.env == "production" {
            if !self.encryption.enabled {
                errors.push("encryption.enabled must be true in production".into());
            }

            // Reject known dev encryption key in production
            const DEV_KEY: &str = "bG9jYWxkZXZlbG9wbWVudG9ubHlrZXkxMjM0NTY3ODk=";
            if let Some(ref key) = self.encryption.master_key {
                if key == DEV_KEY {
                    errors.push(
                        "encryption.master_key is the default dev key - generate a new key for production".into(),
                    );
                }
            }
        }

        if self.env == "production" && self.jwt.algorithm == JwtAlgorithm::Hs256 {
            if let Some(ref secret) = self.jwt.secret {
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
                        errors.push(
                            "jwt: secret appears to be a default/weak value - change it for production".into()
                        );
                        break;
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

/// Configuration error type.
pub type ConfigError = Box<dyn std::error::Error + Send + Sync>;

/// Load configuration with the following priority:
///
/// 1. Environment variables (CONSOLE__*)
/// 2. Config file (if provided)
/// 3. Embedded compile-time config
pub fn load(config_path: Option<&str>) -> Result<Config, ConfigError> {
    let mut figment = Figment::new().merge(Yaml::string(EMBEDDED_CONFIG));

    if let Some(path) = config_path {
        figment = figment.merge(Yaml::file(path));
    }

    // Env vars: CONSOLE_<key> or CONSOLE_<section>__<key>
    figment = figment.merge(Env::prefixed("CONSOLE_").split("__"));

    // Also support DATABASE_URL for compatibility
    if let Ok(url) = std::env::var("DATABASE_URL") {
        figment = figment.merge(figment::providers::Serialized::defaults(
            serde_json::json!({ "database": { "url": url } }),
        ));
    }

    // Also support VICTORIAMETRICS_URL for compatibility
    if let Ok(url) = std::env::var("VICTORIAMETRICS_URL") {
        figment = figment.merge(figment::providers::Serialized::defaults(
            serde_json::json!({ "victoriametrics": { "url": url } }),
        ));
    }

    // Also support GATEWAY_URL for compatibility
    if let Ok(url) = std::env::var("GATEWAY_URL") {
        figment = figment.merge(figment::providers::Serialized::defaults(
            serde_json::json!({ "playground": { "gateway_url": url } }),
        ));
    }

    // Also support REDIS_URL for compatibility
    if let Ok(url) = std::env::var("REDIS_URL") {
        figment = figment.merge(figment::providers::Serialized::defaults(
            serde_json::json!({ "redis": { "url": url } }),
        ));
    }

    figment.extract().map_err(|e| e.into())
}

/// Load configuration from command line args or environment.
///
/// Checks for:
/// 1. `--config <path>` argument
/// 2. `CONSOLE_CONFIG` environment variable
/// 3. Falls back to embedded config
pub fn load_from_args() -> Result<Config, ConfigError> {
    let args: Vec<String> = std::env::args().collect();

    // Check for --config argument first
    let config_path = args
        .iter()
        .position(|arg| arg == "--config" || arg == "-c")
        .and_then(|i| args.get(i + 1))
        .cloned();

    // Fall back to CONSOLE_CONFIG env var
    let path = config_path.or_else(|| std::env::var("CONSOLE_CONFIG").ok());

    load(path.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert!(!config.env.is_empty());
        assert_eq!(config.server.port, 3200);
    }

    #[test]
    fn test_load_embedded() {
        let config = load(None).unwrap();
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
        jwt.public_key_path = None;
        assert!(jwt.validate().is_err());

        jwt.public_key_path = Some("/path/to/public.pem".into());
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
    fn test_server_validation() {
        let mut server = ServerConfig::default();
        assert!(server.validate().is_ok());

        server.port = 0;
        assert!(server.validate().is_err());

        server.port = 3200;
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
        config.jwt.secret = Some("development-only-secret-change-me-later".into());

        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("weak value"));
    }
}
