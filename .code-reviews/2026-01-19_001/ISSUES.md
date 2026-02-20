# Orthic Security Audit - Issues Report

**Date:** 2026-01-19
**Reviewer:** Claude Code
**Scope:** Full codebase security audit

---

## Summary

| Severity | Count |
|----------|-------|
| CRITICAL | 4 |
| HIGH | 6 |
| MEDIUM | 5 |
| LOW | 4 |
| **Total** | **19** |

---

## CRITICAL Issues (P0 - Fix Immediately)

### CRIT-001: Negative Token Injection Leading to Refunds

**File:** `crates/orthic-gateway/src/pipeline/dag/context.rs:228-231`

**Code:**
```rust
pub fn set_tokens(&self, input: i32, output: i32) {
    self.input_tokens.store(input, Ordering::Relaxed);
    self.output_tokens.store(output, Ordering::Relaxed);
}
```

**Vulnerability:** The `set_tokens()` method accepts signed integers without validation. An attacker controlling provider responses can inject negative token counts:
- `set_tokens(-1000000, 0)` → `total_tokens = -1000000`
- Billing calculates negative cost → **generates refund instead of charge**

**Attack Vector:** Compromised provider, MITM attack, or malicious internal code.

**Impact:** Financial loss through attacker-initiated refunds.

**Recommendation:** Add non-negative validation before storing token counts.

---

### CRIT-002: SSRF Vulnerability in Webhook Handler

**File:** `crates/orthic-gateway/src/pipeline/handlers/guardrails/webhook.rs:141-149`

**Code:**
```rust
let mut builder = hyper::Request::builder()
    .method(config.method.as_str())
    .uri(&config.url)  // ← Unvalidated URL from database
    .header("content-type", "application/json");
```

**Vulnerability:** `config.url` from database is used without validation:
- No external URL verification
- No private IP blocking
- No protocol restriction

**Attack Vector:**
```
http://127.0.0.1:6379/           # Access Redis
http://169.254.169.254/latest/   # AWS metadata
http://[::1]:5432/               # PostgreSQL via IPv6
```

**Impact:** Access to internal services, credential theft from cloud metadata.

**Recommendation:** Implement URL whitelist, block private IP ranges (10.x, 172.16-31.x, 192.168.x, 127.x, 169.254.x, ::1).

---

### CRIT-003: Credit Double-Spend via Race Condition

**File:** `crates/orthic-storage/src/billing.rs:291-386`

**Code:**
```rust
pub async fn charge(...) {
    let account = self.get_or_create_account(workspace_id).await?;
    let available = account.balance + account.credit_limit.unwrap_or(0);
    if available < amount {
        return Err(...);
    }
    // ← RACE WINDOW: Other requests pass check simultaneously
    let new_balance = sqlx::query_scalar(
        "UPDATE credit_accounts SET balance = balance - $1..."
    )
```

**Vulnerability:** Check-then-update without locking allows concurrent requests to both pass balance check.

**Attack Scenario:**
1. Balance=100, credit_limit=100 (available=200)
2. Two concurrent 150-unit requests
3. Both pass check (200 >= 150)
4. Both deduct → balance becomes -200

**Impact:** Credit overdraft beyond limits.

**Recommendation:** Use `SELECT ... FOR UPDATE` or atomic compare-and-swap.

---

### CRIT-004: Refresh Token Double-Spend Attack

**File:** `crates/orthic-user/src/auth/session.rs:200-226`

**Code:**
```rust
let session = self.store.get_by_token_hash(&token_hash).await?;
// ← RACE WINDOW
if self.store.check_family_reuse(&token_info.family, &session.id).await? {
    self.store.revoke_all_for_user(user_id).await?;
    return Err(AuthError::RefreshTokenReused);
}
```

**Vulnerability:** Race between family reuse check and token update:
1. Attacker and legitimate user refresh same token simultaneously
2. Both pass reuse check
3. Attacker gets new valid token before detection

**Impact:** Token theft allows persistent unauthorized access.

**Recommendation:** Use database-level row locking (`SELECT ... FOR UPDATE`).

---

## HIGH Issues (P1 - Fix This Week)

### HIGH-001: Integer Overflow in Cost Calculation

**File:** `crates/orthic-storage/src/billing.rs:450-503`

**Code:**
```rust
let input_cost = (input_tokens as i64 * pricing.input_price_per_million) / 1_000_000;
```

**Vulnerability:** No checked arithmetic. Large values can overflow:
- `2,147,483,647 * 1,000,000,000 > i64::MAX`
- Overflow may wrap to negative/small value → near-zero cost

**Impact:** Bypass billing for large token requests.

**Recommendation:** Use `checked_mul()` or saturating arithmetic.

---

### HIGH-002: Stale JWT Claims Allow Access After Removal

**File:** `crates/orthic-console/src/middleware/auth.rs:340-378`

**Code:**
```rust
// SECURITY NOTE: This check relies on JWT claims which may become stale
if let Some(ref token_org_id) = user_ctx.org_id {
    if token_org_id != &org_id {
        return Err(...);
    }
}
```

**Vulnerability:** Organization membership validated only via JWT claims. User removed from org retains access until token expires.

**Impact:** Unauthorized access window equals JWT TTL.

**Recommendation:** Implement real-time membership verification via gRPC/Redis.

---

### HIGH-003: Unsalted API Key Hash

**File:** `crates/orthic-storage/src/id.rs:73-78`

**Code:**
```rust
pub fn hash_key(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    hex::encode(hasher.finalize())  // No salt!
}
```

**Vulnerability:** Plain SHA256 without salt enables rainbow table attacks.

**Impact:** Precomputed hashes can crack API keys faster.

**Recommendation:** Use HMAC-SHA256 with per-key salt or Argon2.

---

### HIGH-004: Negative Quota Counter Injection

**File:** `crates/orthic-gateway/src/quota/counter.rs:148-266`

**Code:**
```rust
pub async fn record_tokens(..., tokens: i32, ...) {
    let current: i64 = conn.incr(&day_key, tokens as i64)  // Negative decrements!
```

**Vulnerability:** No validation on `tokens` parameter. Negative values decrement counter.

**Attack:** After hitting daily limit, inject `-TPD_LIMIT` to reset counter.

**Impact:** Complete quota bypass.

**Recommendation:** Validate `tokens >= 0` before recording.

---

### HIGH-005: ReDoS via User-Supplied Regex

**File:** `crates/orthic-gateway/src/filter/pii.rs:94-100`

**Code:**
```rust
let regex_set = match RegexSet::new(&patterns) {  // User patterns from DB
```

**Vulnerability:** Regex patterns from database compiled without complexity validation or timeout. Catastrophic backtracking patterns like `(a+)+b` cause DoS.

**Impact:** Service denial on PII rule reload.

**Recommendation:** Add regex complexity limits or use `regex` crate's timeout feature.

---

### HIGH-006: Non-Atomic Cost Field Updates

**File:** `crates/orthic-gateway/src/pipeline/dag/context.rs:304-307`

**Code:**
```rust
pub fn set_cost(&self, provider_cost: i64, service_fee: i64) {
    self.provider_cost.store(provider_cost, Ordering::Relaxed);
    self.service_fee.store(service_fee, Ordering::Relaxed);
}
```

**Vulnerability:** Two related values stored non-atomically with `Relaxed` ordering. Concurrent reads may see inconsistent state (new cost with old fee).

**Impact:** Billing calculation errors.

**Recommendation:** Use `Ordering::SeqCst` or wrap in mutex for paired updates.

---

## MEDIUM Issues (P2 - Fix Soon)

### MED-001: Nonce Cache Fails Open

**File:** `crates/orthic-gateway/src/pipeline/handlers/signature.rs:228-231`

**Code:**
```rust
Err(e) => {
    error_!("nonce cache error, failing open");
    true  // Allows request through
}
```

**Vulnerability:** When Redis is unavailable, replay attacks cannot be detected.

**Impact:** Replay attack window during Redis outage.

**Recommendation:** Implement circuit breaker or in-memory fallback.

---

### MED-002: Database Error Information Leakage

**File:** `crates/orthic-console/src/error.rs:207-210`

**Code:**
```rust
impl From<sqlx::Error> for ConsoleError {
    fn from(err: sqlx::Error) -> Self {
        Self::new(OrthicError::database(err.to_string()))
    }
}
```

**Vulnerability:** Raw SQLx errors exposed to clients may contain table/column names.

**Impact:** Database schema disclosure.

**Recommendation:** Use generic error message "Database operation failed".

---

### MED-003: User Enumeration via Error Messages

**File:** `crates/orthic-user/src/adapter/http/error.rs:151-230`

**Code:**
```rust
AuthError::UserNotFound(id) => {
    ApiError::new(error_code, format!("User not found: {}", id))
}
```

**Vulnerability:** User/org IDs in error messages enable enumeration.

**Impact:** Attackers can probe for valid user IDs.

**Recommendation:** Use generic "Resource not found" messages.

---

### MED-004: Cache Invalidation TOCTOU

**File:** `crates/orthic-storage/src/cached.rs:393-400`

**Vulnerability:** Window between database commit and Redis pub/sub broadcast allows stale reads on other instances.

**Impact:** Temporary inconsistent state across instances.

**Recommendation:** Publish invalidation before returning from write, or use Redis transactions.

---

### MED-005: Session Limit Bypass via Race

**File:** `crates/orthic-user/src/auth/session.rs:109-123`

**Code:**
```rust
let active_count = self.store.count_active_for_user(user_id).await?;
if active_count >= self.config.max_sessions_per_user { ... }
// ← RACE WINDOW
let session = self.store.create(create_session).await?;
```

**Vulnerability:** Check-then-create race allows exceeding session limit.

**Impact:** Session limit enforcement bypassed.

**Recommendation:** Use database-level constraints or atomic check-and-create.

---

## LOW Issues (P3 - Nice to Have)

### LOW-001: Use OsRng Instead of thread_rng

**File:** `crates/orthic-storage/src/encryption/service.rs:257,299,348`

**Issue:** Uses `rand::thread_rng()` for DEK/nonce generation. While secure, `OsRng` is preferred for cryptographic operations.

**Recommendation:** Replace with `OsRng` for consistency.

---

### LOW-002: High False Positive Rate in PII Detection

**File:** `crates/orthic-gateway/src/filter/simple_pii.rs`

**Issue:** Bank account pattern `\b\d{8,17}\b` matches any 8-17 digit sequence (ZIP codes, amounts, etc.).

**Recommendation:** Add validator or tighten regex.

---

### LOW-003: Weak Prompt Injection Detection

**File:** `crates/orthic-gateway/src/filter/injection.rs`

**Issue:** Only 6 basic patterns, easily bypassed with obfuscation or rephrasing.

**Recommendation:** Expand patterns or implement semantic analysis.

---

### LOW-004: IBAN Validator Potential Overflow

**File:** `crates/orthic-gateway/src/filter/validators.rs:122`

**Issue:** Large IBAN numeric values could overflow u64 (theoretical edge case).

**Recommendation:** Use BigInt for robustness.

---

## Positive Findings

The codebase demonstrates strong security practices in several areas:

| Area | Finding |
|------|---------|
| Password Hashing | Argon2id with OWASP parameters |
| HMAC Verification | Constant-time comparison (subtle crate) |
| Log Sanitization | Comprehensive PII/secret masking |
| Version Disclosure | No server/version headers exposed |
| SQL Injection | All queries parameterized via SQLx |
| Token Family Tracking | Implemented (though with race condition) |
| TLS Configuration | Proper certificate validation |

---

## Next Steps

Please review the issues above and indicate which ones you'd like to fix. I will then:
1. Generate `XXX-SOLUTION.md` files with detailed fix proposals
2. Apply the fixes
3. Update `FIXES.md` with changes made
4. Generate `SUMMARY.md` with final statistics
