//! Quota and rate limiting configuration types.
//!
//! This module defines types for rate limiting (rpm/tpm/rpd/tpd),
//! budget limits, and concurrency control.

use serde::{Deserialize, Serialize};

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
}

/// Action when budget limit is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetAction {
    /// Send alert but allow requests to continue.
    Alert,
    /// Block requests, return 429.
    Block,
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
        assert_eq!(config.budget.as_ref().unwrap().action, Some(BudgetAction::Alert));
        assert_eq!(config.concurrency.as_ref().unwrap().max_concurrent, Some(50));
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
}
