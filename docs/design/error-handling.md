# Orthic Error Handling

## Overview

Orthic uses a unified, two-layer error architecture:

```
┌─────────────────────────────────────────────────────────────┐
│                    Unified Layer                            │
│  OrthicError - Single error type for all business logic    │
└─────────────────────────────────────────────────────────────┘
                              ▲
                              │ wraps
┌─────────────────────────────────────────────────────────────┐
│                    Bottom Layer                             │
│  StorageError │ ProviderError │ ConfigError │ PipelineError│
│  (sqlx, redis) (http clients)  (config libs)  (DAG errors) │
└─────────────────────────────────────────────────────────────┘
```

## Error Code Format

Error codes follow the `MMM_EEEE` format (7 digits):

| Segment | Digits | Description |
|---------|--------|-------------|
| `MMM`   | 3      | Module identifier |
| `EEEE`  | 4      | Error code within module |

### Module Allocation

| Range | Module | Description |
|-------|--------|-------------|
| `100-199` | Gateway | LLM Gateway |
| `400-499` | User | Authentication & Identity |
| `888` | System | Infrastructure errors (shared) |
| `900-999` | Common | Common components |

### Orthic Gateway Sub-modules (100-199)

| Range | Sub-module | Examples |
|-------|------------|----------|
| `100_xxxx` | General/Validation | `INVALID_PARAM`, `NOT_FOUND` |
| `101_xxxx` | Authentication | `UNAUTHORIZED`, `FORBIDDEN`, `KEY_EXPIRED` |
| `102_xxxx` | Compliance/Filter | `CONTENT_BLOCKED`, `POLICY_VIOLATION` |
| `103_xxxx` | Billing/Quota | `RATE_LIMITED`, `QUOTA_EXCEEDED`, `INSUFFICIENT_CREDITS` |

### System Errors (888_xxxx)

| Code | Name | HTTP Status | Description |
|------|------|-------------|-------------|
| `8880001` | `INTERNAL` | 500 | Internal server error |
| `8880002` | `DATABASE` | 500 | Database error |
| `8880003` | `CACHE` | 503 | Redis/cache error |
| `8880004` | `PROVIDER_ERROR` | 502 | Upstream provider error |
| `8880005` | `PROVIDER_TIMEOUT` | 504 | Provider timeout |
| `8880006` | `PROVIDER_RATE_LIMITED` | 429 | Provider rate limited |
| `8880007` | `PROVIDER_UNAVAILABLE` | 503 | Provider unavailable |
| `8880008` | `NETWORK` | 502 | Network error |
| `8880009` | `SERIALIZATION` | 500 | JSON/serialization error |
| `8880010` | `CONFIG` | 500 | Configuration error |
| `8880011` | `PIPELINE` | 500 | Pipeline execution error |
| `8880012` | `POOL` | 503 | Connection pool error |

## Core Types

### ErrorCode

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorCode(pub i32, pub StatusCode);

impl ErrorCode {
    pub fn code(&self) -> i32 { self.0 }
    pub fn status(&self) -> StatusCode { self.1 }
}
```

### OrthicError

```rust
pub struct OrthicError {
    pub code: ErrorCode,
    pub message: String,
    source: Option<Box<dyn StdError + Send + Sync + 'static>>,
}
```

## Usage

### Creating Errors

```rust
use orthic_common::{ErrorCode, OrthicError};

// Using constructor
let err = OrthicError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");

// Using convenience methods
let err = OrthicError::unauthorized("Invalid API key");
let err = OrthicError::rate_limited("Quota exceeded");
let err = OrthicError::internal("Unexpected error");

// With source error (for debugging)
let err = OrthicError::database("Query failed")
    .with_source(sqlx_error);
```

### HTTP Response

```rust
// Get HTTP status
let status: StatusCode = err.status();  // e.g., 401

// Get JSON response body
let json: String = err.to_json();
// {"error":{"code":1010001,"message":"Invalid API key"}}
```

### Handler Implementation

```rust
use orthic_common::OrthicError;

#[async_trait]
impl Handler<PipelineContext> for MyHandler {
    fn name(&self) -> &'static str { "my_handler" }

    async fn handle(&self, ctx: &mut PipelineContext) -> Result<(), OrthicError> {
        if !valid {
            return Err(OrthicError::unauthorized("Invalid token"));
        }
        Ok(())
    }
}
```

## Adding New Error Codes

### Step 1: Choose Module and Sub-module

Determine which module and sub-module your error belongs to:

- Orthic Gateway errors → `100-103_xxxx`
- System/infra errors → `888_xxxx`

### Step 2: Find Next Available Code

Check existing codes in `orthic-common/src/biz_error.rs`:

```rust
// Orthic Gateway 101_xxxx: Authentication errors
impl ErrorCode {
    pub const UNAUTHORIZED: ErrorCode = ErrorCode(1010001, StatusCode::UNAUTHORIZED);
    pub const FORBIDDEN: ErrorCode = ErrorCode(1010002, StatusCode::FORBIDDEN);
    // ... existing codes

    // Add new code with next available number
    pub const SESSION_EXPIRED: ErrorCode = ErrorCode(1010007, StatusCode::UNAUTHORIZED);
}
```

### Step 3: Add Convenience Constructor (Optional)

If the error is commonly used, add a convenience constructor:

```rust
impl OrthicError {
    pub fn session_expired(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::SESSION_EXPIRED, message)
    }
}
```

### Step 4: Add Tests

```rust
#[test]
fn test_new_error_code() {
    let err = OrthicError::new(ErrorCode::SESSION_EXPIRED, "Session timed out");
    assert_eq!(err.error_code(), 1010007);
    assert_eq!(err.status(), StatusCode::UNAUTHORIZED);
}
```

## Bottom Layer Errors

Bottom layer errors wrap external library errors. They should NOT be used directly in business logic - convert them to `OrthicError` at the boundary.

### StorageError (orthic-storage)

Wraps sqlx and Redis errors:

```rust
pub enum StorageError {
    Pool(String),
    Query(String),
    NotFound,
    Redis(String),
}

// Convert to OrthicError at boundary
impl From<StorageError> for OrthicError {
    fn from(e: StorageError) -> Self {
        match e {
            StorageError::NotFound => OrthicError::not_found("Resource not found"),
            StorageError::Pool(msg) => OrthicError::new(ErrorCode::POOL, msg),
            StorageError::Query(msg) => OrthicError::database(msg),
            StorageError::Redis(msg) => OrthicError::cache(msg),
        }
    }
}
```

### ProviderError (orthic-providers)

Wraps HTTP client errors for LLM providers:

```rust
pub enum ProviderError {
    Auth(String),
    RateLimited,
    Timeout,
    Unavailable(String),
    Request(String),
}
```

### PipelineError (orthic-pipeline)

Aggregates errors from DAG pipeline execution:

```rust
pub enum PipelineError {
    Step(OrthicError),           // Single step failure
    Phase(Vec<OrthicError>),     // Multiple parallel failures
}

impl PipelineError {
    pub fn first_error(&self) -> &OrthicError { ... }
}
```

### ProxyError (orthic-core)

Request lifecycle errors:

```rust
pub enum ProxyError {
    Hook(OrthicError),       // Hook returned error
    Provider(String),        // Provider error
    Internal(String),        // Internal error
}
```

## Type Aliases

For backward compatibility:

```rust
// In orthic-core/src/hooks/mod.rs
pub type HookError = OrthicError;

// In orthic-common/src/lib.rs
pub type Result<T> = std::result::Result<T, OrthicError>;
```

## Best Practices

1. **Use OrthicError for all business logic** - Don't expose bottom layer errors to callers
2. **Convert at boundaries** - Convert external errors to OrthicError at module boundaries
3. **Preserve source for debugging** - Use `.with_source()` when wrapping external errors
4. **Use convenience constructors** - Prefer `OrthicError::unauthorized()` over `OrthicError::new(ErrorCode::UNAUTHORIZED, ...)`
5. **Include context in messages** - "Invalid API key: sk-abc..." not just "Invalid API key"

## Complete Error Code Reference

### Orthic Gateway 100_xxxx: General

| Code | Name | HTTP | Description |
|------|------|------|-------------|
| 1000001 | `INVALID_PARAM` | 400 | Invalid parameter |
| 1000002 | `NOT_FOUND` | 404 | Resource not found |
| 1000003 | `INVALID_REQUEST` | 400 | Invalid request format |
| 1000004 | `DUPLICATE` | 409 | Duplicate resource |

### Orthic Gateway 101_xxxx: Auth

| Code | Name | HTTP | Description |
|------|------|------|-------------|
| 1010001 | `UNAUTHORIZED` | 401 | Invalid/missing API key |
| 1010002 | `FORBIDDEN` | 403 | Permission denied |
| 1010003 | `KEY_EXPIRED` | 401 | API key expired |
| 1010004 | `ENDPOINT_NOT_FOUND` | 404 | Endpoint not found |
| 1010005 | `PROVIDER_NOT_FOUND` | 404 | Provider not configured |
| 1010006 | `MODEL_NOT_SUPPORTED` | 400 | Model not supported |

### Orthic Gateway 102_xxxx: Compliance

| Code | Name | HTTP | Description |
|------|------|------|-------------|
| 1020001 | `CONTENT_BLOCKED` | 403 | Content filter blocked |
| 1020002 | `POLICY_VIOLATION` | 403 | Policy violation |
| 1020003 | `SENSITIVE_CONTENT` | 403 | Sensitive content |

### Orthic Gateway 103_xxxx: Billing

| Code | Name | HTTP | Description |
|------|------|------|-------------|
| 1030001 | `RATE_LIMITED` | 429 | RPM/RPD exceeded |
| 1030002 | `QUOTA_EXCEEDED` | 429 | TPM/TPD exceeded |
| 1030003 | `INSUFFICIENT_CREDITS` | 402 | No credits |
| 1030004 | `BUDGET_EXCEEDED` | 402 | Budget exceeded |
