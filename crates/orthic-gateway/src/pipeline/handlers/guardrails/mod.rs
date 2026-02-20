//! Guardrails handlers for input and output security checks.
//!
//! These handlers use the RouteConfig-based guardrails configuration
//! to perform security checks on requests and responses.
//!
//! Includes support for:
//! - Built-in detection (PII, injection, sensitive words)
//! - Custom webhook validation (HTTP calls to external services)
//! - Third-party moderation APIs (OpenAI, Azure)

mod input;
mod output;
mod types;
mod webhook;

pub use input::InputGuardrailHandler;
pub use output::OutputGuardrailHandler;
#[allow(unused_imports)]
pub use types::{GuardrailAction, GuardrailCheckResult, GuardrailFinding};
#[allow(unused_imports)]
pub use webhook::{
    WebhookClient, WebhookConfig, WebhookError, WebhookFinding, WebhookRequest, WebhookResponse,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guardrail_check_result_pass() {
        let result = GuardrailCheckResult::pass();
        assert!(result.passed);
        assert!(result.findings.is_empty());
    }

    #[test]
    fn test_guardrail_check_result_block() {
        let findings = vec![GuardrailFinding {
            check_type: "test".to_string(),
            category: "test".to_string(),
            location: None,
            severity: "high".to_string(),
        }];
        let result = GuardrailCheckResult::block("test reason", findings);
        assert!(!result.passed);
        assert_eq!(result.action, GuardrailAction::Block);
        assert!(result.reason.is_some());
        assert_eq!(result.findings.len(), 1);
    }

    #[test]
    fn test_action_conversions() {
        use crate::routing::{InjectionAction, PiiAction};

        assert_eq!(
            GuardrailAction::from(PiiAction::Block),
            GuardrailAction::Block
        );
        assert_eq!(
            GuardrailAction::from(PiiAction::Mask),
            GuardrailAction::Mask
        );
        assert_eq!(
            GuardrailAction::from(PiiAction::LogOnly),
            GuardrailAction::Warn
        );
        assert_eq!(
            GuardrailAction::from(InjectionAction::Block),
            GuardrailAction::Block
        );
        assert_eq!(
            GuardrailAction::from(InjectionAction::LogOnly),
            GuardrailAction::Warn
        );
    }
}
