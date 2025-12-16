//! Content filtering handler.

use crate::filter::{InjectionDetector, PiiFilter, SensitiveWordFilter};
use crate::pipeline::dag::{Handler, PipelineContext, StepError};
use async_trait::async_trait;
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

/// Filter mode determines how to handle detected content.
#[derive(Debug, Clone, Copy)]
pub enum FilterMode {
    /// Block the request if content is detected.
    Block,
    /// Mask the content and continue.
    Mask,
    /// Log and continue without modification.
    LogOnly,
}

/// Configuration for the filter handler.
#[derive(Clone)]
pub struct FilterConfig {
    /// Whether to enable PII detection.
    pub pii_enabled: bool,
    /// PII handling mode.
    pub pii_mode: FilterMode,
    /// Whether to enable injection detection.
    pub injection_enabled: bool,
    /// Injection handling mode.
    pub injection_mode: FilterMode,
    /// Whether to enable sensitive word filtering.
    pub sensitive_enabled: bool,
    /// Sensitive word handling mode.
    pub sensitive_mode: FilterMode,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            pii_enabled: true,
            pii_mode: FilterMode::LogOnly,
            injection_enabled: true,
            injection_mode: FilterMode::Block,
            sensitive_enabled: false,
            sensitive_mode: FilterMode::Block,
        }
    }
}

/// Handler for content filtering.
///
/// Combines PII detection, injection detection, and sensitive word filtering.
pub struct FilterHandler {
    pii_filter: Arc<PiiFilter>,
    injection_detector: Arc<InjectionDetector>,
    sensitive_filter: Arc<SensitiveWordFilter>,
    config: FilterConfig,
}

impl FilterHandler {
    /// Create a new filter handler with default filters.
    pub fn new(config: FilterConfig) -> Self {
        Self {
            pii_filter: Arc::new(PiiFilter::new()),
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            config,
        }
    }

    /// Create a new filter handler with custom filters.
    pub fn with_filters(
        pii_filter: Arc<PiiFilter>,
        injection_detector: Arc<InjectionDetector>,
        sensitive_filter: Arc<SensitiveWordFilter>,
        config: FilterConfig,
    ) -> Self {
        Self {
            pii_filter,
            injection_detector,
            sensitive_filter,
            config,
        }
    }

    /// Extract text content from the request for filtering.
    fn extract_content(ctx: &PipelineContext) -> Option<String> {
        ctx.request.as_ref().map(|req| {
            req.messages
                .iter()
                .map(|m| m.content.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
    }
}

#[async_trait]
impl Handler<PipelineContext> for FilterHandler {
    fn name(&self) -> &'static str {
        "filter"
    }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), StepError> {
        let content = match Self::extract_content(ctx) {
            Some(c) if !c.is_empty() => c,
            _ => return Ok(()), // No content to filter
        };

        debug_!(
            request_id = %ctx.request_id,
            content_length = content.len(),
            "filtering content"
        );

        // Injection detection (check first as it's most critical)
        if self.config.injection_enabled {
            let injection_matches = self.injection_detector.detect(&content);
            if !injection_matches.is_empty() {
                let patterns: Vec<_> = injection_matches
                    .iter()
                    .map(|m| m.pattern.as_str())
                    .collect();
                warn_!(
                    request_id = %ctx.request_id,
                    patterns = ?patterns,
                    "injection attempt detected"
                );

                match self.config.injection_mode {
                    FilterMode::Block => {
                        ctx.insert("filter_blocked", "injection".to_string());
                        return Err(StepError::forbidden(
                            "filter",
                            "Request blocked: potential injection detected",
                        ));
                    }
                    FilterMode::Mask | FilterMode::LogOnly => {
                        ctx.insert("filter_injection_detected", true);
                    }
                }
            }
        }

        // Sensitive word filtering
        if self.config.sensitive_enabled && self.sensitive_filter.contains(&content) {
            let words = self.sensitive_filter.find_all(&content);
            warn_!(
                request_id = %ctx.request_id,
                words = ?words,
                "sensitive words detected"
            );

            match self.config.sensitive_mode {
                FilterMode::Block => {
                    ctx.insert("filter_blocked", "sensitive".to_string());
                    return Err(StepError::forbidden(
                        "filter",
                        "Request blocked: sensitive content detected",
                    ));
                }
                FilterMode::Mask | FilterMode::LogOnly => {
                    ctx.insert("filter_sensitive_detected", true);
                }
            }
        }

        // PII detection
        if self.config.pii_enabled {
            let pii_matches = self.pii_filter.detect(&content);
            if !pii_matches.is_empty() {
                let types: Vec<_> = pii_matches
                    .iter()
                    .map(|m| format!("{:?}", m.pii_type))
                    .collect();
                debug_!(
                    request_id = %ctx.request_id,
                    pii_types = ?types,
                    count = pii_matches.len(),
                    "PII detected"
                );

                match self.config.pii_mode {
                    FilterMode::Block => {
                        ctx.insert("filter_blocked", "pii".to_string());
                        return Err(StepError::forbidden(
                            "filter",
                            "Request blocked: PII detected",
                        ));
                    }
                    FilterMode::Mask => {
                        // Note: Actual masking would require modifying the request
                        // which is done at a higher level
                        ctx.insert("filter_pii_detected", true);
                        ctx.insert("filter_pii_mask_required", true);
                    }
                    FilterMode::LogOnly => {
                        ctx.insert("filter_pii_detected", true);
                    }
                }
            }
        }

        Ok(())
    }
}
