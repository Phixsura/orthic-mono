# ARCH-H004: Handler-to-Infrastructure Coupling

**Priority:** P2
**Category:** Architecture
**Status:** Pending
**Created:** 2026-01-19
**Depends On:** ARCH-H003

---

## Summary

Pipeline handlers directly import `GatewayCache` and 7+ storage types. This makes handlers impossible to unit test without a database and Redis.

## Current Implementation

**File:** `crates/orthic-gateway/src/pipeline/handlers/auth.rs`

```rust
use orthic_storage::{GatewayCache, ApiKey, Provider, Route, RouteConfig, ...};

pub struct AuthHandler {
    gateway_cache: Arc<GatewayCache>,
}

impl AuthHandler {
    pub async fn authenticate(&self, api_key: &str, model: &str) -> Result<...> {
        // Direct database access via cache
        let api_key_record = self.gateway_cache.get_api_key_by_hash(&key_hash).await?;
    }
}
```

## Proposed Solution

After ARCH-H003 traits exist, update handlers to accept traits:

```rust
use orthic_storage::traits::{ApiKeyRepository, RouteRepository, ProviderRepository};

pub struct AuthHandler<R>
where
    R: ApiKeyRepository + RouteRepository + ProviderRepository,
{
    repo: Arc<R>,
}

impl<R> AuthHandler<R>
where
    R: ApiKeyRepository + RouteRepository + ProviderRepository,
{
    pub async fn authenticate(&self, api_key: &str, model: &str) -> Result<...> {
        let api_key_record = self.repo.get_api_key_by_hash(&key_hash).await?;
    }
}
```

## Implementation Checklist

- [ ] Wait for ARCH-H003 trait extraction
- [ ] Update `AuthHandler` to use generic type parameter
- [ ] Update `BillingHandler` to use generic type parameter
- [ ] Update `QuotaHandler` to use generic type parameter
- [ ] Update `SignatureHandler` to use generic type parameter
- [ ] Update `PipelineProcessor` to compose handlers with concrete types
- [ ] Verify no performance regression from dynamic dispatch

## Acceptance Criteria

- [ ] All critical handlers use trait bounds
- [ ] Handlers can be instantiated with mock implementations
- [ ] No breaking changes to public API
- [ ] Compilation time increase < 10%

---

_Last updated: 2026-01-19_
