//! Guardrail types and action definitions.

use crate::routing::{InjectionAction, ModerationAction, PiiAction, SensitiveWordsAction};

/// Internal guardrail action type used by handlers.
/// Maps from protocol-specific action enums (PiiAction, InjectionAction, etc.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuardrailAction {
    /// Allow the content through.
    #[default]
    Allow,
    /// Block the request/response.
    Block,
    /// Mask sensitive content.
    Mask,
    /// Log a warning but allow.
    Warn,
}

impl From<PiiAction> for GuardrailAction {
    fn from(action: PiiAction) -> Self {
        match action {
            PiiAction::Block => GuardrailAction::Block,
            PiiAction::Mask => GuardrailAction::Mask,
            PiiAction::LogOnly => GuardrailAction::Warn,
        }
    }
}

impl From<InjectionAction> for GuardrailAction {
    fn from(action: InjectionAction) -> Self {
        match action {
            InjectionAction::Block => GuardrailAction::Block,
            InjectionAction::LogOnly => GuardrailAction::Warn,
        }
    }
}

impl From<SensitiveWordsAction> for GuardrailAction {
    fn from(action: SensitiveWordsAction) -> Self {
        match action {
            SensitiveWordsAction::Block => GuardrailAction::Block,
            SensitiveWordsAction::Mask => GuardrailAction::Mask,
        }
    }
}

impl From<ModerationAction> for GuardrailAction {
    fn from(action: ModerationAction) -> Self {
        match action {
            ModerationAction::Block => GuardrailAction::Block,
            ModerationAction::Flag => GuardrailAction::Warn,
        }
    }
}

/// Result of a guardrail check.
#[derive(Debug, Clone)]
pub struct GuardrailCheckResult {
    /// Whether the check passed.
    pub passed: bool,
    /// Action to take.
    pub action: GuardrailAction,
    /// Reason for the result.
    pub reason: Option<String>,
    /// Findings from the check.
    pub findings: Vec<GuardrailFinding>,
}

impl GuardrailCheckResult {
    /// Create a passing result.
    pub fn pass() -> Self {
        Self {
            passed: true,
            action: GuardrailAction::Allow,
            reason: None,
            findings: Vec::new(),
        }
    }

    /// Create a blocking result.
    pub fn block(reason: impl Into<String>, findings: Vec<GuardrailFinding>) -> Self {
        Self {
            passed: false,
            action: GuardrailAction::Block,
            reason: Some(reason.into()),
            findings,
        }
    }

    /// Create a masking result.
    pub fn mask(findings: Vec<GuardrailFinding>) -> Self {
        Self {
            passed: true,
            action: GuardrailAction::Mask,
            reason: None,
            findings,
        }
    }

    /// Create a warning result.
    pub fn warn(findings: Vec<GuardrailFinding>) -> Self {
        Self {
            passed: true,
            action: GuardrailAction::Warn,
            reason: None,
            findings,
        }
    }
}

/// A single finding from a guardrail check.
/// Fields are populated by guardrail handlers and available for audit logging.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct GuardrailFinding {
    /// Type of the finding (e.g., "pii", "injection", "sensitive_word").
    pub check_type: String,
    /// Category or subtype.
    pub category: String,
    /// Location in the content (if applicable).
    pub location: Option<(usize, usize)>,
    /// Severity level.
    pub severity: String,
}
