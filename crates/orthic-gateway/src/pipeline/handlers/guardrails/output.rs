//! Output guardrails handler.

use super::types::{GuardrailAction, GuardrailCheckResult, GuardrailFinding};
use super::webhook::{WebhookClient, WebhookConfig, WebhookError, WebhookRequest};
use crate::filter::{PiiDetection, SimplePiiDetector};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::routing::{OutputGuardrails, PiiType};
use async_trait::async_trait;
use orthic_common::ErrorCode;
use orthic_telemetry::{debug_, error_, info_, metrics, warn_};
use std::collections::HashMap;
use std::sync::Arc;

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
                // Use on_error config if set, otherwise default to pass for output (fail-open)
                use crate::routing::CustomGuardrailAction;
                let should_block = guardrail
                    .on_error
                    .map(|a| a == CustomGuardrailAction::Block)
                    .unwrap_or(false); // Default: pass on timeout for output guardrails

                if should_block {
                    GuardrailCheckResult::block(
                        "output guardrail timeout",
                        vec![super::types::GuardrailFinding {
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
                    "output custom guardrail error"
                );
                // Use on_error config if set, otherwise default to pass for output (fail-open)
                use crate::routing::CustomGuardrailAction;
                let should_block = guardrail
                    .on_error
                    .map(|a| a == CustomGuardrailAction::Block)
                    .unwrap_or(false); // Default: pass on error for output guardrails

                if should_block {
                    GuardrailCheckResult::block(
                        "output guardrail error",
                        vec![super::types::GuardrailFinding {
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
        let has_checks = guardrails
            .pii
            .as_ref()
            .is_some_and(|p| p.enabled.unwrap_or(false))
            || guardrails
                .content_filter
                .as_ref()
                .is_some_and(|c| c.enabled.unwrap_or(false))
            || guardrails.custom.as_ref().is_some_and(|c| !c.is_empty());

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
                stage: "output",
                guard_type,
                guard_name: guard_type,
                action,
                result,
            };
            metrics::record_guardrail(&labels);
        };

        // 1. PII detection in response
        if let Some(ref pii_config) = guardrails.pii {
            let start = std::time::Instant::now();
            let result = self.check_pii(&content, pii_config).await;
            let duration = start.elapsed().as_secs_f64();
            metrics::record_guardrail_duration(
                &org_id,
                &workspace_id,
                &route_id,
                "output",
                "pii",
                duration,
            );

            if !result.passed {
                record_guardrail_metric("pii", "triggered", "block");
                warn_!(
                    logid = %ctx.logid,
                    reason = ?result.reason,
                    "output blocked by PII detection"
                );
                ctx.insert("guardrail_output_blocked", "pii".to_string());
                // Use SENSITIVE_CONTENT error code for PII detection in output
                return Err(OrthicError::new(
                    ErrorCode::SENSITIVE_CONTENT,
                    result
                        .reason
                        .unwrap_or_else(|| "PII detected in response".to_string()),
                ));
            }
            if !result.findings.is_empty() {
                let action = match result.action {
                    GuardrailAction::Mask => "mask",
                    GuardrailAction::Warn => "log",
                    _ => "none",
                };
                record_guardrail_metric("pii", "triggered", action);
                ctx.insert("guardrail_output_pii_detected", true);
                if matches!(result.action, GuardrailAction::Mask) {
                    ctx.insert("guardrail_output_pii_mask", true);
                }
            } else {
                record_guardrail_metric("pii", "passed", "none");
            }
        }

        // 2. Custom output guardrails
        if let Some(ref custom_guardrails) = guardrails.custom {
            for guardrail in custom_guardrails {
                let start = std::time::Instant::now();
                let result = self.check_custom_guardrail(&content, guardrail, ctx).await;
                let duration = start.elapsed().as_secs_f64();
                metrics::record_guardrail_duration(
                    &org_id,
                    &workspace_id,
                    &route_id,
                    "output",
                    "custom",
                    duration,
                );

                if !result.passed {
                    record_guardrail_metric("custom", "triggered", "block");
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
                    // Use CONTENT_BLOCKED error code for custom guardrail rejections
                    return Err(OrthicError::new(
                        ErrorCode::CONTENT_BLOCKED,
                        result
                            .reason
                            .unwrap_or_else(|| "output guardrail rejected".to_string()),
                    ));
                }
                if !result.findings.is_empty() {
                    record_guardrail_metric("custom", "triggered", "log");
                    ctx.insert("guardrail_output_custom_findings", true);
                } else {
                    record_guardrail_metric("custom", "passed", "none");
                }
            }
        }

        // Content filter not yet implemented

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_output_guardrail_handler_default() {
        let handler = OutputGuardrailHandler::default();
        assert!(handler.pii_detector.is_none());
    }
}
