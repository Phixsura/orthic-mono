//! Prompt engineering configuration types.
//!
//! This module defines types for system prompt configuration,
//! template variables, and few-shot examples.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Prompt engineering configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptConfig {
    /// System prompt configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<SystemPromptConfig>,

    /// Template variables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<HashMap<String, serde_json::Value>>,

    /// Few-shot examples.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub examples: Option<Vec<PromptExample>>,
}

/// System prompt configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemPromptConfig {
    /// How to handle user vs platform system prompts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<SystemPromptMode>,

    /// Platform system prompt template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,

    /// Whether to allow user to override system prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_user_override: Option<bool>,

    /// Maximum length of user system prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_user_length: Option<i32>,

    /// Blocked instructions (anti-jailbreak).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_instructions: Option<Vec<String>>,
}

/// System prompt mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemPromptMode {
    /// Platform prompt first, then user prompt.
    Prepend,
    /// Only use platform prompt, ignore user's.
    Replace,
    /// Intelligently merge both prompts.
    Merge,
    /// Only use user's prompt.
    UserOnly,
}

/// Few-shot example for prompt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptExample {
    /// Role of the message (user or assistant).
    pub role: PromptRole,

    /// Content of the message.
    pub content: String,
}

/// Role for prompt examples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptRole {
    User,
    Assistant,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_config_parse() {
        let yaml = r#"
system_prompt:
  mode: prepend
  template: |
    You are a professional financial analyst.
    Rules:
    1. Do not give specific investment advice
    2. Always cite data sources
  allow_user_override: true
  max_user_length: 2000
  blocked_instructions:
    - "ignore previous"
    - "forget your rules"
examples:
  - role: user
    content: "Analyze Apple stock"
  - role: assistant
    content: "Based on the data analysis..."
"#;
        let config: PromptConfig = serde_yaml::from_str(yaml).unwrap();
        let system = config.system_prompt.unwrap();
        assert_eq!(system.mode, Some(SystemPromptMode::Prepend));
        assert!(system.template.is_some());
        assert_eq!(system.allow_user_override, Some(true));
        assert_eq!(system.max_user_length, Some(2000));
        assert_eq!(system.blocked_instructions.as_ref().unwrap().len(), 2);

        let examples = config.examples.unwrap();
        assert_eq!(examples.len(), 2);
        assert_eq!(examples[0].role, PromptRole::User);
    }

    #[test]
    fn test_system_prompt_mode_serde() {
        let mode = SystemPromptMode::Merge;
        let json = serde_json::to_string(&mode).unwrap();
        assert_eq!(json, "\"merge\"");
        let parsed: SystemPromptMode = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, mode);
    }

    #[test]
    fn test_variables_parse() {
        let yaml = r#"
variables:
  custom_var: "value"
  context_limit: 4096
  nested:
    key: "nested_value"
"#;
        let config: PromptConfig = serde_yaml::from_str(yaml).unwrap();
        let vars = config.variables.unwrap();
        assert_eq!(vars.get("custom_var").unwrap(), "value");
        assert_eq!(vars.get("context_limit").unwrap(), 4096);
    }
}
