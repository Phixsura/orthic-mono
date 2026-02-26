//! Quota and rate limiting configuration types.
//!
//! This module defines types for rate limiting (rpm/tpm/rpd/tpd),
//! budget limits, and concurrency control.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Quota configuration for rate limiting and budget control.
///
/// All fields are optional - the protocol is user-driven,
/// and only user-specified values should be enforced.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaConfig {
    /// Requests per minute limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<i32>,

    /// Tokens per minute limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tpm: Option<i32>,

    /// Requests per day limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpd: Option<i32>,

    /// Tokens per day limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tpd: Option<i64>,

    /// Budget limit configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<BudgetConfig>,

    /// Concurrency control configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concurrency: Option<ConcurrencyConfig>,

    /// Multi-level quota policy (Workspace > Route > ApiKey > IP).
    /// When specified, enables hierarchical rate limiting where all
    /// configured levels must pass (additive check).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<QuotaPolicy>,
}

/// Multi-level quota policy configuration.
///
/// Implements hierarchical rate limiting with priority:
/// Workspace > Route > ApiKey > IP
///
/// All configured levels are checked additively - a request
/// must pass ALL configured quota limits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaPolicy {
    /// Workspace-level limits (highest priority).
    /// Applied across all routes and API keys in the workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<QuotaLevelConfig>,

    /// Route-level limits.
    /// Applied to the specific route regardless of API key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<QuotaLevelConfig>,

    /// API key-level limits.
    /// Note: API key limits are typically managed via API key settings,
    /// but can be overridden here for route-specific policies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<QuotaLevelConfig>,

    /// IP address-level limits.
    /// Applied per client IP address for DDoS protection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<QuotaLevelConfig>,
}

/// Quota limits for a specific level in the hierarchy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaLevelConfig {
    /// Requests per minute limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<i32>,

    /// Tokens per minute limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tpm: Option<i32>,

    /// Requests per day limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpd: Option<i32>,

    /// Tokens per day limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tpd: Option<i64>,
}

/// Budget limit configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetConfig {
    /// Daily budget limit in USD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_usd: Option<f64>,

    /// Monthly budget limit in USD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_usd: Option<f64>,

    /// Alert threshold (0.0-1.0), triggers alert when this percentage is reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_threshold: Option<f64>,

    /// Action when budget limit is reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<BudgetAction>,

    /// Alert notification configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<AlertConfig>,

    /// Model degradation configuration (used when action is `degrade`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degrade: Option<DegradeConfig>,
}

/// Alert notification configuration for budget alerts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertConfig {
    /// Webhook URL to send alert notifications to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webhook_url: Option<String>,

    /// Alert cooldown in seconds (avoid repeated alerts). Default: 3600 (1 hour).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown_seconds: Option<u64>,

    /// Additional thresholds for multi-level alerting (e.g., [0.5, 0.8, 0.95]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thresholds: Option<Vec<f64>>,

    /// Alert channels (for future: slack, email, pagerduty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<Vec<AlertChannel>>,
}

/// Alert notification channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum AlertChannel {
    /// Generic webhook channel.
    Webhook { url: String },
    /// Slack webhook channel.
    Slack {
        webhook_url: String,
        channel: Option<String>,
    },
}

/// Action when budget limit is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetAction {
    /// Send alert but allow requests to continue.
    Alert,
    /// Block requests, return 429.
    Block,
    /// Degrade to a cheaper model when budget is exceeded.
    Degrade,
}

/// Configuration for automatic model degradation when budget is exceeded.
///
/// When the budget action is `degrade`, this config determines which
/// cheaper model to switch to. The handler checks `model_mapping` first,
/// then falls back to `default_model`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DegradeConfig {
    /// Model mapping: original model -> degraded model.
    /// Example: {"gpt-4o": "gpt-4o-mini", "claude-3-5-sonnet": "claude-3-haiku"}
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_mapping: Option<HashMap<String, String>>,

    /// Default fallback model if no mapping exists for the current model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,

    /// Whether to add a header indicating degradation occurred. Defaults to true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add_header: Option<bool>,
}

/// Concurrency control configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConcurrencyConfig {
    /// Maximum concurrent requests allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_concurrent: Option<i32>,

    /// Queue size for waiting requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_size: Option<i32>,

    /// Queue timeout in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_timeout_ms: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quota_config_parse() {
        let yaml = r#"
rpm: 100
tpm: 100000
rpd: 10000
tpd: 10000000
budget:
  daily_usd: 100.0
  monthly_usd: 2000.0
  alert_threshold: 0.8
  action: alert
concurrency:
  max_concurrent: 50
  queue_size: 100
  queue_timeout_ms: 5000
"#;
        let config: QuotaConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.rpm, Some(100));
        assert_eq!(config.tpm, Some(100000));
        assert_eq!(config.budget.as_ref().unwrap().daily_usd, Some(100.0));
        assert_eq!(
            config.budget.as_ref().unwrap().action,
            Some(BudgetAction::Alert)
        );
        assert_eq!(
            config.concurrency.as_ref().unwrap().max_concurrent,
            Some(50)
        );
    }

    #[test]
    fn test_budget_action_serde() {
        let action = BudgetAction::Block;
        let json = serde_json::to_string(&action).unwrap();
        assert_eq!(json, "\"block\"");
        let parsed: BudgetAction = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, action);
    }

    #[test]
    fn test_partial_quota_config() {
        let yaml = r#"
rpm: 100
"#;
        let config: QuotaConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.rpm, Some(100));
        assert!(config.tpm.is_none());
        assert!(config.budget.is_none());
    }

    #[test]
    fn test_quota_policy_parse() {
        let yaml = r#"
rpm: 10000
tpm: 50000000
policy:
  workspace:
    rpm: 100000
    tpm: 500000000
  route:
    rpm: 10000
    tpm: 50000000
  api_key:
    rpm: 1000
    tpm: 5000000
  ip:
    rpm: 100
    tpm: 500000
"#;
        let config: QuotaConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.rpm, Some(10000));

        let policy = config.policy.unwrap();

        // Workspace level
        let workspace = policy.workspace.unwrap();
        assert_eq!(workspace.rpm, Some(100000));
        assert_eq!(workspace.tpm, Some(500000000));

        // Route level
        let route = policy.route.unwrap();
        assert_eq!(route.rpm, Some(10000));

        // API Key level
        let api_key = policy.api_key.unwrap();
        assert_eq!(api_key.rpm, Some(1000));

        // IP level
        let ip = policy.ip.unwrap();
        assert_eq!(ip.rpm, Some(100));
    }

    #[test]
    fn test_quota_policy_partial() {
        let yaml = r#"
policy:
  workspace:
    rpm: 50000
  ip:
    rpm: 50
"#;
        let config: QuotaConfig = serde_yaml::from_str(yaml).unwrap();
        let policy = config.policy.unwrap();

        assert!(policy.workspace.is_some());
        assert!(policy.route.is_none());
        assert!(policy.api_key.is_none());
        assert!(policy.ip.is_some());

        assert_eq!(policy.workspace.unwrap().rpm, Some(50000));
        assert_eq!(policy.ip.unwrap().rpm, Some(50));
    }

    #[test]
    fn test_alert_config_parse() {
        let yaml = r##"
budget:
  daily_usd: 100.0
  monthly_usd: 2000.0
  alert_threshold: 0.8
  action: alert
  alert:
    webhook_url: "https://hooks.example.com/alerts"
    cooldown_seconds: 1800
    thresholds:
      - 0.5
      - 0.8
      - 0.95
    channels:
      - type: webhook
        url: "https://hooks.example.com/budget"
      - type: slack
        webhook_url: "https://hooks.slack.com/services/T00/B00/xxx"
        channel: "#alerts"
"##;
        let config: QuotaConfig = serde_yaml::from_str(yaml).unwrap();
        let budget = config.budget.unwrap();
        assert_eq!(budget.daily_usd, Some(100.0));
        assert_eq!(budget.action, Some(BudgetAction::Alert));

        let alert = budget.alert.unwrap();
        assert_eq!(
            alert.webhook_url,
            Some("https://hooks.example.com/alerts".to_string())
        );
        assert_eq!(alert.cooldown_seconds, Some(1800));

        let thresholds = alert.thresholds.unwrap();
        assert_eq!(thresholds.len(), 3);
        assert!((thresholds[0] - 0.5).abs() < f64::EPSILON);
        assert!((thresholds[1] - 0.8).abs() < f64::EPSILON);
        assert!((thresholds[2] - 0.95).abs() < f64::EPSILON);

        let channels = alert.channels.unwrap();
        assert_eq!(channels.len(), 2);
        match &channels[0] {
            AlertChannel::Webhook { url } => {
                assert_eq!(url, "https://hooks.example.com/budget");
            }
            _ => panic!("expected Webhook channel"),
        }
        match &channels[1] {
            AlertChannel::Slack {
                webhook_url,
                channel,
            } => {
                assert_eq!(webhook_url, "https://hooks.slack.com/services/T00/B00/xxx");
                assert_eq!(channel.as_deref(), Some("#alerts"));
            }
            _ => panic!("expected Slack channel"),
        }
    }

    #[test]
    fn test_alert_config_minimal() {
        let yaml = r#"
budget:
  daily_usd: 50.0
  alert:
    webhook_url: "https://hooks.example.com/alerts"
"#;
        let config: QuotaConfig = serde_yaml::from_str(yaml).unwrap();
        let budget = config.budget.unwrap();
        let alert = budget.alert.unwrap();
        assert_eq!(
            alert.webhook_url,
            Some("https://hooks.example.com/alerts".to_string())
        );
        assert!(alert.cooldown_seconds.is_none());
        assert!(alert.thresholds.is_none());
        assert!(alert.channels.is_none());
    }

    #[test]
    fn test_budget_action_degrade_serde() {
        let action = BudgetAction::Degrade;
        let json = serde_json::to_string(&action).unwrap();
        assert_eq!(json, "\"degrade\"");
        let parsed: BudgetAction = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, action);
    }

    #[test]
    fn test_degrade_config_parse() {
        let yaml = r#"
daily_usd: 100.0
monthly_usd: 2000.0
alert_threshold: 0.8
action: degrade
degrade:
  model_mapping:
    gpt-4o: gpt-4o-mini
    claude-3-5-sonnet: claude-3-haiku
  default_model: gpt-4o-mini
  add_header: true
"#;
        let config: BudgetConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.action, Some(BudgetAction::Degrade));
        let degrade = config.degrade.unwrap();
        let mapping = degrade.model_mapping.unwrap();
        assert_eq!(mapping.get("gpt-4o").unwrap(), "gpt-4o-mini");
        assert_eq!(mapping.get("claude-3-5-sonnet").unwrap(), "claude-3-haiku");
        assert_eq!(degrade.default_model, Some("gpt-4o-mini".to_string()));
        assert_eq!(degrade.add_header, Some(true));
    }

    #[test]
    fn test_degrade_config_default_only() {
        let yaml = r#"
daily_usd: 50.0
action: degrade
degrade:
  default_model: gpt-4o-mini
"#;
        let config: BudgetConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.action, Some(BudgetAction::Degrade));
        let degrade = config.degrade.unwrap();
        assert!(degrade.model_mapping.is_none());
        assert_eq!(degrade.default_model, Some("gpt-4o-mini".to_string()));
        assert!(degrade.add_header.is_none());
    }

    #[test]
    fn test_degrade_config_no_degrade_section() {
        let yaml = r#"
daily_usd: 50.0
action: degrade
"#;
        let config: BudgetConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.action, Some(BudgetAction::Degrade));
        assert!(config.degrade.is_none());
    }

    #[test]
    fn test_alert_channel_serde_roundtrip() {
        let channel = AlertChannel::Slack {
            webhook_url: "https://hooks.slack.com/test".to_string(),
            channel: Some("#budget-alerts".to_string()),
        };
        let json = serde_json::to_string(&channel).unwrap();
        let parsed: AlertChannel = serde_json::from_str(&json).unwrap();
        match parsed {
            AlertChannel::Slack {
                webhook_url,
                channel,
            } => {
                assert_eq!(webhook_url, "https://hooks.slack.com/test");
                assert_eq!(channel.as_deref(), Some("#budget-alerts"));
            }
            _ => panic!("expected Slack channel"),
        }
    }
}
