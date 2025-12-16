//! Request context and metadata.

use crate::auth::AuthContext;
use std::time::Instant;

/// Metadata collected during request processing.
#[derive(Debug, Clone)]
pub struct RequestMetadata {
    /// Endpoint ID used (may differ from original if fallback occurred).
    pub endpoint_id: String,
    /// Provider ID used.
    pub provider_id: String,
    /// Original endpoint ID (if fallback occurred).
    pub fallback_from: Option<String>,
    /// Estimated input tokens (for pre-authorization).
    pub estimated_input_tokens: Option<i32>,
    /// Estimated output tokens (for pre-authorization).
    pub estimated_output_tokens: Option<i32>,
    /// Input tokens used.
    pub input_tokens: i32,
    /// Output tokens used.
    pub output_tokens: i32,
    /// Request latency in milliseconds.
    pub latency_ms: i32,
    /// Total cost in microcents.
    pub total_cost: i64,
    /// Service fee in microcents (BYOK only).
    pub service_fee: i64,
    /// Whether this is a BYOK request.
    pub is_byok: bool,
}

impl RequestMetadata {
    pub fn new(ctx: &AuthContext) -> Self {
        Self {
            endpoint_id: ctx.endpoint.id.clone(),
            provider_id: ctx.provider.id.clone(),
            fallback_from: None,
            estimated_input_tokens: None,
            estimated_output_tokens: None,
            input_tokens: 0,
            output_tokens: 0,
            latency_ms: 0,
            total_cost: 0,
            service_fee: 0,
            is_byok: ctx.provider.source == "byok",
        }
    }
}

/// Full request context including auth and timing.
#[derive(Debug, Clone)]
pub struct RequestContext {
    /// Authentication context.
    pub auth: AuthContext,
    /// Request start time.
    pub start_time: Instant,
    /// Collected metadata.
    pub metadata: RequestMetadata,
}

impl RequestContext {
    pub fn new(auth: AuthContext) -> Self {
        let metadata = RequestMetadata::new(&auth);
        Self {
            auth,
            start_time: Instant::now(),
            metadata,
        }
    }

    /// Get elapsed time in milliseconds.
    pub fn elapsed_ms(&self) -> i32 {
        self.start_time.elapsed().as_millis() as i32
    }

    /// Mark as fallback from another endpoint.
    pub fn set_fallback(&mut self, original_endpoint_id: &str, new_auth: AuthContext) {
        self.metadata.fallback_from = Some(original_endpoint_id.to_string());
        self.metadata.endpoint_id = new_auth.endpoint.id.clone();
        self.metadata.provider_id = new_auth.provider.id.clone();
        self.metadata.is_byok = new_auth.provider.source == "byok";
        self.auth = new_auth;
    }

    /// Update token counts from response.
    pub fn set_tokens(&mut self, input: i32, output: i32) {
        self.metadata.input_tokens = input;
        self.metadata.output_tokens = output;
        self.metadata.latency_ms = self.elapsed_ms();
    }

    /// Update cost information.
    pub fn set_cost(&mut self, total_cost: i64, service_fee: i64) {
        self.metadata.total_cost = total_cost;
        self.metadata.service_fee = service_fee;
    }

    /// Set estimated token counts for pre-authorization.
    pub fn set_estimated_tokens(&mut self, input: i32, output: i32) {
        self.metadata.estimated_input_tokens = Some(input);
        self.metadata.estimated_output_tokens = Some(output);
    }
}
