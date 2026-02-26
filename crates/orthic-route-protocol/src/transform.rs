//! Transform configuration types.
//!
//! This module defines types for request and response transformations
//! including parameter overrides, constraints, and message preprocessing.

use serde::{Deserialize, Serialize};

/// Top-level transform configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformConfig {
    /// Request transformation configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<RequestTransform>,

    /// Response transformation configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<ResponseTransform>,
}

/// Request transformation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestTransform {
    /// Parameter overrides (forced values).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<RequestParams>,

    /// Parameter constraints (limits, not overrides).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<ParamConstraints>,

    /// Message preprocessing configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub messages: Option<MessagesConfig>,
}

/// Request parameter overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestParams {
    /// Temperature parameter (0.0-2.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,

    /// Maximum tokens in response.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<i32>,

    /// Top-p sampling parameter (0.0-1.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,

    /// Presence penalty (-2.0 to 2.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,

    /// Frequency penalty (-2.0 to 2.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,
}

/// Parameter constraints (min/max limits).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamConstraints {
    /// Temperature constraints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<RangeConstraint>,

    /// Max tokens constraint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<RangeConstraint>,

    /// Top-p constraints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<RangeConstraint>,
}

/// Range constraint with min and max.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RangeConstraint {
    /// Minimum value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,

    /// Maximum value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// Message preprocessing configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessagesConfig {
    /// Maximum number of messages to keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_messages: Option<i32>,

    /// Maximum content length per message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_content_length: Option<i32>,

    /// Maximum total content length across all messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_total_length: Option<i32>,

    /// Truncation strategy when limits are exceeded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncate_strategy: Option<TruncateStrategy>,

    /// Allowed roles in messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_roles: Option<Vec<String>>,
}

/// Truncation strategy for messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TruncateStrategy {
    /// Remove from the end (keep oldest).
    Tail,
    /// Remove from the beginning (keep newest).
    Head,
    /// Remove from the middle (keep oldest and newest).
    Middle,
}

/// Response transformation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseTransform {
    /// Normalize response to OpenAI format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalize: Option<bool>,

    /// Fields to include in response (whitelist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_fields: Option<Vec<String>>,

    /// Fields to exclude from response (blacklist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_fields: Option<Vec<String>>,

    /// JSONata expression for custom transformation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jsonata: Option<String>,

    /// Disclaimer injection configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disclaimer: Option<DisclaimerConfig>,
}

/// Disclaimer injection configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisclaimerConfig {
    /// Whether disclaimer injection is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Disclaimer type (determines the template used).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disclaimer_type: Option<DisclaimerType>,

    /// Custom disclaimer text (overrides template).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_text: Option<String>,

    /// Position where disclaimer is injected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<DisclaimerPosition>,

    /// Only inject when specific conditions are met.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditional: Option<DisclaimerCondition>,
}

/// Built-in disclaimer types with templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisclaimerType {
    /// Legal disclaimer for legal-related content.
    Legal,
    /// Medical disclaimer for health-related content.
    Medical,
    /// Financial disclaimer for financial advice content.
    Financial,
    /// General AI-generated content disclaimer.
    General,
}

/// Where to inject the disclaimer in the response.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisclaimerPosition {
    /// Prepend disclaimer before the response content.
    Prepend,
    /// Append disclaimer after the response content.
    Append,
}

/// Conditions for when to inject disclaimers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisclaimerCondition {
    /// Only inject when liability risk is detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_liability_detected: Option<bool>,

    /// Only inject for specific liability types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liability_types: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transform_config_parse() {
        let yaml = r#"
request:
  params:
    temperature: 0.7
    max_tokens: 4096
  constraints:
    temperature:
      min: 0.0
      max: 1.0
    max_tokens:
      max: 8192
  messages:
    max_messages: 20
    max_content_length: 10000
    truncate_strategy: tail
response:
  normalize: true
  exclude_fields:
    - system_fingerprint
    - service_tier
"#;
        let config: TransformConfig = serde_yaml::from_str(yaml).unwrap();
        let request = config.request.unwrap();
        assert_eq!(request.params.as_ref().unwrap().temperature, Some(0.7));
        assert_eq!(request.params.as_ref().unwrap().max_tokens, Some(4096));
        assert_eq!(
            request
                .constraints
                .as_ref()
                .unwrap()
                .temperature
                .as_ref()
                .unwrap()
                .max,
            Some(1.0)
        );
        assert_eq!(
            request.messages.as_ref().unwrap().truncate_strategy,
            Some(TruncateStrategy::Tail)
        );

        let response = config.response.unwrap();
        assert_eq!(response.normalize, Some(true));
        assert_eq!(response.exclude_fields.unwrap().len(), 2);
    }

    #[test]
    fn test_truncate_strategy_serde() {
        let strategy = TruncateStrategy::Middle;
        let json = serde_json::to_string(&strategy).unwrap();
        assert_eq!(json, "\"middle\"");
    }

    #[test]
    fn test_disclaimer_config_parse() {
        let yaml = r#"
response:
  disclaimer:
    enabled: true
    disclaimer_type: medical
    position: append
    conditional:
      on_liability_detected: true
"#;
        let config: TransformConfig = serde_yaml::from_str(yaml).unwrap();
        let response = config.response.unwrap();
        let disclaimer = response.disclaimer.unwrap();
        assert_eq!(disclaimer.enabled, Some(true));
        assert_eq!(disclaimer.disclaimer_type, Some(DisclaimerType::Medical));
        assert_eq!(disclaimer.position, Some(DisclaimerPosition::Append));
        assert!(disclaimer
            .conditional
            .unwrap()
            .on_liability_detected
            .unwrap());
    }

    #[test]
    fn test_disclaimer_type_serde() {
        let dt = DisclaimerType::Financial;
        let json = serde_json::to_string(&dt).unwrap();
        assert_eq!(json, "\"financial\"");

        let parsed: DisclaimerType = serde_json::from_str("\"legal\"").unwrap();
        assert_eq!(parsed, DisclaimerType::Legal);
    }

    #[test]
    fn test_disclaimer_position_serde() {
        let pos = DisclaimerPosition::Prepend;
        let json = serde_json::to_string(&pos).unwrap();
        assert_eq!(json, "\"prepend\"");

        let parsed: DisclaimerPosition = serde_json::from_str("\"append\"").unwrap();
        assert_eq!(parsed, DisclaimerPosition::Append);
    }

    #[test]
    fn test_disclaimer_custom_text() {
        let yaml = r#"
response:
  disclaimer:
    enabled: true
    custom_text: "Custom disclaimer text here."
    position: prepend
"#;
        let config: TransformConfig = serde_yaml::from_str(yaml).unwrap();
        let disclaimer = config.response.unwrap().disclaimer.unwrap();
        assert_eq!(
            disclaimer.custom_text.as_deref(),
            Some("Custom disclaimer text here.")
        );
        assert_eq!(disclaimer.position, Some(DisclaimerPosition::Prepend));
        assert!(disclaimer.disclaimer_type.is_none());
    }

    #[test]
    fn test_disclaimer_conditional_with_types() {
        let yaml = r#"
response:
  disclaimer:
    conditional:
      on_liability_detected: true
      liability_types:
        - medical_advice
        - legal_advice
"#;
        let config: TransformConfig = serde_yaml::from_str(yaml).unwrap();
        let cond = config
            .response
            .unwrap()
            .disclaimer
            .unwrap()
            .conditional
            .unwrap();
        assert!(cond.on_liability_detected.unwrap());
        let types = cond.liability_types.unwrap();
        assert_eq!(types.len(), 2);
        assert_eq!(types[0], "medical_advice");
        assert_eq!(types[1], "legal_advice");
    }

    #[test]
    fn test_jsonata_transform() {
        let yaml = r#"
response:
  jsonata: |
    {
      "text": choices[0].message.content,
      "tokens": usage.total_tokens,
      "model": model
    }
"#;
        let config: TransformConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(config.response.unwrap().jsonata.is_some());
    }
}
