//! Prompt handler for system prompt injection.
//!
//! This handler injects system prompts into requests based on RouteConfig.
//! Runs in PRE_FORWARD phase after authentication.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{PromptConfig, SystemPromptConfig, SystemPromptMode};
use airlock_providers::{Message, Role};
use async_trait::async_trait;
use orthic_telemetry::{debug_, info_, metrics};
use std::collections::HashMap;

/// Handler for system prompt injection.
///
/// Injects system prompts based on RouteConfig settings:
/// - Prepend: Add system message before existing messages
/// - Replace: Replace existing system messages
/// - Merge: Intelligently merge platform and user prompts
/// - UserOnly: Only use user's prompt
pub struct PromptHandler;

impl PromptHandler {
    /// Create a new prompt handler.
    pub fn new() -> Self {
        Self
    }

    /// Get prompt config from route auth context.
    fn get_prompt_config(ctx: &PipelineContext) -> Option<PromptConfig> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.prompt.clone())
    }

    /// Apply template variable substitution to content.
    ///
    /// Variables can be strings, numbers, or other JSON values.
    /// Template format: {{variable_name}}
    fn apply_variables(
        content: &str,
        variables: &Option<HashMap<String, serde_json::Value>>,
    ) -> String {
        let Some(vars) = variables else {
            return content.to_string();
        };

        let mut result = content.to_string();
        for (key, value) in vars {
            let pattern = format!("{{{{{}}}}}", key); // {{key}}
            let replacement = match value {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::Bool(b) => b.to_string(),
                serde_json::Value::Null => "".to_string(),
                // For arrays and objects, use JSON representation
                _ => value.to_string(),
            };
            result = result.replace(&pattern, &replacement);
        }
        result
    }

    /// Inject system prompt into messages based on configuration.
    fn inject_system_prompt(
        messages: &[Message],
        config: &SystemPromptConfig,
        variables: &Option<HashMap<String, serde_json::Value>>,
    ) -> Vec<Message> {
        // Get template content, return original if no template
        let template = match &config.template {
            Some(t) => t,
            None => return messages.to_vec(),
        };

        let content = Self::apply_variables(template, variables);
        let system_message = Message {
            role: Role::System,
            content,
        };

        // Check if user override is allowed (default: true)
        let allow_user_override = config.allow_user_override.unwrap_or(true);

        let mode = config.mode.unwrap_or(SystemPromptMode::Prepend);
        match mode {
            SystemPromptMode::Prepend => {
                // Add platform prompt before existing messages
                let mut new_messages = vec![system_message];
                if !allow_user_override {
                    // Remove existing system messages if user override not allowed
                    new_messages.extend(
                        messages
                            .iter()
                            .filter(|m| !matches!(m.role, Role::System))
                            .cloned(),
                    );
                } else {
                    new_messages.extend(messages.iter().cloned());
                }
                new_messages
            }
            SystemPromptMode::Replace => {
                // Replace first system message or prepend if none exists
                let has_system = messages.iter().any(|m| matches!(m.role, Role::System));
                if has_system {
                    let mut replaced = false;
                    messages
                        .iter()
                        .map(|m| {
                            if matches!(m.role, Role::System) && !replaced {
                                replaced = true;
                                system_message.clone()
                            } else if matches!(m.role, Role::System) && !allow_user_override {
                                // Skip additional system messages if user override not allowed
                                Message {
                                    role: Role::System,
                                    content: String::new(),
                                }
                            } else {
                                m.clone()
                            }
                        })
                        .filter(|m| !m.content.is_empty() || !matches!(m.role, Role::System))
                        .collect()
                } else {
                    // No system message exists, prepend
                    let mut new_messages = vec![system_message];
                    new_messages.extend(messages.iter().cloned());
                    new_messages
                }
            }
            SystemPromptMode::Merge => {
                // Merge platform and user system prompts
                let has_system = messages.iter().any(|m| matches!(m.role, Role::System));
                if has_system && allow_user_override {
                    // Combine platform prompt with user's system prompt
                    messages
                        .iter()
                        .map(|m| {
                            if matches!(m.role, Role::System) {
                                Message {
                                    role: Role::System,
                                    content: format!(
                                        "{}\n\n{}",
                                        system_message.content, m.content
                                    ),
                                }
                            } else {
                                m.clone()
                            }
                        })
                        .collect()
                } else {
                    // Just prepend if no user system message or override not allowed
                    let mut new_messages = vec![system_message];
                    new_messages.extend(
                        messages
                            .iter()
                            .filter(|m| !matches!(m.role, Role::System))
                            .cloned(),
                    );
                    new_messages
                }
            }
            SystemPromptMode::UserOnly => {
                // Keep only user's messages, ignore platform prompt
                messages.to_vec()
            }
        }
    }
}

impl Default for PromptHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for PromptHandler {
    fn name(&self) -> &'static str {
        "prompt"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get prompt config from route
        let prompt_config = match Self::get_prompt_config(ctx) {
            Some(config) => config,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no prompt config, skipping"
                );
                return Ok(());
            }
        };

        // Check if system prompt is configured
        let system_prompt = match prompt_config.system_prompt {
            Some(ref sp) => sp,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no system prompt configured, skipping"
                );
                return Ok(());
            }
        };

        // Get original request messages
        let original_messages = match ctx.request() {
            Some(req) => &req.messages,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no request in context, skipping prompt injection"
                );
                return Ok(());
            }
        };

        // Inject system prompt
        let modified_messages = Self::inject_system_prompt(
            original_messages,
            system_prompt,
            &prompt_config.variables,
        );

        let mode = system_prompt.mode.unwrap_or(SystemPromptMode::Prepend);

        // Record prompt metrics
        if let Some(auth) = ctx.auth() {
            let operation = match mode {
                SystemPromptMode::Prepend => "system_prompt_prepend",
                SystemPromptMode::Replace => "system_prompt_replace",
                SystemPromptMode::Merge => "system_prompt_merge",
                SystemPromptMode::UserOnly => "user_override_blocked",
            };
            metrics::record_prompt_operation(
                &auth.api_key.organization_id,
                &auth.api_key.workspace_id,
                &auth.route.id,
                operation,
            );

            // Estimate injected tokens (rough estimate: ~4 chars per token)
            if let Some(template) = &system_prompt.template {
                let injected_tokens = (template.len() / 4) as u32;
                if injected_tokens > 0 {
                    metrics::record_prompt_tokens_injected(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.route.id,
                        "system_prompt",
                        injected_tokens,
                    );
                }
            }
        }

        info_!(
            logid = %ctx.logid,
            original_count = original_messages.len(),
            modified_count = modified_messages.len(),
            mode = ?mode,
            "injected system prompt"
        );

        // Store modified messages in extensions for the forwarder to use
        ctx.insert("modified_messages", modified_messages);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_message(role: Role, content: &str) -> Message {
        Message {
            role,
            content: content.to_string(),
        }
    }

    #[test]
    fn test_apply_variables() {
        let content = "Hello {{name}}, your ID is {{id}}.";
        let mut variables = HashMap::new();
        variables.insert(
            "name".to_string(),
            serde_json::Value::String("Alice".to_string()),
        );
        variables.insert(
            "id".to_string(),
            serde_json::Value::String("12345".to_string()),
        );

        let result = PromptHandler::apply_variables(content, &Some(variables));
        assert_eq!(result, "Hello Alice, your ID is 12345.");
    }

    #[test]
    fn test_apply_variables_with_numbers() {
        let content = "Max tokens: {{max_tokens}}, temperature: {{temp}}";
        let mut variables = HashMap::new();
        variables.insert(
            "max_tokens".to_string(),
            serde_json::Value::Number(serde_json::Number::from(4096)),
        );
        variables.insert(
            "temp".to_string(),
            serde_json::Value::Number(serde_json::Number::from_f64(0.7).unwrap()),
        );

        let result = PromptHandler::apply_variables(content, &Some(variables));
        assert_eq!(result, "Max tokens: 4096, temperature: 0.7");
    }

    #[test]
    fn test_apply_variables_missing() {
        let content = "Hello {{name}}, your ID is {{id}}.";
        let mut variables = HashMap::new();
        variables.insert(
            "name".to_string(),
            serde_json::Value::String("Alice".to_string()),
        );
        // id is missing

        let result = PromptHandler::apply_variables(content, &Some(variables));
        assert_eq!(result, "Hello Alice, your ID is {{id}}.");
    }

    #[test]
    fn test_apply_variables_none() {
        let content = "Hello {{name}}";
        let result = PromptHandler::apply_variables(content, &None);
        assert_eq!(result, "Hello {{name}}");
    }

    #[test]
    fn test_inject_prepend() {
        let messages = vec![
            make_message(Role::User, "Hello"),
            make_message(Role::Assistant, "Hi there"),
        ];
        let config = SystemPromptConfig {
            template: Some("You are a helpful assistant.".to_string()),
            mode: Some(SystemPromptMode::Prepend),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 3);
        assert!(matches!(result[0].role, Role::System));
        assert_eq!(result[0].content, "You are a helpful assistant.");
    }

    #[test]
    fn test_inject_prepend_no_override() {
        let messages = vec![
            make_message(Role::System, "Old system prompt"),
            make_message(Role::User, "Hello"),
        ];
        let config = SystemPromptConfig {
            template: Some("New system prompt".to_string()),
            mode: Some(SystemPromptMode::Prepend),
            allow_user_override: Some(false),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 2);
        assert!(matches!(result[0].role, Role::System));
        assert_eq!(result[0].content, "New system prompt");
        assert!(matches!(result[1].role, Role::User));
    }

    #[test]
    fn test_inject_replace() {
        let messages = vec![
            make_message(Role::System, "Old system prompt"),
            make_message(Role::User, "Hello"),
        ];
        let config = SystemPromptConfig {
            template: Some("New system prompt".to_string()),
            mode: Some(SystemPromptMode::Replace),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 2);
        assert!(matches!(result[0].role, Role::System));
        assert_eq!(result[0].content, "New system prompt");
    }

    #[test]
    fn test_inject_replace_no_existing() {
        let messages = vec![make_message(Role::User, "Hello")];
        let config = SystemPromptConfig {
            template: Some("System prompt".to_string()),
            mode: Some(SystemPromptMode::Replace),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 2);
        assert!(matches!(result[0].role, Role::System));
        assert_eq!(result[0].content, "System prompt");
    }

    #[test]
    fn test_inject_merge() {
        let messages = vec![
            make_message(Role::System, "User's system prompt"),
            make_message(Role::User, "Hello"),
        ];
        let config = SystemPromptConfig {
            template: Some("Platform rules".to_string()),
            mode: Some(SystemPromptMode::Merge),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 2);
        assert!(matches!(result[0].role, Role::System));
        assert!(result[0].content.contains("Platform rules"));
        assert!(result[0].content.contains("User's system prompt"));
    }

    #[test]
    fn test_inject_user_only() {
        let messages = vec![
            make_message(Role::System, "User's system prompt"),
            make_message(Role::User, "Hello"),
        ];
        let config = SystemPromptConfig {
            template: Some("Platform rules (ignored)".to_string()),
            mode: Some(SystemPromptMode::UserOnly),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 2);
        assert!(matches!(result[0].role, Role::System));
        assert_eq!(result[0].content, "User's system prompt");
    }

    #[test]
    fn test_inject_with_variables() {
        let messages = vec![make_message(Role::User, "Hello")];
        let config = SystemPromptConfig {
            template: Some("You are {{role}} helping with {{task}}.".to_string()),
            mode: Some(SystemPromptMode::Prepend),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };
        let mut variables = HashMap::new();
        variables.insert(
            "role".to_string(),
            serde_json::Value::String("an AI assistant".to_string()),
        );
        variables.insert(
            "task".to_string(),
            serde_json::Value::String("coding".to_string()),
        );

        let result = PromptHandler::inject_system_prompt(&messages, &config, &Some(variables));
        assert_eq!(result.len(), 2);
        assert_eq!(
            result[0].content,
            "You are an AI assistant helping with coding."
        );
    }

    #[test]
    fn test_inject_no_template() {
        let messages = vec![make_message(Role::User, "Hello")];
        let config = SystemPromptConfig {
            template: None,
            mode: Some(SystemPromptMode::Prepend),
            allow_user_override: Some(true),
            max_user_length: None,
            blocked_instructions: None,
        };

        let result = PromptHandler::inject_system_prompt(&messages, &config, &None);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].content, "Hello");
    }
}
