//! Pipeline context for passing data between handlers.

use crate::auth::AuthContext;
use airlock_providers::ChatRequest;
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

/// Context passed through the pipeline.
///
/// Handlers can read/write to this context to pass data to subsequent handlers.
#[derive(Clone)]
pub struct PipelineContext {
    /// Request ID for tracing.
    pub request_id: String,

    /// API key from request.
    pub api_key: Option<String>,

    /// Resolved authentication context (set by AuthHandler).
    pub auth: Option<AuthContext>,

    /// Chat request (may be modified by handlers).
    pub request: Option<ChatRequest>,

    /// Whether this is a streaming request.
    pub is_stream: bool,

    /// Token counts (set by TokenizerHandler).
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub estimated_input_tokens: i32,
    pub estimated_output_tokens: i32,

    /// Billing info (set by BillingHandler).
    pub provider_cost: i64,
    pub service_fee: i64,

    /// Whether using BYOK.
    pub is_byok: bool,

    /// Original endpoint ID (before fallback).
    pub original_endpoint_id: Option<String>,

    /// Request start time.
    pub start_time: std::time::Instant,

    /// Arbitrary typed extensions for custom handlers.
    extensions: HashMap<&'static str, Arc<dyn Any + Send + Sync>>,
}

impl Default for PipelineContext {
    fn default() -> Self {
        Self {
            request_id: String::new(),
            api_key: None,
            auth: None,
            request: None,
            is_stream: false,
            input_tokens: 0,
            output_tokens: 0,
            estimated_input_tokens: 0,
            estimated_output_tokens: 0,
            provider_cost: 0,
            service_fee: 0,
            is_byok: false,
            original_endpoint_id: None,
            start_time: std::time::Instant::now(),
            extensions: HashMap::new(),
        }
    }
}

impl PipelineContext {
    pub fn new(request_id: impl Into<String>) -> Self {
        Self {
            request_id: request_id.into(),
            ..Default::default()
        }
    }

    /// Get elapsed time in milliseconds.
    pub fn elapsed_ms(&self) -> i64 {
        self.start_time.elapsed().as_millis() as i64
    }

    /// Insert a typed extension.
    pub fn insert<T: Any + Send + Sync>(&mut self, key: &'static str, value: T) {
        self.extensions.insert(key, Arc::new(value));
    }

    /// Get a typed extension.
    pub fn get<T: Any + Send + Sync>(&self, key: &'static str) -> Option<&T> {
        self.extensions.get(key).and_then(|v| v.downcast_ref())
    }

    /// Check if extension exists.
    pub fn contains(&self, key: &'static str) -> bool {
        self.extensions.contains_key(key)
    }

    /// Get auth context, panics if not set.
    pub fn auth_context(&self) -> &AuthContext {
        self.auth.as_ref().expect("auth context not set")
    }

    /// Set authentication context and derive related fields.
    pub fn set_auth(&mut self, auth: AuthContext) {
        self.is_byok = auth.provider.source == "byok";
        self.auth = Some(auth);
    }

    /// Record token usage.
    pub fn set_tokens(&mut self, input: i32, output: i32) {
        self.input_tokens = input;
        self.output_tokens = output;
    }

    /// Record estimated tokens for credit check.
    pub fn set_estimated_tokens(&mut self, input: i32, output: i32) {
        self.estimated_input_tokens = input;
        self.estimated_output_tokens = output;
    }

    /// Record billing info.
    pub fn set_cost(&mut self, provider_cost: i64, service_fee: i64) {
        self.provider_cost = provider_cost;
        self.service_fee = service_fee;
    }

    /// Mark that fallback was used.
    pub fn set_fallback(&mut self, original_endpoint_id: &str, new_auth: AuthContext) {
        self.original_endpoint_id = Some(original_endpoint_id.to_string());
        self.set_auth(new_auth);
    }

    /// Clear request to free memory after pipeline execution.
    /// The request is only needed during filtering; afterward it can be released.
    pub fn clear_request(&mut self) {
        self.request = None;
    }
}
