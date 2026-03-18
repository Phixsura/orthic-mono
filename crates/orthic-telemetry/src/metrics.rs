//! Prometheus metrics for Orthic Gateway.
//!
//! Implements metrics according to docs/design/metrics-dashboard-v2.md
//!
//! ## Naming Convention
//!
//! - Prefix: `orthic_gateway_`
//! - Counter: `*_total` (cumulative values)
//! - Histogram: `*_seconds` or `*_histogram` (distributions)
//! - Gauge: `*_gauge` (current values)
//!
//! ## Usage
//!
//! ```rust,ignore
//! use orthic_telemetry::metrics;
//!
//! // Initialize metrics server
//! metrics::init_metrics("0.0.0.0:9090")?;
//!
//! // Record request
//! metrics::record_request(&RequestLabels {
//!     workspace_id: "ws_123",
//!     route_id: "rt_456",
//!     provider: "openai",
//!     model: "gpt-4o",
//!     status: "success",
//!     error_type: "none",
//!     streaming: false,
//! });
//!
//! // Record latency
//! metrics::record_request_duration(&labels, 0.150);
//!
//! // Record tokens
//! metrics::record_tokens(&labels, 100, 500);
//! ```

use metrics::{counter, describe_counter, describe_gauge, describe_histogram, gauge, histogram};
use metrics_exporter_prometheus::PrometheusBuilder;
use std::net::SocketAddr;

// ============================================================================
// Metric Names (Constants)
// ============================================================================

// Core Request Metrics
pub const REQUESTS_TOTAL: &str = "orthic_gateway_requests_total";
pub const REQUEST_DURATION_HISTOGRAM: &str = "orthic_gateway_request_duration_seconds";
pub const TOKENS_TOTAL: &str = "orthic_gateway_tokens_total";
pub const COST_TOTAL: &str = "orthic_gateway_cost_micro_cents_total";
pub const TTFT_HISTOGRAM: &str = "orthic_gateway_time_to_first_token_seconds";

// API Key Metrics
pub const API_KEY_REQUESTS_TOTAL: &str = "orthic_gateway_api_key_requests_total";
pub const API_KEY_TOKENS_TOTAL: &str = "orthic_gateway_api_key_tokens_total";
pub const API_KEY_COST_TOTAL: &str = "orthic_gateway_api_key_cost_micro_cents_total";

// Provider Metrics
pub const PROVIDER_REQUESTS_TOTAL: &str = "orthic_gateway_provider_requests_total";
pub const PROVIDER_DURATION_HISTOGRAM: &str = "orthic_gateway_provider_duration_seconds";
pub const PROVIDER_UP_GAUGE: &str = "orthic_gateway_provider_up_gauge";

// Quota Metrics
pub const QUOTA_REMAINING_GAUGE: &str = "orthic_gateway_quota_remaining_gauge";
pub const QUOTA_LIMIT_GAUGE: &str = "orthic_gateway_quota_limit_gauge";
pub const QUOTA_EXCEEDED_TOTAL: &str = "orthic_gateway_quota_exceeded_total";

// System Metrics
pub const ACTIVE_REQUESTS_GAUGE: &str = "orthic_gateway_active_requests_gauge";
pub const ACTIVE_CONNECTIONS_GAUGE: &str = "orthic_gateway_active_connections_gauge";

// Fallback & Retry Metrics
pub const FALLBACKS_TOTAL: &str = "orthic_gateway_fallbacks_total";
pub const RETRIES_TOTAL: &str = "orthic_gateway_retries_total";

// Cache Metrics
pub const CACHE_OPERATIONS_TOTAL: &str = "orthic_gateway_cache_operations_total";
pub const CACHE_TOKENS_SAVED_TOTAL: &str = "orthic_gateway_cache_tokens_saved_total";
pub const CACHE_SIMILARITY_HISTOGRAM: &str = "orthic_gateway_cache_similarity_histogram";
pub const CACHE_COST_SAVED_TOTAL: &str = "orthic_gateway_cache_cost_saved_micro_cents_total";

// Security Metrics
pub const SECURITY_CHECKS_TOTAL: &str = "orthic_gateway_security_checks_total";

// Guardrails Metrics
pub const GUARDRAILS_TOTAL: &str = "orthic_gateway_guardrails_total";
pub const GUARDRAILS_DURATION_HISTOGRAM: &str = "orthic_gateway_guardrails_duration_seconds";

// Prompt Metrics
pub const PROMPT_OPERATIONS_TOTAL: &str = "orthic_gateway_prompt_operations_total";
pub const PROMPT_TOKENS_INJECTED_TOTAL: &str = "orthic_gateway_prompt_tokens_injected_total";

// Transform Metrics
pub const TRANSFORM_OPERATIONS_TOTAL: &str = "orthic_gateway_transform_operations_total";
pub const MESSAGE_TRUNCATION_TOTAL: &str = "orthic_gateway_message_truncation_total";

// Budget Metrics
pub const BUDGET_USED_GAUGE: &str = "orthic_gateway_budget_used_micro_cents_gauge";
pub const BUDGET_LIMIT_GAUGE: &str = "orthic_gateway_budget_limit_micro_cents_gauge";
pub const BUDGET_ALERT_TRIGGERED_TOTAL: &str = "orthic_gateway_budget_alert_triggered_total";
pub const API_KEY_QUOTA_REMAINING_GAUGE: &str = "orthic_gateway_api_key_quota_remaining_gauge";

// Concurrency Metrics
pub const CONCURRENCY_CURRENT_GAUGE: &str = "orthic_gateway_concurrency_current_gauge";
pub const CONCURRENCY_QUEUE_SIZE_GAUGE: &str = "orthic_gateway_concurrency_queue_size_gauge";
pub const CONCURRENCY_QUEUE_TIMEOUT_TOTAL: &str = "orthic_gateway_concurrency_queue_timeout_total";

// Route Metrics
pub const ROUTE_MATCHES_TOTAL: &str = "orthic_gateway_route_matches_total";
pub const ROUTING_DECISIONS_TOTAL: &str = "orthic_gateway_routing_decisions_total";
pub const SEMANTIC_ROUTING_MATCHES_TOTAL: &str = "orthic_gateway_semantic_routing_matches_total";
pub const SMART_ROUTING_SCORE_GAUGE: &str = "orthic_gateway_smart_routing_score_gauge";

// Provider Extended Metrics
pub const PROVIDER_RATE_LIMIT_REMAINING_GAUGE: &str =
    "orthic_gateway_provider_rate_limit_remaining_gauge";

// Logging Metrics
pub const LOGGING_SAMPLED_TOTAL: &str = "orthic_gateway_logging_sampled_total";
pub const LOGGING_REDACTED_TOTAL: &str = "orthic_gateway_logging_redacted_total";

// ============================================================================
// Label Structures
// ============================================================================

/// Labels for core request metrics.
#[derive(Debug, Clone)]
pub struct RequestLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub route_id: &'a str,
    pub provider: &'a str,
    pub model: &'a str,
    pub status: &'a str,     // "success" or "error"
    pub error_type: &'a str, // "none", "rate_limit", "timeout", etc.
    pub streaming: bool,     // true = streaming, false = non-streaming
    pub end_user: &'a str,   // end-user identifier (empty if not set)
}

impl<'a> RequestLabels<'a> {
    /// Convert to label array for metrics.
    fn to_labels(&self) -> [(&'static str, String); 9] {
        [
            ("org_id", self.org_id.to_string()),
            ("workspace_id", self.workspace_id.to_string()),
            ("route_id", self.route_id.to_string()),
            ("provider", self.provider.to_string()),
            ("model", self.model.to_string()),
            ("status", self.status.to_string()),
            ("error_type", self.error_type.to_string()),
            ("streaming", self.streaming.to_string()),
            ("end_user", self.end_user.to_string()),
        ]
    }

    /// Labels for duration histogram (excludes status/error_type).
    fn duration_labels(&self) -> [(&'static str, String); 7] {
        [
            ("org_id", self.org_id.to_string()),
            ("workspace_id", self.workspace_id.to_string()),
            ("route_id", self.route_id.to_string()),
            ("provider", self.provider.to_string()),
            ("model", self.model.to_string()),
            ("streaming", self.streaming.to_string()),
            ("end_user", self.end_user.to_string()),
        ]
    }
}

/// Labels for API key metrics.
#[derive(Debug, Clone)]
pub struct ApiKeyLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub api_key_id: &'a str,
}

/// Labels for provider-level metrics.
#[derive(Debug, Clone)]
pub struct ProviderLabels<'a> {
    pub provider: &'a str,
    pub model: &'a str,
}

/// Labels for quota metrics.
#[derive(Debug, Clone)]
pub struct QuotaLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub quota_type: &'a str, // "rpm", "tpm", "rpd", "tpd"
}

/// Labels for guardrails metrics.
#[derive(Debug, Clone)]
pub struct GuardrailLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub route_id: &'a str,
    pub stage: &'a str,      // "input" or "output"
    pub guard_type: &'a str, // "pii", "injection", "sensitive_words", "moderation", "custom"
    pub guard_name: &'a str,
    pub action: &'a str, // "block", "mask", "log_only", "passthrough"
    pub result: &'a str, // "triggered", "passed"
}

/// Labels for route metrics.
#[derive(Debug, Clone)]
pub struct RouteLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub route_id: &'a str,
}

/// Labels for budget metrics.
#[derive(Debug, Clone)]
pub struct BudgetLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub budget_type: &'a str, // "daily", "monthly"
}

// ============================================================================
// Initialization
// ============================================================================

/// Initialize Prometheus metrics exporter.
///
/// Starts an HTTP server that exposes metrics at `/metrics`.
/// Also registers all metric descriptions.
pub fn init_metrics(addr: &str) -> Result<(), Box<dyn std::error::Error>> {
    let addr: SocketAddr = addr.parse()?;

    PrometheusBuilder::new()
        .with_http_listener(addr)
        .install()?;

    // Register metric descriptions
    register_metrics();

    Ok(())
}

/// Register all metric descriptions.
fn register_metrics() {
    // Core Request Metrics
    describe_counter!(REQUESTS_TOTAL, "Total requests processed");
    describe_histogram!(
        REQUEST_DURATION_HISTOGRAM,
        "End-to-end request latency in seconds"
    );
    describe_counter!(TOKENS_TOTAL, "Total tokens processed");
    describe_counter!(COST_TOTAL, "Total cost in micro-cents");
    describe_histogram!(TTFT_HISTOGRAM, "Time to first token in seconds (streaming)");

    // API Key Metrics
    describe_counter!(API_KEY_REQUESTS_TOTAL, "Requests per API key");
    describe_counter!(API_KEY_TOKENS_TOTAL, "Tokens per API key");
    describe_counter!(API_KEY_COST_TOTAL, "Cost per API key in micro-cents");

    // Provider Metrics
    describe_counter!(PROVIDER_REQUESTS_TOTAL, "Provider upstream requests");
    describe_histogram!(PROVIDER_DURATION_HISTOGRAM, "Provider latency in seconds");
    describe_gauge!(PROVIDER_UP_GAUGE, "Provider health status (1=up, 0=down)");

    // Quota Metrics
    describe_gauge!(QUOTA_REMAINING_GAUGE, "Remaining quota");
    describe_gauge!(QUOTA_LIMIT_GAUGE, "Quota limit");
    describe_counter!(QUOTA_EXCEEDED_TOTAL, "Quota exceeded events");

    // System Metrics
    describe_gauge!(ACTIVE_REQUESTS_GAUGE, "In-flight requests");
    describe_gauge!(ACTIVE_CONNECTIONS_GAUGE, "Active connections to providers");

    // Fallback & Retry Metrics
    describe_counter!(FALLBACKS_TOTAL, "Fallback events");
    describe_counter!(RETRIES_TOTAL, "Retry attempts");

    // Cache Metrics
    describe_counter!(CACHE_OPERATIONS_TOTAL, "Cache operations");
    describe_counter!(CACHE_TOKENS_SAVED_TOTAL, "Tokens saved by cache");
    describe_histogram!(CACHE_SIMILARITY_HISTOGRAM, "Cache similarity scores");
    describe_counter!(CACHE_COST_SAVED_TOTAL, "Cost saved by cache in micro-cents");

    // Security Metrics
    describe_counter!(SECURITY_CHECKS_TOTAL, "Security check events");

    // Guardrails Metrics
    describe_counter!(GUARDRAILS_TOTAL, "Guardrail check events");
    describe_histogram!(
        GUARDRAILS_DURATION_HISTOGRAM,
        "Guardrail processing duration in seconds"
    );

    // Prompt Metrics
    describe_counter!(PROMPT_OPERATIONS_TOTAL, "Prompt engineering operations");
    describe_counter!(
        PROMPT_TOKENS_INJECTED_TOTAL,
        "Tokens injected via prompt engineering"
    );

    // Transform Metrics
    describe_counter!(TRANSFORM_OPERATIONS_TOTAL, "Message transform operations");
    describe_counter!(MESSAGE_TRUNCATION_TOTAL, "Message truncation events");

    // Budget Metrics
    describe_gauge!(BUDGET_USED_GAUGE, "Budget used in micro-cents");
    describe_gauge!(BUDGET_LIMIT_GAUGE, "Budget limit in micro-cents");
    describe_counter!(
        BUDGET_ALERT_TRIGGERED_TOTAL,
        "Budget alert triggered events"
    );
    describe_gauge!(API_KEY_QUOTA_REMAINING_GAUGE, "API key quota remaining");

    // Concurrency Metrics
    describe_gauge!(CONCURRENCY_CURRENT_GAUGE, "Current concurrent requests");
    describe_gauge!(CONCURRENCY_QUEUE_SIZE_GAUGE, "Concurrency queue size");
    describe_counter!(
        CONCURRENCY_QUEUE_TIMEOUT_TOTAL,
        "Concurrency queue timeout events"
    );

    // Route Metrics
    describe_counter!(ROUTE_MATCHES_TOTAL, "Route match events");
    describe_counter!(ROUTING_DECISIONS_TOTAL, "Routing decision events");
    describe_counter!(
        SEMANTIC_ROUTING_MATCHES_TOTAL,
        "Semantic routing match events"
    );
    describe_gauge!(SMART_ROUTING_SCORE_GAUGE, "Smart routing score");

    // Provider Extended Metrics
    describe_gauge!(
        PROVIDER_RATE_LIMIT_REMAINING_GAUGE,
        "Provider rate limit remaining"
    );

    // Logging Metrics
    describe_counter!(LOGGING_SAMPLED_TOTAL, "Logging sampled events");
    describe_counter!(LOGGING_REDACTED_TOTAL, "Logging redacted events");
}

// ============================================================================
// Core Request Metrics
// ============================================================================

/// Record a request (success or error).
pub fn record_request(labels: &RequestLabels) {
    counter!(REQUESTS_TOTAL, &labels.to_labels()).increment(1);
}

/// Record request duration in seconds.
pub fn record_request_duration(labels: &RequestLabels, duration_seconds: f64) {
    histogram!(REQUEST_DURATION_HISTOGRAM, &labels.duration_labels()).record(duration_seconds);
}

/// Record tokens (input and output).
pub fn record_tokens(labels: &RequestLabels, input_tokens: u32, output_tokens: u32) {
    // Input tokens
    counter!(
        TOKENS_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "route_id" => labels.route_id.to_string(),
        "provider" => labels.provider.to_string(),
        "model" => labels.model.to_string(),
        "direction" => "input"
    )
    .increment(input_tokens as u64);

    // Output tokens
    counter!(
        TOKENS_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "route_id" => labels.route_id.to_string(),
        "provider" => labels.provider.to_string(),
        "model" => labels.model.to_string(),
        "direction" => "output"
    )
    .increment(output_tokens as u64);
}

/// Record cost in micro-cents.
pub fn record_cost(labels: &RequestLabels, cost_micro_cents: u64) {
    counter!(
        COST_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "route_id" => labels.route_id.to_string(),
        "provider" => labels.provider.to_string(),
        "model" => labels.model.to_string()
    )
    .increment(cost_micro_cents);
}

/// Record time to first token (streaming).
pub fn record_ttft(labels: &RequestLabels, ttft_seconds: f64) {
    histogram!(
        TTFT_HISTOGRAM,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "route_id" => labels.route_id.to_string(),
        "provider" => labels.provider.to_string(),
        "model" => labels.model.to_string()
    )
    .record(ttft_seconds);
}

// ============================================================================
// API Key Metrics
// ============================================================================

/// Record API key request.
pub fn record_api_key_request(labels: &ApiKeyLabels, status: &str) {
    counter!(
        API_KEY_REQUESTS_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "api_key_id" => labels.api_key_id.to_string(),
        "status" => status.to_string()
    )
    .increment(1);
}

/// Record API key tokens.
pub fn record_api_key_tokens(labels: &ApiKeyLabels, input_tokens: u32, output_tokens: u32) {
    counter!(
        API_KEY_TOKENS_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "api_key_id" => labels.api_key_id.to_string(),
        "direction" => "input"
    )
    .increment(input_tokens as u64);

    counter!(
        API_KEY_TOKENS_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "api_key_id" => labels.api_key_id.to_string(),
        "direction" => "output"
    )
    .increment(output_tokens as u64);
}

/// Record API key cost.
pub fn record_api_key_cost(labels: &ApiKeyLabels, cost_micro_cents: u64) {
    counter!(
        API_KEY_COST_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "api_key_id" => labels.api_key_id.to_string()
    )
    .increment(cost_micro_cents);
}

// ============================================================================
// Provider Metrics
// ============================================================================

/// Record provider request.
pub fn record_provider_request(labels: &ProviderLabels, status: &str, status_code: u16) {
    counter!(
        PROVIDER_REQUESTS_TOTAL,
        "provider" => labels.provider.to_string(),
        "model" => labels.model.to_string(),
        "status" => status.to_string(),
        "status_code" => status_code.to_string()
    )
    .increment(1);
}

/// Record provider duration.
pub fn record_provider_duration(labels: &ProviderLabels, duration_seconds: f64) {
    histogram!(
        PROVIDER_DURATION_HISTOGRAM,
        "provider" => labels.provider.to_string(),
        "model" => labels.model.to_string()
    )
    .record(duration_seconds);
}

/// Set provider health status.
pub fn set_provider_up(provider: &str, is_up: bool) {
    gauge!(PROVIDER_UP_GAUGE, "provider" => provider.to_string()).set(if is_up {
        1.0
    } else {
        0.0
    });
}

// ============================================================================
// Quota Metrics
// ============================================================================

/// Set quota remaining.
pub fn set_quota_remaining(labels: &QuotaLabels, remaining: i64) {
    gauge!(
        QUOTA_REMAINING_GAUGE,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "quota_type" => labels.quota_type.to_string()
    )
    .set(remaining as f64);
}

/// Set quota limit.
pub fn set_quota_limit(labels: &QuotaLabels, limit: i64) {
    gauge!(
        QUOTA_LIMIT_GAUGE,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "quota_type" => labels.quota_type.to_string()
    )
    .set(limit as f64);
}

/// Record quota exceeded event.
pub fn record_quota_exceeded(labels: &QuotaLabels) {
    counter!(
        QUOTA_EXCEEDED_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "quota_type" => labels.quota_type.to_string()
    )
    .increment(1);
}

// ============================================================================
// System Metrics
// ============================================================================

/// Set active requests count.
pub fn set_active_requests(org_id: &str, workspace_id: &str, provider: &str, count: i64) {
    gauge!(
        ACTIVE_REQUESTS_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "provider" => provider.to_string()
    )
    .set(count as f64);
}

/// Increment active requests.
pub fn inc_active_requests(org_id: &str, workspace_id: &str, provider: &str) {
    gauge!(
        ACTIVE_REQUESTS_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "provider" => provider.to_string()
    )
    .increment(1.0);
}

/// Decrement active requests.
pub fn dec_active_requests(org_id: &str, workspace_id: &str, provider: &str) {
    gauge!(
        ACTIVE_REQUESTS_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "provider" => provider.to_string()
    )
    .decrement(1.0);
}

/// Set active connections count.
pub fn set_active_connections(provider: &str, count: i64) {
    gauge!(ACTIVE_CONNECTIONS_GAUGE, "provider" => provider.to_string()).set(count as f64);
}

// ============================================================================
// Fallback & Retry Metrics
// ============================================================================

/// Record fallback event.
pub fn record_fallback(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    from_provider: &str,
    to_provider: &str,
    reason: &str,
) {
    counter!(
        FALLBACKS_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "from_provider" => from_provider.to_string(),
        "to_provider" => to_provider.to_string(),
        "reason" => reason.to_string()
    )
    .increment(1);
}

/// Record retry attempt.
pub fn record_retry(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    provider: &str,
    attempt: u32,
    reason: &str,
) {
    counter!(
        RETRIES_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "provider" => provider.to_string(),
        "attempt" => attempt.to_string(),
        "reason" => reason.to_string()
    )
    .increment(1);
}

// ============================================================================
// Cache Metrics
// ============================================================================

/// Record cache operation.
pub fn record_cache_operation(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    cache_type: &str,
    operation: &str, // "hit", "miss", "write", "evict", "exclude"
) {
    counter!(
        CACHE_OPERATIONS_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "cache_type" => cache_type.to_string(),
        "operation" => operation.to_string()
    )
    .increment(1);
}

/// Record tokens saved by cache.
pub fn record_cache_tokens_saved(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    cache_type: &str,
    input_tokens: u32,
    output_tokens: u32,
) {
    counter!(
        CACHE_TOKENS_SAVED_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "cache_type" => cache_type.to_string(),
        "direction" => "input"
    )
    .increment(input_tokens as u64);

    counter!(
        CACHE_TOKENS_SAVED_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "cache_type" => cache_type.to_string(),
        "direction" => "output"
    )
    .increment(output_tokens as u64);
}

/// Record cache similarity score.
pub fn record_cache_similarity(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    result: &str, // "hit", "miss"
    score: f64,
) {
    histogram!(
        CACHE_SIMILARITY_HISTOGRAM,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "result" => result.to_string()
    )
    .record(score);
}

/// Record cost saved by cache.
pub fn record_cache_cost_saved(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    cache_type: &str,
    cost_micro_cents: u64,
) {
    counter!(
        CACHE_COST_SAVED_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "cache_type" => cache_type.to_string()
    )
    .increment(cost_micro_cents);
}

// ============================================================================
// Security Metrics
// ============================================================================

/// Record security check event.
pub fn record_security_check(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    check_type: &str,     // "signature", "ip_allowlist"
    result: &str,         // "passed", "failed"
    failure_reason: &str, // "timestamp_expired", "nonce_reused", "signature_mismatch", "ip_denied", "none"
) {
    counter!(
        SECURITY_CHECKS_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "check_type" => check_type.to_string(),
        "result" => result.to_string(),
        "failure_reason" => failure_reason.to_string()
    )
    .increment(1);
}

// ============================================================================
// Guardrails Metrics
// ============================================================================

/// Record guardrail check event.
pub fn record_guardrail(labels: &GuardrailLabels) {
    counter!(
        GUARDRAILS_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "route_id" => labels.route_id.to_string(),
        "stage" => labels.stage.to_string(),
        "guard_type" => labels.guard_type.to_string(),
        "guard_name" => labels.guard_name.to_string(),
        "action" => labels.action.to_string(),
        "result" => labels.result.to_string()
    )
    .increment(1);
}

/// Record guardrail processing duration.
pub fn record_guardrail_duration(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    stage: &str,
    guard_type: &str,
    duration_seconds: f64,
) {
    histogram!(
        GUARDRAILS_DURATION_HISTOGRAM,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "stage" => stage.to_string(),
        "guard_type" => guard_type.to_string()
    )
    .record(duration_seconds);
}

// ============================================================================
// Prompt Metrics
// ============================================================================

/// Record prompt operation.
pub fn record_prompt_operation(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    operation: &str, // "system_prompt_prepend", "system_prompt_replace", "system_prompt_merge",
                     // "user_override_blocked", "injection_blocked", "variable_inject", "example_inject"
) {
    counter!(
        PROMPT_OPERATIONS_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "operation" => operation.to_string()
    )
    .increment(1);
}

/// Record tokens injected via prompt engineering.
pub fn record_prompt_tokens_injected(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    source: &str, // "system_prompt", "variables", "examples"
    tokens: u32,
) {
    counter!(
        PROMPT_TOKENS_INJECTED_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "source" => source.to_string()
    )
    .increment(tokens as u64);
}

// ============================================================================
// Transform Metrics
// ============================================================================

/// Record transform operation.
pub fn record_transform_operation(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    stage: &str, // "request", "response"
    operation: &str, // "param_override", "param_constrain", "message_truncate",
                 // "role_filter", "normalize", "field_filter", "jsonata"
) {
    counter!(
        TRANSFORM_OPERATIONS_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "stage" => stage.to_string(),
        "operation" => operation.to_string()
    )
    .increment(1);
}

/// Record message truncation event.
pub fn record_message_truncation(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    reason: &str,   // "max_messages", "max_content_length", "max_total_length"
    strategy: &str, // "tail", "head", "middle"
) {
    counter!(
        MESSAGE_TRUNCATION_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "reason" => reason.to_string(),
        "strategy" => strategy.to_string()
    )
    .increment(1);
}

// ============================================================================
// Budget Metrics
// ============================================================================

/// Set budget used amount.
pub fn set_budget_used(labels: &BudgetLabels, used_micro_cents: i64) {
    gauge!(
        BUDGET_USED_GAUGE,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "budget_type" => labels.budget_type.to_string()
    )
    .set(used_micro_cents as f64);
}

/// Set budget limit.
pub fn set_budget_limit(labels: &BudgetLabels, limit_micro_cents: i64) {
    gauge!(
        BUDGET_LIMIT_GAUGE,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "budget_type" => labels.budget_type.to_string()
    )
    .set(limit_micro_cents as f64);
}

/// Record budget alert triggered event.
pub fn record_budget_alert(labels: &BudgetLabels, threshold: &str) {
    counter!(
        BUDGET_ALERT_TRIGGERED_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "budget_type" => labels.budget_type.to_string(),
        "threshold" => threshold.to_string() // "0.8", "1.0"
    )
    .increment(1);
}

/// Set API key quota remaining.
pub fn set_api_key_quota_remaining(
    org_id: &str,
    workspace_id: &str,
    api_key_id: &str,
    quota_type: &str,
    remaining: i64,
) {
    gauge!(
        API_KEY_QUOTA_REMAINING_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "api_key_id" => api_key_id.to_string(),
        "quota_type" => quota_type.to_string()
    )
    .set(remaining as f64);
}

// ============================================================================
// Concurrency Metrics
// ============================================================================

/// Set current concurrent requests.
pub fn set_concurrency_current(org_id: &str, workspace_id: &str, route_id: &str, count: i64) {
    gauge!(
        CONCURRENCY_CURRENT_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string()
    )
    .set(count as f64);
}

/// Increment concurrent requests.
pub fn inc_concurrency(org_id: &str, workspace_id: &str, route_id: &str) {
    gauge!(
        CONCURRENCY_CURRENT_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string()
    )
    .increment(1.0);
}

/// Decrement concurrent requests.
pub fn dec_concurrency(org_id: &str, workspace_id: &str, route_id: &str) {
    gauge!(
        CONCURRENCY_CURRENT_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string()
    )
    .decrement(1.0);
}

/// Set concurrency queue size.
pub fn set_concurrency_queue_size(org_id: &str, workspace_id: &str, route_id: &str, size: i64) {
    gauge!(
        CONCURRENCY_QUEUE_SIZE_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string()
    )
    .set(size as f64);
}

/// Record concurrency queue timeout.
pub fn record_concurrency_queue_timeout(org_id: &str, workspace_id: &str, route_id: &str) {
    counter!(
        CONCURRENCY_QUEUE_TIMEOUT_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string()
    )
    .increment(1);
}

// ============================================================================
// Route Metrics
// ============================================================================

/// Record route match event.
pub fn record_route_match(labels: &RouteLabels) {
    counter!(
        ROUTE_MATCHES_TOTAL,
        "org_id" => labels.org_id.to_string(),
        "workspace_id" => labels.workspace_id.to_string(),
        "route_id" => labels.route_id.to_string()
    )
    .increment(1);
}

/// Record routing decision.
pub fn record_routing_decision(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    strategy: &str, // "single", "fallback", "weighted", "round_robin", "semantic", "smart"
    selected_provider: &str,
    selected_model: &str,
    selection_reason: &str, // "primary", "fallback", "weight", "semantic_match", "cost_optimized", "latency_optimized"
) {
    counter!(
        ROUTING_DECISIONS_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "strategy" => strategy.to_string(),
        "selected_provider" => selected_provider.to_string(),
        "selected_model" => selected_model.to_string(),
        "selection_reason" => selection_reason.to_string()
    )
    .increment(1);
}

/// Record semantic routing match.
pub fn record_semantic_routing_match(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    intent: &str,
    target_provider: &str,
    target_model: &str,
) {
    counter!(
        SEMANTIC_ROUTING_MATCHES_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "intent" => intent.to_string(),
        "target_provider" => target_provider.to_string(),
        "target_model" => target_model.to_string()
    )
    .increment(1);
}

/// Set smart routing score.
pub fn set_smart_routing_score(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    candidate_provider: &str,
    candidate_model: &str,
    score_type: &str, // "cost", "latency", "quality", "overall"
    score: f64,
) {
    gauge!(
        SMART_ROUTING_SCORE_GAUGE,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "candidate_provider" => candidate_provider.to_string(),
        "candidate_model" => candidate_model.to_string(),
        "score_type" => score_type.to_string()
    )
    .set(score);
}

// ============================================================================
// Provider Extended Metrics
// ============================================================================

/// Set provider rate limit remaining.
pub fn set_provider_rate_limit_remaining(provider: &str, limit_type: &str, remaining: i64) {
    gauge!(
        PROVIDER_RATE_LIMIT_REMAINING_GAUGE,
        "provider" => provider.to_string(),
        "limit_type" => limit_type.to_string() // "rpm", "tpm"
    )
    .set(remaining as f64);
}

// ============================================================================
// Logging Metrics
// ============================================================================

/// Record logging sampled event.
pub fn record_logging_sampled(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    decision: &str, // "logged", "dropped"
    rule: &str,     // "error", "slow", "high_cost", "default"
) {
    counter!(
        LOGGING_SAMPLED_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "decision" => decision.to_string(),
        "rule" => rule.to_string()
    )
    .increment(1);
}

/// Record logging redacted event.
pub fn record_logging_redacted(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    field_type: &str, // "api_key", "pii", "custom_pattern"
) {
    counter!(
        LOGGING_REDACTED_TOTAL,
        "org_id" => org_id.to_string(),
        "workspace_id" => workspace_id.to_string(),
        "route_id" => route_id.to_string(),
        "field_type" => field_type.to_string()
    )
    .increment(1);
}

// ============================================================================
// Convenience Functions
// ============================================================================

/// Record a complete successful request with all metrics.
// TODO: Consolidate parameters into a RequestMetricLabels struct to reduce argument count.
// Deferred because this function is called from multiple sites across orthic-gateway.
#[allow(clippy::too_many_arguments)]
pub fn record_success(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    api_key_id: &str,
    provider: &str,
    model: &str,
    streaming: bool,
    duration_seconds: f64,
    input_tokens: u32,
    output_tokens: u32,
    cost_micro_cents: u64,
    end_user: &str,
) {
    let request_labels = RequestLabels {
        org_id,
        workspace_id,
        route_id,
        provider,
        model,
        status: "success",
        error_type: "none",
        streaming,
        end_user,
    };

    let api_key_labels = ApiKeyLabels {
        org_id,
        workspace_id,
        api_key_id,
    };

    let provider_labels = ProviderLabels { provider, model };

    // Core metrics
    record_request(&request_labels);
    record_request_duration(&request_labels, duration_seconds);
    record_tokens(&request_labels, input_tokens, output_tokens);
    record_cost(&request_labels, cost_micro_cents);

    // API key metrics
    record_api_key_request(&api_key_labels, "success");
    record_api_key_tokens(&api_key_labels, input_tokens, output_tokens);
    record_api_key_cost(&api_key_labels, cost_micro_cents);

    // Provider metrics
    record_provider_request(&provider_labels, "success", 200);
    record_provider_duration(&provider_labels, duration_seconds);
}

/// Record a complete error request with all metrics.
// TODO: Consolidate parameters into a RequestMetricLabels struct to reduce argument count.
#[allow(clippy::too_many_arguments)]
pub fn record_error(
    org_id: &str,
    workspace_id: &str,
    route_id: &str,
    api_key_id: &str,
    provider: &str,
    model: &str,
    streaming: bool,
    duration_seconds: f64,
    error_type: &str,
    status_code: u16,
    end_user: &str,
) {
    let request_labels = RequestLabels {
        org_id,
        workspace_id,
        route_id,
        provider,
        model,
        status: "error",
        error_type,
        streaming,
        end_user,
    };

    let api_key_labels = ApiKeyLabels {
        org_id,
        workspace_id,
        api_key_id,
    };

    let provider_labels = ProviderLabels { provider, model };

    // Core metrics
    record_request(&request_labels);
    record_request_duration(&request_labels, duration_seconds);

    // API key metrics
    record_api_key_request(&api_key_labels, "error");

    // Provider metrics
    record_provider_request(&provider_labels, "error", status_code);
    record_provider_duration(&provider_labels, duration_seconds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_labels() {
        let labels = RequestLabels {
            org_id: "org_456",
            workspace_id: "ws_123",
            route_id: "rt_789",
            provider: "openai",
            model: "gpt-4o",
            status: "success",
            error_type: "none",
            streaming: false,
            end_user: "user_42",
        };

        let arr = labels.to_labels();
        assert_eq!(arr.len(), 9);
        assert_eq!(arr[0], ("org_id", "org_456".to_string()));
        assert_eq!(arr[1], ("workspace_id", "ws_123".to_string()));
        assert_eq!(arr[5], ("status", "success".to_string()));
        assert_eq!(arr[7], ("streaming", "false".to_string()));
        assert_eq!(arr[8], ("end_user", "user_42".to_string()));
    }

    #[test]
    fn test_duration_labels() {
        let labels = RequestLabels {
            org_id: "org_456",
            workspace_id: "ws_123",
            route_id: "rt_789",
            provider: "openai",
            model: "gpt-4o",
            status: "success",
            error_type: "none",
            streaming: true,
            end_user: "",
        };

        let arr = labels.duration_labels();
        assert_eq!(arr.len(), 7);
        assert_eq!(arr[5], ("streaming", "true".to_string()));
        assert_eq!(arr[6], ("end_user", "".to_string()));
    }

    #[test]
    fn test_api_key_labels() {
        let labels = ApiKeyLabels {
            org_id: "org_456",
            workspace_id: "ws_123",
            api_key_id: "key_789",
        };
        assert_eq!(labels.api_key_id, "key_789");
    }

    #[test]
    fn test_provider_labels() {
        let labels = ProviderLabels {
            provider: "openai",
            model: "gpt-4o",
        };
        assert_eq!(labels.model, "gpt-4o");
    }
}
