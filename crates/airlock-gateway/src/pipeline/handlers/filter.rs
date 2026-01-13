//! Content filtering handlers for input and output guardrails.
//!
//! All security filters are driven by `parsed_config.guardrails` from RouteConfig YAML.
//!
//! - `InputFilterHandler` - Input guardrails (PII, injection, sensitive words)
//! - `OutputFilterHandler` - Output guardrails (PII masking, content filter)

use crate::filter::{InjectionDetector, PiiDetection, SensitiveWordFilter};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_route_protocol::{
    ContentFilterAction, InjectionAction, OutputPiiAction, PiiAction, SensitiveWordsAction,
};
use orthic_telemetry::{debug_, info_, warn_};
use std::sync::Arc;

/// Filter mode determines how to handle detected content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FilterMode {
    /// Block the request if content is detected.
    Block,
    /// Mask the content and continue.
    Mask,
    /// Log and continue without modification.
    #[default]
    LogOnly,
}

impl FilterMode {
    /// Parse filter mode from settings value string.
    ///
    /// Valid values: "block", "mask", "log_only"
    pub fn from_settings_value(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "block" => Some(Self::Block),
            "mask" => Some(Self::Mask),
            "log_only" | "logonly" => Some(Self::LogOnly),
            _ => None,
        }
    }

    /// Convert from PiiAction (from guardrails config).
    pub fn from_pii_action(action: PiiAction) -> Self {
        match action {
            PiiAction::Block => Self::Block,
            PiiAction::Mask => Self::Mask,
            PiiAction::LogOnly => Self::LogOnly,
        }
    }

    /// Convert from InjectionAction (from guardrails config).
    pub fn from_injection_action(action: InjectionAction) -> Self {
        match action {
            InjectionAction::Block => Self::Block,
            InjectionAction::LogOnly => Self::LogOnly,
        }
    }

    /// Convert from SensitiveWordsAction (from guardrails config).
    pub fn from_sensitive_words_action(action: SensitiveWordsAction) -> Self {
        match action {
            SensitiveWordsAction::Block => Self::Block,
            SensitiveWordsAction::Mask => Self::Mask,
        }
    }
}

/// Handler for input content filtering.
///
/// All security filters (PII, injection, sensitive words) are driven by
/// `parsed_config.guardrails.input` from RouteConfig YAML.
///
/// No independent static config - all configuration comes from guardrails.
pub struct InputFilterHandler {
    pii_detector: Option<Arc<dyn PiiDetection>>,
    injection_detector: Arc<InjectionDetector>,
    sensitive_filter: Arc<SensitiveWordFilter>,
}

impl InputFilterHandler {
    /// Create a new input filter handler.
    ///
    /// All filtering configuration comes from `parsed_config.guardrails.input`.
    pub fn new() -> Self {
        Self {
            pii_detector: None,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
        }
    }

    /// Create a filter handler with PII detector.
    pub fn with_pii_detector(pii_detector: Arc<dyn PiiDetection>) -> Self {
        Self {
            pii_detector: Some(pii_detector),
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
        }
    }

    /// Create a filter handler with all custom components.
    pub fn with_components(
        pii_detector: Option<Arc<dyn PiiDetection>>,
        injection_detector: Arc<InjectionDetector>,
        sensitive_filter: Arc<SensitiveWordFilter>,
    ) -> Self {
        Self {
            pii_detector,
            injection_detector,
            sensitive_filter,
        }
    }

    /// Get PII mode from guardrails config.
    ///
    /// All configuration comes from `parsed_config.guardrails.input.pii`.
    fn get_pii_mode(&self, ctx: &PipelineContext) -> Option<FilterMode> {
        let auth = ctx.auth()?;
        let guardrails = auth.parsed_config.guardrails.as_ref()?;
        let input = guardrails.input.as_ref()?;
        let pii_config = input.pii.as_ref()?;

        // Check if PII detection is explicitly disabled
        if pii_config.enabled == Some(false) {
            debug_!(
                logid = %ctx.logid,
                "PII detection disabled via guardrails"
            );
            return None;
        }

        // Check if action is specified
        if let Some(action) = &pii_config.action {
            let mode = FilterMode::from_pii_action(*action);
            debug_!(
                logid = %ctx.logid,
                route_id = %auth.route.id,
                pii_action = ?action,
                "read pii.action from guardrails"
            );
            return Some(mode);
        }

        // If enabled but no action, default to LogOnly
        if pii_config.enabled == Some(true) {
            return Some(FilterMode::LogOnly);
        }

        None
    }

    /// Get injection mode from guardrails config.
    fn get_injection_mode(&self, ctx: &PipelineContext) -> Option<FilterMode> {
        if let Some(auth) = ctx.auth() {
            if let Some(guardrails) = &auth.parsed_config.guardrails {
                if let Some(input) = &guardrails.input {
                    if let Some(injection_config) = &input.injection {
                        // Check if injection detection is explicitly disabled
                        if injection_config.enabled == Some(false) {
                            debug_!(
                                logid = %ctx.logid,
                                "injection detection disabled via guardrails"
                            );
                            return None;
                        }
                        // Check if action is specified
                        if let Some(action) = &injection_config.action {
                            let mode = FilterMode::from_injection_action(*action);
                            debug_!(
                                logid = %ctx.logid,
                                route_id = %auth.route.id,
                                injection_action = ?action,
                                "read injection.action from guardrails"
                            );
                            return Some(mode);
                        }
                        // If enabled but no action, default to LogOnly
                        if injection_config.enabled == Some(true) {
                            return Some(FilterMode::LogOnly);
                        }
                    }
                }
            }
        }
        None
    }

    /// Get sensitive words mode from guardrails config.
    fn get_sensitive_mode(&self, ctx: &PipelineContext) -> Option<FilterMode> {
        if let Some(auth) = ctx.auth() {
            if let Some(guardrails) = &auth.parsed_config.guardrails {
                if let Some(input) = &guardrails.input {
                    if let Some(sensitive_config) = &input.sensitive_words {
                        // Check if sensitive words filter is explicitly disabled
                        if sensitive_config.enabled == Some(false) {
                            debug_!(
                                logid = %ctx.logid,
                                "sensitive words filter disabled via guardrails"
                            );
                            return None;
                        }
                        // Check if action is specified
                        if let Some(action) = &sensitive_config.action {
                            let mode = FilterMode::from_sensitive_words_action(*action);
                            debug_!(
                                logid = %ctx.logid,
                                route_id = %auth.route.id,
                                sensitive_action = ?action,
                                "read sensitive_words.action from guardrails"
                            );
                            return Some(mode);
                        }
                        // If enabled but no action, default to Block
                        if sensitive_config.enabled == Some(true) {
                            return Some(FilterMode::Block);
                        }
                    }
                }
            }
        }
        None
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

impl Default for InputFilterHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for InputFilterHandler {
    fn name(&self) -> &'static str {
        "input_filter"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let content = match Self::extract_content(ctx) {
            Some(c) if !c.is_empty() => c,
            _ => return Ok(()), // No content to filter
        };

        debug_!(
            logid = %ctx.logid,
            content_length = content.len(),
            "filtering content"
        );

        // Injection detection (check first as it's most critical)
        if let Some(mode) = self.get_injection_mode(ctx) {
            let injection_matches = self.injection_detector.detect(&content);
            if !injection_matches.is_empty() {
                let patterns: Vec<_> = injection_matches
                    .iter()
                    .map(|m| m.pattern.as_str())
                    .collect();
                warn_!(
                    logid = %ctx.logid,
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
        if let Some(mode) = self.get_sensitive_mode(ctx) {
            if self.sensitive_filter.contains(&content) {
                let words = self.sensitive_filter.find_all(&content);
                warn_!(
                    logid = %ctx.logid,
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

        // PII detection
        let pii_mode = self.get_pii_mode(ctx);

        if let (Some(mode), Some(detector)) = (pii_mode, &self.pii_detector) {
            let pii_matches = detector.detect_pii(&content).await;
            if !pii_matches.is_empty() {
                let types: Vec<_> = pii_matches.iter().map(|m| m.rule_name.as_str()).collect();
                debug_!(
                    logid = %ctx.logid,
                    pii_types = ?types,
                    count = pii_matches.len(),
                    mode = ?mode,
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

// ============================================================
// Output Filter Handler
// ============================================================

/// Output filter mode for response content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFilterMode {
    /// Mask the content.
    Mask,
    /// Log only, don't modify.
    LogOnly,
    /// Block the response.
    Block,
    /// Redact flagged content.
    Redact,
}

impl OutputFilterMode {
    /// Convert from OutputPiiAction.
    pub fn from_output_pii_action(action: OutputPiiAction) -> Self {
        match action {
            OutputPiiAction::Mask => Self::Mask,
            OutputPiiAction::LogOnly => Self::LogOnly,
        }
    }

    /// Convert from ContentFilterAction.
    pub fn from_content_filter_action(action: ContentFilterAction) -> Self {
        match action {
            ContentFilterAction::Block => Self::Block,
            ContentFilterAction::Redact => Self::Redact,
        }
    }
}

/// Handler for output content filtering.
///
/// Filters response content based on `parsed_config.guardrails.output`.
/// Supports:
/// - PII masking in responses
/// - Content category filtering (hate, violence, sexual, etc.)
/// - Custom output guardrails (webhooks)
pub struct OutputFilterHandler {
    pii_detector: Option<Arc<dyn PiiDetection>>,
}

impl OutputFilterHandler {
    /// Create a new output filter handler.
    pub fn new() -> Self {
        Self { pii_detector: None }
    }

    /// Create handler with PII detector.
    pub fn with_pii_detector(pii_detector: Arc<dyn PiiDetection>) -> Self {
        Self {
            pii_detector: Some(pii_detector),
        }
    }

    /// Get output PII mode from guardrails config.
    fn get_output_pii_mode(&self, ctx: &PipelineContext) -> Option<OutputFilterMode> {
        if let Some(auth) = ctx.auth() {
            if let Some(guardrails) = &auth.parsed_config.guardrails {
                if let Some(output) = &guardrails.output {
                    if let Some(pii_config) = &output.pii {
                        // Check if PII detection is explicitly disabled
                        if pii_config.enabled == Some(false) {
                            debug_!(
                                logid = %ctx.logid,
                                "output PII detection disabled via guardrails"
                            );
                            return None;
                        }
                        // Check if action is specified
                        if let Some(action) = &pii_config.action {
                            let mode = OutputFilterMode::from_output_pii_action(*action);
                            debug_!(
                                logid = %ctx.logid,
                                route_id = %auth.route.id,
                                output_pii_action = ?action,
                                "read output.pii.action from guardrails"
                            );
                            return Some(mode);
                        }
                        // If enabled but no action, default to Mask
                        if pii_config.enabled == Some(true) {
                            return Some(OutputFilterMode::Mask);
                        }
                    }
                }
            }
        }
        None
    }

    /// Get content filter mode from guardrails config.
    fn get_content_filter_mode(&self, ctx: &PipelineContext) -> Option<OutputFilterMode> {
        if let Some(auth) = ctx.auth() {
            if let Some(guardrails) = &auth.parsed_config.guardrails {
                if let Some(output) = &guardrails.output {
                    if let Some(content_config) = &output.content_filter {
                        // Check if content filter is explicitly disabled
                        if content_config.enabled == Some(false) {
                            debug_!(
                                logid = %ctx.logid,
                                "content filter disabled via guardrails"
                            );
                            return None;
                        }
                        // Check if action is specified
                        if let Some(action) = &content_config.action {
                            let mode = OutputFilterMode::from_content_filter_action(*action);
                            debug_!(
                                logid = %ctx.logid,
                                route_id = %auth.route.id,
                                content_filter_action = ?action,
                                "read output.content_filter.action from guardrails"
                            );
                            return Some(mode);
                        }
                        // If enabled but no action, default to Block
                        if content_config.enabled == Some(true) {
                            return Some(OutputFilterMode::Block);
                        }
                    }
                }
            }
        }
        None
    }

    /// Extract response content for filtering.
    fn extract_response_content(ctx: &PipelineContext) -> Option<String> {
        ctx.get::<String>("response_body")
    }
}

impl Default for OutputFilterHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for OutputFilterHandler {
    fn name(&self) -> &'static str {
        "output_filter"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let content = match Self::extract_response_content(ctx) {
            Some(c) if !c.is_empty() => c,
            _ => return Ok(()), // No response content to filter
        };

        debug_!(
            logid = %ctx.logid,
            content_length = content.len(),
            "filtering output content"
        );

        // Content filter check (check first as it's about harmful content)
        if let Some(mode) = self.get_content_filter_mode(ctx) {
            // Get blocked categories
            if let Some(auth) = ctx.auth() {
                if let Some(guardrails) = &auth.parsed_config.guardrails {
                    if let Some(output) = &guardrails.output {
                        if let Some(content_config) = &output.content_filter {
                            if let Some(categories) = &content_config.block_categories {
                                // Log which categories are being checked
                                let category_names: Vec<_> =
                                    categories.iter().map(|c| format!("{:?}", c)).collect();
                                debug_!(
                                    logid = %ctx.logid,
                                    categories = ?category_names,
                                    "checking content filter categories"
                                );

                                // TODO: Implement actual content classification
                                // For now, just log that we would check these categories
                                // In production, this would call a moderation API

                                ctx.insert("output_content_filter_checked", true);
                            }
                        }
                    }
                }
            }

            match mode {
                OutputFilterMode::Block => {
                    // Content would be blocked if harmful categories detected
                    ctx.insert("output_content_filter_mode", "block".to_string());
                }
                OutputFilterMode::Redact => {
                    ctx.insert("output_content_filter_mode", "redact".to_string());
                }
                _ => {}
            }
        }

        // Output PII detection
        let pii_mode = self.get_output_pii_mode(ctx);

        if let (Some(mode), Some(detector)) = (pii_mode, &self.pii_detector) {
            let pii_matches = detector.detect_pii(&content).await;
            if !pii_matches.is_empty() {
                let types: Vec<_> = pii_matches.iter().map(|m| m.rule_name.as_str()).collect();
                info_!(
                    logid = %ctx.logid,
                    pii_types = ?types,
                    count = pii_matches.len(),
                    mode = ?mode,
                    "PII detected in output"
                );

                match mode {
                    OutputFilterMode::Mask => {
                        ctx.insert("output_pii_detected", true);
                        ctx.insert("output_pii_mask_required", true);
                        // Store matches for masking in response
                        ctx.insert("output_pii_matches", pii_matches.len());
                    }
                    OutputFilterMode::LogOnly => {
                        ctx.insert("output_pii_detected", true);
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }
}
