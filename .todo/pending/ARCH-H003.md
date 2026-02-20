# ARCH-H003: Storage Layer God Object

**Priority:** P2
**Category:** Architecture
**Status:** Pending
**Created:** 2026-01-19
**Depends On:** None

---

## Summary

`Store` in `orthic-storage` implements 200+ methods for all entity types (providers, routes, API keys, users, organizations, etc.) in a single struct. This makes unit testing handlers difficult and couples the entire system to the concrete implementation.

## Current Implementation

**File:** `crates/orthic-storage/src/store.rs`

The `Store` struct has methods for every entity type:
- Provider CRUD
- Route CRUD
- RouteConfig CRUD
- ApiKey CRUD
- User management
- Organization management
- Webhook management
- ChatLog management
- And more...

## Proposed Solution

### Phase 1: Extract Core Repository Traits

```rust
// crates/orthic-storage/src/traits/mod.rs
pub mod provider;
pub mod route;
pub mod api_key;

// crates/orthic-storage/src/traits/provider.rs
use async_trait::async_trait;
use crate::{Provider, StorageError};

#[async_trait]
pub trait ProviderRepository: Send + Sync {
    async fn get_provider(&self, id: &str) -> Result<Provider, StorageError>;
    async fn get_providers_by_ids(&self, ids: &[String]) -> Result<Vec<Provider>, StorageError>;
    async fn list_providers(&self, workspace_id: &str) -> Result<Vec<Provider>, StorageError>;
}

// Implement for Store
impl ProviderRepository for Store { ... }
```

### Phase 2: Update GatewayCache

```rust
// crates/orthic-storage/src/cached.rs
pub struct GatewayCache<R: ProviderRepository + RouteRepository + ApiKeyRepository> {
    store: R,
    // ...
}
```

### Phase 3: Update Handlers

```rust
// crates/orthic-gateway/src/pipeline/handlers/auth.rs
pub struct AuthHandler<R: ApiKeyRepository + RouteRepository> {
    repo: Arc<R>,
}
```

## Implementation Checklist

### Phase 1 (1 day)
- [ ] Create `crates/orthic-storage/src/traits/` module
- [ ] Extract `ProviderRepository` trait
- [ ] Extract `ApiKeyRepository` trait
- [ ] Extract `RouteRepository` trait
- [ ] Implement traits for `Store`
- [ ] Update `GatewayCache` to accept trait bounds

### Phase 2 (4-8 hours)
- [ ] Update `AuthHandler` to use traits
- [ ] Update `BillingHandler` to use traits
- [ ] Update `QuotaHandler` to use traits

### Phase 3 (4-8 hours)
- [ ] Create mock implementations
- [ ] Add handler unit tests
- [ ] Document testing patterns

## Acceptance Criteria

- [ ] Core repository traits extracted
- [ ] Handlers accept trait bounds instead of concrete types
- [ ] Mock implementations available for testing
- [ ] At least one handler has unit tests
- [ ] No breaking changes to existing API

---

_Last updated: 2026-01-19_
