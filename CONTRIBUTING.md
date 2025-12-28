# Orthic Development Guidelines

> [中文版](./docs/CONTRIBUTING.zh-CN.md)

## Core Philosophy

**Data structures first.** Bad programmers worry about code. Good programmers worry about data structures and their relationships.

**Eliminate special cases.** If you have an if/else for edge cases, your data structure is wrong. Redesign it until the special case becomes the normal case.

**3 levels max.** More than 3 indentation levels means you're already fucked. Fix your program.

**Solve real problems.** Not imaginary threats, not theoretical elegance. If no user will hit this issue, don't write code for it.

## Before Writing Code

1. Is this a real problem or am I inventing work?
2. Is there a simpler way?
3. What will this break?

## Code Standards

**Language:** All code, comments, commits, and documentation in English.

**Functions:** Do one thing. Do it well. Keep it short.

**Naming:** Sparse, Spartan. `buf` not `buffer_for_incoming_request_data`.

**Comments:** Explain WHY, never WHAT. If you need to explain what, your code is unclear.

## Commit Convention

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Types:** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `chore`

**Scopes:** `airlock`, `nexus`, `helix`, `common`, `config`, `telemetry`

**Rules:**

- Subject: imperative mood, no period, under 50 chars
- Body: wrap at 72 chars, explain what and why (not how)
- One logical change per commit

**Examples:**

```
feat(airlock): add streaming SSE support

perf(airlock): use SIMD for sensitive word matching

fix(nexus): handle workflow timeout correctly

refactor(common): eliminate special case for empty context
```

## Testing

See [Testing Guide](./docs/guides/testing.md) for complete documentation.

```bash
# Run all tests
cargo test

# Run specific crate tests
cargo test -p airlock-core

# Run benchmarks
cargo bench -p airlock-core

# Run load tests (requires k6)
k6 run tests/load/health.js
```

**Test Coverage:**

- Unit tests: inline in `src/` with `#[cfg(test)]`
- Integration tests: in `tests/` directory
- Benchmarks: in `benches/` directory using Criterion
- Load tests: in `tests/load/` using k6

## Pull Request Checklist

- [ ] Solves a real, documented problem
- [ ] No increase in cyclomatic complexity without justification
- [ ] No special case handling (redesign if needed)
- [ ] All tests pass
- [ ] Benchmarks show no regression (for hot paths)
- [ ] Commit history is clean and logical

## Logging Guidelines

We use `tracing` for structured logging with `orthic_telemetry` macros. Every log is automatically traceable and locatable.

### Logging Macros

Use `orthic_telemetry` macros instead of `tracing` directly. They auto-inject `where_` field with source location:

```rust
use orthic_telemetry::{info_, debug_, warn_, error_, info_span_};

// Logs automatically include where_="crates/my-crate/src/file.rs:10"
info_!(user_id = 123, "processing request");
warn_!(error = %e, "connection failed");
debug_!(model = %model, "chat request");
```

### Trace ID and LogId

Every request gets a unique `trace_id` (UUID) and `logid` that propagate through the call chain:

```rust
use orthic_telemetry::info_span_;
use orthic_common::LogId;
use tracing::Instrument;

let trace_id = Uuid::new_v4().to_string();
let logid = LogId::new();  // Format: yyyyMMddHHmmss + IP(12) + millis(3) + hex(3)
let span = info_span_!("request", trace_id = %trace_id, logid = %logid);

async {
    // All logs within this span inherit trace_id and logid
    info_!("processing");
}.instrument(span).await;
```

**Return in response headers** for client debugging:

```rust
response.headers_mut().insert("X-Trace-Id", HeaderValue::from_str(&trace_id)?);
response.headers_mut().insert("X-Log-Id", HeaderValue::from_str(logid.as_str())?);
```

### Log Levels

| Level | Macro | Use Case |
|-------|-------|----------|
| ERROR | `error_!` | Unrecoverable failures, requires attention |
| WARN | `warn_!` | Recoverable failures, retries, degraded service |
| INFO | `info_!` | Important state changes, startup/shutdown |
| DEBUG | `debug_!` | Request details, internal state for debugging |
| TRACE | `trace_!` | Very verbose, hot path details |

### Complete Example

```rust
use orthic_telemetry::{info_, debug_, warn_, info_span_};
use orthic_common::LogId;
use tracing::Instrument;

impl ProxyService {
    pub async fn handle(&self, req: Request) -> Response {
        let trace_id = Uuid::new_v4().to_string();
        let logid = LogId::new();
        let span = info_span_!("request", trace_id = %trace_id, logid = %logid);

        let mut response = self.chat(req)
            .instrument(span)
            .await;

        response.headers_mut().insert("X-Trace-Id", HeaderValue::from_str(&trace_id)?);
        response.headers_mut().insert("X-Log-Id", HeaderValue::from_str(logid.as_str())?);
        response
    }

    async fn chat(&self, req: Request) -> Response {
        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                // where_, trace_id, logid all included automatically
                warn_!(error = %e, "failed to read request body");
                return error_response();
            }
        };

        debug_!(model = %model, "processing chat request");
        // ...
    }
}

## Code Review Questions

1. What problem does this solve? (one sentence)
2. What's the data flow? Who owns what?
3. Can this be done with half the code?
4. What breaks if we merge this?

## Forbidden

- `// TODO: fix later` without linked issue
- Commented-out code
- Magic numbers without const
- Unwrap in non-test code without comment justifying panic
- Breaking changes without migration path