# Orthic Architecture

## Overview

Orthic is an enterprise LLM gateway providing high-performance proxy with security, observability, and multi-tenancy.

```
┌─────────────────────────────────────────────────────────────────┐
│                      Orthic Platform                            │
├─────────────────────────────────────────────────────────────────┤
│                         Orthic Gateway                                 │
│                       LLM Gateway                               │
│                                                                 │
│  • Routing          • Security         • Multi-tenancy          │
│  • Caching          • Observability    • Billing                │
└─────────────────────────────────────────────────────────────────┘
                              │
                ┌─────────────┴─────────────┐
                │     Shared Foundation     │
                │  orthic-common            │
                │  orthic-storage           │
                │  orthic-telemetry         │
                └───────────────────────────┘
```

## Crate Dependency Graph

```
                    ┌──────────────────┐
                    │  orthic-common   │
                    └────────┬─────────┘
                             │
              ┌──────────────┼──────────────┐
              ▼              ▼              ▼
    ┌─────────────────┐ ┌─────────────┐ ┌─────────────────┐
    │ orthic-storage  │ │orthic-telem │ │ orthic-pipeline │
    └────────┬────────┘ └──────┬──────┘ └────────┬────────┘
             │                 │                 │
             └────────┬────────┴─────────────────┘
                      │
        ┌─────────────┼─────────────────┐
        ▼             ▼                 ▼
  ┌───────────┐ ┌───────────┐    ┌───────────┐
  │ orthic-   │ │ orthic-   │    │  orthic-  │
  │ providers │ │   core    │    │   user    │
  └─────┬─────┘ └─────┬─────┘    └───────────┘
        │             │
        └──────┬──────┘
               ▼
        ┌───────────┐
        │ orthic-   │
        │  gateway  │
        └───────────┘
               │
               ▼
        ┌───────────┐
        │  orthic-  │
        │  console  │
        └───────────┘
```

## Request Flow

```
Client Request
      │
      ▼
┌─────────────────────────────────────────────────────────┐
│                    HTTP Server (Hyper)                  │
│                   orthic-core/server                   │
└──────────────────────────┬──────────────────────────────┘
                           │
      ┌────────────────────┼────────────────────┐
      ▼                    ▼                    ▼
┌───────────┐       ┌───────────┐        ┌───────────┐
│   Auth    │       │ RateLimit │        │   Quota   │
│  Stage    │──────▶│   Stage   │───────▶│   Stage   │
└───────────┘       └───────────┘        └───────────┘
      │                                        │
      │              Pipeline                  │
      └────────────────┬───────────────────────┘
                       ▼
              ┌─────────────────┐
              │  Content Filter │
              │  (PII, Inject)  │
              └────────┬────────┘
                       ▼
              ┌─────────────────┐
              │     Router      │
              │ (model → provider)
              └────────┬────────┘
                       ▼
              ┌─────────────────┐
              │  Load Balancer  │
              └────────┬────────┘
                       ▼
      ┌────────────────┼────────────────┐
      ▼                ▼                ▼
┌───────────┐   ┌───────────┐   ┌───────────┐
│  Native   │   │ Compatible│   │   Proxy   │
│  OpenAI   │   │  DeepSeek │   │ Passthru  │
│ Anthropic │   │  Zhipu... │   │ Transform │
└───────────┘   └───────────┘   └───────────┘
```

## Provider Modes

| Mode | Use Case | Protocol |
|------|----------|----------|
| **Native** | Direct integration with provider SDK | Provider-specific |
| **Compatible** | OpenAI-compatible APIs | OpenAI format |
| **Proxy** | Raw forwarding or custom transform | Passthrough |

## Key Components

- **ProxyService** (`server/service.rs`): Main request handler
- **Pipeline** (`pipeline/pipeline_processor.rs`): DAG-based processing stages
- **Router** (`routing/router.rs`): Model → Provider mapping
- **LoadBalancer** (`routing/balancer.rs`): Round-robin, weighted
- **ProviderRegistry** (`providers/registry.rs`): Provider management

## Data Flow

### Chat Completion Request

```
1. Client sends POST /v1/chat/completions
2. Auth middleware validates API key
3. Rate limiter checks request quota
4. Content filter scans for PII/injection
5. Router resolves model → provider
6. Load balancer selects endpoint
7. Provider adapter sends request
8. Response flows back through pipeline
9. Audit logger records the request
```

## Configuration

### Layered Config (figment)

```
┌─────────────────┐
│   Environment   │  ORTHIC__SERVER__PORT=9090
├─────────────────┤
│  config/*.yaml  │  server.port: 8080
├─────────────────┤
│    Defaults     │  Built-in defaults
└─────────────────┘
        ▼
   Final Config
```

### Example

```yaml
# config/orthic.yaml
server:
  host: "0.0.0.0"
  port: 8080

database:
  url: "postgres://user:pass@localhost/orthic"

redis:
  url: "redis://localhost:6379"

ratelimit:
  requests_per_second: 100
  burst: 200

filter:
  pii_enabled: true
  injection_detection: true
```

## Error Handling

### Error Types

```rust
pub enum OrthicError {
    Auth(String),      // 401
    RateLimited,       // 429
    Blocked(String),   // 403
    Provider(String),  // 502
    Timeout,           // 504
    Config(String),    // 500
    Internal(String),  // 500
}
```

### Error Response Format

```json
{
  "error": {
    "code": 1010001,
    "type": "unauthorized",
    "message": "Invalid API key"
  }
}
```

## Observability

### Tracing

```rust
use orthic_telemetry::info_;

info_!(
    request_id = %ctx.request_id,
    model = %req.model,
    provider = %provider.name(),
    latency_ms = %elapsed.as_millis(),
    "request completed"
);
```

### Metrics

- `orthic_gateway_requests_total` - Counter by status, provider
- `orthic_latency_seconds` - Histogram by provider
- `orthic_tokens_total` - Counter by direction (in/out)

### Audit Log

```json
{
  "timestamp": "2025-01-01T00:00:00Z",
  "event_type": "request",
  "request_id": "req_xxx",
  "tenant_id": "tenant_xxx",
  "model": "gpt-4",
  "provider": "openai",
  "latency_ms": 1234,
  "tokens_in": 100,
  "tokens_out": 50,
  "status_code": 200
}
```

## Security

### Authentication

1. **API Key** - Bearer token in Authorization header
2. **RBAC** - Role-based permissions per resource

### Content Security

1. **PII Detection** - Email, phone, ID card patterns
2. **Injection Detection** - Prompt injection patterns
3. **Sensitive Words** - Aho-Corasick multi-pattern matching

### Best Practices

- Rotate API keys regularly
- Use separate keys per environment
- Enable audit logging in production
- Set appropriate rate limits
