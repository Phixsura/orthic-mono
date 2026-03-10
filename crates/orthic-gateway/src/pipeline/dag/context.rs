//! Pipeline context for passing data between handlers.
//!
//! Uses interior mutability patterns for concurrent-safe access:
//! - `OnceLock` for write-once fields (auth, request)
//! - `Atomic*` for counters (tokens, cost)
//! - `DashMap` for extensions
//!
//! ## Clone Performance (ARCH-H001)
//!
//! `PipelineContext` implements `Clone` with the following characteristics:
//! - **O(1)** for atomic fields and OnceLock fields (cheap copies)
//! - **O(n)** for extensions DashMap where n = number of extensions
//!
//! Extensions are `Arc`-wrapped, so cloning iterates the map but only
//! increments reference counts (no deep copies). For typical usage with
//! 0-5 extensions, this is very fast.
//!
//! **Avoid cloning** in hot paths when possible. For fallback scenarios,
//! consider reusing the context or selectively copying only needed fields.

use super::OrthicError;
use crate::routing::RouteAuthContext;
use dashmap::DashMap;
use orthic_providers::UniversalRequest;
use orthic_telemetry::warn_;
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
    request: OnceLock<UniversalRequest>,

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

// Manual Clone implementation since DashMap doesn't derive Clone automatically.
//
// ARCH (ARCH-H001 fix): Document clone cost and optimization notes
//
// Clone is O(n) where n = number of extensions, but:
// - Atomic fields are cheap (just copy the value)
// - OnceLock fields clone the inner value (String, RouteAuthContext)
// - Extensions are Arc-wrapped, so we only increment ref counts
//
// For most requests with 0-5 extensions, this takes < 1 microsecond.
//
// SAFETY: Clone is only called from `clone_for_fallback()` (and tests), which
// runs after pipeline execution returns. At that point, no concurrent writers
// exist for the source context, so the Relaxed loads in clone see consistent
// values. Do not call clone on a context that has concurrent writers.
impl Clone for PipelineContext {
    fn clone(&self) -> Self {
        // ARCH (ARCH-H001): Shallow clone of Arc-wrapped extensions
        // This iterates the map but only increments reference counts
        let new_extensions = DashMap::with_capacity(self.extensions.len());
        for entry in self.extensions.iter() {
            new_extensions.insert(*entry.key(), Arc::clone(entry.value()));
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
    ///
    /// **DEPRECATED**: Use `auth()` instead and handle the None case properly.
    /// This method will panic if called before authentication is complete.
    #[deprecated(since = "0.2.0", note = "Use auth() and handle None case instead")]
    pub fn auth_context(&self) -> &RouteAuthContext {
        self.auth
            .get()
            .expect("auth context not set - ensure auth handler runs before this point")
    }

    /// Get authentication context or return an error.
    ///
    /// This is the preferred way to get auth context as it returns a proper error
    /// instead of panicking.
    pub fn require_auth(&self) -> Result<&RouteAuthContext, OrthicError> {
        self.auth
            .get()
            .ok_or_else(|| OrthicError::internal("auth context not set - authentication required"))
    }

    /// Get chat request.
    pub fn request(&self) -> Option<&UniversalRequest> {
        self.request.get()
    }

    /// Check if streaming.
    pub fn is_stream(&self) -> bool {
        self.is_stream.load(Ordering::Relaxed)
    }

    /// Get input tokens.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for consistency with setters.
    pub fn input_tokens(&self) -> i32 {
        self.input_tokens.load(Ordering::SeqCst)
    }

    /// Get output tokens.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for consistency with setters.
    pub fn output_tokens(&self) -> i32 {
        self.output_tokens.load(Ordering::SeqCst)
    }

    /// Get token counts as tuple.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for individual loads.
    /// Note: Two separate loads are not atomic as a pair, but safe
    /// due to pipeline phase ordering (writer completes before reader).
    pub fn tokens(&self) -> (i32, i32) {
        (
            self.input_tokens.load(Ordering::SeqCst),
            self.output_tokens.load(Ordering::SeqCst),
        )
    }

    /// Get estimated input tokens.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for consistency with setters.
    pub fn estimated_input_tokens(&self) -> i32 {
        self.estimated_input_tokens.load(Ordering::SeqCst)
    }

    /// Get estimated output tokens.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for consistency with setters.
    pub fn estimated_output_tokens(&self) -> i32 {
        self.estimated_output_tokens.load(Ordering::SeqCst)
    }

    /// Get provider cost.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for consistency with setters.
    pub fn provider_cost(&self) -> i64 {
        self.provider_cost.load(Ordering::SeqCst)
    }

    /// Get service fee.
    /// SECURITY (HIGH-006 fix): Uses SeqCst for consistency with setters.
    pub fn service_fee(&self) -> i64 {
        self.service_fee.load(Ordering::SeqCst)
    }

    /// Get cost as tuple (provider_cost, service_fee).
    /// SECURITY (HIGH-006 fix): Uses SeqCst for individual loads.
    /// Note: Two separate loads are not atomic as a pair, but safe
    /// due to pipeline phase ordering (writer completes before reader).
    pub fn cost(&self) -> (i64, i64) {
        (
            self.provider_cost.load(Ordering::SeqCst),
            self.service_fee.load(Ordering::SeqCst),
        )
    }

    /// Check if BYOK mode.
    pub fn is_byok(&self) -> bool {
        self.is_byok.load(Ordering::Relaxed)
    }

    /// Set BYOK mode (used when fallback changes provider type).
    ///
    /// CRITICAL-001 fix: After fallback succeeds, the actual provider may have
    /// different BYOK status than the original. This must be updated for
    /// correct billing calculation.
    pub fn set_byok(&self, is_byok: bool) {
        self.is_byok.store(is_byok, Ordering::Relaxed);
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
    ///
    /// Ordering: `auth` (OnceLock) must be set before `is_byok` (AtomicBool).
    /// Readers call `ctx.auth()` first and only read `is_byok` if auth is Some,
    /// so `auth` must be visible before `is_byok` to avoid observing a stale
    /// `is_byok` value without the corresponding auth context.
    pub fn set_auth(&self, auth: RouteAuthContext) -> bool {
        let is_byok = auth.provider.source == "byok";
        let ok = self.auth.set(auth).is_ok();
        self.is_byok.store(is_byok, Ordering::Relaxed);
        ok
    }

    /// Set chat request (write-once).
    pub fn set_request(&self, request: UniversalRequest) -> bool {
        self.request.set(request).is_ok()
    }

    /// Set streaming flag.
    pub fn set_stream(&self, is_stream: bool) {
        self.is_stream.store(is_stream, Ordering::Relaxed);
    }

    /// Set token counts (atomic).
    /// Negative values are clamped to 0 to prevent billing manipulation.
    ///
    /// SECURITY (HIGH-006 fix): Uses SeqCst ordering for individual stores.
    /// Note: Two separate atomic stores are NOT atomic as a pair -- a concurrent
    /// reader could observe (new input, old output). Safe due to pipeline phase
    /// ordering: the writer (TokenizerHandler) completes before readers
    /// (BillingHandler, UsageHandler) begin. Not atomic as a pair under
    /// concurrent access.
    pub fn set_tokens(&self, input: i32, output: i32) {
        // SECURITY (HIGH-003 fix): Log negative token attempts as suspicious
        // This could indicate a bug or attempted billing manipulation
        if input < 0 || output < 0 {
            warn_!(
                logid = %self.logid,
                input_tokens = input,
                output_tokens = output,
                "attempted to set negative tokens, clamping to 0"
            );
        }

        // SECURITY: Prevent negative token injection that could cause refunds
        self.input_tokens.store(input.max(0), Ordering::SeqCst);
        self.output_tokens.store(output.max(0), Ordering::SeqCst);
    }

    /// Set estimated tokens (atomic).
    /// Negative values are clamped to 0 to prevent billing manipulation.
    ///
    /// SECURITY (HIGH-006 fix): Uses SeqCst ordering for individual stores.
    /// Note: Two separate atomic stores are NOT atomic as a pair. Safe due to
    /// pipeline phase ordering: writer completes before reader begins. Not
    /// atomic as a pair under concurrent access.
    pub fn set_estimated_tokens(&self, input: i32, output: i32) {
        // SECURITY: Prevent negative token injection
        self.estimated_input_tokens
            .store(input.max(0), Ordering::SeqCst);
        self.estimated_output_tokens
            .store(output.max(0), Ordering::SeqCst);
    }

    /// Set billing info (atomic).
    /// Negative values are clamped to 0 to prevent billing manipulation.
    ///
    /// SECURITY (HIGH-006 fix): Uses SeqCst ordering for individual stores.
    /// Note: Two separate atomic stores are NOT atomic as a pair -- a concurrent
    /// reader could observe (new cost, old fee). Safe due to pipeline phase
    /// ordering: writer completes before reader begins. Not atomic as a pair
    /// under concurrent access.
    pub fn set_cost(&self, provider_cost: i64, service_fee: i64) {
        // SECURITY (HIGH-003 fix): Log negative cost attempts as suspicious
        if provider_cost < 0 || service_fee < 0 {
            warn_!(
                logid = %self.logid,
                provider_cost = provider_cost,
                service_fee = service_fee,
                "attempted to set negative cost, clamping to 0"
            );
        }

        // SECURITY: Prevent negative cost injection
        self.provider_cost
            .store(provider_cost.max(0), Ordering::SeqCst);
        self.service_fee.store(service_fee.max(0), Ordering::SeqCst);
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
    /// Sets original_route_id and updates is_byok for the new provider.
    ///
    /// IMPORTANT: `ctx.auth()` will continue to return the *original* provider's
    /// auth context after this call because `auth` is an OnceLock (write-once).
    /// Only `is_byok` is updated to reflect the fallback provider. Callers that
    /// need the actual fallback provider must check extensions:
    /// - `"actual_provider_id"` - fallback provider ID
    /// - `"actual_provider_type"` - fallback provider type
    /// - `"actual_model"` - fallback model name
    ///
    /// Prefer `clone_for_fallback()` for new code, which creates a fresh context
    /// with the correct auth.
    pub fn set_fallback(&self, original_route_id: &str, new_auth: RouteAuthContext) {
        let _ = self.original_route_id.set(original_route_id.to_string());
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

    /// Clone context for fallback with a new auth context.
    ///
    /// This creates a new context that:
    /// - Copies SAFE extensions only (not error state or provider-specific data)
    /// - Preserves logid, api_key, request, is_stream
    /// - Resets token/cost counters to 0 (fallback will recalculate)
    /// - Sets the new auth context
    /// - Tracks original_route_id for fallback attribution
    ///
    /// Use this instead of creating a new empty context to preserve
    /// pre-forward handler results (guardrails, transforms, cache lookups).
    ///
    /// ## Extensions copied to fallback:
    /// - `client_ip` - Client IP for quota tracking
    /// - `modified_messages` - Transformed messages from PromptHandler
    /// - `params_override` - Parameter overrides from TransformHandler
    /// - `max_tokens_limit` - Token limit from TransformHandler
    /// - `token_limit_applied` - Whether token limit was applied
    /// - `budget_status` - Budget status from BudgetHandler
    /// - `injection_detected`, `injection_patterns` - Security detection results
    /// - `guardrail_*` - Guardrail check results
    ///
    /// ## Extensions NOT copied (provider/attempt specific):
    /// - `error_code` - Error from previous attempt
    /// - `cache_hit`, `cached_response`, `cache_key` - Cache state (may differ per provider)
    /// - `selected_provider_key` - Key from previous provider
    /// - `stream_content` - Accumulated stream content
    pub fn clone_for_fallback(&self, new_auth: RouteAuthContext, original_route_id: &str) -> Self {
        // Only copy safe extensions that should transfer between providers
        // Excludes: error_code, cache state, provider-specific state
        const SAFE_EXTENSIONS: &[&str] = &[
            // Client/request info
            "client_ip",
            // Transform results (should be reused)
            "modified_messages",
            "params_override",
            "max_tokens_limit",
            "message_limit",
            "max_content_length",
            "token_limit_applied",
            "fallback_model",
            "normalize_response",
            "strip_response_fields",
            "include_response_fields",
            "jsonata_transform",
            "disclaimer_text",
            "disclaimer_position",
            // Budget/quota info
            "budget_status",
            // Security detection results (should be preserved)
            "injection_detected",
            "injection_patterns",
            "injection_logged",
            "guardrail_blocked",
            "guardrail_injection_detected",
            "guardrail_injection_mask",
            "guardrail_pii_detected",
            "guardrail_pii_mask",
            "guardrail_sensitive_detected",
            "guardrail_sensitive_mask",
            "guardrail_custom_findings",
            "guardrail_moderation_findings",
        ];

        let new_extensions = DashMap::with_capacity(SAFE_EXTENSIONS.len());
        for key in SAFE_EXTENSIONS {
            if let Some(entry) = self.extensions.get(*key) {
                new_extensions.insert(*key, Arc::clone(entry.value()));
            }
        }

        // Create new context with fresh auth
        let ctx = Self {
            logid: self.logid.clone(),
            api_key: self
                .api_key
                .get()
                .cloned()
                .map(once_lock_from)
                .unwrap_or_default(),
            auth: once_lock_from(new_auth),
            request: self
                .request
                .get()
                .cloned()
                .map(once_lock_from)
                .unwrap_or_default(),
            is_stream: AtomicBool::new(self.is_stream.load(Ordering::Relaxed)),
            // Reset counters for fallback (will be recalculated)
            input_tokens: AtomicI32::new(0),
            output_tokens: AtomicI32::new(0),
            estimated_input_tokens: AtomicI32::new(0),
            estimated_output_tokens: AtomicI32::new(0),
            provider_cost: AtomicI64::new(0),
            service_fee: AtomicI64::new(0),
            // Preserve flags
            is_byok: AtomicBool::new(false), // Will be set by set_auth logic below
            is_synthetic: AtomicBool::new(self.is_synthetic.load(Ordering::Relaxed)),
            original_route_id: once_lock_from(original_route_id.to_string()),
            start_time: self.start_time, // Keep original start time for latency tracking
            extensions: new_extensions,
        };

        // Update is_byok based on new auth
        if let Some(auth) = ctx.auth.get() {
            ctx.is_byok
                .store(auth.provider.source == "byok", Ordering::Relaxed);
        }

        ctx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_context_with_logid() {
        let ctx = PipelineContext::new("test-logid-123");
        assert_eq!(ctx.logid, "test-logid-123");
    }

    #[test]
    fn test_default_context() {
        let ctx = PipelineContext::default();
        assert!(ctx.logid.is_empty());
        assert!(ctx.api_key().is_none());
        assert!(ctx.auth().is_none());
        assert!(ctx.request().is_none());
        assert!(!ctx.is_stream());
        assert_eq!(ctx.input_tokens(), 0);
        assert_eq!(ctx.output_tokens(), 0);
        assert_eq!(ctx.estimated_input_tokens(), 0);
        assert_eq!(ctx.estimated_output_tokens(), 0);
        assert_eq!(ctx.provider_cost(), 0);
        assert_eq!(ctx.service_fee(), 0);
        assert!(!ctx.is_byok());
        assert!(!ctx.is_synthetic());
        assert!(ctx.original_route_id().is_none());
    }

    #[test]
    fn test_set_api_key() {
        let ctx = PipelineContext::new("test");
        assert!(ctx.set_api_key("sk-air-test123".to_string()));
        assert_eq!(ctx.api_key(), Some(&"sk-air-test123".to_string()));
    }

    #[test]
    fn test_set_api_key_write_once() {
        let ctx = PipelineContext::new("test");
        assert!(ctx.set_api_key("first".to_string()));
        assert!(!ctx.set_api_key("second".to_string())); // Should fail
        assert_eq!(ctx.api_key(), Some(&"first".to_string()));
    }

    #[test]
    fn test_set_stream() {
        let ctx = PipelineContext::new("test");
        assert!(!ctx.is_stream());
        ctx.set_stream(true);
        assert!(ctx.is_stream());
        ctx.set_stream(false);
        assert!(!ctx.is_stream());
    }

    #[test]
    fn test_set_tokens() {
        let ctx = PipelineContext::new("test");
        ctx.set_tokens(100, 200);
        assert_eq!(ctx.input_tokens(), 100);
        assert_eq!(ctx.output_tokens(), 200);
        assert_eq!(ctx.tokens(), (100, 200));
    }

    #[test]
    fn test_set_tokens_negative_clamped_to_zero() {
        let ctx = PipelineContext::new("test");
        ctx.set_tokens(-10, -20);
        assert_eq!(ctx.input_tokens(), 0);
        assert_eq!(ctx.output_tokens(), 0);
    }

    #[test]
    fn test_set_tokens_partial_negative() {
        let ctx = PipelineContext::new("test");
        ctx.set_tokens(-5, 100);
        assert_eq!(ctx.input_tokens(), 0);
        assert_eq!(ctx.output_tokens(), 100);
    }

    #[test]
    fn test_set_estimated_tokens() {
        let ctx = PipelineContext::new("test");
        ctx.set_estimated_tokens(50, 150);
        assert_eq!(ctx.estimated_input_tokens(), 50);
        assert_eq!(ctx.estimated_output_tokens(), 150);
    }

    #[test]
    fn test_set_estimated_tokens_negative_clamped() {
        let ctx = PipelineContext::new("test");
        ctx.set_estimated_tokens(-10, -20);
        assert_eq!(ctx.estimated_input_tokens(), 0);
        assert_eq!(ctx.estimated_output_tokens(), 0);
    }

    #[test]
    fn test_set_cost() {
        let ctx = PipelineContext::new("test");
        ctx.set_cost(1000, 50);
        assert_eq!(ctx.provider_cost(), 1000);
        assert_eq!(ctx.service_fee(), 50);
        assert_eq!(ctx.cost(), (1000, 50));
    }

    #[test]
    fn test_set_cost_negative_clamped_to_zero() {
        let ctx = PipelineContext::new("test");
        ctx.set_cost(-100, -50);
        assert_eq!(ctx.provider_cost(), 0);
        assert_eq!(ctx.service_fee(), 0);
    }

    #[test]
    fn test_set_byok() {
        let ctx = PipelineContext::new("test");
        assert!(!ctx.is_byok());
        ctx.set_byok(true);
        assert!(ctx.is_byok());
        ctx.set_byok(false);
        assert!(!ctx.is_byok());
    }

    #[test]
    fn test_set_synthetic() {
        let ctx = PipelineContext::new("test");
        assert!(!ctx.is_synthetic());
        ctx.set_synthetic(true);
        assert!(ctx.is_synthetic());
    }

    #[test]
    fn test_set_original_route_id() {
        let ctx = PipelineContext::new("test");
        assert!(ctx.set_original_route_id("route-123".to_string()));
        assert_eq!(ctx.original_route_id(), Some(&"route-123".to_string()));
    }

    #[test]
    fn test_set_original_route_id_write_once() {
        let ctx = PipelineContext::new("test");
        assert!(ctx.set_original_route_id("first".to_string()));
        assert!(!ctx.set_original_route_id("second".to_string()));
        assert_eq!(ctx.original_route_id(), Some(&"first".to_string()));
    }

    #[test]
    fn test_elapsed_ms() {
        let ctx = PipelineContext::new("test");
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert!(ctx.elapsed_ms() >= 10);
    }

    #[test]
    fn test_extensions_insert_and_get() {
        let ctx = PipelineContext::new("test");
        ctx.insert("client_ip", "192.168.1.1".to_string());
        let ip = ctx.get::<String>("client_ip");
        assert_eq!(ip, Some("192.168.1.1".to_string()));
    }

    #[test]
    fn test_extensions_get_missing() {
        let ctx = PipelineContext::new("test");
        let val = ctx.get::<String>("nonexistent");
        assert!(val.is_none());
    }

    #[test]
    fn test_extensions_contains() {
        let ctx = PipelineContext::new("test");
        assert!(!ctx.contains("key"));
        ctx.insert("key", 42i32);
        assert!(ctx.contains("key"));
    }

    #[test]
    fn test_extensions_remove() {
        let ctx = PipelineContext::new("test");
        ctx.insert("temp", true);
        assert!(ctx.contains("temp"));
        assert!(ctx.remove("temp"));
        assert!(!ctx.contains("temp"));
    }

    #[test]
    fn test_extensions_remove_nonexistent() {
        let ctx = PipelineContext::new("test");
        assert!(!ctx.remove("nonexistent"));
    }

    #[test]
    fn test_extensions_type_safety() {
        let ctx = PipelineContext::new("test");
        ctx.insert("count", 42i32);
        // Try to get as wrong type
        let wrong_type = ctx.get::<String>("count");
        assert!(wrong_type.is_none());
        // Get as correct type
        let correct = ctx.get::<i32>("count");
        assert_eq!(correct, Some(42));
    }

    #[test]
    fn test_extensions_overwrite() {
        let ctx = PipelineContext::new("test");
        ctx.insert("key", "value1".to_string());
        ctx.insert("key", "value2".to_string());
        assert_eq!(ctx.get::<String>("key"), Some("value2".to_string()));
    }

    #[test]
    fn test_clone_preserves_basic_fields() {
        let ctx = PipelineContext::new("clone-test");
        ctx.set_api_key("sk-air-abc".to_string());
        ctx.set_stream(true);
        ctx.set_tokens(100, 200);
        ctx.set_cost(500, 25);
        ctx.set_byok(true);
        ctx.set_synthetic(true);
        ctx.insert("extra", "data".to_string());

        let cloned = ctx.clone();
        assert_eq!(cloned.logid, "clone-test");
        assert_eq!(cloned.api_key(), Some(&"sk-air-abc".to_string()));
        assert!(cloned.is_stream());
        assert_eq!(cloned.input_tokens(), 100);
        assert_eq!(cloned.output_tokens(), 200);
        assert_eq!(cloned.provider_cost(), 500);
        assert_eq!(cloned.service_fee(), 25);
        assert!(cloned.is_byok());
        assert!(cloned.is_synthetic());
        assert_eq!(cloned.get::<String>("extra"), Some("data".to_string()));
    }

    #[test]
    fn test_require_auth_without_auth() {
        let ctx = PipelineContext::new("test");
        let result = ctx.require_auth();
        assert!(result.is_err());
    }

    #[test]
    fn test_multiple_extensions() {
        let ctx = PipelineContext::new("test");
        ctx.insert("string_val", "hello".to_string());
        ctx.insert("int_val", 42i32);
        ctx.insert("bool_val", true);
        ctx.insert("float_val", std::f64::consts::PI);

        assert_eq!(ctx.get::<String>("string_val"), Some("hello".to_string()));
        assert_eq!(ctx.get::<i32>("int_val"), Some(42));
        assert_eq!(ctx.get::<bool>("bool_val"), Some(true));
        assert_eq!(ctx.get::<f64>("float_val"), Some(std::f64::consts::PI));
    }

    // ── Concurrent access tests ──

    #[test]
    fn test_concurrent_extension_access() {
        use std::sync::Arc;
        use std::thread;

        let ctx = Arc::new(PipelineContext::new("concurrent-test"));
        let mut handles = Vec::new();

        // 4 writer threads
        for i in 0..4u32 {
            let ctx = Arc::clone(&ctx);
            handles.push(thread::spawn(move || {
                for j in 0..100u32 {
                    let key: &'static str = match (i * 100 + j) % 4 {
                        0 => "slot_a",
                        1 => "slot_b",
                        2 => "slot_c",
                        _ => "slot_d",
                    };
                    ctx.insert(key, i * 1000 + j);
                }
            }));
        }

        // 4 reader threads
        for _ in 0..4 {
            let ctx = Arc::clone(&ctx);
            handles.push(thread::spawn(move || {
                for _ in 0..100 {
                    let _ = ctx.get::<u32>("slot_a");
                    let _ = ctx.get::<u32>("slot_b");
                    let _ = ctx.contains("slot_c");
                }
            }));
        }

        for h in handles {
            h.join().expect("thread panicked during concurrent access");
        }

        // All slots should have a value (last writer wins)
        assert!(ctx.contains("slot_a"));
        assert!(ctx.contains("slot_b"));
        assert!(ctx.contains("slot_c"));
        assert!(ctx.contains("slot_d"));
    }

    #[test]
    fn test_set_auth_sets_byok_flag() {
        use crate::pipeline::handlers::test_helpers;

        let ctx = PipelineContext::new("auth-byok-test");
        let auth = test_helpers::test_auth_context();

        // Default provider source is "platform" → not byok
        assert!(ctx.set_auth(auth));
        assert!(!ctx.is_byok());
    }

    #[test]
    fn test_set_auth_byok_provider() {
        use crate::pipeline::handlers::test_helpers;

        let ctx = PipelineContext::new("auth-byok-true");
        let mut auth = test_helpers::test_auth_context();
        auth.provider.source = "byok".to_string();

        assert!(ctx.set_auth(auth));
        assert!(ctx.is_byok());
    }

    #[test]
    fn test_clone_for_fallback_resets_counters() {
        use crate::pipeline::handlers::test_helpers;

        let ctx = PipelineContext::new("fallback-test");
        let auth = test_helpers::test_auth_context();
        ctx.set_auth(auth);
        ctx.set_api_key("sk-air-test".to_string());
        ctx.set_stream(true);
        ctx.set_tokens(100, 200);
        ctx.set_cost(5000, 250);
        ctx.insert("client_ip", "10.0.0.1".to_string());
        ctx.insert("error_code", "TIMEOUT".to_string());

        let new_auth = test_helpers::test_auth_context();
        let fallback = ctx.clone_for_fallback(new_auth, "rt_test_001");

        // Preserved
        assert_eq!(fallback.api_key(), Some(&"sk-air-test".to_string()));
        assert!(fallback.is_stream());
        assert_eq!(
            fallback.get::<String>("client_ip"),
            Some("10.0.0.1".to_string())
        );

        // Reset
        assert_eq!(
            fallback.input_tokens(),
            0,
            "tokens should reset for fallback"
        );
        assert_eq!(fallback.output_tokens(), 0);
        assert_eq!(
            fallback.provider_cost(),
            0,
            "cost should reset for fallback"
        );
        assert_eq!(fallback.service_fee(), 0);

        // Error state NOT copied
        assert!(
            fallback.get::<String>("error_code").is_none(),
            "error_code should not transfer to fallback"
        );

        // Original route tracked
        assert_eq!(
            fallback.original_route_id(),
            Some(&"rt_test_001".to_string())
        );
    }

    #[test]
    fn test_set_tokens_saturating_behavior() {
        let ctx = PipelineContext::new("test");
        ctx.set_tokens(i32::MAX, i32::MAX);
        assert_eq!(ctx.input_tokens(), i32::MAX);
        assert_eq!(ctx.output_tokens(), i32::MAX);
    }

    #[test]
    fn test_set_cost_saturating_behavior() {
        let ctx = PipelineContext::new("test");
        ctx.set_cost(i64::MAX, i64::MAX);
        assert_eq!(ctx.provider_cost(), i64::MAX);
        assert_eq!(ctx.service_fee(), i64::MAX);
    }
}
