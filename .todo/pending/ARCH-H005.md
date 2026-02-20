# ARCH-H005: No Handler Mock Infrastructure

**Priority:** P3
**Category:** Architecture
**Status:** Pending
**Created:** 2026-01-19
**Depends On:** ARCH-H003, ARCH-H004

---

## Summary

23 handler types with complex dependencies have no mock implementations or test utilities, making isolated unit testing impossible.

## Current State

- Handlers can only be tested with full integration setup (PostgreSQL + Redis)
- No mock implementations for repository traits
- No test utilities for creating handler instances
- Tests are slow and flaky due to external dependencies

## Proposed Solution

### 1. Mock Repository Implementations

```rust
// crates/orthic-gateway/src/testing/mocks.rs

use std::collections::HashMap;
use orthic_storage::traits::{ProviderRepository, ApiKeyRepository, RouteRepository};

pub struct MockProviderRepository {
    providers: HashMap<String, Provider>,
}

impl MockProviderRepository {
    pub fn new() -> Self {
        Self { providers: HashMap::new() }
    }

    pub fn with_provider(mut self, provider: Provider) -> Self {
        self.providers.insert(provider.id.clone(), provider);
        self
    }
}

#[async_trait]
impl ProviderRepository for MockProviderRepository {
    async fn get_provider(&self, id: &str) -> Result<Provider, StorageError> {
        self.providers.get(id)
            .cloned()
            .ok_or_else(|| StorageError::NotFound(format!("provider: {}", id)))
    }

    async fn get_providers_by_ids(&self, ids: &[String]) -> Result<Vec<Provider>, StorageError> {
        Ok(ids.iter()
            .filter_map(|id| self.providers.get(id).cloned())
            .collect())
    }
}
```

### 2. Test Fixtures

```rust
// crates/orthic-gateway/src/testing/fixtures.rs

pub fn test_provider() -> Provider {
    Provider {
        id: "prov_test".to_string(),
        name: "Test Provider".to_string(),
        provider_type: "openai".to_string(),
        // ...
    }
}

pub fn test_api_key() -> ApiKey {
    ApiKey {
        id: "key_test".to_string(),
        key_hash: "hash123".to_string(),
        // ...
    }
}
```

### 3. Handler Test Utilities

```rust
// crates/orthic-gateway/src/testing/handlers.rs

pub struct TestAuthHandler {
    inner: AuthHandler<MockCombinedRepository>,
}

impl TestAuthHandler {
    pub fn new() -> Self {
        Self {
            inner: AuthHandler::new(Arc::new(MockCombinedRepository::default())),
        }
    }

    pub fn with_api_key(mut self, key: ApiKey) -> Self {
        // ...
    }
}
```

## Implementation Checklist

- [ ] Wait for ARCH-H003 and ARCH-H004
- [ ] Create `crates/orthic-gateway/src/testing/` module
- [ ] Implement `MockProviderRepository`
- [ ] Implement `MockApiKeyRepository`
- [ ] Implement `MockRouteRepository`
- [ ] Create combined mock repository struct
- [ ] Add test fixtures for common entities
- [ ] Add handler test utilities
- [ ] Write example unit tests for `AuthHandler`
- [ ] Document testing patterns in README

## Acceptance Criteria

- [ ] Mock implementations for all repository traits
- [ ] Test fixtures for common entities
- [ ] At least 3 handler unit tests demonstrating the pattern
- [ ] Testing documentation
- [ ] CI pipeline uses mocks for unit tests

---

_Last updated: 2026-01-19_
