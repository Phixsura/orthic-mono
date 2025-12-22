//! Content filtering handler.

use crate::filter::{InjectionDetector, PiiDetection, SensitiveWordFilter};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

/// Filter mode determines how to handle detected content.
#[derive(Debug, Clone, Copy, Default)]
pub enum FilterMode {
    /// Block the request if content is detected.
    Block,
    /// Mask the content and continue.
    Mask,
    /// Log and continue without modification.
    #[default]
    LogOnly,
}

/// Configuration for the filter handler.
#[derive(Clone, Default)]
pub struct FilterConfig {
    /// PII handling mode (None = disabled).
    pub pii_mode: Option<FilterMode>,
    /// Injection handling mode (None = disabled).
    pub injection_mode: Option<FilterMode>,
    /// Sensitive word handling mode (None = disabled).
    pub sensitive_mode: Option<FilterMode>,
}

impl FilterConfig {
    /// Create config with all filters enabled in log-only mode.
    pub fn all_log_only() -> Self {
        Self {
            pii_mode: Some(FilterMode::LogOnly),
            injection_mode: Some(FilterMode::LogOnly),
            sensitive_mode: Some(FilterMode::LogOnly),
        }
    }

    /// Create config with injection blocking enabled.
    pub fn with_injection_blocking() -> Self {
        Self {
            pii_mode: Some(FilterMode::LogOnly),
            injection_mode: Some(FilterMode::Block),
            sensitive_mode: None,
        }
    }
}

/// Handler for content filtering.
///
/// Combines PII detection, injection detection, and sensitive word filtering.
pub struct FilterHandler {
    pii_detector: Option<Arc<dyn PiiDetection>>,
    injection_detector: Arc<InjectionDetector>,
    sensitive_filter: Arc<SensitiveWordFilter>,
    config: FilterConfig,
}

impl FilterHandler {
    /// Create a new filter handler without PII detection.
    ///
    /// Use `with_pii_detector` to enable database-driven PII detection.
    pub fn new(config: FilterConfig) -> Self {
        Self {
            pii_detector: None,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            config,
        }
    }

    /// Create a new filter handler with a PII detector.
    pub fn with_pii_detector(
        pii_detector: Arc<dyn PiiDetection>,
        config: FilterConfig,
    ) -> Self {
        Self {
            pii_detector: Some(pii_detector),
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            config,
        }
    }

    /// Create a new filter handler with all custom components.
    pub fn with_components(
        pii_detector: Option<Arc<dyn PiiDetection>>,
        injection_detector: Arc<InjectionDetector>,
        sensitive_filter: Arc<SensitiveWordFilter>,
        config: FilterConfig,
    ) -> Self {
        Self {
            pii_detector,
            injection_detector,
            sensitive_filter,
            config,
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
}

#[async_trait]
impl Handler<PipelineContext> for FilterHandler {
    fn name(&self) -> &'static str {
        "filter"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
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
        if let Some(mode) = self.config.injection_mode {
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

                match mode {
                    FilterMode::Block => {
                        ctx.insert("filter_blocked", "injection".to_string());
                        return Err(OrthicError::forbidden(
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
        if let Some(mode) = self.config.sensitive_mode {
            if self.sensitive_filter.contains(&content) {
                let words = self.sensitive_filter.find_all(&content);
                warn_!(
                    request_id = %ctx.request_id,
                    words = ?words,
                    "sensitive words detected"
                );

                match mode {
                    FilterMode::Block => {
                        ctx.insert("filter_blocked", "sensitive".to_string());
                        return Err(OrthicError::forbidden(
                            "Request blocked: sensitive content detected",
                        ));
                    }
                    FilterMode::Mask | FilterMode::LogOnly => {
                        ctx.insert("filter_sensitive_detected", true);
                    }
                }
            }
        }

        // PII detection (requires detector to be configured)
        if let (Some(mode), Some(detector)) = (self.config.pii_mode, &self.pii_detector) {
            let pii_matches = detector.detect_pii(&content).await;
            if !pii_matches.is_empty() {
                let types: Vec<_> = pii_matches
                    .iter()
                    .map(|m| m.rule_name.as_str())
                    .collect();
                debug_!(
                    request_id = %ctx.request_id,
                    pii_types = ?types,
                    count = pii_matches.len(),
                    "PII detected"
                );

                match mode {
                    FilterMode::Block => {
                        ctx.insert("filter_blocked", "pii".to_string());
                        return Err(OrthicError::forbidden("Request blocked: PII detected"));
                    }
                    FilterMode::Mask => {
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
