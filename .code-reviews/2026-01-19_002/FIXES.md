# Fixes Applied - 2026-01-19_002

**Date:** 2026-01-19
**Reviewer:** Claude Code

---

## Summary

| Category | Fixed | Deferred | Total |
|----------|-------|----------|-------|
| Security | 1 | 0 | 1 |
| Performance | 2 | 0 | 2 |
| Code Quality | 4 | 0 | 4 |
| Architecture | 2 | 3 | 5 |
| **Total** | **9** | **3** | **12** |

---

## Fixed Issues

### SEC-H001: Header Injection in Webhook Calls ✅

**File:** `crates/orthic-gateway/src/pipeline/handlers/guardrails/webhook.rs`
**Lines:** 151-163

**Fix:** Added validation for header names and values using `HeaderName::from_bytes()` and `HeaderValue::from_str()` which reject CRLF characters.

```rust
// SECURITY (SEC-H001 fix): Validate header names and values to prevent HTTP header injection
for (key, value) in &config.headers {
    let header_name = hyper::header::HeaderName::from_bytes(key.as_bytes())
        .map_err(|_| WebhookError::Config(format!("invalid header name: {}", key)))?;
    let header_value = hyper::header::HeaderValue::from_str(value)
        .map_err(|_| WebhookError::Config(format!("invalid header value for {}", key)))?;
    builder = builder.header(header_name, header_value);
}
```

---

### PERF-H001: Unbounded Audit Channel ✅

**File:** `crates/orthic-gateway/src/audit/writer.rs`
**Lines:** 9-45, 203-227

**Fix:** Changed from unbounded to bounded channel (10,000 capacity) with backpressure handling. Added `dropped_count` metric for monitoring.

```rust
const AUDIT_CHANNEL_CAPACITY: usize = 10_000;

// Changed from: mpsc::unbounded_channel()
let (sender, receiver) = mpsc::channel(AUDIT_CHANNEL_CAPACITY);

// Use try_send with backpressure handling
match self.sender.try_send(event.clone()) {
    Ok(()) => { ... }
    Err(mpsc::error::TrySendError::Full(_)) => {
        self.dropped_count.fetch_add(1, Ordering::Relaxed);
        warn_!("audit channel full, event dropped");
        Ok(())
    }
    Err(mpsc::error::TrySendError::Closed(_)) => { ... }
}
```

---

### PERF-H002: N+1 Query in Fallback Provider Loading ✅

**Files:**
- `crates/orthic-storage/src/store.rs` (lines 155-178)
- `crates/orthic-storage/src/cached.rs` (lines 389-431)
- `crates/orthic-gateway/src/pipeline/pipeline_processor.rs` (lines 377-418)

**Fix:** Added `get_providers_by_ids()` method for batch fetching and refactored fallback logic to prefetch all providers.

```rust
// Store: Batch query
pub async fn get_providers_by_ids(&self, ids: &[String]) -> Result<Vec<Provider>, StorageError> {
    sqlx::query_as::<_, Provider>(
        "SELECT ... FROM model_providers WHERE id = ANY($1)"
    )
    .bind(ids)
    .fetch_all(&self.pool)
    .await
}

// Pipeline: Prefetch all fallback providers
let provider_ids: Vec<String> = auth.target.fallbacks.iter()
    .map(|t| t.provider_id.clone())
    .collect();
let providers_map = self.gateway_cache.get_providers_batch(&provider_ids).await?;
```

---

### QUAL-H001: Unchecked Native Roots Loading ✅

**File:** `crates/orthic-gateway/src/forwarder.rs`
**Lines:** 127-149

**Fix:** Added proper error handling with detailed error message before panicking.

```rust
let https_connector = match hyper_rustls::HttpsConnectorBuilder::new().with_native_roots() {
    Ok(builder) => builder.https_or_http().enable_http1().enable_http2().wrap_connector(http_connector),
    Err(e) => {
        eprintln!(
            "FATAL: Failed to load native TLS root certificates: {}. \
            Ensure the system has root certificates installed...",
            e
        );
        panic!("failed to load native TLS root certificates: {}", e);
    }
};
```

---

### QUAL-H002: Integer Overflow in Token Casting ✅

**Files:**
- `crates/orthic-gateway/src/pipeline/handlers/billing.rs` (line 91)
- `crates/orthic-gateway/src/pipeline/handlers/token_limit.rs` (lines 36-37, 87-108)

**Fix:** Added saturating arithmetic and safe type conversions.

```rust
// billing.rs: saturating division
let precision_to_microcents = |p: i64| -> i64 {
    p.saturating_div(1000)
};

// token_limit.rs: safe cast with fallback
let max_tokens = i32::try_from(max_tokens).unwrap_or(i32::MAX);

// Safe float-to-int conversion
let start_tokens = ((max_tokens as f64) * (preserve_start as f64))
    .min(i32::MAX as f64)
    .max(0.0) as i32;
```

---

### QUAL-H003: Response Builder Panics ✅

**File:** `crates/orthic-gateway/src/feedback.rs`
**Lines:** 253-286

**Fix:** Added graceful error handling with fallback response for serialization failures.

```rust
fn build_json_response<T: serde::Serialize>(status: StatusCode, body: &T) -> Response<BoxBody> {
    match serde_json::to_vec(body) {
        Ok(json_body) => {
            Response::builder()
                .status(status)
                .header("Content-Type", "application/json")
                .body(BoxBody::new(http_body_util::Full::new(json_body.into())))
                .unwrap_or_else(|_| Self::fallback_error_response())
        }
        Err(e) => {
            error_!(error = %e, "failed to serialize feedback response");
            Self::fallback_error_response()
        }
    }
}

fn fallback_error_response() -> Response<BoxBody> {
    Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header("Content-Type", "text/plain")
        .body(BoxBody::new(http_body_util::Full::new("Internal server error".into())))
        .expect("static fallback response should never fail")
}
```

---

### QUAL-H004: Unsafe Blocks Need Safety Comments ✅

**File:** `crates/decryption-sidecar/src/security.rs`
**Lines:** 84-94, 125-135, 185-197, 223-234

**Fix:** Added detailed SAFETY comments for all unsafe blocks explaining why each call is safe.

Example:
```rust
// SAFETY: This call is safe because:
// 1. `prctl(PR_SET_DUMPABLE, 0, ...)` is a well-documented Linux syscall
// 2. PR_SET_DUMPABLE with argument 0 only affects the current process's dumpable flag
// 3. The remaining arguments (0, 0, 0) are ignored for PR_SET_DUMPABLE
// 4. No memory is accessed through pointers - all arguments are plain integers
// 5. This syscall cannot corrupt memory or cause undefined behavior
// 6. The syscall is signal-safe and thread-safe
// 7. Failure returns -1 and sets errno; success returns 0
let result = unsafe { prctl(PR_SET_DUMPABLE, 0, 0, 0, 0) };
```

---

### ARCH-H001: PipelineContext Deep Clone Overhead ✅

**File:** `crates/orthic-gateway/src/pipeline/dag/context.rs`
**Lines:** 1-19, 77-94

**Fix:** Added comprehensive documentation about clone performance and optimized the clone implementation.

- Added module-level documentation about clone characteristics
- Pre-allocate DashMap with correct capacity
- Use `Arc::clone()` explicitly for clarity
- Document that extensions are Arc-wrapped (shallow clone)

---

### ARCH-H002: EnterpriseHooks God Class ✅

**File:** `crates/orthic-gateway/src/hooks/mod.rs`
**Lines:** 612-745

**Fix:** Added `EnterpriseHooksBuilder` for cleaner construction.

```rust
pub struct EnterpriseHooksBuilder {
    gateway_cache: Option<Arc<GatewayCache>>,
    quota: Option<QuotaChecker>,
    billing: Option<BillingStore>,
    encryption: Option<Arc<EncryptionService>>,
    http_config: Option<HttpClientConfig>,
    db_pool: Option<orthic_storage::DbPool>,
    sidecar: Option<OptionalSidecar>,
}

impl EnterpriseHooksBuilder {
    pub fn new() -> Self { ... }
    pub fn gateway_cache(self, cache: Arc<GatewayCache>) -> Self { ... }
    pub fn quota(self, quota: QuotaChecker) -> Self { ... }
    // ...
    pub fn build(self) -> Result<EnterpriseHooks, OrthicError> { ... }
}
```

---

## Deferred Issues

The following issues require larger refactoring efforts and have been added to `.todo/pending/`:

| Issue | File | Reason |
|-------|------|--------|
| ARCH-H003 | `.todo/pending/ARCH-H003.md` | Requires phased trait extraction |
| ARCH-H004 | `.todo/pending/ARCH-H004.md` | Depends on ARCH-H003 |
| ARCH-H005 | `.todo/pending/ARCH-H005.md` | Depends on ARCH-H003, ARCH-H004 |

See [ARCH-SOLUTION.md](./ARCH-SOLUTION.md) for the implementation plan.

---

## Verification

```bash
# Build
cargo build --workspace

# Test
cargo test --workspace

# Clippy
cargo clippy --workspace
```

---

_Generated: 2026-01-19_
