//! Guardrails (security policy) configuration types.
//!
//! This module defines types for input and output guardrails including
//! PII detection, injection detection, sensitive words, moderation, and custom guardrails.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Top-level guardrails configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailsConfig {
    /// Input guardrails (applied before request processing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<InputGuardrails>,

    /// Output guardrails (applied after response).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<OutputGuardrails>,
}

// ============================================================
// Input Guardrails
// ============================================================

/// Input guardrails configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputGuardrails {
    /// PII detection configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pii: Option<PiiConfig>,

    /// Injection detection configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub injection: Option<InjectionConfig>,

    /// Sensitive words filter configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensitive_words: Option<SensitiveWordsConfig>,

    /// Content moderation configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderation: Option<ModerationConfig>,

    /// Custom guardrails (webhooks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<Vec<CustomGuardrail>>,
}

/// PII detection configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PiiConfig {
    /// Whether PII detection is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Action to take when PII is detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<PiiAction>,

    /// PII types to detect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<PiiType>>,

    /// Custom PII patterns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_patterns: Option<Vec<CustomPiiPattern>>,

    /// PII redaction mode (only used when action is Mask).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redaction_mode: Option<PiiRedactionMode>,
}

/// PII detection action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PiiAction {
    /// Block the request.
    Block,
    /// Mask PII data.
    Mask,
    /// Log only, don't modify.
    LogOnly,
}

/// PII redaction mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PiiRedactionMode {
    /// Irreversible masking with indexed placeholders.
    Irreversible,
    /// Reversible masking with encrypted tokens (can be restored in response).
    Reversible,
}

/// PII types that can be detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PiiType {
    Email,
    Phone,
    IdCard,
    CreditCard,
    Address,
    Name,
    Ssn,
    IpAddress,
    Passport,
    DriversLicense,
    BankAccount,
    Dob,
    MedicalRecord,
}

/// Custom PII pattern definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPiiPattern {
    /// Pattern name.
    pub name: String,

    /// Regex pattern.
    pub pattern: String,

    /// Action for this pattern (inherits from parent if not set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<PiiAction>,
}

/// Injection detection configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InjectionConfig {
    /// Whether injection detection is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Action to take when injection is detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<InjectionAction>,

    /// Additional injection patterns to detect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patterns: Option<Vec<String>>,
}

/// Injection detection action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InjectionAction {
    /// Block the request.
    Block,
    /// Log only, don't modify.
    LogOnly,
}

/// Sensitive words filter configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitiveWordsConfig {
    /// Whether sensitive words filter is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Action to take when sensitive words are found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<SensitiveWordsAction>,

    /// Built-in category filters to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin_categories: Option<Vec<SensitiveWordCategory>>,

    /// Custom sensitive words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_words: Option<Vec<String>>,

    /// Reference to a word list by ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_list_id: Option<String>,
}

/// Sensitive words action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensitiveWordsAction {
    /// Block the request.
    Block,
    /// Mask the sensitive words.
    Mask,
}

/// Built-in sensitive word categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensitiveWordCategory {
    Politics,
    Violence,
    Adult,
    Gambling,
    Drugs,
}

/// Content moderation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModerationConfig {
    /// Whether moderation is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Moderation provider to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<ModerationProvider>,

    /// OpenAI moderation configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openai: Option<OpenAiModerationConfig>,

    /// Azure Content Safety configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub azure: Option<AzureModerationConfig>,

    /// Custom moderation webhook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomModerationConfig>,

    /// Action when moderation flags content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ModerationAction>,
}

/// Moderation provider options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModerationProvider {
    Platform,
    Openai,
    Azure,
    Custom,
}

/// OpenAI moderation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAiModerationConfig {
    /// Model to use for moderation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,

    /// Threshold for flagging content (0.0-1.0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

/// Azure Content Safety configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureModerationConfig {
    /// Azure endpoint URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,

    /// API key (supports ${ENV_VAR} syntax).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

/// Custom moderation webhook configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomModerationConfig {
    /// Webhook endpoint URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,

    /// Timeout in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<i32>,

    /// Custom headers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
}

/// Moderation action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModerationAction {
    /// Block the request.
    Block,
    /// Flag but allow.
    Flag,
}

/// Custom guardrail (webhook) configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomGuardrail {
    /// Guardrail name.
    pub name: String,

    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Webhook endpoint URL.
    pub endpoint: String,

    /// HTTP method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,

    /// Timeout in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<i32>,

    /// Custom headers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,

    /// Request body template (Handlebars).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_template: Option<String>,

    /// Response parsing configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<GuardrailResponseConfig>,

    /// Action when guardrail fails (content rejected).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<CustomGuardrailAction>,

    /// Action when webhook times out or errors.
    ///
    /// - `Block` (default for input guardrails): Reject the request if webhook fails.
    /// - `Passthrough` (default for output guardrails): Allow the request if webhook fails.
    ///
    /// If not specified:
    /// - Input guardrails default to `Block` (fail-closed for safety)
    /// - Output guardrails default to `Passthrough` (fail-open, response already generated)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_error: Option<CustomGuardrailAction>,
}

/// Custom guardrail response parsing configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailResponseConfig {
    /// JSON path to the allow/deny boolean field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_field: Option<String>,

    /// JSON path to the error message field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_field: Option<String>,
}

/// Custom guardrail action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomGuardrailAction {
    /// Block the request.
    Block,
    /// Allow the request to pass through.
    Passthrough,
}

// ============================================================
// Output Guardrails
// ============================================================

/// Output guardrails configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputGuardrails {
    /// PII masking configuration for output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pii: Option<OutputPiiConfig>,

    /// Content filter configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_filter: Option<ContentFilterConfig>,

    /// Liability risk detection configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liability: Option<LiabilityConfig>,

    /// Custom output guardrails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<Vec<CustomOutputGuardrail>>,
}

/// Output PII masking configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputPiiConfig {
    /// Whether PII masking is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Action for output PII.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<OutputPiiAction>,

    /// Character to use for masking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask_char: Option<String>,

    /// Number of characters to preserve at start/end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask_length: Option<i32>,
}

/// Output PII action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputPiiAction {
    /// Mask the PII data.
    Mask,
    /// Log only.
    LogOnly,
}

/// Content filter configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentFilterConfig {
    /// Whether content filter is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Categories to block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_categories: Option<Vec<ContentCategory>>,

    /// Action when content is flagged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ContentFilterAction>,
}

/// Content categories for filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentCategory {
    Hate,
    Violence,
    Sexual,
    SelfHarm,
    Harassment,
}

/// Content filter action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentFilterAction {
    /// Block the response.
    Block,
    /// Redact flagged content.
    Redact,
}

/// Custom output guardrail configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomOutputGuardrail {
    /// Guardrail name.
    pub name: String,

    /// Webhook endpoint.
    pub endpoint: String,

    /// Timeout in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<i32>,

    /// Whether to run asynchronously (non-blocking).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#async: Option<bool>,

    /// Action when webhook times out or errors.
    ///
    /// - `Block`: Reject the response if webhook fails.
    /// - `Passthrough` (default): Allow the response if webhook fails.
    ///
    /// Output guardrails default to `Passthrough` (fail-open) since
    /// the response has already been generated by the LLM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_error: Option<CustomGuardrailAction>,
}

// ============================================================
// Liability Detection
// ============================================================

/// Liability risk detection configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiabilityConfig {
    /// Whether liability detection is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Liability types to detect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<LiabilityType>>,

    /// Action to take when liability is detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<LiabilityAction>,

    /// Custom liability patterns (regex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_patterns: Option<Vec<CustomLiabilityPattern>>,

    /// Disclaimer template to inject when action is `inject_disclaimer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disclaimer_template: Option<String>,

    /// Languages to detect (e.g. ["en", "zh"]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
}

/// Types of liability risk that can be detected in AI output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiabilityType {
    /// Price guarantees ("guaranteed lowest price", "we'll match any price").
    PriceGuarantee,
    /// Service promises ("24-hour resolution", "100% satisfaction").
    ServicePromise,
    /// Refund promises ("unconditional refund", "full money back").
    RefundPromise,
    /// Legal advice ("according to law, you can sue").
    LegalAdvice,
    /// Medical advice ("you should take", "this symptom indicates").
    MedicalAdvice,
    /// Financial advice ("you should invest", "guaranteed returns").
    FinancialAdvice,
    /// Insurance claims ("your policy covers", "you are entitled to").
    InsuranceClaim,
    /// Warranty promises ("lifetime warranty", "guaranteed for X years").
    WarrantyPromise,
}

/// Action when liability is detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiabilityAction {
    /// Block the response entirely.
    Block,
    /// Flag for review but allow.
    Flag,
    /// Inject a disclaimer into the response.
    InjectDisclaimer,
    /// Log only, no modification.
    LogOnly,
}

/// Custom liability detection pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomLiabilityPattern {
    /// Pattern name.
    pub name: String,

    /// Regex pattern to match.
    pub pattern: String,

    /// Liability type this pattern belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liability_type: Option<LiabilityType>,

    /// Risk level for this pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<LiabilityRiskLevel>,
}

/// Risk level for liability detections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiabilityRiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guardrails_config_parse() {
        let yaml = r#"
input:
  pii:
    enabled: true
    action: mask
    types:
      - email
      - phone
      - id_card
  injection:
    enabled: true
    action: block
  sensitive_words:
    enabled: true
    action: block
    builtin_categories:
      - politics
output:
  pii:
    enabled: true
    action: mask
  content_filter:
    enabled: true
    block_categories:
      - hate
      - violence
"#;
        let config: GuardrailsConfig = serde_yaml::from_str(yaml).unwrap();
        let input = config.input.unwrap();
        assert_eq!(input.pii.as_ref().unwrap().enabled, Some(true));
        assert_eq!(input.pii.as_ref().unwrap().action, Some(PiiAction::Mask));
        assert_eq!(
            input.injection.as_ref().unwrap().action,
            Some(InjectionAction::Block)
        );

        let output = config.output.unwrap();
        assert_eq!(output.content_filter.as_ref().unwrap().enabled, Some(true));
    }

    #[test]
    fn test_custom_guardrail_parse() {
        let yaml = r#"
input:
  custom:
    - name: "business-rules"
      description: "Business rule validation"
      endpoint: "https://api.example.com/validate"
      method: POST
      timeout_ms: 1000
      action: block
"#;
        let config: GuardrailsConfig = serde_yaml::from_str(yaml).unwrap();
        let custom = config.input.unwrap().custom.unwrap();
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].name, "business-rules");
        assert_eq!(custom[0].action, Some(CustomGuardrailAction::Block));
    }

    #[test]
    fn test_pii_type_serde() {
        let pii_type = PiiType::CreditCard;
        let json = serde_json::to_string(&pii_type).unwrap();
        assert_eq!(json, "\"credit_card\"");

        let dob = PiiType::Dob;
        let json = serde_json::to_string(&dob).unwrap();
        assert_eq!(json, "\"dob\"");

        let mrn = PiiType::MedicalRecord;
        let json = serde_json::to_string(&mrn).unwrap();
        assert_eq!(json, "\"medical_record\"");
    }

    #[test]
    fn test_liability_config_parse() {
        let yaml = r#"
output:
  liability:
    enabled: true
    types:
      - price_guarantee
      - legal_advice
      - medical_advice
      - financial_advice
    action: inject_disclaimer
    disclaimer_template: "This content is AI-generated and should not be relied upon."
    languages:
      - en
      - zh
    custom_patterns:
      - name: "custom-guarantee"
        pattern: "we guarantee.*satisfaction"
        liability_type: service_promise
        risk_level: high
"#;
        let config: GuardrailsConfig = serde_yaml::from_str(yaml).unwrap();
        let output = config.output.unwrap();
        let liability = output.liability.unwrap();
        assert_eq!(liability.enabled, Some(true));
        assert_eq!(liability.action, Some(LiabilityAction::InjectDisclaimer));
        let types = liability.types.unwrap();
        assert_eq!(types.len(), 4);
        assert_eq!(types[0], LiabilityType::PriceGuarantee);
        assert_eq!(types[1], LiabilityType::LegalAdvice);
        let custom = liability.custom_patterns.unwrap();
        assert_eq!(custom.len(), 1);
        assert_eq!(custom[0].risk_level, Some(LiabilityRiskLevel::High));
    }

    #[test]
    fn test_liability_type_serde() {
        let t = LiabilityType::MedicalAdvice;
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(json, "\"medical_advice\"");
    }
}
