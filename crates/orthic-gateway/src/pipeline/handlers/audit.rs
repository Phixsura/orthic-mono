//! Audit logging handler.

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
        let mut event = AuditEvent::new(self.event_type, ctx.logid.clone());

        // Populate from auth context if available
        if let Some(auth) = ctx.auth() {
            // Identity fields
            event.api_key_id = Some(auth.api_key.id.clone());
            event.workspace_id = Some(auth.api_key.workspace_id.clone());
            event.organization_id = Some(auth.api_key.organization_id.clone());
            event.tenant_id = Some(auth.api_key.workspace_id.clone()); // Use workspace_id as tenant

            // Request information
            event.model = Some(auth.target.model.clone());
            event.provider = Some(auth.provider.provider_type.clone());
            event.provider_id = Some(auth.provider.id.clone());
            event.route_id = Some(auth.route.id.clone());
            event.is_streaming = Some(ctx.is_stream());
        }

        // Populate token counts
        if ctx.input_tokens() > 0 || ctx.output_tokens() > 0 {
            event.tokens_in = Some(ctx.input_tokens() as u32);
            event.tokens_out = Some(ctx.output_tokens() as u32);
        }

        // Populate latency
        let latency = ctx.elapsed_ms();
        if latency > 0 {
            event.latency_ms = Some(latency as u64);
        }

        // Check for error
        if let Some(error_code) = ctx.get::<String>("error_code") {
            event.error = Some(error_code);
        }

        // Custom metadata from X-Orthic-Meta-* headers
        if let Some(metadata) = ctx.get::<serde_json::Value>("metadata") {
            event.set_metadata(metadata);
        }

        debug_!(
            logid = %ctx.logid,
            event_type = ?self.event_type,
            "logging audit event"
        );

        // Record logging metrics
        if let Some(auth) = ctx.auth() {
            let rule = match self.event_type {
                EventType::Error => "error",
                EventType::RateLimited => "error",
                EventType::QuotaExceeded => "error",
                EventType::ContentBlocked => "error",
                _ => "default",
            };
            metrics::record_logging_sampled(
                &auth.api_key.organization_id,
                &auth.api_key.workspace_id,
                &auth.route.id,
                "logged",
                rule,
            );
        }

        self.logger.log(event);

        Ok(())
    }
}
