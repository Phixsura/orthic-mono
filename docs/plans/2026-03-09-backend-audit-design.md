# Backend Audit: Production Hardening Design

## Problem

Backend audit found 0 P0, 5 P1, 7 P2 issues across security, error handling, and operational readiness. All need fixing before production.

## Findings Summary

**P1:** 3x `.unwrap()` on hot path (forwarder streaming), `.parse().unwrap()` in feedback, `.as_object_mut().unwrap()` in hooks, CORS `allow_origin(Any)` on console, console lacks graceful shutdown.

**P2:** Hardcoded API key salt, no explicit body size limits, PubSub no reconnect, migration binary unwraps, panic on invalid email URL, unwrap in guardrails handler.

---

## Phase 1: Eliminate Unwrap (P1 #1-3 + P2 #10,11,12)

### 1.1 forwarder.rs — Mutex::lock().unwrap() (3 sites)

Lines 359, 519, 693 all do `line_buf.lock().unwrap().feed(&bytes)`.

**Fix:** Replace `.unwrap()` with `.unwrap_or_else(|e| e.into_inner())` which recovers from poisoned mutex by extracting the inner value. This is safe because SseLineBuffer has no invariants that a panic could violate.

### 1.2 feedback.rs:103 — .parse().unwrap()

`created_by_type.parse().unwrap()` on a string from the caller.

**Fix:** Replace with `.parse().map_err(|_| StorageError::Invalid("invalid actor type".into()))?`

### 1.3 hooks/mod.rs:1110 — .as_object_mut().unwrap()

`lifecycle.as_object_mut().unwrap()` after `json!({})`.

**Fix:** Use `if let Some(obj) = lifecycle.as_object_mut()`.

### 1.4 migrate.rs:97,224 — .unwrap() in migration parser

**Fix:** Replace with `.ok_or_else(|| anyhow!("..."))?` or `.unwrap_or_default()`.

### 1.5 verification.rs:65 — panic on invalid URL

**Fix:** Change `EmailVerificationConfig::with_base_url` to return `Result`.

### 1.6 guardrails/input.rs:179,196 — .unwrap() after guard

**Fix:** Use `if let Some(types) = config_types` pattern matching.

---

## Phase 2: Security Hardening (P1 #4 + P2 #6,7,8)

### 2.1 Console CORS — Use CorsConfig.origins

`CorsConfig` already has an `origins: Vec<String>` field (config.rs:313). It's just not wired up in `init.rs:184-195`.

**Fix:** In `build_router`, check `config.cors.origins`:
- If non-empty → use `AllowOrigin::list(origins.iter().map(|s| s.parse().unwrap()))`
- If empty → keep `Any` (dev mode / backwards compat)

### 2.2 API Key Hash Salt

**Fix:** Add `api_key_salt` field to a config. If env var `ORTHIC_API_KEY_SALT` is set, use it; otherwise fall back to the compile-time constant. Load once at startup via `OnceLock`.

### 2.3 Body Size Limits

**Fix:** Add `DefaultBodyLimit::max(2 * 1024 * 1024)` to the console router. For the gateway, the proxy path already forwards bodies in streaming fashion — adding a limit would require a different approach (content-length check). Skip gateway body limit as it streams to providers who have their own limits.

---

## Phase 3: Operational Stability (P1 #5 + P2 #9)

### 3.1 Console Graceful Shutdown

**Fix:** Add `with_graceful_shutdown(shutdown_signal())` to the console server. Create a `shutdown_signal()` async fn that listens for SIGTERM/SIGINT (same pattern as gateway).

### 3.2 PubSub Reconnect

**Fix:** Wrap the subscriber loop in an outer reconnection loop with exponential backoff (1s, 2s, 4s, max 30s). On stream end, log warning and retry connection. Cap retries at some reasonable number before logging error and giving up.

---

## Success Criteria

- `cargo clippy --workspace` passes
- `cargo test --workspace` passes (non-db tests)
- Zero `.unwrap()` on hot paths in non-test code
- Console CORS configurable via `cors.origins`
- Console server drains connections on SIGTERM
