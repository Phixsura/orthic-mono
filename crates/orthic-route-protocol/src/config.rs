//! Complete route configuration types.

use crate::cache::CacheConfig;
use crate::guardrails::GuardrailsConfig;
use crate::policy::PolicyConfig;
use crate::prompt::PromptConfig;
use crate::quota::QuotaConfig;
use crate::security::SecurityConfig;
use crate::target::RoutingConfig;
use crate::token_limit::TokenLimitConfig;
use crate::tools::ToolConfig;
use crate::transform::TransformConfig;
use serde::{Deserialize, Serialize};

/// Complete route configuration parsed from YAML.
///
/// This structure represents the full protocol that can be defined in
/// a RouteConfig's `config_yaml` field. All sections are optional and
/// are entirely user/frontend-driven (no server-side defaults).
///
/// # Example YAML
///
/// ```yaml
/// routing:
///   strategy: fallback
///   targets:
///     - provider_id: "prv_abc123"
///       model: "gpt-4"
///   retry:
///     max_attempts: 3
///     retry_on: [429, 500, 502, 503, 504]
///
/// quota:
///   rpm: 100
///   tpm: 100000
///
/// guardrails:
///   input:
///     pii:
///       enabled: true
///       action: mask
///
/// logging:
///   enabled: true
///   level: full
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedRouteConfig {
    /// Routing configuration (targets, strategy, retry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing: Option<RoutingConfig>,

    /// Rate limiting and budget configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota: Option<QuotaConfig>,

    /// Security policies (guardrails) configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guardrails: Option<GuardrailsConfig>,

    /// Policy engine configuration (rule-based conditions and actions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<PolicyConfig>,

    /// Prompt engineering configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<PromptConfig>,

    /// Request/response transformation configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<TransformConfig>,

    /// Caching configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<CacheConfig>,

    /// Security configuration (signature verification, IP allowlist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<SecurityConfig>,

    /// Token limit handling configuration (truncate, middle-out, fallback).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_limit: Option<TokenLimitConfig>,

    /// Tool execution configuration (server-side tool loop, HTTP webhooks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<ToolConfig>,

    /// Logging and audit configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<LoggingConfig>,

    /// Route-level default for content block conversion policy.
    /// Values: "strict", "graceful", "silent".
    ///
    /// Used as a fallback when no `X-Orthic-Conversion-Policy` header is
    /// present in the request.  Read by EnterpriseHooks during request
    /// processing and injected as the header default via HookContext.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_conversion_policy"
    )]
    pub conversion_policy: Option<String>,
}

/// Validate conversion_policy at parse time — only "strict", "graceful", "silent" are accepted.
fn deserialize_conversion_policy<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let opt: Option<String> = Option::deserialize(deserializer)?;
    if let Some(ref val) = opt {
        match val.as_str() {
            "strict" | "graceful" | "silent" => Ok(opt),
            other => Err(serde::de::Error::custom(format!(
                "invalid conversion_policy: \"{other}\". Must be \"strict\", \"graceful\", or \"silent\""
            ))),
        }
    } else {
        Ok(None)
    }
}

impl ParsedRouteConfig {
    /// Parse configuration from YAML string.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        serde_yaml::from_str(yaml)
    }

    /// Serialize to YAML string.
    pub fn to_yaml(&self) -> Result<String, serde_yaml::Error> {
        serde_yaml::to_string(self)
    }

    /// Get the primary (first) target from routing configuration.
    pub fn primary_target(&self) -> Option<&crate::RoutingTarget> {
        self.routing.as_ref().and_then(|r| r.primary_target())
    }
}

/// Logging and audit configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    /// Whether logging is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Log level: full, minimal, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<LogLevel>,

    /// What to record in logs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<RecordConfig>,

    /// What to redact from logs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redact: Option<RedactConfig>,

    /// Sampling configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sampling: Option<SamplingConfig>,
}

/// Log level per the protocol spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    /// Full logging: complete request/response body, metadata, latency, tokens, cost.
    Full,
    /// Minimal logging: only metadata, latency, token count (no content).
    Minimal,
    /// No logging.
    None,
}

/// Configuration for what to record in logs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordConfig {
    /// Record request body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_body: Option<bool>,

    /// Record response body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_body: Option<bool>,

    /// Record latency metrics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency: Option<bool>,

    /// Record token counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<bool>,

    /// Record cost information.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<bool>,

    /// Record metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<bool>,

    /// Specific headers to record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<Vec<String>>,
}

/// Configuration for what to redact from logs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactConfig {
    /// Whether redaction is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Fields to redact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<String>>,

    /// Auto-redact PII from logs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pii: Option<bool>,

    /// Custom patterns to redact (regex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patterns: Option<Vec<String>>,
}

/// Sampling configuration for logs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingConfig {
    /// Sample rate (0.0-1.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,

    /// Conditional sampling rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<SamplingRule>>,
}

/// A conditional sampling rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SamplingRule {
    /// Condition expression (e.g., "status >= 400", "latency_ms > 5000", "*").
    pub condition: String,

    /// Sample rate for this condition (0.0-1.0).
    pub rate: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_minimal_config() {
        let yaml = r#"
routing:
  targets:
    - provider_id: "prv_abc123"
      model: "gpt-4"
"#;
        let config = ParsedRouteConfig::from_yaml(yaml).unwrap();
        let routing = config.routing.unwrap();
        assert_eq!(routing.targets.len(), 1);
        assert_eq!(routing.targets[0].provider_id, "prv_abc123");
    }

    #[test]
    fn test_parse_with_logging() {
        let yaml = r#"
routing:
  targets:
    - provider_id: "prv_abc123"
      model: "gpt-4"
logging:
  enabled: true
  level: full
"#;
        let config = ParsedRouteConfig::from_yaml(yaml).unwrap();
        let logging = config.logging.unwrap();
        assert_eq!(logging.enabled, Some(true));
        assert_eq!(logging.level, Some(LogLevel::Full));
    }

    #[test]
    fn test_default_config_is_empty() {
        let config = ParsedRouteConfig::default();
        assert!(config.routing.is_none());
        assert!(config.quota.is_none());
        assert!(config.guardrails.is_none());
        assert!(config.policy.is_none());
        assert!(config.prompt.is_none());
        assert!(config.transform.is_none());
        assert!(config.cache.is_none());
        assert!(config.security.is_none());
        assert!(config.tools.is_none());
        assert!(config.logging.is_none());
    }

    #[test]
    fn test_log_level_serde() {
        let level = LogLevel::Minimal;
        let json = serde_json::to_string(&level).unwrap();
        assert_eq!(json, "\"minimal\"");
        let parsed: LogLevel = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, level);
    }

    #[test]
    fn test_full_config_parse() {
        let yaml = r#"
routing:
  strategy: fallback
  targets:
    - provider: openai
      model: gpt-4o
      priority: 1
    - provider: anthropic
      model: claude-3-5-sonnet
      priority: 2

quota:
  rpm: 100
  tpm: 100000
  budget:
    daily_usd: 100.0
    action: alert

guardrails:
  input:
    pii:
      enabled: true
      action: mask

prompt:
  system_prompt:
    mode: prepend
    template: "You are a helpful assistant."

transform:
  request:
    params:
      temperature: 0.7
      max_tokens: 4096

cache:
  semantic:
    enabled: true
    similarity_threshold: 0.92

logging:
  enabled: true
  level: full
  sampling:
    rules:
      - condition: "status >= 400"
        rate: 1.0
      - condition: "*"
        rate: 0.1
"#;
        let config = ParsedRouteConfig::from_yaml(yaml).unwrap();

        // Verify routing
        let routing = config.routing.unwrap();
        assert_eq!(routing.targets.len(), 2);

        // Verify quota
        let quota = config.quota.unwrap();
        assert_eq!(quota.rpm, Some(100));
        assert_eq!(quota.tpm, Some(100000));

        // Verify guardrails
        let guardrails = config.guardrails.unwrap();
        let input = guardrails.input.unwrap();
        assert!(input.pii.is_some());

        // Verify prompt
        let prompt = config.prompt.unwrap();
        assert!(prompt.system_prompt.is_some());

        // Verify transform
        let transform = config.transform.unwrap();
        assert!(transform.request.is_some());

        // Verify cache
        let cache = config.cache.unwrap();
        assert!(cache.semantic.is_some());

        // Verify logging
        let logging = config.logging.unwrap();
        assert_eq!(logging.enabled, Some(true));
        assert_eq!(logging.level, Some(LogLevel::Full));
        let sampling = logging.sampling.unwrap();
        let rules = sampling.rules.unwrap();
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].condition, "status >= 400");
        assert_eq!(rules[0].rate, 1.0);
    }

    #[test]
    fn test_sampling_rules_parse() {
        let yaml = r#"
logging:
  sampling:
    rate: 0.5
    rules:
      - condition: "status >= 400"
        rate: 1.0
      - condition: "latency_ms > 5000"
        rate: 1.0
      - condition: "cost_usd > 0.1"
        rate: 0.8
      - condition: "*"
        rate: 0.1
"#;
        let config = ParsedRouteConfig::from_yaml(yaml).unwrap();
        let sampling = config.logging.unwrap().sampling.unwrap();
        assert_eq!(sampling.rate, Some(0.5));
        let rules = sampling.rules.unwrap();
        assert_eq!(rules.len(), 4);
    }

    // ── conversion_policy validation ──

    #[test]
    fn test_conversion_policy_valid_values() {
        for policy in &["strict", "graceful", "silent"] {
            let yaml = format!("conversion_policy: {policy}");
            let config = ParsedRouteConfig::from_yaml(&yaml).unwrap();
            assert_eq!(config.conversion_policy.as_deref(), Some(*policy));
        }
    }

    #[test]
    fn test_conversion_policy_invalid_rejected() {
        let yaml = "conversion_policy: strickt";
        let result = ParsedRouteConfig::from_yaml(yaml);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("strickt"),
            "error should mention the typo: {err}"
        );
    }

    #[test]
    fn test_conversion_policy_none_by_default() {
        let config = ParsedRouteConfig::default();
        assert!(config.conversion_policy.is_none());
    }
}
