//! Routing target definitions.

use crate::RoutingStrategy;
use serde::{Deserialize, Serialize};

/// A single routing target (provider + model combination).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingTarget {
    /// Provider ID to use (alternative: `provider`).
    #[serde(alias = "provider")]
    pub provider_id: String,
    /// Model name to use.
    pub model: String,
    /// Weight for weighted routing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<u32>,
    /// Priority for fallback (lower = higher priority).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u32>,
}

/// Routing configuration containing targets.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoutingConfig {
    /// List of routing targets.
    #[serde(default)]
    pub targets: Vec<RoutingTarget>,
    /// Routing strategy (can be overridden at this level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<RoutingStrategy>,
    /// Semantic routing configuration (for strategy=semantic).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic: Option<SemanticRoutingConfig>,
    /// Smart routing configuration (for strategy=smart).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<SmartRoutingConfig>,
    /// Retry configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<RetryConfig>,
    /// Request timeout in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

/// Semantic routing configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticRoutingConfig {
    /// Model to use for intent classification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classifier: Option<String>,
    /// Intent matching rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intents: Option<Vec<SemanticIntent>>,
}

/// A semantic intent matching rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticIntent {
    /// Pattern to match (regex, or "*" for default).
    pub pattern: String,
    /// Description of this intent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Target to route to when matched.
    pub target: SemanticTarget,
}

/// Target for semantic routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticTarget {
    /// Provider ID.
    #[serde(alias = "provider")]
    pub provider_id: String,
    /// Model name.
    pub model: String,
}

/// Smart routing configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartRoutingConfig {
    /// Optimization goal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optimize_for: Option<SmartOptimizeFor>,
    /// Constraints for routing decisions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<SmartConstraints>,
    /// Quality evaluator model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evaluator: Option<SemanticTarget>,
    /// Candidate models for smart routing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidates: Option<Vec<RoutingTarget>>,
}

/// Smart routing optimization goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartOptimizeFor {
    /// Minimize cost.
    Cost,
    /// Minimize latency.
    Latency,
    /// Maximize quality.
    Quality,
    /// Balance all factors.
    Balanced,
}

/// Smart routing constraints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartConstraints {
    /// Maximum latency in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_latency_ms: Option<i32>,
    /// Maximum cost per 1000 tokens (USD).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_cost_per_1k: Option<f64>,
}

impl RoutingConfig {
    /// Parse routing config from YAML string.
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        serde_yaml::from_str(yaml)
    }

    /// Get the primary (first) target.
    pub fn primary_target(&self) -> Option<&RoutingTarget> {
        self.targets.first()
    }
}

/// Retry configuration for failed requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryConfig {
    /// Maximum number of retry attempts.
    #[serde(default = "default_max_attempts")]
    pub max_attempts: u32,

    /// HTTP status codes that trigger a retry.
    #[serde(default = "default_retry_on")]
    pub retry_on: Vec<u16>,

    /// Backoff strategy.
    #[serde(default)]
    pub backoff: BackoffStrategy,

    /// Initial backoff delay in milliseconds.
    #[serde(default = "default_initial_backoff_ms")]
    pub initial_backoff_ms: u64,

    /// Maximum backoff delay in milliseconds.
    #[serde(default = "default_max_backoff_ms")]
    pub max_backoff_ms: u64,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_attempts: default_max_attempts(),
            retry_on: default_retry_on(),
            backoff: BackoffStrategy::default(),
            initial_backoff_ms: default_initial_backoff_ms(),
            max_backoff_ms: default_max_backoff_ms(),
        }
    }
}

fn default_max_attempts() -> u32 {
    3
}

fn default_retry_on() -> Vec<u16> {
    vec![429, 500, 502, 503, 504]
}

fn default_initial_backoff_ms() -> u64 {
    1000
}

fn default_max_backoff_ms() -> u64 {
    30000
}

/// Backoff strategy for retries.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackoffStrategy {
    /// Fixed delay between retries.
    Fixed,
    /// Linearly increasing delay.
    Linear,
    /// Exponentially increasing delay with jitter.
    #[default]
    Exponential,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_routing_config() {
        let yaml = r#"
targets:
  - provider_id: "prv_abc123"
    model: "gpt-4"
    weight: 80
  - provider_id: "prv_def456"
    model: "claude-3-opus"
    weight: 20
"#;
        let config = RoutingConfig::from_yaml(yaml).unwrap();
        assert_eq!(config.targets.len(), 2);
        assert_eq!(config.targets[0].provider_id, "prv_abc123");
        assert_eq!(config.targets[0].model, "gpt-4");
        assert_eq!(config.targets[0].weight, Some(80));
    }

    #[test]
    fn test_primary_target() {
        let yaml = r#"
targets:
  - provider_id: "prv_1"
    model: "model-a"
  - provider_id: "prv_2"
    model: "model-b"
"#;
        let config = RoutingConfig::from_yaml(yaml).unwrap();
        let primary = config.primary_target().unwrap();
        assert_eq!(primary.provider_id, "prv_1");
    }

    #[test]
    fn test_retry_config_defaults() {
        let config = RetryConfig::default();
        assert_eq!(config.max_attempts, 3);
        assert_eq!(config.retry_on, vec![429, 500, 502, 503, 504]);
        assert_eq!(config.backoff, BackoffStrategy::Exponential);
        assert_eq!(config.initial_backoff_ms, 1000);
        assert_eq!(config.max_backoff_ms, 30000);
    }
}
