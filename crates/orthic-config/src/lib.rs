//! Configuration loading with compile-time defaults.
//!
//! # Configuration Priority (highest to lowest)
//!
//! 1. Environment variables (AIRLOCK__*)
//! 2. Config file specified via --config or AIRLOCK_CONFIG
//! 3. Compile-time embedded config (debug=development, release=release)

use figment::{
    providers::{Env, Format, Yaml},
    Figment,
};
use serde::Deserialize;

// Embed config at compile time based on build profile
#[cfg(debug_assertions)]
pub const EMBEDDED_CONFIG: &str = include_str!("../../../config/airlock.development.yaml");

#[cfg(not(debug_assertions))]
pub const EMBEDDED_CONFIG: &str = include_str!("../../../config/airlock.release.yaml");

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
        serde_yaml::from_str(EMBEDDED_CONFIG).unwrap_or_else(|_| Self {
            env: default_env(),
            mode: Mode::default(),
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
    300 // 5 minutes
}

fn default_nonce_ttl() -> u64 {
    600 // 10 minutes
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
    9090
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
    "airlock".into()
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
    10000 // 10 seconds
}

fn default_request_timeout() -> u64 {
    120000 // 2 minutes for slow LLM responses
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
/// 2. `AIRLOCK_CONFIG` environment variable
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
        .merge(Yaml::string(EMBEDDED_CONFIG));

    if let Some(path) = config_path {
        figment = figment.merge(Yaml::file(path));
    }

    // Env vars: AIRLOCK_<key> or AIRLOCK_<section>__<key>
    figment = figment.merge(Env::prefixed("AIRLOCK_").split("__"));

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
