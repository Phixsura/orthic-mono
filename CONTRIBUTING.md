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

## Pull Request Checklist

- [ ] Solves a real, documented problem
- [ ] No increase in cyclomatic complexity without justification
- [ ] No special case handling (redesign if needed)
- [ ] All tests pass
- [ ] Benchmarks show no regression (for hot paths)
- [ ] Commit history is clean and logical

## Logging Guidelines

We use `tracing` for structured logging. Every log must be traceable and locatable.

### Trace ID

Every incoming request gets a unique `trace_id` that propagates through the entire call chain. Set it once at the request entry point, and it automatically propagates via `tracing::Span`:

```rust
// At request entry point (e.g., middleware or handler)
let trace_id = Uuid::new_v4().to_string();
let span = tracing::info_span!("request", trace_id = %trace_id);
async move {
    // All logs within this async block automatically inherit trace_id
    process_request(req).await
}.instrument(span).await
```

**Return trace_id in response header** for client-side debugging:

```rust
response.headers_mut().insert(
    "X-Trace-Id",
    HeaderValue::from_str(&trace_id).unwrap(),
);
```

### Location Identifier

Use `#[tracing::instrument]` for automatic function name injection:

```rust
#[tracing::instrument(skip(self, req), fields(where_ = "ProxyService::chat"))]
async fn chat(&self, req: Request) -> Response {
    // trace_id is inherited from parent span
    // where_ is automatically included in all logs
    tracing::debug!(model = %chat_req.model, "processing request");
}
```

For manual logging, declare location as a const:

```rust
const WHERE: &str = "StructName::function_name";

tracing::warn!(where_ = WHERE, error = %e, "failed to connect");
```

### Log Format

Always include `where_` in structured fields. `trace_id` propagates automatically from the request span:

```rust
// Good - where_ explicit, trace_id inherited from span
tracing::warn!(where_ = WHERE, error = %e, "failed to connect");

// Good - using #[instrument] macro
#[tracing::instrument(fields(where_ = "Handler::process"))]
async fn process(&self) { ... }

// Bad - missing location
tracing::warn!("failed to connect: {}", e);
```

### Log Levels

| Level | Use Case |
|-------|----------|
| `error!` | Unrecoverable failures, requires attention |
| `warn!` | Recoverable failures, retries, degraded service |
| `info!` | Important state changes, startup/shutdown |
| `debug!` | Request details, internal state for debugging |
| `trace!` | Very verbose, hot path details |

### Complete Example

```rust
use tracing::Instrument;

impl ProxyService {
    /// Entry point - creates trace_id span
    pub async fn handle(&self, req: Request) -> Response {
        let trace_id = Uuid::new_v4().to_string();
        let span = tracing::info_span!("request", trace_id = %trace_id);

        let mut response = self.chat(req)
            .instrument(span)
            .await;

        // Return trace_id to client for debugging
        response.headers_mut().insert(
            "X-Trace-Id",
            HeaderValue::from_str(&trace_id).unwrap(),
        );
        response
    }

    #[tracing::instrument(skip(self, req), fields(where_ = "ProxyService::chat"))]
    async fn chat(&self, req: Request) -> Response {
        let body = match req.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                // trace_id and where_ automatically included
                tracing::warn!(error = %e, "failed to read request body");
                return error_response();
            }
        };

        tracing::debug!(model = %chat_req.model, "processing chat request");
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