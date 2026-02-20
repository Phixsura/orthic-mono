# Security Audit - 2026-01-19

**Status:** Completed
**Completion Rate:** 95% (18/19 issues fixed)
**Auditor:** Claude Code

---

## Executive Summary

对 Orthic LLM Gateway 进行了全面安全审计，发现 19 个安全问题，已修复 18 个，覆盖认证、计费、输入验证和并发等领域。

---

## Fixed Issues

### Critical (P0) - 4/4 Fixed ✅

| ID | Issue | Solution | Files Modified |
|----|-------|----------|----------------|
| CRIT-001 | Negative Token Injection | Clamped values to 0 | `quota/counter.rs` |
| CRIT-002 | SSRF in Webhooks | URL validation with allowlist | `handlers/guardrails/webhook.rs`, `utils/url_validator.rs` |
| CRIT-003 | Credit Double-Spend | Row locking with `FOR UPDATE` | `billing.rs` |
| CRIT-004 | Refresh Token Double-Spend | Atomic refresh with row locking | `sessions.rs` |

### High (P1) - 6/6 Fixed ✅

| ID | Issue | Solution | Files Modified |
|----|-------|----------|----------------|
| HIGH-001 | Integer Overflow | Saturating arithmetic | `billing.rs` |
| HIGH-002 | JWT Claims Staleness | 3-layer solution: token version + claims refresh + permission cache | `claims_refresh.rs`, `jwt.rs` |
| HIGH-003 | Unsalted API Key Hash | HMAC-SHA256 with server key | `id.rs` |
| HIGH-004 | Negative Quota Injection | Input validation | `dag/context.rs` |
| HIGH-005 | ReDoS in PII Regex | RegexBuilder with size/nest limits | `filter/pii.rs` |
| HIGH-006 | Non-atomic Cost Updates | SeqCst ordering | `dag/context.rs` |

### Medium (P2) - 5/5 Fixed ✅

| ID | Issue | Solution | Files Modified |
|----|-------|----------|----------------|
| MED-001 | Nonce Cache Fails Open | Local cache fallback | `handlers/signature.rs` |
| MED-002 | Database Error Leakage | Generic error messages | `error.rs` |
| MED-003 | User Enumeration | Removed IDs from errors | `adapter/http/error.rs` |
| MED-004 | Cache Invalidation TOCTOU | Double invalidation pattern | `cached.rs` |
| MED-005 | Session Limit Bypass | Atomic check-and-create | `sessions.rs` |

### Low (P3) - 3/4 Fixed ✅

| ID | Issue | Solution | Files Modified |
|----|-------|----------|----------------|
| LOW-001 | RNG Compliance | OsRng (CSPRNG) for all security ops | Multiple (10+ files) |
| LOW-002 | PII False Positives | Confidence adjustment | `validators.rs` |
| LOW-004 | IBAN Validator Edge Cases | Country code validation | `validators.rs` |

### Deferred (P2) - 1 Issue

| ID | Issue | Reason | Link |
|----|-------|--------|------|
| LOW-003 | Prompt Injection Detection | Requires ML/NLP integration | [pending/LOW-003.md](../pending/LOW-003.md) |

---

## New Security Features

### 1. JWT Claims Staleness Solution (HIGH-002)

实现了三层方案：

```
┌─────────────────────────────────────────────────────┐
│                   Token Version                      │
│  Per-user version in Redis, checked every request   │
├─────────────────────────────────────────────────────┤
│                Claims Refresh Flag                   │
│  Signals client to refresh when permissions change  │
├─────────────────────────────────────────────────────┤
│                 Permission Cache                     │
│  60-second TTL Redis cache for fine-grained perms   │
└─────────────────────────────────────────────────────┘
```

**Files:**
- `crates/orthic-user/src/auth/claims_refresh.rs` (NEW)
- `crates/orthic-user/src/auth/jwt.rs` (Modified)

### 2. Cache TOCTOU Fix (MED-004)

实现 "Invalidate Before Write" 模式：

```
1. Pre-invalidation  → Clear cache
2. Database write    → Execute change
3. Post-invalidation → Clear any stale cache
```

**File:** `crates/orthic-storage/src/cached.rs`

### 3. CSPRNG Compliance (LOW-001)

所有安全敏感的随机操作使用 `OsRng`：

| Operation | File |
|-----------|------|
| DEK generation | `encryption/service.rs` |
| Master key generation | `encryption/master_key.rs` |
| Encryption nonces | `encryption/service.rs` |
| OAuth state/PKCE | `sso/service.rs` |
| Webhook secrets | `service/webhook.rs` |
| Phone verification codes | `auth/phone.rs` |

**Compliance:** SOC2, GDPR, 等保 Level 3+

### 4. Enhanced PII Validators (LOW-002/LOW-004)

添加了置信度调整机制：

| Validator | Checks |
|-----------|--------|
| Luhn | Test patterns, sequential, repeating |
| ID Card CN | Region codes, birth dates |
| IBAN | Country codes, expected lengths |

**File:** `crates/orthic-gateway/src/filter/validators.rs`

---

## Positive Findings

审计也发现了良好的安全实践：

| Area | Status |
|------|--------|
| Password Hashing (Argon2id) | ✅ Excellent |
| HMAC Timing Attacks | ✅ Protected |
| SQL Injection | ✅ None found |
| Log Sanitization | ✅ Comprehensive |
| Version Disclosure | ✅ None |
| TLS Configuration | ✅ Proper |

---

## Statistics

| Metric | Value |
|--------|-------|
| Issues Found | 19 |
| Issues Fixed | 18 |
| Fix Rate | 95% |
| Files Modified | 25+ |
| Files Created | 3 |
| Lines Added | ~800 |
| Lines Removed | ~150 |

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

_Completed: 2026-01-19_
_Next audit recommended: 2026-02-19_
