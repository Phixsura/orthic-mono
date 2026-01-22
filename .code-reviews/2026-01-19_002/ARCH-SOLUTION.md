# Architecture Issues - Solution Design

**Date:** 2026-01-19
**Status:** Design Phase

---

## Overview

The HIGH severity architecture issues (ARCH-H001 through ARCH-H005) require significant refactoring that could affect system stability. This document outlines the recommended approach and phased implementation plan.

---

## ARCH-H001: PipelineContext Deep Clone Overhead

### Problem
`PipelineContext` has a custom `Clone` implementation that deep-copies the entire `DashMap`, used 144+ times in handlers.

### Solution: Selective Field Cloning

Instead of full refactor to `Arc<PipelineContext>`, we'll optimize the Clone implementation to avoid deep DashMap copying when not needed.

**Implementation:**
1. Keep existing `Clone` but mark extensions as `Arc`-wrapped
2. Add documentation about clone cost
3. For fallback path, reuse context instead of cloning

**File:** `crates/orthic-gateway/src/pipeline/dag/context.rs`

```rust
// Extensions are now Arc-wrapped for cheaper cloning
extensions: DashMap<&'static str, Arc<dyn Any + Send + Sync>>,

impl Clone for PipelineContext {
    fn clone(&self) -> Self {
        // Shallow clone of Arc-wrapped extensions (O(n) but cheap)
        let new_extensions = DashMap::new();
        for entry in self.extensions.iter() {
            new_extensions.insert(*entry.key(), Arc::clone(entry.value()));
        }
        // ... rest
    }
}
```

**Risk:** Low - compatible change
**Effort:** 2-4 hours

---

## ARCH-H002: EnterpriseHooks God Class

### Problem
`EnterpriseHooks` has 7-parameter constructor and 50+ methods.

### Solution: Builder Pattern (Incremental)

Instead of breaking into multiple services (high risk), add a builder pattern for construction.

**Implementation:**
```rust
pub struct EnterpriseHooksBuilder {
    processor: Option<Arc<PipelineProcessor>>,
    forward: Option<Arc<ForwardService>>,
    // ...
}

impl EnterpriseHooksBuilder {
    pub fn new() -> Self { ... }
    pub fn with_processor(mut self, p: Arc<PipelineProcessor>) -> Self { ... }
    pub fn build(self) -> Result<EnterpriseHooks, ConfigError> { ... }
}
```

**Risk:** Low - additive change
**Effort:** 2-3 hours

---

## ARCH-H003: Storage Layer God Object

### Problem
`Store` implements 200+ methods for all entity types.

### Solution: Trait Extraction (Phased)

Extract repository traits incrementally, starting with the most used ones.

**Phase 1:** Extract `ProviderRepository` trait
```rust
// crates/orthic-storage/src/traits/provider.rs
#[async_trait]
pub trait ProviderRepository: Send + Sync {
    async fn get_provider(&self, id: &str) -> Result<Provider, StorageError>;
    async fn get_providers_by_ids(&self, ids: &[String]) -> Result<Vec<Provider>, StorageError>;
}

impl ProviderRepository for Store { ... }
```

**Phase 2:** Extract `ApiKeyRepository`, `RouteRepository`
**Phase 3:** Extract remaining repositories

**Risk:** Medium - requires updating handler dependencies
**Effort:** 1-2 days per phase

---

## ARCH-H004: Handler-to-Infrastructure Coupling

### Problem
Handlers directly import `GatewayCache` and storage types.

### Solution: Inject Repository Traits

After ARCH-H003 traits exist, update handlers to accept traits instead of concrete types.

```rust
pub struct AuthHandler<R: ApiKeyRepository + RouteRepository> {
    repo: Arc<R>,
}
```

**Depends on:** ARCH-H003
**Risk:** Medium
**Effort:** 4-8 hours after ARCH-H003

---

## ARCH-H005: No Handler Mock Infrastructure

### Problem
23 handler types with complex dependencies, no mocks.

### Solution: Test Utilities Module

Create mock implementations after trait extraction.

```rust
// crates/orthic-gateway/src/testing/mod.rs
pub mod mocks {
    pub struct MockProviderRepository {
        providers: HashMap<String, Provider>,
    }

    impl ProviderRepository for MockProviderRepository { ... }
}
```

**Depends on:** ARCH-H003, ARCH-H004
**Risk:** Low
**Effort:** 4-8 hours after ARCH-H004

---

## Recommended Implementation Order

| Order | Issue | Dependencies | Risk | Effort |
|-------|-------|--------------|------|--------|
| 1 | ARCH-H001 | None | Low | 2-4h |
| 2 | ARCH-H002 | None | Low | 2-3h |
| 3 | ARCH-H003 Phase 1 | None | Medium | 1 day |
| 4 | ARCH-H004 | ARCH-H003 | Medium | 4-8h |
| 5 | ARCH-H005 | ARCH-H004 | Low | 4-8h |
| 6 | ARCH-H003 Phase 2-3 | Phase 1 | Medium | 2-3 days |

---

## Immediate Actions (This Session)

Given the scope and risk, we will:

1. **ARCH-H001:** Add documentation and optimize DashMap clone
2. **ARCH-H002:** Add builder pattern for EnterpriseHooks
3. **ARCH-H003-H005:** Create `.todo/pending/` files for future work

The remaining architecture issues are better suited for a dedicated refactoring sprint with proper testing.

---

_Last updated: 2026-01-19_
