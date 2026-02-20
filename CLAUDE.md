# Orthic - Claude Code Guidelines

## Project Overview

Orthic is an enterprise LLM gateway. Built in Rust for high performance and reliability.

## Tech Stack

- **Language:** Rust (2021 edition)
- **Async Runtime:** Tokio
- **HTTP:** Hyper, Axum
- **Database:** PostgreSQL (SQLx)
- **Cache:** Redis
- **Telemetry:** OpenTelemetry, Prometheus
- **Frontend:** React (TypeScript)

## Project Structure

```
crates/
├── orthic-gateway    # Enterprise gateway: auth, quota, billing, guardrails
├── orthic-providers  # LLM provider adapters (OpenAI, Anthropic, etc.)
├── orthic-common      # Shared types, error handling, LogId
├── orthic-console     # Admin console API
├── orthic-route-protocol  # Route configuration protocol
├── orthic-storage     # Database models and queries
├── orthic-telemetry   # Logging, metrics, tracing macros
└── orthic-user        # User management
apps/
├── orthic-dashboard   # React admin dashboard
└── demo-dashboard     # Demo dashboard
```

## Core Philosophy

1. **Data structures first.** Worry about data structures, not code.
2. **Eliminate special cases.** If using if/else for edge cases, redesign the data structure.
3. **3 levels max.** More than 3 indentation levels = fix your program.
4. **Solve real problems.** No imaginary threats or theoretical elegance.

## Code Standards

### Rust

- **Functions:** Do one thing. Keep it short.
- **Naming:** Sparse, Spartan. `buf` not `buffer_for_incoming_request_data`.
- **Comments:** Explain WHY, never WHAT.
- **Error Handling:** Use `Result<T, E>`, avoid `.unwrap()` in non-test code.
- **Async:** Use `async_trait` for async trait methods.

### Logging

Use `orthic_telemetry` macros (auto-inject source location):

```rust
use orthic_telemetry::{info_, debug_, warn_, error_, info_span_};

info_!(user_id = 123, "processing request");
warn_!(error = %e, "connection failed");

let span = info_span_!("request", logid = %logid);
async { ... }.instrument(span).await;
```

### Pipeline Handlers

Handlers implement `Handler<PipelineContext>` trait:

```rust
#[async_trait]
impl Handler<PipelineContext> for MyHandler {
    fn name(&self) -> &'static str { "my_handler" }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        // Access auth context
        let auth = ctx.auth().ok_or_else(|| OrthicError::internal("no auth"))?;

        // Store data for downstream handlers
        ctx.insert("my_key", my_value);

        Ok(())
    }
}
```

## Common Commands

```bash
# Build
cargo build
cargo build --release

# Test
cargo test --workspace
cargo test -p orthic-gateway

# Check
cargo check --workspace
cargo clippy --workspace

# Run gateway
cargo run -p orthic-gateway

# Benchmarks
cargo bench -p orthic-gateway
```

## Commit Convention

```
<type>(<scope>): <subject>
```

- **Types:** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`
- **Scopes:** `gateway`, `console`, `user`, `storage`, `common`, `telemetry`
- **Rules:** imperative mood, no period, under 50 chars

Examples:
```
feat(gateway): add streaming SSE support
fix(user): handle session timeout correctly
refactor(common): eliminate special case for empty context
```

## Key Files

| File | Purpose |
|------|---------|
| `crates/orthic-gateway/src/hooks.rs` | Request lifecycle hooks |
| `crates/orthic-gateway/src/pipeline/pipeline_processor.rs` | DAG pipeline orchestration |
| `crates/orthic-gateway/src/pipeline/handlers/*.rs` | Individual pipeline handlers |
| `crates/orthic-route-protocol/src/lib.rs` | Route configuration types |
| `crates/orthic-gateway/src/core/server/service.rs` | HTTP request handling |

## Forbidden

- `// TODO: fix later` without linked issue
- Commented-out code
- Magic numbers without const
- `.unwrap()` in non-test code without justification
- Breaking changes without migration path
- Nested ternary operators (use if/else or match)

## Before Writing Code

1. Is this a real problem or am I inventing work?
2. Is there a simpler way?
3. What will this break?
4. Can this be done with half the code?

---

## Architecture Deep Dive

### Layer Architecture

```
Layer 1: Gateway (core proxy + pipeline merged)
├── orthic-gateway    # HTTP proxy, pipeline, auth, quota, billing, guardrails
└── orthic-providers  # LLM adapters (OpenAI, Anthropic, etc.)

Layer 2: Infrastructure
├── orthic-storage     # PostgreSQL + Redis caching
└── orthic-telemetry   # Observability

Layer 3: Management
├── orthic-console     # Admin API
├── orthic-user        # User/Auth management
├── orthic-common      # Shared types/errors
└── orthic-route-protocol  # Config types
```

### Error Code System

Unified `OrthicError` with 7-digit codes (MMM_EEEE):

```
100-199: Gateway
  100_xxxx: General/validation (1000001 INVALID_PARAM, 1000002 NOT_FOUND)
  101_xxxx: Auth (1010001 UNAUTHORIZED, 1010003 KEY_EXPIRED)
  102_xxxx: Compliance (1020001 CONTENT_BLOCKED)
  103_xxxx: Billing/Quota (1030001 RATE_LIMITED, 1030002 QUOTA_EXCEEDED)

400-499: User Management
  401_xxxx: User (4010001 USER_NOT_FOUND)
  402_xxxx: Auth (4020001 AUTH_INVALID_CREDENTIALS)

888_xxxx: Infrastructure (8880001 INTERNAL, 8880002 DATABASE, 8880003 CACHE)
900_xxxx: Reserved
```

All errors auto-map to HTTP status codes.

### PipelineContext Pattern

Uses interior mutability for concurrent-safe handler execution:

```rust
pub struct PipelineContext {
    api_key: OnceLock<String>,           // write-once
    input_tokens: AtomicI32,              // concurrent updates
    provider_cost: AtomicI64,             // concurrent updates
    extensions: DashMap<&'static str, Arc<dyn Any>>, // custom data
}
```

- **OnceLock**: Write-once fields (auth, request, route_id)
- **Atomic\***: Counters (tokens, costs)
- **DashMap**: Arbitrary typed extensions

Handlers receive `&PipelineContext` and use atomic operations.

### Handler Trait

```rust
#[async_trait]
pub trait Handler<Ctx>: Send + Sync {
    fn name(&self) -> &'static str;
    async fn handle(&self, ctx: &Ctx) -> Result<(), OrthicError>;
    async fn on_success(&self, ctx: &Ctx) {}      // cleanup on success
    async fn on_error(&self, ctx: &Ctx, error: &OrthicError) {} // cleanup on error
    fn required(&self) -> bool { true }           // fail step if error
}
```

Key handlers:
- `AuthHandler` - API key verification + route resolution
- `SignatureHandler` - HMAC-SHA256 verification
- `QuotaHandler` - RPM/TPM/TPD checking
- `TokenizerHandler` - Token counting
- `BillingHandler` - Credit deduction
- `InputGuardrailHandler` / `OutputGuardrailHandler` - Content security

### Pipeline Phases

```
Pipeline
  ├── Phase (sequential | parallel)
  │     ├── Step (logical group)
  │     │     └── Handler (processing unit)
```

Execution order:
1. `pre_request_auth` - Authentication (sequential)
2. `pre_request_provider_key` - Multi-key rotation
3. `pre_request_security` - Signature, injection, guardrails (parallel)
4. `pre_request_token_limit` - Max token validation
5. `pre_request_quota_check` - RPM quota enforcement
6. `pre_request_billing` - Credit checking
7. `pre_forward_audit` - Request logging
8. `post_response_*` - Response processing

### Caching Architecture

Two-level cache with immediate invalidation:

```
GatewayCache
  ├── Moka L1 (in-memory, TTL 300s)
  │     ├── Provider cache
  │     ├── ApiKey cache (hashed lookup)
  │     └── Route cache
  └── Redis L2 + Pub/Sub invalidation
```

When console updates config → Redis Pub/Sub → all gateways invalidate L1 cache.

### Database Patterns

**Entity + Changeset** pattern:

```rust
// Entity (immutable after fetch)
#[derive(FromRow)]
pub struct Route { id, name, enabled, ... }

// Changeset (builder for create/update)
#[derive(Default)]
pub struct RouteChangeset {
    name: Option<String>,
    enabled: Option<bool>,
}

impl RouteChangeset {
    pub fn new() -> Self { Self::default() }
    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }
}
```

Key entities:
- `Provider` - LLM source (OpenAI, Anthropic, etc.)
- `Route` - API entry point (rate limiting bucket)
- `RouteConfig` - Versioned config (tags: latest, dev, canary)
- `ApiKey` - Authentication credential
- `ProviderKey` - Multi-key rotation
- `ChatLog` - Audit trail

### Route vs RouteConfig

- **Route** = metadata container (name, enabled flag)
- **RouteConfig** = versioned configuration (routing, quotas, guardrails)

Benefits:
- Tag-based versioning: `route "finance-bot"` → configs `latest`, `dev`, `canary`
- Zero-downtime rollouts
- Easy rollback via tag switch

### Authentication Flow

1. Extract API key: `Authorization: Bearer sk-air-...`
2. Hash key for lookup: `hash_key(api_key)`
3. Cached lookup: `get_api_key_by_hash(hash)`
4. Validate expiration + enabled status
5. Parse model field: `"finance-bot"` or `"finance-bot:dev"`
6. Resolve route config + provider
7. Store in `RouteAuthContext`

### Quota Management

Fixed-window counters in Redis:

```
RPM (Requests Per Minute)   - pre-request
TPM (Tokens Per Minute)     - post-response
TPD (Tokens Per Day)        - post-response
RPD (Requests Per Day)      - post-response
```

### Encryption

AES-256-GCM for Provider API keys:

```
Master Key (env or KMS)
  └── DEK strategy: Platform | Instance | Organization
      └── Encrypts: provider.api_key_encrypted + nonce
```

### Multi-Tenancy

```
Organization → Workspace → Project
```

- All tables have `workspace_id` + `organization_id`
- Encryption scoped to organization
- Supports SaaS (multi-org) and self-hosted (single-org)

---

## Extended Key Files

| File | Purpose |
|------|---------|
| `orthic-gateway/src/main.rs` | Entry point, config loading |
| `orthic-gateway/src/config.rs` | Config structure (Figment YAML) |
| `orthic-gateway/src/gateway.rs` | GatewayService wraps ProxyService |
| `orthic-gateway/src/hooks/mod.rs` | EnterpriseHooks implementation |
| `orthic-gateway/src/pipeline/dag/context.rs` | PipelineContext |
| `orthic-gateway/src/auth/apikey.rs` | API key auth logic |
| `orthic-gateway/src/quota/mod.rs` | Quota checking |
| `orthic-gateway/src/filter/*.rs` | Content filtering (PII, injection) |
| `orthic-storage/src/store.rs` | Store operations (SQLX) |
| `orthic-storage/src/cached.rs` | GatewayCache (Moka + Redis) |
| `orthic-storage/src/encryption/service.rs` | Encryption service |
| `orthic-storage/src/models/` | Database entities & changesets |
| `orthic-common/src/orthic_error.rs` | Error codes & OrthicError |
| `orthic-common/src/pricing.rs` | Token cost calculation |
| `orthic-gateway/src/pipeline/handler.rs` | Handler trait |
| `orthic-telemetry/src/macros.rs` | Logging/span macros |

---

## Configuration

Precedence (highest to lowest):
1. Environment variables: `ORTHIC__SERVER__PORT=8080`
2. Config file: `--config config.yaml` or `ORTHIC_CONFIG`
3. Embedded defaults

Uses Figment with YAML format.

---

## Testing

```bash
# Unit tests
cargo test --workspace

# Integration tests (require DATABASE_URL)
DATABASE_URL=postgres://... cargo test --workspace

# Single crate
cargo test -p orthic-gateway
```

Integration tests use `#[ignore = "requires database"]` attribute.

---

## Type Safety Infrastructure

### Rust → OpenAPI → TypeScript Pipeline

The codebase uses a type-first approach where Rust types are the single source of truth:

```
Rust DTOs (with #[derive(utoipa::ToSchema)])
    ↓ openapi-export binary
OpenAPI 3.1 JSON (apps/orthic-dashboard/openapi-console.json)
    ↓ openapi-typescript
TypeScript types (apps/orthic-dashboard/src/api/types/console.ts)
```

**Commands:**
```bash
# Generate OpenAPI spec from Rust (no server needed)
cargo run --bin openapi-export --features openapi -p orthic-console -- -o apps/orthic-dashboard/openapi-console.json

# Generate TypeScript types
cd apps/orthic-dashboard && pnpm run generate:types

# Full pipeline
cd apps/orthic-dashboard && pnpm run generate-api
```

**Rules:**
- Never hand-write frontend TypeScript types that correspond to backend DTOs
- After changing any DTO in `crates/orthic-console/src/dto/`, run `generate-api`
- CI validates contract: backend DTO changes → OpenAPI changes → TS changes → compile check

### Workspace Extractors

Use typed extractors instead of manual workspace_id extraction in handlers:

```rust
// GOOD: Compile-time enforced workspace context
use crate::middleware::{StrictWorkspaceId, FallbackWorkspaceId};

async fn list_items(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,  // Fails if no workspace
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<Json<Vec<Item>>> { ... }

async fn create_item(
    FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,  // Falls back to org_id/user_id
    State(state): State<Arc<AppState>>,
) -> ConsoleResult<Json<Item>> { ... }
```

**When to use which:**
- `StrictWorkspaceId`: For read/update/delete operations that require workspace context
- `FallbackWorkspaceId`: For create operations where new users may not have workspace yet

**Exceptions (no workspace extractor needed):**
- `api/metrics.rs` - Cross-workspace metrics by design
- `api/billing.rs` - Per-user billing operations
- `api/pii_rule.rs` - Global platform-level rules

---

## Security Highlights

- **API key hashing**: Keys never stored in plain text
- **Signature verification**: HMAC-SHA256 with replay prevention (nonce cache)
- **Content filtering**: PII regex + injection detection + moderation APIs
- **Audit logging**: All requests logged to ChatLog
- **Encryption at rest**: Provider keys with AES-256-GCM
