//! Pipeline context for passing data between handlers.
//!
//! Uses interior mutability patterns for concurrent-safe access:
//! - `OnceLock` for write-once fields (auth, request)
//! - `Atomic*` for counters (tokens, cost)
//! - `DashMap` for extensions

use crate::routing::RouteAuthContext;
use airlock_providers::ChatRequest;
use dashmap::DashMap;
use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};

/// Context passed through the pipeline.
///
/// Uses interior mutability for concurrent-safe access by parallel handlers.
/// Handlers receive `&PipelineContext` (immutable reference) and use
/// atomic operations or `OnceLock::set` for writes.
pub struct PipelineContext {
    /// Log ID for tracing (immutable after creation, 34-char unique ID).
    pub logid: String,

    /// API key from request (write-once).
    api_key: OnceLock<String>,

    /// Resolved authentication context (write-once by AuthHandler).
    auth: OnceLock<RouteAuthContext>,

    /// Chat request (write-once).
    request: OnceLock<ChatRequest>,

    /// Whether this is a streaming request (set once).
    is_stream: AtomicBool,

    /// Token counts (atomic for concurrent updates).
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    estimated_input_tokens: AtomicI32,
    estimated_output_tokens: AtomicI32,

    /// Billing info (atomic for concurrent updates).
    provider_cost: AtomicI64,
    service_fee: AtomicI64,

    /// Whether using BYOK (derived from auth).
    is_byok: AtomicBool,

    /// Whether this is synthetic (mock) traffic.
    /// Synthetic traffic is recorded in Prometheus but NOT in PostgreSQL.
    is_synthetic: AtomicBool,

    /// Original route ID (before fallback, write-once).
    original_route_id: OnceLock<String>,

    /// Request start time (immutable).
    start_time: std::time::Instant,

    /// Arbitrary typed extensions for custom handlers (concurrent-safe).
    extensions: DashMap<&'static str, Arc<dyn Any + Send + Sync>>,
}

// Manual Clone implementation since DashMap doesn't derive Clone automatically
impl Clone for PipelineContext {
    fn clone(&self) -> Self {
        let new_extensions = DashMap::new();
        for entry in self.extensions.iter() {
            new_extensions.insert(*entry.key(), entry.value().clone());
        }

        Self {
            logid: self.logid.clone(),
            api_key: self
                .api_key
                .get()
                .cloned()
                .map(once_lock_from)
                .unwrap_or_default(),
            auth: self
                .auth
                .get()
                .cloned()
                .map(once_lock_from)
                .unwrap_or_default(),
            request: self
                .request
                .get()
                .cloned()
                .map(once_lock_from)
                .unwrap_or_default(),
            is_stream: AtomicBool::new(self.is_stream.load(Ordering::Relaxed)),
            input_tokens: AtomicI32::new(self.input_tokens.load(Ordering::Relaxed)),
            output_tokens: AtomicI32::new(self.output_tokens.load(Ordering::Relaxed)),
            estimated_input_tokens: AtomicI32::new(
                self.estimated_input_tokens.load(Ordering::Relaxed),
            ),
            estimated_output_tokens: AtomicI32::new(
                self.estimated_output_tokens.load(Ordering::Relaxed),
            ),
            provider_cost: AtomicI64::new(self.provider_cost.load(Ordering::Relaxed)),
            service_fee: AtomicI64::new(self.service_fee.load(Ordering::Relaxed)),
            is_byok: AtomicBool::new(self.is_byok.load(Ordering::Relaxed)),
            is_synthetic: AtomicBool::new(self.is_synthetic.load(Ordering::Relaxed)),
            original_route_id: self
                .original_route_id
                .get()
                .cloned()
                .map(once_lock_from)
                .unwrap_or_default(),
            start_time: self.start_time,
            extensions: new_extensions,
        }
    }
}

/// Helper function for creating OnceLock from value
fn once_lock_from<T>(value: T) -> OnceLock<T> {
    let lock = OnceLock::new();
    let _ = lock.set(value);
    lock
}

impl Default for PipelineContext {
    fn default() -> Self {
        Self {
            logid: String::new(),
            api_key: OnceLock::new(),
            auth: OnceLock::new(),
            request: OnceLock::new(),
            is_stream: AtomicBool::new(false),
            input_tokens: AtomicI32::new(0),
            output_tokens: AtomicI32::new(0),
            estimated_input_tokens: AtomicI32::new(0),
            estimated_output_tokens: AtomicI32::new(0),
            provider_cost: AtomicI64::new(0),
            service_fee: AtomicI64::new(0),
            is_byok: AtomicBool::new(false),
            is_synthetic: AtomicBool::new(false),
            original_route_id: OnceLock::new(),
            start_time: std::time::Instant::now(),
            extensions: DashMap::new(),
        }
    }
}

impl PipelineContext {
    /// Create a new context with the given log ID.
    pub fn new(logid: impl Into<String>) -> Self {
        Self {
            logid: logid.into(),
            ..Default::default()
        }
    }

    // === Immutable accessors ===

    /// Get elapsed time in milliseconds.
    pub fn elapsed_ms(&self) -> i64 {
        self.start_time.elapsed().as_millis() as i64
    }

    /// Get API key.
    pub fn api_key(&self) -> Option<&String> {
        self.api_key.get()
    }

    /// Get authentication context.
    pub fn auth(&self) -> Option<&RouteAuthContext> {
        self.auth.get()
    }

    /// Get authentication context, panics if not set.
    pub fn auth_context(&self) -> &RouteAuthContext {
        self.auth.get().expect("auth context not set")
    }

    /// Get chat request.
    pub fn request(&self) -> Option<&ChatRequest> {
        self.request.get()
    }

    /// Check if streaming.
    pub fn is_stream(&self) -> bool {
        self.is_stream.load(Ordering::Relaxed)
    }

    /// Get input tokens.
    pub fn input_tokens(&self) -> i32 {
        self.input_tokens.load(Ordering::Relaxed)
    }

    /// Get output tokens.
    pub fn output_tokens(&self) -> i32 {
        self.output_tokens.load(Ordering::Relaxed)
    }

    /// Get token counts as tuple.
    pub fn tokens(&self) -> (i32, i32) {
        (
            self.input_tokens.load(Ordering::Relaxed),
            self.output_tokens.load(Ordering::Relaxed),
        )
    }

    /// Get estimated input tokens.
    pub fn estimated_input_tokens(&self) -> i32 {
        self.estimated_input_tokens.load(Ordering::Relaxed)
    }

    /// Get estimated output tokens.
    pub fn estimated_output_tokens(&self) -> i32 {
        self.estimated_output_tokens.load(Ordering::Relaxed)
    }

    /// Get provider cost.
    pub fn provider_cost(&self) -> i64 {
        self.provider_cost.load(Ordering::Relaxed)
    }

    /// Get service fee.
    pub fn service_fee(&self) -> i64 {
        self.service_fee.load(Ordering::Relaxed)
    }

    /// Get cost as tuple (provider_cost, service_fee).
    pub fn cost(&self) -> (i64, i64) {
        (
            self.provider_cost.load(Ordering::Relaxed),
            self.service_fee.load(Ordering::Relaxed),
        )
    }

    /// Check if BYOK mode.
    pub fn is_byok(&self) -> bool {
        self.is_byok.load(Ordering::Relaxed)
    }

    /// Check if synthetic (mock) traffic.
    ///
    /// Synthetic traffic is recorded in Prometheus but NOT in PostgreSQL.
    pub fn is_synthetic(&self) -> bool {
        self.is_synthetic.load(Ordering::Relaxed)
    }

    /// Get original route ID (before fallback).
    pub fn original_route_id(&self) -> Option<&String> {
        self.original_route_id.get()
    }

    // === Interior mutable setters (thread-safe) ===

    /// Set API key (write-once).
    pub fn set_api_key(&self, key: String) -> bool {
        self.api_key.set(key).is_ok()
    }

    /// Set authentication context (write-once).
    /// Also sets is_byok based on provider source.
    pub fn set_auth(&self, auth: RouteAuthContext) -> bool {
        let is_byok = auth.provider.source == "byok";
        self.is_byok.store(is_byok, Ordering::Relaxed);
        self.auth.set(auth).is_ok()
    }

    /// Set chat request (write-once).
    pub fn set_request(&self, request: ChatRequest) -> bool {
        self.request.set(request).is_ok()
    }

    /// Set streaming flag.
    pub fn set_stream(&self, is_stream: bool) {
        self.is_stream.store(is_stream, Ordering::Relaxed);
    }

    /// Set token counts (atomic).
    pub fn set_tokens(&self, input: i32, output: i32) {
        self.input_tokens.store(input, Ordering::Relaxed);
        self.output_tokens.store(output, Ordering::Relaxed);
    }

    /// Set estimated tokens (atomic).
    pub fn set_estimated_tokens(&self, input: i32, output: i32) {
        self.estimated_input_tokens.store(input, Ordering::Relaxed);
        self.estimated_output_tokens
            .store(output, Ordering::Relaxed);
    }

    /// Set billing info (atomic).
    pub fn set_cost(&self, provider_cost: i64, service_fee: i64) {
        self.provider_cost.store(provider_cost, Ordering::Relaxed);
        self.service_fee.store(service_fee, Ordering::Relaxed);
    }

    /// Set original route ID for fallback tracking (write-once).
    pub fn set_original_route_id(&self, route_id: String) -> bool {
        self.original_route_id.set(route_id).is_ok()
    }

    /// Mark this as synthetic (mock) traffic.
    ///
    /// Synthetic traffic is recorded in Prometheus but NOT in PostgreSQL.
    pub fn set_synthetic(&self, synthetic: bool) {
        self.is_synthetic.store(synthetic, Ordering::Relaxed);
    }

    /// Mark that fallback was used.
    /// Sets original_route_id and updates auth with new context.
    pub fn set_fallback(&self, original_route_id: &str, new_auth: RouteAuthContext) {
        let _ = self
            .original_route_id
            .set(original_route_id.to_string());
        // Note: Cannot update auth if already set (OnceLock limitation)
        // For fallback, we update is_byok atomically
        self.is_byok
            .store(new_auth.provider.source == "byok", Ordering::Relaxed);
    }

    // === Extensions (concurrent-safe via DashMap) ===

    /// Insert a typed extension.
    pub fn insert<T: Any + Send + Sync>(&self, key: &'static str, value: T) {
        self.extensions.insert(key, Arc::new(value));
    }

    /// Get a typed extension.
    pub fn get<T: Any + Send + Sync + Clone>(&self, key: &'static str) -> Option<T> {
        self.extensions
            .get(key)
            .and_then(|v| v.downcast_ref::<T>().cloned())
    }

    /// Check if extension exists.
    pub fn contains(&self, key: &'static str) -> bool {
        self.extensions.contains_key(key)
    }

    /// Remove an extension.
    pub fn remove(&self, key: &'static str) -> bool {
        self.extensions.remove(key).is_some()
    }
}
