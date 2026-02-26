//! Input guardrails handler.

use super::types::{GuardrailAction, GuardrailCheckResult, GuardrailFinding};
use super::webhook::{WebhookClient, WebhookConfig, WebhookError, WebhookRequest};
use crate::filter::{
    InjectionDetector, OpenAIModerator, PiiDetection, SensitiveWordFilter, SimplePiiDetector,
};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{
    CustomGuardrail, InputGuardrails, ModerationConfig, ModerationProvider, PiiType,
};
use async_trait::async_trait;
use orthic_telemetry::{debug_, error_, info_, metrics, warn_};
use std::sync::Arc;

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
                location: None,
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
            if config_types.is_none_or(|v| v.is_empty()) {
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
            let types = if config_types.is_none_or(|v| v.is_empty()) {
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
    ///
    /// MEDIUM-008 fix: Build filter dynamically from RouteConfig's custom_words
    /// instead of using a static default filter. This allows per-route sensitive
    /// word lists as configured in the route configuration.
    async fn check_sensitive_words(
        &self,
        content: &str,
        config: &crate::routing::SensitiveWordsConfig,
    ) -> GuardrailCheckResult {
        if !config.enabled.unwrap_or(false) {
            return GuardrailCheckResult::pass();
        }

        // Check if any words are configured
        let has_custom_words = config.custom_words.as_ref().is_some_and(|v| !v.is_empty());
        let has_builtin_categories = config
            .builtin_categories
            .as_ref()
            .is_some_and(|v| !v.is_empty());

        if !has_custom_words && !has_builtin_categories {
            return GuardrailCheckResult::pass();
        }

        // MEDIUM-008 fix: Build filter from route config's custom_words
        // This ensures each route uses its own configured sensitive word list
        let words = if let Some(custom_words) = &config.custom_words {
            if !custom_words.is_empty() {
                // Build dynamic filter from route's custom_words
                let word_refs: Vec<&str> = custom_words.iter().map(|s| s.as_str()).collect();
                let dynamic_filter = SensitiveWordFilter::new(&word_refs);
                dynamic_filter.find_all(content)
            } else {
                // Fallback to default filter if no custom words
                self.sensitive_filter.find_all(content)
            }
        } else {
            // Fallback to default filter
            self.sensitive_filter.find_all(content)
        };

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
                // Use on_error config if set, otherwise default to block for input (fail-closed)
                use crate::routing::CustomGuardrailAction;
                let should_block = guardrail
                    .on_error
                    .map(|a| a == CustomGuardrailAction::Block)
                    .unwrap_or(true); // Default: block on timeout for input guardrails

                if should_block {
                    GuardrailCheckResult::block(
                        "custom guardrail timeout",
                        vec![GuardrailFinding {
                            check_type: "custom".to_string(),
                            category: "timeout".to_string(),
                            location: None,
                            severity: "high".to_string(),
                        }],
                    )
                } else {
                    GuardrailCheckResult::pass()
                }
            }
            Err(e) => {
                error_!(
                    logid = %ctx.logid,
                    name = %guardrail.name,
                    error = ?e,
                    "custom guardrail error"
                );
                // Use on_error config if set, otherwise default to block for input (fail-closed)
                use crate::routing::CustomGuardrailAction;
                let should_block = guardrail
                    .on_error
                    .map(|a| a == CustomGuardrailAction::Block)
                    .unwrap_or(true); // Default: block on error for input guardrails

                if should_block {
                    GuardrailCheckResult::block(
                        "custom guardrail error",
                        vec![GuardrailFinding {
                            check_type: "custom".to_string(),
                            category: "error".to_string(),
                            location: None,
                            severity: "high".to_string(),
                        }],
                    )
                } else {
                    GuardrailCheckResult::pass()
                }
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
        let has_checks = guardrails
            .pii
            .as_ref()
            .is_some_and(|p| p.enabled.unwrap_or(false))
            || guardrails
                .injection
                .as_ref()
                .is_some_and(|i| i.enabled.unwrap_or(false))
            || guardrails
                .sensitive_words
                .as_ref()
                .is_some_and(|s| s.enabled.unwrap_or(false))
            || guardrails
                .moderation
                .as_ref()
                .is_some_and(|m| m.enabled.unwrap_or(false))
            || guardrails.custom.as_ref().is_some_and(|c| !c.is_empty());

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
            .map(|a| {
                (
                    a.api_key.organization_id.clone(),
                    a.api_key.workspace_id.clone(),
                    a.route.id.clone(),
                )
            })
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
        // Skip if InjectionHandler already detected (avoid duplicate detection)
        let injection_already_checked = ctx.get::<bool>("injection_detected").unwrap_or(false);
        if let Some(ref injection_config) = guardrails.injection {
            if injection_already_checked {
                debug_!(
                    logid = %ctx.logid,
                    "skipping injection detection - already checked by InjectionHandler"
                );
            } else {
                let start = std::time::Instant::now();
                let result = self.check_injection(&content, injection_config).await;
                let duration = start.elapsed().as_secs_f64();
                metrics::record_guardrail_duration(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "input",
                    "injection",
                    duration,
                );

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
            } // end if !injection_already_checked
        }

        // 2. PII detection
        if let Some(ref pii_config) = guardrails.pii {
            let start = std::time::Instant::now();
            let result = self.check_pii(&content, pii_config).await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(
                &org_id,
                &workspace_id,
                &route_id,
                "input",
                "pii",
                duration,
            );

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
            metrics::record_guardrail_duration(
                &org_id,
                &workspace_id,
                &route_id,
                "input",
                "sensitive_words",
                duration,
            );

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
                let result = self.check_custom_guardrail(&content, guardrail, ctx).await;
                let duration = start.elapsed().as_secs_f64();
                metrics::record_guardrail_duration(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "input",
                    "custom",
                    duration,
                );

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
            let result = self
                .check_moderation(&content, moderation_config, ctx)
                .await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(
                &org_id,
                &workspace_id,
                &route_id,
                "input",
                "moderation",
                duration,
            );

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
        PiiType::Dob => rule_lower.contains("dob") || rule_lower.contains("birth"),
        PiiType::MedicalRecord => rule_lower.contains("medical") || rule_lower.contains("mrn"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
