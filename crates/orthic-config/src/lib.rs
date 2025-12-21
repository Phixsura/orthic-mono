//! Configuration loading with compile-time defaults.
//!
//! # Configuration Priority (highest to lowest)
//!
//! 1. Environment variables (AIRLOCK__*)
//! 2. Config file specified via --config or AIRLOCK_CONFIG
//! 3. Compile-time embedded config (debug=development, release=release)

use figment::{
    providers::{Env, Format, Toml},
    Figment,
};
use serde::Deserialize;

// Embed config at compile time based on build profile
#[cfg(debug_assertions)]
pub const EMBEDDED_CONFIG: &str = include_str!("../../../config/airlock.development.toml");

#[cfg(not(debug_assertions))]
pub const EMBEDDED_CONFIG: &str = include_str!("../../../config/airlock.release.toml");

/// Gateway mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Simple mode: env-configured providers, no database.
    #[default]
    Simple,
    /// Enterprise mode: full auth/quota/billing with database.
    Enterprise,
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mode::Simple => write!(f, "simple"),
            Mode::Enterprise => write!(f, "enterprise"),
        }
    }
}

/// Full Airlock configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_env")]
    pub env: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub database: DatabaseConfig,
    #[serde(default)]
    pub redis: RedisConfig,
    #[serde(default)]
    pub quota: QuotaConfig,
    #[serde(default)]
    pub logging: LoggingConfig,
    #[serde(default)]
    pub audit: AuditConfig,
}

impl Config {
    /// Returns the gateway mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Returns true if running in enterprise mode.
    pub fn is_enterprise(&self) -> bool {
        self.mode == Mode::Enterprise
    }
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
        // Parse embedded config as default
        toml::from_str(EMBEDDED_CONFIG).unwrap_or_else(|_| Self {
            env: default_env(),
            mode: Mode::default(),
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
            redis: RedisConfig::default(),
            quota: QuotaConfig::default(),
            logging: LoggingConfig::default(),
            audit: AuditConfig::default(),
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
    50
}

fn default_min_connections() -> u32 {
    5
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

/// Redis configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct RedisConfig {
    #[serde(default = "default_redis_url")]
    pub url: String,
}

fn default_redis_url() -> String {
    "redis://localhost:6379".into()
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            url: default_redis_url(),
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

/// Audit write mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditWriteMode {
    /// Best effort - non-blocking, may drop events if buffer full.
    #[default]
    BestEffort,
    /// Guaranteed - blocks until event is persisted.
    Guaranteed,
}

/// Audit output target.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutput {
    /// Log to stdout (default).
    #[default]
    Stdout,
    /// Log to file.
    File,
    /// Log to database.
    Database,
}

/// Audit configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct AuditConfig {
    /// Enable audit logging.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Write mode: best_effort or guaranteed.
    #[serde(default)]
    pub write_mode: AuditWriteMode,
    /// Output target: stdout, file, or database.
    #[serde(default)]
    pub output: AuditOutput,
    /// File path for file output.
    #[serde(default)]
    pub file_path: Option<String>,
    /// Buffer size for async writes.
    #[serde(default = "default_buffer_size")]
    pub buffer_size: usize,
    /// Flush interval in milliseconds.
    #[serde(default = "default_flush_interval")]
    pub flush_interval_ms: u64,
}

fn default_true() -> bool {
    true
}

fn default_buffer_size() -> usize {
    1000
}

fn default_flush_interval() -> u64 {
    1000
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            write_mode: AuditWriteMode::default(),
            output: AuditOutput::default(),
            file_path: None,
            buffer_size: default_buffer_size(),
            flush_interval_ms: default_flush_interval(),
        }
    }
}

/// Rate limiting algorithm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RateLimitAlgorithm {
    /// Fixed window counter (simple, default).
    #[default]
    FixedWindow,
    /// Token bucket (smooth, supports burst).
    TokenBucket,
}

/// Token bucket configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct TokenBucketConfig {
    /// Burst multiplier (capacity = rpm / burst_divisor).
    /// Lower = more burst allowed. Default: 6 (allows ~10 sec burst).
    #[serde(default = "default_burst_divisor")]
    pub burst_divisor: f64,
}

fn default_burst_divisor() -> f64 {
    6.0
}

impl Default for TokenBucketConfig {
    fn default() -> Self {
        Self {
            burst_divisor: default_burst_divisor(),
        }
    }
}

/// Quota and rate limiting configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct QuotaConfig {
    /// Rate limiting algorithm.
    #[serde(default)]
    pub algorithm: RateLimitAlgorithm,
    /// Token bucket specific settings.
    #[serde(default)]
    pub token_bucket: TokenBucketConfig,
}

/// Configuration error type.
pub type ConfigError = Box<dyn std::error::Error + Send + Sync>;

/// Load configuration with the following priority:
///
/// 1. Environment variables ({prefix}__*)
/// 2. Config file (if provided)
/// 3. Embedded compile-time config
///
/// # Arguments
/// * `config_path` - Optional path to external config file
/// * `env_prefix` - Environment variable prefix (e.g., "AIRLOCK")
pub fn load(config_path: impl Into<Option<&'static str>>, env_prefix: &str) -> Result<Config, ConfigError> {
    let path = config_path.into();

    let mut figment = Figment::new()
        // Start with embedded config
        .merge(Toml::string(EMBEDDED_CONFIG));

    // Merge external config file if provided
    if let Some(p) = path {
        figment = figment.merge(Toml::file(p));
    }

    // Environment variables have highest priority
    // Format: {PREFIX}_<key> or {PREFIX}_<section>__<key>
    let prefix = format!("{}_", env_prefix);
    figment = figment.merge(Env::prefixed(&prefix).split("__"));

    figment.extract().map_err(|e| e.into())
}

/// Load configuration from command line args or environment.
///
/// Checks for:
/// 1. --config <path> argument
/// 2. AIRLOCK_CONFIG environment variable
/// 3. Falls back to embedded config
pub fn load_from_args() -> Result<Config, ConfigError> {
    let args: Vec<String> = std::env::args().collect();

    // Check for --config argument first
    let config_path = args
        .iter()
        .position(|arg| arg == "--config" || arg == "-c")
        .and_then(|i| args.get(i + 1))
        .cloned();

    // Fall back to AIRLOCK_CONFIG env var
    let path = config_path.or_else(|| std::env::var("AIRLOCK_CONFIG").ok());

    load_with_path(path.as_deref())
}

/// Load configuration with optional file path (used by load_from_args).
fn load_with_path(config_path: Option<&str>) -> Result<Config, ConfigError> {
    let mut figment = Figment::new()
        .merge(Toml::string(EMBEDDED_CONFIG));

    if let Some(path) = config_path {
        figment = figment.merge(Toml::file(path));
    }

    // Env vars: AIRLOCK_<key> or AIRLOCK_<section>__<key>
    figment = figment.merge(Env::prefixed("AIRLOCK_").split("__"));

    figment.extract().map_err(|e| e.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_config() {
        assert!(!EMBEDDED_CONFIG.is_empty());
    }

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert!(!config.env.is_empty());
    }

    #[test]
    fn test_load_embedded() {
        let config = load(None, "AIRLOCK").unwrap();
        assert!(!config.env.is_empty());
    }

    #[test]
    fn test_load_from_args() {
        let config = load_from_args().unwrap();
        assert!(!config.env.is_empty());
    }

    #[test]
    fn test_env_override() {
        // Set env var before loading
        std::env::set_var("AIRLOCK_SERVER__PORT", "9999");
        let config = load_from_args().unwrap();
        std::env::remove_var("AIRLOCK_SERVER__PORT");
        assert_eq!(config.server.port, 9999);
    }
}
