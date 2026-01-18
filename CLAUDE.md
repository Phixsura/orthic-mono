# Orthic - Claude Code Guidelines

## Project Overview

Orthic is an enterprise LLM gateway (Airlock) with workflow orchestration (Nexus/Helix). Built in Rust for high performance and reliability.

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
├── airlock-core       # Core proxy service, HTTP handling
├── airlock-gateway    # Enterprise gateway: auth, quota, billing, guardrails
├── airlock-providers  # LLM provider adapters (OpenAI, Anthropic, etc.)
├── orthic-common      # Shared types, error handling, LogId
├── orthic-console     # Admin console API
├── orthic-pipeline    # DAG-based pipeline framework
├── orthic-route-protocol  # Route configuration protocol
├── orthic-settings    # Configuration management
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
cargo test -p airlock-gateway

# Check
cargo check --workspace
cargo clippy --workspace

# Run gateway
cargo run -p airlock-gateway

# Benchmarks
cargo bench -p airlock-core
```

## Commit Convention

```
<type>(<scope>): <subject>
```

- **Types:** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`
- **Scopes:** `airlock`, `nexus`, `helix`, `common`, `config`, `telemetry`
- **Rules:** imperative mood, no period, under 50 chars

Examples:
```
feat(airlock): add streaming SSE support
fix(nexus): handle workflow timeout correctly
refactor(common): eliminate special case for empty context
```

## Key Files

| File | Purpose |
|------|---------|
| `crates/airlock-gateway/src/hooks.rs` | Request lifecycle hooks |
| `crates/airlock-gateway/src/pipeline/pipeline_processor.rs` | DAG pipeline orchestration |
| `crates/airlock-gateway/src/pipeline/handlers/*.rs` | Individual pipeline handlers |
| `crates/orthic-route-protocol/src/lib.rs` | Route configuration types |
| `crates/airlock-core/src/server/service.rs` | HTTP request handling |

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
