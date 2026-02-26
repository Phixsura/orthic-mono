//! Policy rule evaluator.
//!
//! Evaluates conditions against request context and returns matching actions.

use orthic_route_protocol::{PolicyAction, PolicyCondition, PolicyConfig, PolicyRule};

/// Context data extracted from the pipeline for policy evaluation.
#[derive(Debug, Default)]
pub struct PolicyContext {
    pub model: Option<String>,
    pub provider: Option<String>,
    pub route_id: Option<String>,
    pub pii_detected: bool,
    pub pii_types: Vec<String>,
    pub injection_detected: bool,
    pub liability_detected: bool,
    pub liability_types: Vec<String>,
    pub estimated_cost_usd: Option<f64>,
    pub budget_usage_percent: Option<f64>,
    pub token_count: Option<i32>,
    pub client_ip: Option<String>,
    pub headers: Vec<(String, String)>,
    pub current_hour_utc: u8,
}

/// Result of policy evaluation.
#[derive(Debug)]
pub struct PolicyDecision {
    /// The rule that matched.
    pub rule_name: String,
    /// Actions to execute.
    pub actions: Vec<PolicyAction>,
}

/// Evaluates policy rules against a context.
pub struct PolicyEvaluator;

impl PolicyEvaluator {
    /// Evaluate policy rules against the given context.
    ///
    /// Rules are sorted by priority (higher first), and the first matching rule stops evaluation.
    /// Returns `None` if no rules match.
    pub fn evaluate(config: &PolicyConfig, ctx: &PolicyContext) -> Option<PolicyDecision> {
        let rules = config.rules.as_ref()?;

        // Sort by priority descending
        let mut sorted: Vec<&PolicyRule> = rules.iter().collect();
        sorted.sort_by(|a, b| b.priority.unwrap_or(0).cmp(&a.priority.unwrap_or(0)));

        for rule in sorted {
            if !rule.enabled.unwrap_or(true) {
                continue;
            }

            if Self::all_conditions_match(&rule.conditions, ctx) {
                return Some(PolicyDecision {
                    rule_name: rule.name.clone(),
                    actions: rule.actions.clone(),
                });
            }
        }

        None
    }

    fn all_conditions_match(conditions: &[PolicyCondition], ctx: &PolicyContext) -> bool {
        conditions.iter().all(|c| Self::check_condition(c, ctx))
    }

    fn check_condition(condition: &PolicyCondition, ctx: &PolicyContext) -> bool {
        match condition {
            PolicyCondition::ModelIs { model } => ctx
                .model
                .as_ref()
                .is_some_and(|m| m.eq_ignore_ascii_case(model)),
            PolicyCondition::ModelIn { models } => ctx
                .model
                .as_ref()
                .is_some_and(|m| models.iter().any(|model| m.eq_ignore_ascii_case(model))),
            PolicyCondition::ProviderIs { provider } => ctx
                .provider
                .as_ref()
                .is_some_and(|p| p.eq_ignore_ascii_case(provider)),
            PolicyCondition::ProviderIn { providers } => ctx
                .provider
                .as_ref()
                .is_some_and(|p| providers.iter().any(|prov| p.eq_ignore_ascii_case(prov))),
            PolicyCondition::RouteIs { route } => ctx.route_id.as_ref().is_some_and(|r| r == route),
            PolicyCondition::InputContainsPii { pii_types } => {
                if !ctx.pii_detected {
                    return false;
                }
                match pii_types {
                    Some(types) if !types.is_empty() => {
                        types.iter().any(|t| ctx.pii_types.contains(t))
                    }
                    _ => true, // Any PII detected
                }
            }
            PolicyCondition::InputContainsInjection => ctx.injection_detected,
            PolicyCondition::OutputContainsLiability { liability_types } => {
                if !ctx.liability_detected {
                    return false;
                }
                match liability_types {
                    Some(types) if !types.is_empty() => {
                        types.iter().any(|t| ctx.liability_types.contains(t))
                    }
                    _ => true,
                }
            }
            PolicyCondition::OutputRiskAbove { threshold } => {
                // Risk score could be derived from liability findings
                ctx.liability_detected && threshold < &1.0
            }
            PolicyCondition::EstimatedCostAbove { threshold_usd } => {
                ctx.estimated_cost_usd.is_some_and(|c| c > *threshold_usd)
            }
            PolicyCondition::BudgetUsageAbove { threshold_percent } => ctx
                .budget_usage_percent
                .is_some_and(|u| u > *threshold_percent),
            PolicyCondition::TokenCountAbove { threshold } => {
                ctx.token_count.is_some_and(|t| t > *threshold)
            }
            PolicyCondition::IpInRange { ranges } => {
                // Simple prefix match for now; full CIDR can be added later
                ctx.client_ip.as_ref().is_some_and(|ip| {
                    ranges.iter().any(|range| {
                        if let Some(prefix) = range.split('/').next() {
                            ip.starts_with(
                                prefix
                                    .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
                                    .trim_end_matches('.'),
                            )
                        } else {
                            ip == range
                        }
                    })
                })
            }
            PolicyCondition::HeaderContains { header, pattern } => ctx
                .headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case(header) && v.contains(pattern.as_str())),
            PolicyCondition::TimeInRange {
                start_hour,
                end_hour,
            } => {
                if start_hour <= end_hour {
                    ctx.current_hour_utc >= *start_hour && ctx.current_hour_utc < *end_hour
                } else {
                    // Wraps midnight: e.g., 22-06 means 22,23,0,1,2,3,4,5
                    ctx.current_hour_utc >= *start_hour || ctx.current_hour_utc < *end_hour
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config(yaml: &str) -> PolicyConfig {
        serde_yaml::from_str(yaml).unwrap()
    }

    #[test]
    fn test_model_is_condition() {
        let config = make_config(
            r#"
rules:
  - name: block-gpt4
    conditions:
      - type: model_is
        model: gpt-4
    actions:
      - type: block
        message: "GPT-4 not allowed"
"#,
        );
        let ctx = PolicyContext {
            model: Some("gpt-4".to_string()),
            ..Default::default()
        };
        let decision = PolicyEvaluator::evaluate(&config, &ctx).unwrap();
        assert_eq!(decision.rule_name, "block-gpt4");
    }

    #[test]
    fn test_no_match_returns_none() {
        let config = make_config(
            r#"
rules:
  - name: block-gpt4
    conditions:
      - type: model_is
        model: gpt-4
    actions:
      - type: block
"#,
        );
        let ctx = PolicyContext {
            model: Some("gpt-3.5-turbo".to_string()),
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx).is_none());
    }

    #[test]
    fn test_priority_ordering() {
        let config = make_config(
            r#"
rules:
  - name: low-priority
    priority: 10
    conditions:
      - type: model_is
        model: gpt-4
    actions:
      - type: flag_for_review
  - name: high-priority
    priority: 100
    conditions:
      - type: model_is
        model: gpt-4
    actions:
      - type: block
        message: "blocked"
"#,
        );
        let ctx = PolicyContext {
            model: Some("gpt-4".to_string()),
            ..Default::default()
        };
        let decision = PolicyEvaluator::evaluate(&config, &ctx).unwrap();
        assert_eq!(decision.rule_name, "high-priority");
    }

    #[test]
    fn test_pii_condition() {
        let config = make_config(
            r#"
rules:
  - name: pii-block
    conditions:
      - type: input_contains_pii
        pii_types: [email]
    actions:
      - type: block
"#,
        );
        let ctx = PolicyContext {
            pii_detected: true,
            pii_types: vec!["email".to_string()],
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx).is_some());

        let ctx_no_match = PolicyContext {
            pii_detected: true,
            pii_types: vec!["phone".to_string()],
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx_no_match).is_none());
    }

    #[test]
    fn test_multiple_conditions_all_must_match() {
        let config = make_config(
            r#"
rules:
  - name: combined
    conditions:
      - type: model_is
        model: gpt-4
      - type: token_count_above
        threshold: 1000
    actions:
      - type: block
"#,
        );
        // Only model matches
        let ctx1 = PolicyContext {
            model: Some("gpt-4".to_string()),
            token_count: Some(500),
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx1).is_none());

        // Both match
        let ctx2 = PolicyContext {
            model: Some("gpt-4".to_string()),
            token_count: Some(2000),
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx2).is_some());
    }

    #[test]
    fn test_disabled_rule_skipped() {
        let config = make_config(
            r#"
rules:
  - name: disabled-rule
    enabled: false
    conditions:
      - type: model_is
        model: gpt-4
    actions:
      - type: block
"#,
        );
        let ctx = PolicyContext {
            model: Some("gpt-4".to_string()),
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx).is_none());
    }

    #[test]
    fn test_time_range_condition() {
        let config = make_config(
            r#"
rules:
  - name: business-hours
    conditions:
      - type: time_in_range
        start_hour: 9
        end_hour: 17
    actions:
      - type: flag_for_review
"#,
        );
        let ctx_in = PolicyContext {
            current_hour_utc: 12,
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx_in).is_some());

        let ctx_out = PolicyContext {
            current_hour_utc: 20,
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx_out).is_none());
    }

    #[test]
    fn test_header_condition() {
        let config = make_config(
            r#"
rules:
  - name: header-check
    conditions:
      - type: header_contains
        header: X-Custom
        pattern: "test"
    actions:
      - type: log_event
        message: "header matched"
"#,
        );
        let ctx = PolicyContext {
            headers: vec![("X-Custom".to_string(), "this is a test value".to_string())],
            ..Default::default()
        };
        assert!(PolicyEvaluator::evaluate(&config, &ctx).is_some());
    }

    #[test]
    fn test_cost_condition() {
        let config = make_config(
            r#"
rules:
  - name: expensive-request
    conditions:
      - type: estimated_cost_above
        threshold_usd: 0.5
    actions:
      - type: downgrade_model
        from: gpt-4
        to: gpt-3.5-turbo
"#,
        );
        let ctx = PolicyContext {
            estimated_cost_usd: Some(1.0),
            ..Default::default()
        };
        let decision = PolicyEvaluator::evaluate(&config, &ctx).unwrap();
        assert_eq!(decision.rule_name, "expensive-request");
    }
}
