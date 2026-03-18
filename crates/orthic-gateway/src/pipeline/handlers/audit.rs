//! Audit logging handler.
//!
//! Supports tail-based sampling: after seeing the request outcome,
//! errors/slow/expensive requests always get full detail, while normal
//! requests may have content and handler timings stripped per config.

use crate::audit::{AuditEvent, AuditLogger, EventType};
use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use async_trait::async_trait;
use orthic_telemetry::{debug_, metrics};
use std::sync::Arc;

/// Handler for audit logging.
///
/// Logs request/response events for compliance and debugging.
pub struct AuditHandler {
    logger: Arc<AuditLogger>,
    event_type: EventType,
}

impl AuditHandler {
    /// Create a new audit handler for request events.
    pub fn for_request(logger: Arc<AuditLogger>) -> Self {
        Self {
            logger,
            event_type: EventType::Request,
        }
    }

    /// Create a new audit handler for response events.
    pub fn for_response(logger: Arc<AuditLogger>) -> Self {
        Self {
            logger,
            event_type: EventType::Response,
        }
    }

    /// Create a new audit handler for auth success events.
    pub fn for_auth_success(logger: Arc<AuditLogger>) -> Self {
        Self {
            logger,
            event_type: EventType::AuthSuccess,
        }
    }

    /// Create a new audit handler for error events.
    pub fn for_error(logger: Arc<AuditLogger>) -> Self {
        Self {
            logger,
            event_type: EventType::Error,
        }
    }
}

#[async_trait]
impl Handler<PipelineContext> for AuditHandler {
    fn name(&self) -> &'static str {
        "audit"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        debug_!(logid = %ctx.logid, event_type = ?self.event_type, "audit handler started");

        let mut event = AuditEvent::new(self.event_type, ctx.logid.clone());

        // Populate from auth context if available
        if let Some(auth) = ctx.auth() {
            // Identity fields
            event.api_key_id = Some(auth.api_key.id.clone());
            event.workspace_id = Some(auth.api_key.workspace_id.clone());
            event.organization_id = Some(auth.api_key.organization_id.clone());
            event.tenant_id = Some(auth.api_key.workspace_id.clone()); // Use workspace_id as tenant

            // Use actual provider/model if fallback occurred
            let model = ctx
                .get::<String>("actual_model")
                .unwrap_or_else(|| auth.target.model.clone());
            let provider_type = ctx
                .get::<String>("actual_provider_type")
                .unwrap_or_else(|| auth.provider.provider_type.clone());
            let provider_id = ctx
                .get::<String>("actual_provider_id")
                .unwrap_or_else(|| auth.provider.id.clone());

            // Request information
            event.model = Some(model);
            event.provider = Some(provider_type);
            event.provider_id = Some(provider_id);
            event.route_id = Some(auth.route.id.clone());
            event.is_streaming = Some(ctx.is_stream());
        }

        // Populate token counts
        if ctx.input_tokens() > 0 || ctx.output_tokens() > 0 {
            event.tokens_in = Some(ctx.input_tokens() as u32);
            event.tokens_out = Some(ctx.output_tokens() as u32);
        }

        // Populate cost (provider_cost + service_fee in microcents)
        let (provider_cost, service_fee) = ctx.cost();
        if provider_cost > 0 || service_fee > 0 {
            event.cost_microcents = Some(provider_cost + service_fee);
        }

        // Populate latency
        let latency = ctx.elapsed_ms();
        if latency > 0 {
            event.latency_ms = Some(latency as u64);
        }

        // Capture prompt content from request (messages → JSON string)
        if let Some(request) = ctx.request() {
            if !request.messages.is_empty() {
                if let Ok(json) = serde_json::to_string(&request.messages) {
                    event.set_prompt(json);
                }
            }
        }

        // Capture response content from context extensions
        if let Some(response_blocks) = ctx.get::<String>("response_content_blocks") {
            event.set_response(response_blocks);
        }

        // Check for error
        if let Some(error_code) = ctx.get::<String>("error_code") {
            event.error = Some(error_code);
        }

        // Trace context from session tracking headers
        if let Some(trace_id) = ctx.get::<String>("trace_id") {
            event.trace_id = Some(trace_id);
        }
        if let Some(span_id) = ctx.get::<String>("span_id") {
            event.span_id = Some(span_id);
        }
        if let Some(parent_span_id) = ctx.get::<String>("parent_span_id") {
            event.parent_span_id = Some(parent_span_id);
        }
        if let Some(session_id) = ctx.get::<String>("session_id") {
            event.session_id = Some(session_id);
        }
        if let Some(response_id) = ctx.get::<String>("response_id") {
            event.response_id = Some(response_id);
        }
        if let Some(prev_id) = ctx.get::<String>("previous_response_id") {
            event.previous_response_id = Some(prev_id);
        }

        // Custom metadata from X-Orthic-Meta-* headers
        if let Some(metadata) = ctx.get::<serde_json::Value>("metadata") {
            event.set_metadata(metadata);
        }

        // Pipeline timing from PipelineProcessor
        if let Some(timing) = ctx.get::<serde_json::Value>("pipeline_timing") {
            let meta = event.metadata.get_or_insert_with(|| serde_json::json!({}));
            if let Some(obj) = meta.as_object_mut() {
                obj.insert("_pipeline_timing".to_string(), timing);
            }
        }

        // Handler-level timing from PipelineProcessor
        if let Some(handler_timings) = ctx.get::<serde_json::Value>("handler_timings") {
            let meta = event.metadata.get_or_insert_with(|| serde_json::json!({}));
            if let Some(obj) = meta.as_object_mut() {
                obj.insert("_handler_timings".to_string(), handler_timings);
            }
        }

        // Lifecycle timing (pipeline + provider + post-response)
        if let Some(lifecycle) = ctx.get::<serde_json::Value>("lifecycle") {
            let meta = event.metadata.get_or_insert_with(|| serde_json::json!({}));
            if let Some(obj) = meta.as_object_mut() {
                obj.insert("_lifecycle".to_string(), lifecycle);
            }
        }

        // Retry attempts from provider forwarding
        if let Some(retry_attempts) = ctx.get::<serde_json::Value>("retry_attempts") {
            let meta = event.metadata.get_or_insert_with(|| serde_json::json!({}));
            if let Some(obj) = meta.as_object_mut() {
                obj.insert("_retry_attempts".to_string(), retry_attempts);
            }
        }

        // Tool loop metrics from server-side tool execution
        if let Some(iterations) = ctx.get::<u32>("tool_iterations") {
            event.tool_iterations = Some(iterations);
        }
        if let Some(calls) = ctx.get::<u32>("tool_calls_count") {
            event.tool_calls_count = Some(calls);
        }
        if let Some(errors) = ctx.get::<u32>("tool_errors_count") {
            event.tool_errors_count = Some(errors);
        }
        if let Some(latency) = ctx.get::<u64>("tool_latency_ms") {
            event.tool_latency_ms = Some(latency);
        }

        // Tail-based sampling: evaluate after outcome is known
        let sampling_decision = self.evaluate_sampling(ctx, &event);

        match sampling_decision {
            SamplingDecision::Drop => {
                debug_!(
                    logid = %ctx.logid,
                    event_type = ?self.event_type,
                    "audit event dropped by sampling"
                );
                if let Some(auth) = ctx.auth() {
                    metrics::record_logging_sampled(
                        &auth.api_key.organization_id,
                        &auth.api_key.workspace_id,
                        &auth.route.id,
                        "dropped",
                        &sampling_decision.rule_name(),
                    );
                }
                return Ok(());
            }
            SamplingDecision::Minimal(ref rule_name) => {
                debug_!(
                    logid = %ctx.logid,
                    event_type = ?self.event_type,
                    rule = %rule_name,
                    "audit event sampled down to minimal"
                );
                event.strip_detail();
            }
            SamplingDecision::Full(ref rule_name) => {
                debug_!(
                    logid = %ctx.logid,
                    event_type = ?self.event_type,
                    rule = %rule_name,
                    "audit event logged with full detail"
                );
            }
        }

        // Record logging metrics
        if let Some(auth) = ctx.auth() {
            let status = if matches!(sampling_decision, SamplingDecision::Minimal(_)) {
                "minimal"
            } else {
                "logged"
            };
            metrics::record_logging_sampled(
                &auth.api_key.organization_id,
                &auth.api_key.workspace_id,
                &auth.route.id,
                status,
                &sampling_decision.rule_name(),
            );
        }

        self.logger.log(event);

        Ok(())
    }
}

/// Sampling outcome after tail-based evaluation.
enum SamplingDecision {
    /// Log with full detail.
    Full(String),
    /// Log with stripped detail (no content, no handler timings).
    Minimal(String),
    /// Drop entirely — don't log this event.
    Drop,
}

impl SamplingDecision {
    fn rule_name(&self) -> String {
        match self {
            Self::Full(r) | Self::Minimal(r) => r.clone(),
            Self::Drop => "drop".into(),
        }
    }
}

impl AuditHandler {
    /// Evaluate tail-based sampling rules.
    ///
    /// Priority: error/exceptional events always get full detail.
    /// Then evaluate config sampling rules by condition.
    /// Default: full detail if no sampling config.
    fn evaluate_sampling(&self, ctx: &PipelineContext, event: &AuditEvent) -> SamplingDecision {
        // Error events always get full detail
        if event.error.is_some()
            || matches!(
                self.event_type,
                EventType::Error
                    | EventType::RateLimited
                    | EventType::QuotaExceeded
                    | EventType::ContentBlocked
            )
        {
            return SamplingDecision::Full("error_always_full".into());
        }

        // Get sampling config from route
        let sampling = ctx
            .auth()
            .and_then(|auth| auth.parsed_config.logging.as_ref())
            .and_then(|logging| logging.sampling.as_ref());

        let sampling = match sampling {
            Some(s) => s,
            None => return SamplingDecision::Full("default".into()),
        };

        // Evaluate conditional rules first (order matters)
        if let Some(rules) = &sampling.rules {
            for rule in rules {
                if self.matches_condition(&rule.condition, event) {
                    return self.apply_rate(rule.rate, &rule.condition);
                }
            }
        }

        // Fall back to base rate
        match sampling.rate {
            Some(rate) => self.apply_rate(rate, "base_rate"),
            None => SamplingDecision::Full("default".into()),
        }
    }

    /// Check if event matches a sampling rule condition.
    fn matches_condition(&self, condition: &str, event: &AuditEvent) -> bool {
        match condition.trim() {
            "*" => true,
            c if c.starts_with("latency_ms") => parse_threshold(c, "latency_ms")
                .map(|thresh| event.latency_ms.unwrap_or(0) > thresh as u64)
                .unwrap_or(false),
            c if c.starts_with("cost_microcents") => parse_threshold(c, "cost_microcents")
                .map(|thresh| event.cost_microcents.unwrap_or(0) > thresh as i64)
                .unwrap_or(false),
            c if c.starts_with("tokens_total") => {
                let total = event.tokens_in.unwrap_or(0) + event.tokens_out.unwrap_or(0);
                parse_threshold(c, "tokens_total")
                    .map(|thresh| total > thresh as u32)
                    .unwrap_or(false)
            }
            _ => false,
        }
    }

    /// Apply a sampling rate: 1.0 = always full, 0.0 = always drop.
    /// Values between 0.0 and 1.0 randomly decide; below 0.5 → minimal, else full.
    fn apply_rate(&self, rate: f64, rule_name: &str) -> SamplingDecision {
        // Reject NaN/Infinity — treat as full sampling to avoid silent bypass
        if !rate.is_finite() || rate >= 1.0 {
            return SamplingDecision::Full(rule_name.into());
        }
        if rate <= 0.0 {
            return SamplingDecision::Drop;
        }

        if should_sample(rate) {
            SamplingDecision::Full(rule_name.into())
        } else {
            SamplingDecision::Minimal(rule_name.into())
        }
    }
}

/// Parse a threshold condition like "latency_ms > 5000".
fn parse_threshold(condition: &str, prefix: &str) -> Option<f64> {
    let rest = condition.strip_prefix(prefix)?.trim();
    let rest = rest.strip_prefix('>')?.trim();
    rest.parse::<f64>().ok()
}

/// Fast thread-local xorshift64 PRNG for sampling decisions.
fn should_sample(rate: f64) -> bool {
    use std::cell::Cell;
    thread_local! {
        static RNG: Cell<u64> = const { Cell::new(0) };
    }
    RNG.with(|cell| {
        let mut state = cell.get();
        if state == 0 {
            state = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64;
            if state == 0 {
                state = 1;
            }
        }
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        cell.set(state);
        (state as f64 / u64::MAX as f64) < rate
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_threshold() {
        assert_eq!(
            parse_threshold("latency_ms > 5000", "latency_ms"),
            Some(5000.0)
        );
        assert_eq!(
            parse_threshold("latency_ms >5000", "latency_ms"),
            Some(5000.0)
        );
        assert_eq!(
            parse_threshold("cost_microcents > 100000", "cost_microcents"),
            Some(100000.0)
        );
        assert_eq!(
            parse_threshold("tokens_total > 10000", "tokens_total"),
            Some(10000.0)
        );
        assert_eq!(parse_threshold("invalid", "latency_ms"), None);
    }

    #[test]
    fn test_should_sample_extremes() {
        // rate = 1.0 should always sample (but should_sample is <, so 1.0 always true)
        let mut sampled = 0;
        for _ in 0..100 {
            if should_sample(1.0) {
                sampled += 1;
            }
        }
        assert_eq!(sampled, 100);

        // rate = 0.0 should never sample
        sampled = 0;
        for _ in 0..100 {
            if should_sample(0.0) {
                sampled += 1;
            }
        }
        assert_eq!(sampled, 0);
    }

    #[test]
    fn test_should_sample_partial() {
        // rate = 0.5 should sample roughly half
        let mut sampled = 0;
        let total = 10000;
        for _ in 0..total {
            if should_sample(0.5) {
                sampled += 1;
            }
        }
        let ratio = sampled as f64 / total as f64;
        assert!(ratio > 0.3 && ratio < 0.7, "ratio was {ratio}");
    }

    #[test]
    fn test_strip_detail() {
        let mut event = AuditEvent::new(EventType::Response, "test".into());
        event.prompt_content = Some("hello".into());
        event.response_content = Some("world".into());
        event.tools_used = Some(vec![]);
        event.metadata = Some(serde_json::json!({
            "_handler_timings": [],
            "_pipeline_timing": {},
            "_lifecycle": {"total_ms": 100},
            "_retry_attempts": [],
            "user_key": "kept"
        }));

        event.strip_detail();

        assert!(event.prompt_content.is_none());
        assert!(event.response_content.is_none());
        assert!(event.tools_used.is_none());
        let meta = event.metadata.unwrap();
        let obj = meta.as_object().unwrap();
        assert!(!obj.contains_key("_handler_timings"));
        assert!(!obj.contains_key("_retry_attempts"));
        assert!(obj.contains_key("_lifecycle"), "lifecycle should be kept");
        assert!(
            obj.contains_key("_pipeline_timing"),
            "pipeline_timing should be kept"
        );
        assert!(obj.contains_key("user_key"), "user metadata should be kept");
    }
}
