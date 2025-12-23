//! Content filtering handler.

use crate::filter::{InjectionDetector, PiiDetection, SensitiveWordFilter};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::pipeline::SettingsStoreType;
use async_trait::async_trait;
use orthic_settings::{Scope, SettingsStoreExt};
use orthic_telemetry::{debug_, warn_};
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
    /// Disabled - no action taken.
    Disabled,
}

impl FilterMode {
    /// Parse filter mode from settings value string.
    ///
    /// Valid values: "block", "mask", "log_only", "disabled"
    pub fn from_settings_value(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "block" => Some(Self::Block),
            "mask" => Some(Self::Mask),
            "log_only" | "logonly" => Some(Self::LogOnly),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }

    /// Check if this mode is effectively disabled (no action).
    pub fn is_disabled(&self) -> bool {
        matches!(self, Self::Disabled)
    }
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
/// Supports dynamic per-tenant settings via orthic-settings.
pub struct FilterHandler {
    pii_detector: Option<Arc<dyn PiiDetection>>,
    injection_detector: Arc<InjectionDetector>,
    sensitive_filter: Arc<SensitiveWordFilter>,
    config: FilterConfig,
    /// Settings store for dynamic pii.action reading.
    settings: Option<Arc<SettingsStoreType>>,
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
            settings: None,
        }
    }

    /// Create a new filter handler with settings store for dynamic configuration.
    ///
    /// When settings is available, pii.action is read dynamically per-request
    /// based on the tenant from auth context.
    pub fn with_settings(config: FilterConfig, settings: Arc<SettingsStoreType>) -> Self {
        Self {
            pii_detector: None,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            config,
            settings: Some(settings),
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
            settings: None,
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
            settings: None,
        }
    }

    /// Create a filter handler with PII detector and settings store.
    ///
    /// This is the most complete constructor that enables:
    /// - Database-driven PII detection
    /// - Dynamic per-tenant pii.action settings
    /// - Endpoint-level pii_action overrides
    pub fn with_full_config(
        config: FilterConfig,
        pii_detector: Option<Arc<dyn PiiDetection>>,
        settings: Option<Arc<SettingsStoreType>>,
    ) -> Self {
        Self {
            pii_detector,
            injection_detector: Arc::new(InjectionDetector::new()),
            sensitive_filter: Arc::new(SensitiveWordFilter::default()),
            config,
            settings,
        }
    }

    /// Get effective PII mode with priority: endpoint > settings > config.
    ///
    /// Priority order:
    /// 1. `endpoint.pii_action` - endpoint-level override (most specific)
    /// 2. `settings["pii.action"]` - tenant-level settings
    /// 3. `config.pii_mode` - static configuration (default)
    ///
    /// The tenant for settings lookup is determined by:
    /// - `organization_id` if present (organization-level settings)
    /// - `owner_id` otherwise (personal user settings)
    async fn effective_pii_mode(&self, ctx: &PipelineContext) -> Option<FilterMode> {
        if let Some(auth) = ctx.auth() {
            // Priority 1: Check endpoint-level pii_action override
            if let Some(ref action) = auth.endpoint.pii_action {
                debug_!(
                    request_id = %ctx.request_id,
                    endpoint_id = %auth.endpoint.id,
                    pii_action = %action,
                    "using endpoint-level pii_action"
                );
                match FilterMode::from_settings_value(action) {
                    Some(mode) if mode.is_disabled() => return None,
                    Some(mode) => return Some(mode),
                    None => {
                        warn_!(
                            request_id = %ctx.request_id,
                            action = %action,
                            "unknown endpoint pii_action value, checking settings"
                        );
                    }
                }
            }

            // Priority 2: Check settings store
            if let Some(settings) = &self.settings {
                // Use organization_id if present, otherwise fall back to owner_id
                // This ensures org-level settings apply to all members
                let tenant_id = auth
                    .api_key
                    .organization_id
                    .as_ref()
                    .unwrap_or(&auth.api_key.owner_id);
                let scope = Scope::Tenant(tenant_id.clone());

                // Read pii.action setting with fallback to "log_only"
                let action: String = settings.get_or("pii.action", &scope, "log_only".to_string()).await;

                let is_org = auth.api_key.organization_id.is_some();
                debug_!(
                    request_id = %ctx.request_id,
                    tenant = %tenant_id,
                    tenant_type = if is_org { "organization" } else { "user" },
                    pii_action = %action,
                    "read pii.action from settings"
                );

                // Convert to FilterMode
                match FilterMode::from_settings_value(&action) {
                    Some(mode) if mode.is_disabled() => return None,
                    Some(mode) => return Some(mode),
                    None => {
                        warn_!(
                            request_id = %ctx.request_id,
                            action = %action,
                            "unknown pii.action value, falling back to config"
                        );
                    }
                }
            }
        }

        // Priority 3: Fall back to static config
        self.config.pii_mode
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
                    FilterMode::Disabled => {
                        // Should not reach here as injection_mode is Option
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
                    FilterMode::Disabled => {
                        // Should not reach here as sensitive_mode is Option
                    }
                }
            }
        }

        // PII detection - use dynamic mode from settings if available
        // Get effective PII mode (from settings or config)
        let pii_mode = self.effective_pii_mode(ctx).await;

        if let (Some(mode), Some(detector)) = (pii_mode, &self.pii_detector) {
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
                    FilterMode::Disabled => {
                        // Should not reach here as effective_pii_mode returns None for disabled
                    }
                }
            }
        }

        Ok(())
    }
}
