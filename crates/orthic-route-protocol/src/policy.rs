//! Policy engine configuration types.
//!
//! Defines a YAML DSL for flexible policy rules with conditions and actions.
//! Policies are evaluated per-request based on priority, first-match-stops.

use serde::{Deserialize, Serialize};

/// Top-level policy configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyConfig {
    /// Policy rules, evaluated in priority order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<PolicyRule>>,

    /// Default action when no rule matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_action: Option<PolicyAction>,
}

/// A single policy rule with conditions and actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRule {
    /// Rule name for identification and logging.
    pub name: String,

    /// Priority (higher = evaluated first). Default: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i32>,

    /// Whether this rule is enabled. Default: true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Conditions that must ALL be true for this rule to match.
    pub conditions: Vec<PolicyCondition>,

    /// Actions to execute when all conditions match.
    pub actions: Vec<PolicyAction>,
}

/// A condition in a policy rule.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PolicyCondition {
    /// Match when model equals a specific value.
    ModelIs {
        model: String,
    },
    /// Match when model is in a list.
    ModelIn {
        models: Vec<String>,
    },
    /// Match when provider equals a specific value.
    ProviderIs {
        provider: String,
    },
    /// Match when provider is in a list.
    ProviderIn {
        providers: Vec<String>,
    },
    /// Match when route equals a specific value.
    RouteIs {
        route: String,
    },
    /// Match when input contains PII of specified types.
    InputContainsPii {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pii_types: Option<Vec<String>>,
    },
    /// Match when input contains injection attempt.
    InputContainsInjection,
    /// Match when output contains liability risk.
    OutputContainsLiability {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        liability_types: Option<Vec<String>>,
    },
    /// Match when output risk score is above threshold.
    OutputRiskAbove {
        threshold: f64,
    },
    /// Match when estimated cost is above threshold (USD).
    EstimatedCostAbove {
        threshold_usd: f64,
    },
    /// Match when budget usage percentage is above threshold.
    BudgetUsageAbove {
        threshold_percent: f64,
    },
    /// Match when estimated token count is above threshold.
    TokenCountAbove {
        threshold: i32,
    },
    /// Match when client IP is in a range (CIDR notation).
    IpInRange {
        ranges: Vec<String>,
    },
    /// Match when a specific header contains a pattern.
    HeaderContains {
        header: String,
        pattern: String,
    },
    /// Match during specific hours (UTC).
    TimeInRange {
        start_hour: u8,
        end_hour: u8,
    },
}

/// An action to execute when policy conditions match.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PolicyAction {
    /// Block the request with a message.
    Block {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// Require human approval before proceeding.
    RequireApproval,
    /// Redact PII from the content.
    RedactPii {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        types: Option<Vec<String>>,
    },
    /// Inject a disclaimer into the response.
    InjectDisclaimer {
        template: String,
    },
    /// Route to a specific provider/model.
    RouteToProvider {
        provider_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
    /// Downgrade to a cheaper model.
    DowngradeModel {
        from: String,
        to: String,
    },
    /// Flag request for review (non-blocking).
    FlagForReview,
    /// Log an event at specified level.
    LogEvent {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        level: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// Send a webhook notification.
    WebhookNotify {
        url: String,
    },
    /// Set a custom response header.
    SetHeader {
        key: String,
        value: String,
    },
    /// Throttle the request rate.
    ThrottleRate {
        rpm: i32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_policy_config_parse() {
        let yaml = r#"
rules:
  - name: block-medical-advice
    priority: 100
    conditions:
      - type: output_contains_liability
        liability_types:
          - medical_advice
    actions:
      - type: inject_disclaimer
        template: "This is not medical advice."
      - type: flag_for_review

  - name: pii-redaction
    priority: 50
    conditions:
      - type: input_contains_pii
        pii_types:
          - email
          - phone
    actions:
      - type: redact_pii
        types:
          - email
          - phone
"#;
        let config: PolicyConfig = serde_yaml::from_str(yaml).unwrap();
        let rules = config.rules.unwrap();
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].name, "block-medical-advice");
        assert_eq!(rules[0].priority, Some(100));
        assert_eq!(rules[0].conditions.len(), 1);
        assert_eq!(rules[0].actions.len(), 2);
    }

    #[test]
    fn test_all_condition_types() {
        let yaml = r#"
rules:
  - name: test-all-conditions
    conditions:
      - type: model_is
        model: gpt-4
      - type: model_in
        models: [gpt-4, gpt-4o]
      - type: provider_is
        provider: openai
      - type: provider_in
        providers: [openai, anthropic]
      - type: route_is
        route: finance-bot
      - type: input_contains_pii
      - type: input_contains_injection
      - type: output_contains_liability
      - type: output_risk_above
        threshold: 0.8
      - type: estimated_cost_above
        threshold_usd: 1.0
      - type: budget_usage_above
        threshold_percent: 80.0
      - type: token_count_above
        threshold: 10000
      - type: ip_in_range
        ranges: ["10.0.0.0/8"]
      - type: header_contains
        header: X-Custom
        pattern: "test"
      - type: time_in_range
        start_hour: 9
        end_hour: 17
    actions:
      - type: block
        message: "Blocked by policy"
"#;
        let config: PolicyConfig = serde_yaml::from_str(yaml).unwrap();
        let rules = config.rules.unwrap();
        assert_eq!(rules[0].conditions.len(), 15);
    }

    #[test]
    fn test_all_action_types() {
        let yaml = r#"
rules:
  - name: test-all-actions
    conditions:
      - type: model_is
        model: gpt-4
    actions:
      - type: block
        message: "blocked"
      - type: require_approval
      - type: redact_pii
        types: [email]
      - type: inject_disclaimer
        template: "AI generated"
      - type: route_to_provider
        provider_id: prv_123
        model: gpt-3.5-turbo
      - type: downgrade_model
        from: gpt-4
        to: gpt-3.5-turbo
      - type: flag_for_review
      - type: log_event
        level: warn
        message: "Policy triggered"
      - type: webhook_notify
        url: https://hooks.example.com/alert
      - type: set_header
        key: X-Policy
        value: triggered
      - type: throttle_rate
        rpm: 10
"#;
        let config: PolicyConfig = serde_yaml::from_str(yaml).unwrap();
        let rules = config.rules.unwrap();
        assert_eq!(rules[0].actions.len(), 11);
    }

    #[test]
    fn test_policy_action_serde() {
        let action = PolicyAction::Block { message: Some("test".to_string()) };
        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains("block"));
    }
}
