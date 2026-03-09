//! Configuration loading with compile-time defaults.
//!
//! # Configuration Priority (highest to lowest)
//!
//! 1. Environment variables (ORTHIC__*)
//! 2. Config file specified via --config or ORTHIC_CONFIG
//! 3. Compile-time embedded config (debug=development, release=release)

use figment::{
    providers::{Env, Format, Yaml},
    Figment,
};
use serde::Deserialize;

// Re-export encryption config from orthic-storage
pub use orthic_storage::encryption::{DekStrategy, EncryptionConfig, MasterKeySource};

// Re-export region config from orthic-common
pub use orthic_common::RegionConfig;

// Embed config at compile time based on build profile
#[cfg(debug_assertions)]
pub const EMBEDDED_CONFIG: &str = include_str!("../../../config/orthic.development.yaml");

#[cfg(not(debug_assertions))]
pub const EMBEDDED_CONFIG: &str = include_str!("../../../config/orthic.release.yaml");

/// Full Orthic Gateway configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_env")]
    pub env: String,
    /// Region configuration (currency, timezone, etc.).
    #[serde(default)]
    pub region: RegionConfig,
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
    #[serde(default)]
    pub signature: SignatureConfig,
    #[serde(default)]
    pub encryption: EncryptionConfig,
    #[serde(default)]
    pub metrics: MetricsConfig,
    #[serde(default)]
    pub tracing: TracingConfig,
    #[serde(default)]
    pub http_client: HttpClientConfig,
    #[serde(default)]
    pub filter: FilterConfig,
    /// Decryption Sidecar configuration.
    #[serde(default)]
    pub sidecar: SidecarConfigYaml,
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
        serde_yaml::from_str(EMBEDDED_CONFIG).unwrap_or_else(|_| Self {
            env: default_env(),
            region: RegionConfig::default(),
            server: ServerConfig::default(),
            database: DatabaseConfig::default(),
            redis: RedisConfig::default(),
            quota: QuotaConfig::default(),
            logging: LoggingConfig::default(),
            audit: AuditConfig::default(),
            signature: SignatureConfig::default(),
            encryption: EncryptionConfig::default(),
            metrics: MetricsConfig::default(),
            tracing: TracingConfig::default(),
            http_client: HttpClientConfig::default(),
            filter: FilterConfig::default(),
            sidecar: SidecarConfigYaml::default(),
        })
    }
}

/// Decryption Sidecar configuration (YAML representation).
///
/// Configuration can be set via:
/// - YAML config file
/// - Environment variables (ORTHIC_SIDECAR__* or direct SIDECAR_*)
///   - SIDECAR_ENABLED / ORTHIC_SIDECAR__ENABLED
///   - SIDECAR_ADDRESS / ORTHIC_SIDECAR__ADDRESS
#[derive(Debug, Clone, Deserialize)]
pub struct SidecarConfigYaml {
    /// Enable Sidecar for key decryption.
    #[serde(default = "default_sidecar_enabled")]
    pub enabled: bool,
    /// Sidecar address (e.g., "unix:///var/run/decryption-sidecar.sock" or "http://127.0.0.1:50051").
    #[serde(default = "default_sidecar_address")]
    pub address: String,
    /// Connection timeout in milliseconds.
    #[serde(default = "default_sidecar_connect_timeout")]
    pub connect_timeout_ms: u64,
    /// Request timeout in milliseconds.
    #[serde(default = "default_sidecar_request_timeout")]
    pub request_timeout_ms: u64,
    /// Enable health checks.
    #[serde(default = "default_sidecar_health_check")]
    pub health_check_enabled: bool,
    /// Health check interval in seconds (when healthy).
    #[serde(default = "default_sidecar_health_interval")]
    pub health_check_interval_secs: u64,
    /// Reconnect interval in seconds (when unhealthy).
    #[serde(default = "default_sidecar_reconnect_interval")]
    pub reconnect_interval_secs: u64,
    /// Maximum consecutive failures before marking unhealthy.
    #[serde(default = "default_sidecar_max_failures")]
    pub max_failures: u32,
}

fn default_sidecar_enabled() -> bool {
    std::env::var("ORTHIC_SIDECAR__ENABLED")
        .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
        .unwrap_or(false)
}

fn default_sidecar_address() -> String {
    std::env::var("ORTHIC_SIDECAR__ADDRESS")
        .unwrap_or_else(|_| "unix:///var/run/decryption-sidecar.sock".to_string())
}

fn default_sidecar_connect_timeout() -> u64 {
    5000 // 5s — fast-fail if sidecar is not reachable
}

fn default_sidecar_request_timeout() -> u64 {
    10000 // 10s — single AES-GCM decrypt should be sub-millisecond
}

fn default_sidecar_health_check() -> bool {
    true
}

fn default_sidecar_health_interval() -> u64 {
    30 // 30 seconds
}

fn default_sidecar_reconnect_interval() -> u64 {
    5 // 5 seconds - more aggressive retry when unhealthy
}

fn default_sidecar_max_failures() -> u32 {
    3 // Mark unhealthy after 3 consecutive failures
}

impl Default for SidecarConfigYaml {
    fn default() -> Self {
        Self {
            enabled: default_sidecar_enabled(),
            address: default_sidecar_address(),
            connect_timeout_ms: default_sidecar_connect_timeout(),
            request_timeout_ms: default_sidecar_request_timeout(),
            health_check_enabled: default_sidecar_health_check(),
            health_check_interval_secs: default_sidecar_health_interval(),
            reconnect_interval_secs: default_sidecar_reconnect_interval(),
            max_failures: default_sidecar_max_failures(),
        }
    }
}

impl SidecarConfigYaml {
    /// Convert to SidecarConfig for use with SidecarClient.
    pub fn to_sidecar_config(&self) -> crate::sidecar::SidecarConfig {
        crate::sidecar::SidecarConfig {
            address: self.address.clone(),
            connect_timeout: std::time::Duration::from_millis(self.connect_timeout_ms),
            request_timeout: std::time::Duration::from_millis(self.request_timeout_ms),
            health_check_enabled: self.health_check_enabled,
            health_check_interval: std::time::Duration::from_secs(self.health_check_interval_secs),
            reconnect_interval: std::time::Duration::from_secs(self.reconnect_interval_secs),
            max_failures: self.max_failures,
        }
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

/// Request signature verification configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct SignatureConfig {
    /// Enable signature verification.
    #[serde(default)]
    pub enabled: bool,
    /// Timestamp tolerance in seconds (prevents replay attacks).
    #[serde(default = "default_timestamp_tolerance")]
    pub timestamp_tolerance_secs: u64,
    /// Nonce cache TTL in seconds.
    #[serde(default = "default_nonce_ttl")]
    pub nonce_ttl_secs: u64,
}

fn default_timestamp_tolerance() -> u64 {
    300 // 5 min — reject replayed requests older than this
}

fn default_nonce_ttl() -> u64 {
    600 // 10 min — must exceed tolerance to catch all replays
}

impl Default for SignatureConfig {
    fn default() -> Self {
        Self {
            enabled: false, // Disabled by default for backward compatibility
            timestamp_tolerance_secs: default_timestamp_tolerance(),
            nonce_ttl_secs: default_nonce_ttl(),
        }
    }
}

/// Prometheus metrics configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct MetricsConfig {
    /// Enable metrics endpoint.
    #[serde(default)]
    pub enabled: bool,
    /// Metrics server port.
    #[serde(default = "default_metrics_port")]
    pub port: u16,
}

fn default_metrics_port() -> u16 {
    9091
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: default_metrics_port(),
        }
    }
}

/// OpenTelemetry distributed tracing configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct TracingConfig {
    /// Enable OpenTelemetry tracing.
    #[serde(default)]
    pub enabled: bool,
    /// OTLP endpoint (e.g., "http://localhost:4317").
    #[serde(default = "default_otlp_endpoint")]
    pub otlp_endpoint: String,
    /// Service name for traces.
    #[serde(default = "default_service_name")]
    pub service_name: String,
    /// Sample rate (0.0 to 1.0). Default: 1.0 (sample all).
    #[serde(default = "default_sample_rate")]
    pub sample_rate: f64,
}

fn default_otlp_endpoint() -> String {
    "http://localhost:4317".into()
}

fn default_service_name() -> String {
    "orthic-gateway".into()
}

fn default_sample_rate() -> f64 {
    1.0
}

impl Default for TracingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            otlp_endpoint: default_otlp_endpoint(),
            service_name: default_service_name(),
            sample_rate: default_sample_rate(),
        }
    }
}

/// HTTP client configuration for downstream Provider connections.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HttpClientConfig {
    /// Connection pool settings.
    #[serde(default)]
    pub pool: PoolConfig,
    /// Timeout settings.
    #[serde(default)]
    pub timeout: TimeoutConfig,
    /// HTTP/2 settings.
    #[serde(default)]
    pub http2: Http2Config,
}

/// Connection pool configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct PoolConfig {
    /// Maximum idle connections per host.
    #[serde(default = "default_max_idle_per_host")]
    pub max_idle_per_host: usize,
    /// Idle connection timeout in seconds.
    #[serde(default = "default_idle_timeout")]
    pub idle_timeout_secs: u64,
}

fn default_max_idle_per_host() -> usize {
    32
}

fn default_idle_timeout() -> u64 {
    90
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_idle_per_host: default_max_idle_per_host(),
            idle_timeout_secs: default_idle_timeout(),
        }
    }
}

/// Timeout configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct TimeoutConfig {
    /// Connection timeout in milliseconds.
    #[serde(default = "default_connect_timeout")]
    pub connect_ms: u64,
    /// Request timeout in milliseconds (includes response).
    #[serde(default = "default_request_timeout")]
    pub request_ms: u64,
}

fn default_connect_timeout() -> u64 {
    10000 // 10s — TCP connect to LLM provider
}

fn default_request_timeout() -> u64 {
    120000 // 2 min — includes streaming; long-context LLM calls can take 60s+
}

impl Default for TimeoutConfig {
    fn default() -> Self {
        Self {
            connect_ms: default_connect_timeout(),
            request_ms: default_request_timeout(),
        }
    }
}

/// HTTP/2 configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Http2Config {
    /// Enable HTTP/2 (recommended for LLM providers).
    #[serde(default = "default_http2_enabled")]
    pub enabled: bool,
    /// Keep-alive interval in seconds.
    #[serde(default = "default_keep_alive_interval")]
    pub keep_alive_interval_secs: u64,
    /// Keep-alive timeout in seconds.
    #[serde(default = "default_keep_alive_timeout")]
    pub keep_alive_timeout_secs: u64,
}

fn default_http2_enabled() -> bool {
    true
}

fn default_keep_alive_interval() -> u64 {
    20
}

fn default_keep_alive_timeout() -> u64 {
    20
}

impl Default for Http2Config {
    fn default() -> Self {
        Self {
            enabled: default_http2_enabled(),
            keep_alive_interval_secs: default_keep_alive_interval(),
            keep_alive_timeout_secs: default_keep_alive_timeout(),
        }
    }
}

/// Filter action mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterAction {
    /// Disable filter entirely.
    Disabled,
    /// Log detections but don't block.
    #[default]
    LogOnly,
    /// Block requests with detected content.
    Block,
    /// Mask detected content and continue.
    Mask,
}

/// PII detection configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct PiiConfig {
    /// PII detection action.
    #[serde(default)]
    pub action: FilterAction,
    /// Polling interval for rule updates (seconds). 0 = disabled.
    #[serde(default = "default_pii_reload_interval")]
    pub reload_interval_secs: u64,
}

fn default_pii_reload_interval() -> u64 {
    60 // Check for rule updates every 60 seconds
}

impl Default for PiiConfig {
    fn default() -> Self {
        Self {
            action: FilterAction::LogOnly,
            reload_interval_secs: default_pii_reload_interval(),
        }
    }
}

/// Content filtering configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct FilterConfig {
    /// PII detection settings.
    #[serde(default)]
    pub pii: PiiConfig,
    /// Injection detection action.
    #[serde(default = "default_injection_action")]
    pub injection_action: FilterAction,
    /// Sensitive word filtering action.
    #[serde(default)]
    pub sensitive_action: FilterAction,
}

fn default_injection_action() -> FilterAction {
    FilterAction::Block // Block injection by default
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            pii: PiiConfig::default(),
            injection_action: default_injection_action(),
            sensitive_action: FilterAction::Disabled,
        }
    }
}

impl Config {
    /// Validate all configuration sections.
    ///
    /// Call at startup to catch configuration errors early.
    pub fn validate(&self) -> Result<(), String> {
        let mut errors: Vec<String> = Vec::new();

        // Server
        if self.server.port == 0 {
            errors.push("server.port must be greater than 0".into());
        }
        if self.server.host.is_empty() {
            errors.push("server.host is required".into());
        }

        // Database
        if self.database.url.is_empty() {
            errors.push("database.url is required".into());
        } else if !self.database.url.starts_with("postgres://")
            && !self.database.url.starts_with("postgresql://")
        {
            errors.push("database.url must start with postgres:// or postgresql://".into());
        }
        if self.database.max_connections == 0 {
            errors.push("database.max_connections must be greater than 0".into());
        }
        if self.database.min_connections > self.database.max_connections {
            errors.push("database.min_connections must not exceed max_connections".into());
        }

        // Redis
        if self.redis.url.is_empty() {
            errors.push("redis.url is required".into());
        } else if !self.redis.url.starts_with("redis://")
            && !self.redis.url.starts_with("rediss://")
        {
            errors.push("redis.url must start with redis:// or rediss://".into());
        }

        // Encryption
        if !self.encryption.enabled {
            errors.push("encryption.enabled must be true".into());
        }

        // Reject known dev encryption key in production
        if self.env == "production" {
            const DEV_KEY: &str = "bG9jYWxkZXZlbG9wbWVudG9ubHlrZXkxMjM0NTY3ODk=";
            if let Some(ref key) = self.encryption.master_key {
                if key == DEV_KEY {
                    errors.push(
                        "encryption.master_key is the default dev key - generate a new key for production".into(),
                    );
                }
            }
        }

        // Timeouts
        if self.http_client.timeout.connect_ms == 0 {
            errors.push("http_client.timeout.connect_ms must be greater than 0".into());
        }
        if self.http_client.timeout.request_ms == 0 {
            errors.push("http_client.timeout.request_ms must be greater than 0".into());
        }

        // Tracing
        if self.tracing.enabled
            && !(0.0..=1.0).contains(&self.tracing.sample_rate)
        {
            errors.push("tracing.sample_rate must be between 0.0 and 1.0".into());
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
/// 1. Environment variables ({prefix}__*)
/// 2. Config file (if provided)
/// 3. Embedded compile-time config
///
/// # Arguments
/// * `config_path` - Optional path to external config file
/// * `env_prefix` - Environment variable prefix (e.g., "ORTHIC")
pub fn load(
    config_path: impl Into<Option<&'static str>>,
    env_prefix: &str,
) -> Result<Config, ConfigError> {
    let path = config_path.into();

    let mut figment = Figment::new()
        // Start with embedded config
        .merge(Yaml::string(EMBEDDED_CONFIG));

    // Merge external config file if provided
    if let Some(p) = path {
        figment = figment.merge(Yaml::file(p));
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
/// 1. `--config <path>` argument
/// 2. `ORTHIC_CONFIG` environment variable
/// 3. Falls back to embedded config
pub fn load_from_args() -> Result<Config, ConfigError> {
    let args: Vec<String> = std::env::args().collect();

    // Check for --config argument first
    let config_path = args
        .iter()
        .position(|arg| arg == "--config" || arg == "-c")
        .and_then(|i| args.get(i + 1))
        .cloned();

    // Fall back to ORTHIC_CONFIG env var
    let path = config_path.or_else(|| std::env::var("ORTHIC_CONFIG").ok());

    load_with_path(path.as_deref())
}

/// Load configuration with optional file path (used by load_from_args).
fn load_with_path(config_path: Option<&str>) -> Result<Config, ConfigError> {
    let mut figment = Figment::new().merge(Yaml::string(EMBEDDED_CONFIG));

    if let Some(path) = config_path {
        figment = figment.merge(Yaml::file(path));
    }

    // Env vars: ORTHIC_<key> or ORTHIC_<section>__<key>
    figment = figment.merge(Env::prefixed("ORTHIC_").split("__"));

    figment.extract().map_err(|e| e.into())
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
    fn test_load_embedded() {
        let config = load(None, "ORTHIC").unwrap();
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
        std::env::set_var("ORTHIC_SERVER__PORT", "9999");
        let config = load_from_args().unwrap();
        std::env::remove_var("ORTHIC_SERVER__PORT");
        assert_eq!(config.server.port, 9999);
    }

    #[test]
    fn test_default_server_config() {
        let config = ServerConfig::default();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 8080);
    }

    #[test]
    fn test_server_addr() {
        let config = ServerConfig {
            host: "127.0.0.1".into(),
            port: 3000,
        };
        assert_eq!(config.addr(), "127.0.0.1:3000");
    }

    #[test]
    fn test_default_database_config() {
        let config = DatabaseConfig::default();
        assert!(config.url.is_empty());
        assert_eq!(config.max_connections, 50);
        assert_eq!(config.min_connections, 5);
    }

    #[test]
    fn test_default_redis_config() {
        let config = RedisConfig::default();
        assert_eq!(config.url, "redis://localhost:6379");
    }

    #[test]
    fn test_default_logging_config() {
        let config = LoggingConfig::default();
        // In debug mode, default level is "debug"
        assert!(!config.level.is_empty());
    }

    #[test]
    fn test_default_audit_config() {
        let config = AuditConfig::default();
        assert!(config.enabled);
        assert_eq!(config.write_mode, AuditWriteMode::BestEffort);
        assert_eq!(config.output, AuditOutput::Stdout);
        assert!(config.file_path.is_none());
        assert_eq!(config.buffer_size, 1000);
        assert_eq!(config.flush_interval_ms, 1000);
    }

    #[test]
    fn test_default_signature_config() {
        let config = SignatureConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.timestamp_tolerance_secs, 300);
        assert_eq!(config.nonce_ttl_secs, 600);
    }

    #[test]
    fn test_default_metrics_config() {
        let config = MetricsConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.port, 9091);
    }

    #[test]
    fn test_default_tracing_config() {
        let config = TracingConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.otlp_endpoint, "http://localhost:4317");
        assert_eq!(config.service_name, "orthic-gateway");
        assert!((config.sample_rate - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_default_http_client_config() {
        let config = HttpClientConfig::default();
        assert_eq!(config.pool.max_idle_per_host, 32);
        assert_eq!(config.pool.idle_timeout_secs, 90);
        assert_eq!(config.timeout.connect_ms, 10000);
        assert_eq!(config.timeout.request_ms, 120000);
        assert!(config.http2.enabled);
        assert_eq!(config.http2.keep_alive_interval_secs, 20);
        assert_eq!(config.http2.keep_alive_timeout_secs, 20);
    }

    #[test]
    fn test_default_filter_config() {
        let config = FilterConfig::default();
        assert_eq!(config.pii.action, FilterAction::LogOnly);
        assert_eq!(config.injection_action, FilterAction::Block);
        assert_eq!(config.sensitive_action, FilterAction::Disabled);
    }

    #[test]
    fn test_default_pii_config() {
        let config = PiiConfig::default();
        assert_eq!(config.action, FilterAction::LogOnly);
        assert_eq!(config.reload_interval_secs, 60);
    }

    #[test]
    fn test_default_quota_config() {
        let config = QuotaConfig::default();
        assert_eq!(config.algorithm, RateLimitAlgorithm::FixedWindow);
        assert!((config.token_bucket.burst_divisor - 6.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_default_sidecar_config() {
        let config = SidecarConfigYaml::default();
        assert!(!config.enabled);
        assert!(config.address.contains("decryption-sidecar"));
        assert_eq!(config.connect_timeout_ms, 5000);
        assert_eq!(config.request_timeout_ms, 10000);
        assert!(config.health_check_enabled);
        assert_eq!(config.health_check_interval_secs, 30);
        assert_eq!(config.reconnect_interval_secs, 5);
        assert_eq!(config.max_failures, 3);
    }

    #[test]
    fn test_sidecar_config_conversion() {
        let yaml_config = SidecarConfigYaml {
            enabled: true,
            address: "http://127.0.0.1:50051".to_string(),
            connect_timeout_ms: 3000,
            request_timeout_ms: 5000,
            health_check_enabled: false,
            health_check_interval_secs: 60,
            reconnect_interval_secs: 10,
            max_failures: 5,
        };
        let sidecar = yaml_config.to_sidecar_config();
        assert_eq!(sidecar.address, "http://127.0.0.1:50051");
        assert_eq!(
            sidecar.connect_timeout,
            std::time::Duration::from_millis(3000)
        );
        assert_eq!(
            sidecar.request_timeout,
            std::time::Duration::from_millis(5000)
        );
        assert!(!sidecar.health_check_enabled);
        assert_eq!(
            sidecar.health_check_interval,
            std::time::Duration::from_secs(60)
        );
        assert_eq!(
            sidecar.reconnect_interval,
            std::time::Duration::from_secs(10)
        );
        assert_eq!(sidecar.max_failures, 5);
    }

    #[test]
    fn test_filter_action_variants() {
        assert_eq!(FilterAction::default(), FilterAction::LogOnly);
        let disabled = FilterAction::Disabled;
        let block = FilterAction::Block;
        let mask = FilterAction::Mask;
        assert_ne!(disabled, block);
        assert_ne!(block, mask);
    }

    #[test]
    fn test_rate_limit_algorithm_default() {
        assert_eq!(
            RateLimitAlgorithm::default(),
            RateLimitAlgorithm::FixedWindow
        );
    }

    #[test]
    fn test_audit_write_mode_default() {
        assert_eq!(AuditWriteMode::default(), AuditWriteMode::BestEffort);
    }

    #[test]
    fn test_audit_output_default() {
        assert_eq!(AuditOutput::default(), AuditOutput::Stdout);
    }

    #[test]
    fn test_embedded_config_is_valid_yaml() {
        let config: Config =
            serde_yaml::from_str(EMBEDDED_CONFIG).expect("embedded config should be valid YAML");
        assert!(!config.env.is_empty());
    }

    #[test]
    fn test_config_yaml_deserialization() {
        let yaml = r#"
env: test
server:
  host: "127.0.0.1"
  port: 3000
database:
  max_connections: 10
  min_connections: 2
redis:
  url: "redis://custom:6380"
"#;
        let config: Config = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.env, "test");
        assert_eq!(config.server.host, "127.0.0.1");
        assert_eq!(config.server.port, 3000);
        assert_eq!(config.database.max_connections, 10);
        assert_eq!(config.database.min_connections, 2);
        assert_eq!(config.redis.url, "redis://custom:6380");
    }

    #[test]
    fn test_invalid_yaml_returns_error() {
        let invalid = "{{{{not yaml at all";
        let result: Result<Config, _> = serde_yaml::from_str(invalid);
        assert!(result.is_err());
    }

    #[test]
    fn test_empty_yaml_uses_defaults() {
        // Empty YAML should parse successfully with all defaults
        let config: Config = serde_yaml::from_str("{}").unwrap();
        assert_eq!(config.server.host, "0.0.0.0");
        assert_eq!(config.server.port, 8080);
        assert_eq!(config.database.max_connections, 50);
    }

    #[test]
    fn test_partial_yaml_fills_defaults() {
        // Only setting server.port, everything else should default
        let yaml = "server:\n  port: 4000\n";
        let config: Config = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.server.port, 4000);
        assert_eq!(config.server.host, "0.0.0.0"); // default
        assert_eq!(config.database.max_connections, 50); // default
    }

    #[test]
    fn test_unknown_fields_ignored() {
        // Extra unknown fields should not cause parse failure
        let yaml = r#"
env: test
server:
  host: "127.0.0.1"
  port: 3000
  unknown_field: "should be ignored"
"#;
        // serde_yaml with deny_unknown_fields would fail, but our structs don't use it
        let result: Result<Config, _> = serde_yaml::from_str(yaml);
        assert!(result.is_ok());
    }

    #[test]
    fn test_sample_rate_boundary_values() {
        let yaml = r#"
tracing:
  enabled: true
  sample_rate: 0.0
"#;
        let config: Config = serde_yaml::from_str(yaml).unwrap();
        assert!((config.tracing.sample_rate).abs() < f64::EPSILON);

        let yaml2 = r#"
tracing:
  sample_rate: 1.0
"#;
        let config2: Config = serde_yaml::from_str(yaml2).unwrap();
        assert!((config2.tracing.sample_rate - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_audit_config_all_modes() {
        let yaml_best = r#"audit: { write_mode: best_effort }"#;
        let c: Config = serde_yaml::from_str(yaml_best).unwrap();
        assert_eq!(c.audit.write_mode, AuditWriteMode::BestEffort);

        let yaml_guaranteed = r#"audit: { write_mode: guaranteed }"#;
        let c2: Config = serde_yaml::from_str(yaml_guaranteed).unwrap();
        assert_eq!(c2.audit.write_mode, AuditWriteMode::Guaranteed);
    }

    #[test]
    fn test_audit_output_all_variants() {
        for (yaml_val, expected) in [
            ("stdout", AuditOutput::Stdout),
            ("file", AuditOutput::File),
            ("database", AuditOutput::Database),
        ] {
            let yaml = format!("audit:\n  output: {}", yaml_val);
            let c: Config = serde_yaml::from_str(&yaml).unwrap();
            assert_eq!(c.audit.output, expected);
        }
    }

    #[test]
    fn test_filter_action_all_variants_from_yaml() {
        for (yaml_val, expected) in [
            ("disabled", FilterAction::Disabled),
            ("log_only", FilterAction::LogOnly),
            ("block", FilterAction::Block),
            ("mask", FilterAction::Mask),
        ] {
            let yaml = format!("filter:\n  injection_action: {}", yaml_val);
            let c: Config = serde_yaml::from_str(&yaml).unwrap();
            assert_eq!(c.filter.injection_action, expected);
        }
    }
}
