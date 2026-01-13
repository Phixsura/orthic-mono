//! Guardrails handlers for input and output security checks.
//!
//! These handlers use the RouteConfig-based guardrails configuration
//! to perform security checks on requests and responses.
//!
//! Includes support for:
//! - Built-in detection (PII, injection, sensitive words)
//! - Custom webhook validation (HTTP calls to external services)
//! - Third-party moderation APIs (OpenAI, Azure)

use crate::filter::{
    InjectionDetector, OpenAIModerator, PiiDetection, SensitiveWordFilter, SimplePiiDetector,
};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{
    CustomGuardrail, InjectionAction, InputGuardrails, ModerationAction, ModerationConfig,
    ModerationProvider, OutputGuardrails, PiiAction, PiiType, SensitiveWordsAction,
};
use async_trait::async_trait;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use orthic_telemetry::{debug_, error_, info_, metrics, warn_};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

// =============================================================================
// Internal Action Types
// =============================================================================

/// Internal guardrail action type used by handlers.
/// Maps from protocol-specific action enums (PiiAction, InjectionAction, etc.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardrailAction {
    /// Allow the content through.
    Allow,
    /// Block the request/response.
    Block,
    /// Mask sensitive content.
    Mask,
    /// Log a warning but allow.
    Warn,
}

impl Default for GuardrailAction {
    fn default() -> Self {
        Self::Allow
    }
}

// Conversion from protocol action types to internal action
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

// =============================================================================
// Webhook Client
// =============================================================================

type HttpsConnector = hyper_rustls::HttpsConnector<HttpConnector>;
type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Internal webhook configuration built from CustomGuardrail.
#[derive(Debug, Clone)]
pub struct WebhookConfig {
    pub url: String,
    pub method: String,
    pub timeout_ms: u64,
    pub headers: HashMap<String, String>,
}

impl From<&CustomGuardrail> for WebhookConfig {
    fn from(guardrail: &CustomGuardrail) -> Self {
        Self {
            url: guardrail.endpoint.clone(),
            method: guardrail.method.clone().unwrap_or_else(|| "POST".to_string()),
            timeout_ms: guardrail.timeout_ms.unwrap_or(5000) as u64,
            headers: guardrail.headers.clone().unwrap_or_default(),
        }
    }
}

/// Request body sent to webhook endpoints.
#[derive(Debug, Clone, Serialize)]
pub struct WebhookRequest {
    /// The content being validated.
    pub content: String,
    /// Type of check: "input" or "output".
    pub check_type: String,
    /// Log ID for correlation (34-char unique ID).
    pub logid: String,
    /// Route ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    /// Additional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

/// Response expected from webhook endpoints.
#[derive(Debug, Clone, Deserialize)]
pub struct WebhookResponse {
    /// Whether the content is allowed.
    #[serde(default = "default_true")]
    pub allowed: bool,
    /// Action to take if not allowed.
    #[serde(default)]
    pub action: Option<String>,
    /// Reason for rejection.
    #[serde(default)]
    pub reason: Option<String>,
    /// Findings/details.
    #[serde(default)]
    pub findings: Vec<WebhookFinding>,
}

fn default_true() -> bool {
    true
}

/// A finding returned by the webhook.
#[derive(Debug, Clone, Deserialize)]
pub struct WebhookFinding {
    /// Type of finding.
    #[serde(rename = "type", default)]
    pub finding_type: String,
    /// Category.
    #[serde(default)]
    pub category: String,
    /// Severity.
    #[serde(default)]
    pub severity: String,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
}

/// HTTP client for webhook calls.
#[derive(Clone)]
pub struct WebhookClient {
    client: Arc<HttpClient>,
}

impl WebhookClient {
    /// Create a new webhook client.
    pub fn new() -> Self {
        let mut http_connector = HttpConnector::new();
        http_connector.enforce_http(false);
        http_connector.set_connect_timeout(Some(Duration::from_secs(5)));

        let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        let client = Client::builder(TokioExecutor::new()).build(https_connector);

        Self {
            client: Arc::new(client),
        }
    }

    /// Call a webhook endpoint.
    pub async fn call(
        &self,
        config: &WebhookConfig,
        request: &WebhookRequest,
    ) -> Result<WebhookResponse, WebhookError> {
        let body =
            serde_json::to_vec(request).map_err(|e| WebhookError::Serialize(e.to_string()))?;

        let timeout_duration = Duration::from_millis(config.timeout_ms);

        // Build request
        let mut builder = hyper::Request::builder()
            .method(config.method.as_str())
            .uri(&config.url)
            .header("content-type", "application/json");

        // Add custom headers
        for (key, value) in &config.headers {
            builder = builder.header(key.as_str(), value.as_str());
        }

        let http_request = builder
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| WebhookError::Request(e.to_string()))?;

        debug_!(
            url = %config.url,
            method = %config.method,
            timeout_ms = config.timeout_ms,
            "calling webhook"
        );

        // Send request with timeout
        let response = timeout(timeout_duration, self.client.request(http_request))
            .await
            .map_err(|_| WebhookError::Timeout)?
            .map_err(|e| WebhookError::Request(e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .collect()
                .await
                .map_err(|e| WebhookError::Request(e.to_string()))?
                .to_bytes();
            return Err(WebhookError::HttpStatus(
                status.as_u16(),
                String::from_utf8_lossy(&body).to_string(),
            ));
        }

        // Parse response
        let body = response
            .collect()
            .await
            .map_err(|e| WebhookError::Request(e.to_string()))?
            .to_bytes();

        serde_json::from_slice(&body).map_err(|e| {
            WebhookError::Deserialize(format!(
                "{}: {}",
                e,
                String::from_utf8_lossy(&body)
            ))
        })
    }
}

impl Default for WebhookClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors that can occur during webhook calls.
#[derive(Debug, Clone)]
pub enum WebhookError {
    /// Request serialization failed.
    Serialize(String),
    /// Request building or sending failed.
    Request(String),
    /// Request timed out.
    Timeout,
    /// Non-success HTTP status.
    HttpStatus(u16, String),
    /// Response deserialization failed.
    Deserialize(String),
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
#[derive(Debug, Clone)]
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

/// Input guardrails handler.
///
/// Runs security checks on incoming requests based on RouteConfig.
/// Checks run in priority order:
/// 1. Injection detection (highest priority)
/// 2. PII detection
/// 3. Sensitive word detection
/// 4. Custom webhooks (if configured)
/// 5. Content moderation (OpenAI API)
pub struct InputGuardrailHandler {
    pii_detector: Option<Arc<dyn PiiDetection>>,
    injection_detector: Arc<InjectionDetector>,
    sensitive_filter: Arc<SensitiveWordFilter>,
    webhook_client: Option<Arc<WebhookClient>>,
    /// OpenAI API key for moderation (optional).
    openai_api_key: Option<String>,
}

impl InputGuardrailHandler {
    /// Create a new input guardrail handler with default detectors.
    pub fn new() -> Self {
        Self {
            pii_detector: None,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            webhook_client: None,
            openai_api_key: None,
        }
    }

    /// Create handler with a PII detector.
    pub fn with_pii_detector(pii_detector: Arc<dyn PiiDetection>) -> Self {
        Self {
            pii_detector: Some(pii_detector),
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            webhook_client: None,
            openai_api_key: None,
        }
    }

    /// Create handler with an optional PII detector.
    pub fn with_optional_pii_detector(pii_detector: Option<Arc<dyn PiiDetection>>) -> Self {
        Self {
            pii_detector,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            webhook_client: None,
            openai_api_key: None,
        }
    }

    /// Create handler with all custom components.
    pub fn with_components(
        pii_detector: Option<Arc<dyn PiiDetection>>,
        injection_detector: Arc<InjectionDetector>,
        sensitive_filter: Arc<SensitiveWordFilter>,
    ) -> Self {
        Self {
            pii_detector,
            injection_detector,
            sensitive_filter,
            webhook_client: None,
            openai_api_key: None,
        }
    }

    /// Create handler with a shared webhook client.
    pub fn with_webhook_client(client: Arc<WebhookClient>) -> Self {
        Self {
            pii_detector: None,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            webhook_client: Some(client),
            openai_api_key: None,
        }
    }

    /// Extract text content from the request for filtering.
    fn extract_content(ctx: &PipelineContext) -> Option<String> {
        ctx.request().map(|req| {
            req.messages
                .iter()
                .map(|m| m.content.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
    }

    /// Get input guardrails config from route auth context.
    fn get_input_guardrails(ctx: &PipelineContext) -> Option<InputGuardrails> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.guardrails.as_ref())
            .and_then(|g| g.input.clone())
    }

    /// Check for prompt injection.
    async fn check_injection(
        &self,
        content: &str,
        config: &crate::routing::InjectionConfig,
    ) -> GuardrailCheckResult {
        if !config.enabled.unwrap_or(false) {
            return GuardrailCheckResult::pass();
        }

        let matches = self.injection_detector.detect(content);
        if matches.is_empty() {
            return GuardrailCheckResult::pass();
        }

        let findings: Vec<_> = matches
            .iter()
            .map(|m| GuardrailFinding {
                check_type: "injection".to_string(),
                category: m.pattern.clone(),
                location: None, // InjectionMatch doesn't track location
                severity: "high".to_string(),
            })
            .collect();

        let action: GuardrailAction = config
            .action
            .map(GuardrailAction::from)
            .unwrap_or(GuardrailAction::Block);

        match action {
            GuardrailAction::Block => {
                GuardrailCheckResult::block("prompt injection detected", findings)
            }
            GuardrailAction::Warn => GuardrailCheckResult::warn(findings),
            GuardrailAction::Mask => GuardrailCheckResult::mask(findings),
            GuardrailAction::Allow => GuardrailCheckResult::pass(),
        }
    }

    /// Check for PII.
    ///
    /// Uses external detector if available, otherwise falls back to built-in
    /// SimplePiiDetector based on RouteConfig's PII types.
    async fn check_pii(
        &self,
        content: &str,
        config: &crate::routing::PiiConfig,
    ) -> GuardrailCheckResult {
        if !config.enabled.unwrap_or(false) {
            return GuardrailCheckResult::pass();
        }

        let config_types = config.types.as_ref();

        // Use external detector if available, otherwise use built-in SimplePiiDetector
        let matches = if let Some(detector) = &self.pii_detector {
            // External detector (database-driven)
            let all_matches = detector.detect_pii(content).await;
            // Filter by configured types if specified
            if config_types.map_or(true, |v| v.is_empty()) {
                all_matches
            } else {
                all_matches
                    .into_iter()
                    .filter(|m| {
                        config_types
                            .unwrap()
                            .iter()
                            .any(|t| matches_pii_type(t, &m.rule_name))
                    })
                    .collect()
            }
        } else {
            // Built-in SimplePiiDetector based on config types
            let types = if config_types.map_or(true, |v| v.is_empty()) {
                // Default to common types
                vec![
                    PiiType::Email,
                    PiiType::Phone,
                    PiiType::CreditCard,
                    PiiType::Ssn,
                ]
            } else {
                config_types.unwrap().clone()
            };
            let simple_detector = SimplePiiDetector::new(types);
            simple_detector.detect(content)
        };

        if matches.is_empty() {
            return GuardrailCheckResult::pass();
        }

        let findings: Vec<_> = matches
            .iter()
            .map(|m| GuardrailFinding {
                check_type: "pii".to_string(),
                category: m.rule_name.clone(),
                location: Some((m.start, m.end)),
                severity: "medium".to_string(),
            })
            .collect();

        let action: GuardrailAction = config
            .action
            .map(GuardrailAction::from)
            .unwrap_or(GuardrailAction::Mask);

        match action {
            GuardrailAction::Block => GuardrailCheckResult::block("PII detected", findings),
            GuardrailAction::Mask => GuardrailCheckResult::mask(findings),
            GuardrailAction::Warn => GuardrailCheckResult::warn(findings),
            GuardrailAction::Allow => GuardrailCheckResult::pass(),
        }
    }

    /// Check for sensitive words.
    async fn check_sensitive_words(
        &self,
        content: &str,
        config: &crate::routing::SensitiveWordsConfig,
    ) -> GuardrailCheckResult {
        if !config.enabled.unwrap_or(false) {
            return GuardrailCheckResult::pass();
        }

        // Check if any words are configured
        let has_custom_words = config
            .custom_words
            .as_ref()
            .map_or(false, |v| !v.is_empty());
        let has_builtin_categories = config
            .builtin_categories
            .as_ref()
            .map_or(false, |v| !v.is_empty());

        if !has_custom_words && !has_builtin_categories {
            return GuardrailCheckResult::pass();
        }

        // Use the default filter for now
        // In future, we could build a custom filter from config.custom_words
        let words = self.sensitive_filter.find_all(content);
        if words.is_empty() {
            return GuardrailCheckResult::pass();
        }

        let findings: Vec<_> = words
            .iter()
            .map(|w| GuardrailFinding {
                check_type: "sensitive_word".to_string(),
                category: w.clone(),
                location: None,
                severity: "medium".to_string(),
            })
            .collect();

        let action: GuardrailAction = config
            .action
            .map(GuardrailAction::from)
            .unwrap_or(GuardrailAction::Block);

        match action {
            GuardrailAction::Block => {
                GuardrailCheckResult::block("sensitive words detected", findings)
            }
            GuardrailAction::Mask => GuardrailCheckResult::mask(findings),
            GuardrailAction::Warn => GuardrailCheckResult::warn(findings),
            GuardrailAction::Allow => GuardrailCheckResult::pass(),
        }
    }

    /// Check content via custom guardrail webhook.
    async fn check_custom_guardrail(
        &self,
        content: &str,
        guardrail: &CustomGuardrail,
        ctx: &PipelineContext,
    ) -> GuardrailCheckResult {
        let client = match &self.webhook_client {
            Some(c) => c,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    "custom guardrail configured but no webhook client available"
                );
                return GuardrailCheckResult::pass();
            }
        };

        let webhook_config = WebhookConfig::from(guardrail);

        // Build webhook request
        let route_id = ctx.auth().map(|a| a.route.id.clone());
        let webhook_request = WebhookRequest {
            content: content.to_string(),
            check_type: "input".to_string(),
            logid: ctx.logid.clone(),
            route_id,
            metadata: None,
        };

        // Call webhook
        match client.call(&webhook_config, &webhook_request).await {
            Ok(response) => {
                if response.allowed {
                    debug_!(
                        logid = %ctx.logid,
                        name = %guardrail.name,
                        "custom guardrail allowed content"
                    );

                    // Convert findings if any (for warning/info)
                    if !response.findings.is_empty() {
                        let findings: Vec<_> = response
                            .findings
                            .iter()
                            .map(|f| GuardrailFinding {
                                check_type: "custom".to_string(),
                                category: f.category.clone(),
                                location: None,
                                severity: f.severity.clone(),
                            })
                            .collect();
                        return GuardrailCheckResult::warn(findings);
                    }

                    GuardrailCheckResult::pass()
                } else {
                    info_!(
                        logid = %ctx.logid,
                        name = %guardrail.name,
                        reason = ?response.reason,
                        "custom guardrail rejected content"
                    );

                    let findings: Vec<_> = response
                        .findings
                        .iter()
                        .map(|f| GuardrailFinding {
                            check_type: "custom".to_string(),
                            category: f.category.clone(),
                            location: None,
                            severity: f.severity.clone(),
                        })
                        .collect();

                    GuardrailCheckResult::block(
                        response
                            .reason
                            .unwrap_or_else(|| "custom guardrail rejected".to_string()),
                        findings,
                    )
                }
            }
            Err(WebhookError::Timeout) => {
                warn_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    timeout_ms = webhook_config.timeout_ms,
                    "custom guardrail timeout"
                );
                // Default to block on timeout for safety
                GuardrailCheckResult::block(
                    "custom guardrail timeout",
                    vec![GuardrailFinding {
                        check_type: "custom".to_string(),
                        category: "timeout".to_string(),
                        location: None,
                        severity: "high".to_string(),
                    }],
                )
            }
            Err(e) => {
                error_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    error = ?e,
                    "custom guardrail error"
                );
                // Default to block on error for safety
                GuardrailCheckResult::block(
                    "custom guardrail error",
                    vec![GuardrailFinding {
                        check_type: "custom".to_string(),
                        category: "error".to_string(),
                        location: None,
                        severity: "high".to_string(),
                    }],
                )
            }
        }
    }

    /// Check content via OpenAI Moderation API.
    async fn check_moderation(
        &self,
        content: &str,
        config: &ModerationConfig,
        ctx: &PipelineContext,
    ) -> GuardrailCheckResult {
        if !config.enabled.unwrap_or(false) {
            return GuardrailCheckResult::pass();
        }

        // Only support OpenAI for now
        let provider = config.provider.unwrap_or(ModerationProvider::Openai);
        if provider != ModerationProvider::Openai {
            warn_!(
                logid = %ctx.logid,
                provider = ?provider,
                "unsupported moderation provider, skipping"
            );
            return GuardrailCheckResult::pass();
        }

        // Need API key
        let api_key = match &self.openai_api_key {
            Some(key) => key,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "OpenAI moderation configured but no API key available"
                );
                return GuardrailCheckResult::pass();
            }
        };

        // Build moderator with config
        let mut moderator = OpenAIModerator::new(api_key);

        // Apply OpenAI-specific config
        if let Some(ref openai_config) = config.openai {
            if let Some(ref model) = openai_config.model {
                moderator = moderator.with_model(model);
            }
            if let Some(threshold) = openai_config.threshold {
                if threshold > 0.0 {
                    moderator = moderator.with_threshold(threshold);
                }
            }
        }

        debug_!(
            logid = %ctx.logid,
            content_len = content.len(),
            "calling OpenAI moderation API"
        );

        match moderator.check(content).await {
            Ok(result) => {
                if result.flagged {
                    info_!(
                        logid = %ctx.logid,
                        summary = %result.summary(),
                        "content flagged by moderation"
                    );

                    let findings: Vec<_> = result
                        .flags
                        .iter()
                        .map(|f| GuardrailFinding {
                            check_type: "moderation".to_string(),
                            category: f.category.api_name().to_string(),
                            location: None,
                            severity: if f.score > 0.8 {
                                "high".to_string()
                            } else if f.score > 0.5 {
                                "medium".to_string()
                            } else {
                                "low".to_string()
                            },
                        })
                        .collect();

                    let action: GuardrailAction = config
                        .action
                        .map(GuardrailAction::from)
                        .unwrap_or(GuardrailAction::Block);

                    match action {
                        GuardrailAction::Block => {
                            GuardrailCheckResult::block("harmful content detected", findings)
                        }
                        GuardrailAction::Warn => GuardrailCheckResult::warn(findings),
                        GuardrailAction::Mask => GuardrailCheckResult::mask(findings),
                        GuardrailAction::Allow => GuardrailCheckResult::pass(),
                    }
                } else {
                    debug_!(
                        logid = %ctx.logid,
                        "content passed moderation"
                    );
                    GuardrailCheckResult::pass()
                }
            }
            Err(e) => {
                error_!(
                    logid = %ctx.logid,
                    error = ?e,
                    "moderation API error"
                );
                // On error, allow through (fail-open)
                GuardrailCheckResult::pass()
            }
        }
    }
}

impl Default for InputGuardrailHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for InputGuardrailHandler {
    fn name(&self) -> &'static str {
        "input_guardrails"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get guardrails config from route
        let guardrails = match Self::get_input_guardrails(ctx) {
            Some(g) => g,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no input guardrails configured, skipping"
                );
                return Ok(());
            }
        };

        // Check if any guardrails are enabled
        let has_checks = guardrails.pii.as_ref().map_or(false, |p| p.enabled.unwrap_or(false))
            || guardrails
                .injection
                .as_ref()
                .map_or(false, |i| i.enabled.unwrap_or(false))
            || guardrails
                .sensitive_words
                .as_ref()
                .map_or(false, |s| s.enabled.unwrap_or(false))
            || guardrails
                .moderation
                .as_ref()
                .map_or(false, |m| m.enabled.unwrap_or(false))
            || guardrails
                .custom
                .as_ref()
                .map_or(false, |c| !c.is_empty());

        if !has_checks {
            debug_!(
                logid = %ctx.logid,
                "no input guardrails enabled, skipping"
            );
            return Ok(());
        }

        // Extract content
        let content = match Self::extract_content(ctx) {
            Some(c) if !c.is_empty() => c,
            _ => return Ok(()), // No content to check
        };

        debug_!(
            logid = %ctx.logid,
            content_length = content.len(),
            "running input guardrails"
        );

        let mut total_findings = 0;

        // Get workspace_id and route_id for metrics
        let (org_id, workspace_id, route_id) = ctx
            .auth()
            .map(|a| (
                a.api_key.organization_id.clone(),
                a.api_key.workspace_id.clone(),
                a.route.id.clone(),
            ))
            .unwrap_or_default();

        // Helper to record guardrail metrics
        let record_guardrail_metric = |guard_type: &str, result: &str, action: &str| {
            let labels = metrics::GuardrailLabels {
                org_id: &org_id,
                workspace_id: &workspace_id,
                route_id: &route_id,
                stage: "input",
                guard_type,
                guard_name: guard_type,
                action,
                result,
            };
            metrics::record_guardrail(&labels);
        };

        // 1. Injection detection (highest priority)
        if let Some(ref injection_config) = guardrails.injection {
            let start = std::time::Instant::now();
            let result = self.check_injection(&content, injection_config).await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(&org_id, &workspace_id, &route_id, "input", "injection", duration);

            if !result.passed {
                record_guardrail_metric("injection", "triggered", "block");
                warn_!(
                    logid = %ctx.logid,
                    reason = ?result.reason,
                    findings = result.findings.len(),
                    "input blocked by injection detection"
                );
                ctx.insert("guardrail_blocked", "injection".to_string());
                return Err(OrthicError::forbidden(
                    result
                        .reason
                        .unwrap_or_else(|| "injection detected".to_string()),
                ));
            }
            if !result.findings.is_empty() {
                let action = match result.action {
                    GuardrailAction::Mask => "mask",
                    GuardrailAction::Warn => "log",
                    _ => "none",
                };
                record_guardrail_metric("injection", "triggered", action);
                total_findings += result.findings.len();
                ctx.insert("guardrail_injection_detected", true);
                if matches!(result.action, GuardrailAction::Mask) {
                    ctx.insert("guardrail_injection_mask", true);
                }
            } else {
                record_guardrail_metric("injection", "passed", "none");
            }
        }

        // 2. PII detection
        if let Some(ref pii_config) = guardrails.pii {
            let start = std::time::Instant::now();
            let result = self.check_pii(&content, pii_config).await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(&org_id, &workspace_id, &route_id, "input", "pii", duration);

            if !result.passed {
                record_guardrail_metric("pii", "triggered", "block");
                warn_!(
                    logid = %ctx.logid,
                    reason = ?result.reason,
                    findings = result.findings.len(),
                    "input blocked by PII detection"
                );
                ctx.insert("guardrail_blocked", "pii".to_string());
                return Err(OrthicError::forbidden(
                    result.reason.unwrap_or_else(|| "PII detected".to_string()),
                ));
            }
            if !result.findings.is_empty() {
                let action = match result.action {
                    GuardrailAction::Mask => "mask",
                    GuardrailAction::Warn => "log",
                    _ => "none",
                };
                record_guardrail_metric("pii", "triggered", action);
                total_findings += result.findings.len();
                ctx.insert("guardrail_pii_detected", true);
                if matches!(result.action, GuardrailAction::Mask) {
                    ctx.insert("guardrail_pii_mask", true);
                }
            } else {
                record_guardrail_metric("pii", "passed", "none");
            }
        }

        // 3. Sensitive words detection
        if let Some(ref sensitive_config) = guardrails.sensitive_words {
            let start = std::time::Instant::now();
            let result = self.check_sensitive_words(&content, sensitive_config).await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(&org_id, &workspace_id, &route_id, "input", "sensitive_words", duration);

            if !result.passed {
                record_guardrail_metric("sensitive_words", "triggered", "block");
                warn_!(
                    logid = %ctx.logid,
                    reason = ?result.reason,
                    findings = result.findings.len(),
                    "input blocked by sensitive words detection"
                );
                ctx.insert("guardrail_blocked", "sensitive_words".to_string());
                return Err(OrthicError::forbidden(
                    result
                        .reason
                        .unwrap_or_else(|| "sensitive content detected".to_string()),
                ));
            }
            if !result.findings.is_empty() {
                let action = match result.action {
                    GuardrailAction::Mask => "mask",
                    GuardrailAction::Warn => "log",
                    _ => "none",
                };
                record_guardrail_metric("sensitive_words", "triggered", action);
                total_findings += result.findings.len();
                ctx.insert("guardrail_sensitive_detected", true);
                if matches!(result.action, GuardrailAction::Mask) {
                    ctx.insert("guardrail_sensitive_mask", true);
                }
            } else {
                record_guardrail_metric("sensitive_words", "passed", "none");
            }
        }

        // 4. Custom guardrails (webhooks)
        if let Some(ref custom_guardrails) = guardrails.custom {
            for guardrail in custom_guardrails {
                let start = std::time::Instant::now();
                let result = self
                    .check_custom_guardrail(&content, guardrail, ctx)
                    .await;
                let duration = start.elapsed().as_secs_f64();
                metrics::record_guardrail_duration(&org_id, &workspace_id, &route_id, "input", "custom", duration);

                if !result.passed {
                    record_guardrail_metric("custom", "triggered", "block");
                    warn_!(
                        logid = %ctx.logid,
                        name = %guardrail.name,
                        reason = ?result.reason,
                        findings = result.findings.len(),
                        "input blocked by custom guardrail"
                    );
                    ctx.insert("guardrail_blocked", format!("custom:{}", guardrail.name));
                    return Err(OrthicError::forbidden(
                        result
                            .reason
                            .unwrap_or_else(|| "custom guardrail rejected".to_string()),
                    ));
                }
                if !result.findings.is_empty() {
                    record_guardrail_metric("custom", "triggered", "log");
                    total_findings += result.findings.len();
                    ctx.insert("guardrail_custom_findings", true);
                } else {
                    record_guardrail_metric("custom", "passed", "none");
                }
            }
        }

        // 5. Content moderation (OpenAI API)
        if let Some(ref moderation_config) = guardrails.moderation {
            let start = std::time::Instant::now();
            let result = self.check_moderation(&content, moderation_config, ctx).await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(&org_id, &workspace_id, &route_id, "input", "moderation", duration);

            if !result.passed {
                record_guardrail_metric("moderation", "triggered", "block");
                warn_!(
                    logid = %ctx.logid,
                    reason = ?result.reason,
                    findings = result.findings.len(),
                    "input blocked by moderation"
                );
                ctx.insert("guardrail_blocked", "moderation".to_string());
                return Err(OrthicError::forbidden(
                    result
                        .reason
                        .unwrap_or_else(|| "harmful content detected".to_string()),
                ));
            }
            if !result.findings.is_empty() {
                record_guardrail_metric("moderation", "triggered", "log");
                total_findings += result.findings.len();
                ctx.insert("guardrail_moderation_findings", true);
            } else {
                record_guardrail_metric("moderation", "passed", "none");
            }
        }

        if total_findings > 0 {
            info_!(
                logid = %ctx.logid,
                findings = total_findings,
                "input guardrails completed with findings"
            );
        }

        Ok(())
    }
}

/// Output guardrails handler.
///
/// Runs security checks on outgoing responses based on RouteConfig.
pub struct OutputGuardrailHandler {
    pii_detector: Option<Arc<dyn PiiDetection>>,
    webhook_client: Option<Arc<WebhookClient>>,
}

impl OutputGuardrailHandler {
    /// Create a new output guardrail handler.
    pub fn new() -> Self {
        Self {
            pii_detector: None,
            webhook_client: None,
        }
    }

    /// Create handler with a PII detector.
    pub fn with_pii_detector(pii_detector: Arc<dyn PiiDetection>) -> Self {
        Self {
            pii_detector: Some(pii_detector),
            webhook_client: None,
        }
    }

    /// Create handler with an optional PII detector.
    pub fn with_optional_pii_detector(pii_detector: Option<Arc<dyn PiiDetection>>) -> Self {
        Self {
            pii_detector,
            webhook_client: None,
        }
    }

    /// Create handler with a shared webhook client.
    pub fn with_webhook_client(client: Arc<WebhookClient>) -> Self {
        Self {
            pii_detector: None,
            webhook_client: Some(client),
        }
    }

    /// Get output guardrails config from route auth context.
    fn get_output_guardrails(ctx: &PipelineContext) -> Option<OutputGuardrails> {
        ctx.auth()
            .and_then(|auth| auth.parsed_config.guardrails.as_ref())
            .and_then(|g| g.output.clone())
    }

    /// Extract content from the response for filtering.
    /// The response body should be stored in extensions by the gateway service
    /// before running post_response handlers.
    fn extract_response_content(ctx: &PipelineContext) -> Option<String> {
        ctx.get::<String>("response_body")
    }

    /// Check for PII in response.
    ///
    /// Uses external detector if available, otherwise falls back to built-in
    /// SimplePiiDetector.
    async fn check_pii(
        &self,
        content: &str,
        config: &crate::routing::OutputPiiConfig,
    ) -> GuardrailCheckResult {
        if !config.enabled.unwrap_or(false) {
            return GuardrailCheckResult::pass();
        }

        // Use external detector if available, otherwise use built-in SimplePiiDetector
        let matches = if let Some(detector) = &self.pii_detector {
            detector.detect_pii(content).await
        } else {
            // Built-in SimplePiiDetector with default types
            let types = vec![
                PiiType::Email,
                PiiType::Phone,
                PiiType::CreditCard,
                PiiType::Ssn,
            ];
            let simple_detector = SimplePiiDetector::new(types);
            simple_detector.detect(content)
        };

        if matches.is_empty() {
            return GuardrailCheckResult::pass();
        }

        let findings: Vec<_> = matches
            .iter()
            .map(|m| GuardrailFinding {
                check_type: "pii".to_string(),
                category: m.rule_name.clone(),
                location: Some((m.start, m.end)),
                severity: "medium".to_string(),
            })
            .collect();

        // OutputPiiAction has different variants than input PiiAction
        let action = match config.action {
            Some(crate::routing::OutputPiiAction::Mask) => GuardrailAction::Mask,
            Some(crate::routing::OutputPiiAction::LogOnly) => GuardrailAction::Warn,
            None => GuardrailAction::Mask, // Default to mask for output
        };

        match action {
            GuardrailAction::Mask => GuardrailCheckResult::mask(findings),
            GuardrailAction::Warn => GuardrailCheckResult::warn(findings),
            _ => GuardrailCheckResult::pass(),
        }
    }

    /// Check content via custom output guardrail webhook.
    async fn check_custom_guardrail(
        &self,
        content: &str,
        guardrail: &crate::routing::CustomOutputGuardrail,
        ctx: &PipelineContext,
    ) -> GuardrailCheckResult {
        let client = match &self.webhook_client {
            Some(c) => c,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    "output custom guardrail configured but no webhook client available"
                );
                return GuardrailCheckResult::pass();
            }
        };

        let webhook_config = WebhookConfig {
            url: guardrail.endpoint.clone(),
            method: "POST".to_string(),
            timeout_ms: guardrail.timeout_ms.unwrap_or(5000) as u64,
            headers: HashMap::new(),
        };

        // Build webhook request
        let route_id = ctx.auth().map(|a| a.route.id.clone());
        let webhook_request = WebhookRequest {
            content: content.to_string(),
            check_type: "output".to_string(),
            logid: ctx.logid.clone(),
            route_id,
            metadata: None,
        };

        // Call webhook
        match client.call(&webhook_config, &webhook_request).await {
            Ok(response) => {
                if response.allowed {
                    debug_!(
                        logid = %ctx.logid,
                        name = %guardrail.name,
                        "output custom guardrail allowed content"
                    );

                    if !response.findings.is_empty() {
                        let findings: Vec<_> = response
                            .findings
                            .iter()
                            .map(|f| GuardrailFinding {
                                check_type: "custom".to_string(),
                                category: f.category.clone(),
                                location: None,
                                severity: f.severity.clone(),
                            })
                            .collect();
                        return GuardrailCheckResult::warn(findings);
                    }

                    GuardrailCheckResult::pass()
                } else {
                    info_!(
                        logid = %ctx.logid,
                        name = %guardrail.name,
                        reason = ?response.reason,
                        "output custom guardrail rejected content"
                    );

                    let findings: Vec<_> = response
                        .findings
                        .iter()
                        .map(|f| GuardrailFinding {
                            check_type: "custom".to_string(),
                            category: f.category.clone(),
                            location: None,
                            severity: f.severity.clone(),
                        })
                        .collect();

                    GuardrailCheckResult::block(
                        response
                            .reason
                            .unwrap_or_else(|| "output guardrail rejected".to_string()),
                        findings,
                    )
                }
            }
            Err(WebhookError::Timeout) => {
                warn_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    timeout_ms = webhook_config.timeout_ms,
                    "output custom guardrail timeout"
                );
                // For output, we might want to allow on timeout (fail-open)
                GuardrailCheckResult::pass()
            }
            Err(e) => {
                error_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    error = ?e,
                    "output custom guardrail error"
                );
                // For output, we might want to allow on error (fail-open)
                GuardrailCheckResult::pass()
            }
        }
    }
}

impl Default for OutputGuardrailHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for OutputGuardrailHandler {
    fn name(&self) -> &'static str {
        "output_guardrails"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Get guardrails config from route
        let guardrails = match Self::get_output_guardrails(ctx) {
            Some(g) => g,
            None => {
                debug_!(
                    logid = %ctx.logid,
                    "no output guardrails configured, skipping"
                );
                return Ok(());
            }
        };

        // Check if any guardrails are enabled
        let has_checks = guardrails.pii.as_ref().map_or(false, |p| p.enabled.unwrap_or(false))
            || guardrails
                .content_filter
                .as_ref()
                .map_or(false, |c| c.enabled.unwrap_or(false))
            || guardrails.custom.as_ref().map_or(false, |c| !c.is_empty());

        if !has_checks {
            debug_!(
                logid = %ctx.logid,
                "no output guardrails enabled, skipping"
            );
            return Ok(());
        }

        // Extract response content
        let content = match Self::extract_response_content(ctx) {
            Some(c) if !c.is_empty() => c,
            _ => return Ok(()), // No content to check
        };

        debug_!(
            logid = %ctx.logid,
            content_length = content.len(),
            "running output guardrails"
        );

        // 1. PII detection in response
        if let Some(ref pii_config) = guardrails.pii {
            let result = self.check_pii(&content, pii_config).await;
            if !result.passed {
                warn_!(
                    logid = %ctx.logid,
                    reason = ?result.reason,
                    "output blocked by PII detection"
                );
                ctx.insert("guardrail_output_blocked", "pii".to_string());
                return Err(OrthicError::internal(
                    result.reason.unwrap_or_else(|| "PII in response".to_string()),
                ));
            }
            if !result.findings.is_empty() {
                ctx.insert("guardrail_output_pii_detected", true);
                if matches!(result.action, GuardrailAction::Mask) {
                    ctx.insert("guardrail_output_pii_mask", true);
                }
            }
        }

        // 2. Custom output guardrails
        if let Some(ref custom_guardrails) = guardrails.custom {
            for guardrail in custom_guardrails {
                let result = self
                    .check_custom_guardrail(&content, guardrail, ctx)
                    .await;
                if !result.passed {
                    warn_!(
                        logid = %ctx.logid,
                        name = %guardrail.name,
                        reason = ?result.reason,
                        "output blocked by custom guardrail"
                    );
                    ctx.insert(
                        "guardrail_output_blocked",
                        format!("custom:{}", guardrail.name),
                    );
                    return Err(OrthicError::internal(
                        result
                            .reason
                            .unwrap_or_else(|| "output guardrail rejected".to_string()),
                    ));
                }
                if !result.findings.is_empty() {
                    ctx.insert("guardrail_output_custom_findings", true);
                }
            }
        }

        // TODO: 3. Content filter

        Ok(())
    }
}

/// Helper function to match PII type from config to detected rule name.
fn matches_pii_type(pii_type: &PiiType, rule_name: &str) -> bool {
    let rule_lower = rule_name.to_lowercase();
    match pii_type {
        PiiType::Email => rule_lower.contains("email"),
        PiiType::Phone => rule_lower.contains("phone"),
        PiiType::Ssn => rule_lower.contains("ssn") || rule_lower.contains("social"),
        PiiType::CreditCard => rule_lower.contains("credit") || rule_lower.contains("card"),
        PiiType::IpAddress => rule_lower.contains("ip"),
        PiiType::Name => rule_lower.contains("name"),
        PiiType::Address => rule_lower.contains("address"),
        PiiType::Passport => rule_lower.contains("passport"),
        PiiType::DriversLicense => rule_lower.contains("driver") || rule_lower.contains("license"),
        PiiType::BankAccount => rule_lower.contains("bank") || rule_lower.contains("account"),
        PiiType::IdCard => rule_lower.contains("id") || rule_lower.contains("identity"),
    }
}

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
    fn test_matches_pii_type() {
        assert!(matches_pii_type(&PiiType::Email, "email_address"));
        assert!(matches_pii_type(&PiiType::Phone, "PHONE_NUMBER"));
        assert!(matches_pii_type(&PiiType::CreditCard, "credit_card_number"));
        assert!(!matches_pii_type(&PiiType::Email, "phone_number"));
    }

    #[test]
    fn test_input_guardrail_handler_default() {
        let handler = InputGuardrailHandler::default();
        assert!(handler.pii_detector.is_none());
    }

    #[test]
    fn test_output_guardrail_handler_default() {
        let handler = OutputGuardrailHandler::default();
        assert!(handler.pii_detector.is_none());
    }

    #[test]
    fn test_action_conversions() {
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
