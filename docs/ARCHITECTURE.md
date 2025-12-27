# Orthic Architecture

## Overview

Orthic is an enterprise AI infrastructure platform consisting of three products:

```
┌─────────────────────────────────────────────────────────────────┐
│                        Orthic Platform                          │
├─────────────────┬─────────────────────┬─────────────────────────┤
│    Airlock      │       Nexus         │        Helix            │
│   LLM Gateway   │     Agent OS        │    Agent Framework      │
│                 │                     │                         │
│  • Routing      │  • Workflows        │  • Agent Definition     │
│  • Caching      │  • Orchestration    │  • Memory Systems       │
│  • Security     │  • Integrations     │  • Tool Ecosystem       │
│  • Observability│  • Multi-tenant     │  • Multi-agent          │
└─────────────────┴─────────────────────┴─────────────────────────┘
         ▲                  ▲                      ▲
         │                  │                      │
         └──────────────────┴──────────────────────┘
                            │
              ┌─────────────┴─────────────┐
              │     Shared Foundation     │
              │  orthic-common            │
              │  orthic-config            │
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
    │ orthic-config   │ │orthic-telem │ │                 │
    └────────┬────────┘ └──────┬──────┘ │                 │
             │                 │        │                 │
             └────────┬────────┘        │                 │
                      │                 │                 │
        ┌─────────────┼─────────────────┤                 │
        ▼             ▼                 ▼                 │
  ┌───────────┐ ┌───────────┐    ┌───────────┐           │
  │ airlock-  │ │ airlock-  │    │  nexus-   │           │
  │ providers │ │   core    │    │   core    │           │
  └─────┬─────┘ └─────┬─────┘    └─────┬─────┘           │
        │             │                │                 │
        └──────┬──────┘                │                 │
               ▼                       ▼                 │
        ┌───────────┐           ┌───────────┐           │
        │ airlock-  │           │  nexus-   │           │
        │  gateway  │           │ adapters  │           │
        └───────────┘           └─────┬─────┘           │
                                      │                 │
                                      ▼                 │
                                ┌───────────┐           │
                                │  nexus-   │           │
                                │ platform  │           │
                                └───────────┘           │
                                                        │
                              ┌─────────────────────────┘
                              ▼
                        ┌───────────┐
                        │  helix-   │
                        │   core    │
                        └─────┬─────┘
                              │
                    ┌─────────┴─────────┐
                    ▼                   ▼
              ┌───────────┐       ┌───────────┐
              │  helix-   │       │  helix-   │
              │   tools   │       │  python   │
              └───────────┘       └───────────┘
```

## Airlock Architecture

### Request Flow

```
Client Request
      │
      ▼
┌─────────────────────────────────────────────────────────┐
│                    HTTP Server (Hyper)                  │
│                   airlock-core/server                   │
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

### Provider Modes

| Mode | Use Case | Protocol |
|------|----------|----------|
| **Native** | Direct integration with provider SDK | Provider-specific |
| **Compatible** | OpenAI-compatible APIs | OpenAI format |
| **Proxy** | Raw forwarding or custom transform | Passthrough |

### Key Components

- **ProxyService** (`server/service.rs`): Main request handler
- **Pipeline** (`proxy/pipeline.rs`): Composable processing stages
- **Router** (`routing/router.rs`): Model → Provider mapping
- **LoadBalancer** (`routing/balancer.rs`): Round-robin, weighted
- **ProviderRegistry** (`providers/registry.rs`): Provider management

## Nexus Architecture

### Workflow Engine

```
┌─────────────────────────────────────────────────────────┐
│                    Workflow Definition                   │
│                                                         │
│  ┌─────┐    ┌─────┐    ┌─────┐    ┌─────┐    ┌─────┐  │
│  │Start│───▶│ LLM │───▶│Tool │───▶│Cond │───▶│ End │  │
│  └─────┘    └─────┘    └─────┘    └──┬──┘    └─────┘  │
│                                      │                 │
│                                      ▼                 │
│                                 ┌─────────┐            │
│                                 │Approval │            │
│                                 └─────────┘            │
└─────────────────────────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────┐
│                    Execution Engine                      │
│                                                         │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐ │
│  │  Scheduler  │───▶│   Worker    │───▶│   Runtime   │ │
│  │   (Queue)   │    │   (Pool)    │    │  (Execute)  │ │
│  └─────────────┘    └─────────────┘    └─────────────┘ │
└─────────────────────────────────────────────────────────┘
```

### Node Types

| Type | Description |
|------|-------------|
| Start/End | Flow control |
| LLM | Call language model |
| Tool | Execute external tool |
| Condition | Branch based on expression |
| Loop | Iterate over data |
| Parallel | Concurrent execution |
| Approval | Human-in-the-loop |

### Platform Features

- **Multi-tenant** (`nexus-platform/tenant`): Workspace isolation
- **Marketplace** (`nexus-platform/marketplace`): Share workflows
- **Versioning** (`nexus-platform/versioning`): Canary deployments
- **Billing** (`nexus-platform/billing`): Cost tracking

## FE 
```
Framework:
- Next.js (App Router)

UI:
- shadcn/ui
- Tailwind CSS
- React Flow

State & Data:
- TanStack Query
- Zustand
- Axios

Forms & Schema:
- React Hook Form
- Zod

Visualization:
- Recharts / ECharts
- TanStack Table

Workflow:
- react-flow

Auth & Permission:
- better-auth

Engineering:
- Biome
- Playwright
- MSW

```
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

### Workflow Execution

```
1. API receives workflow run request
2. Scheduler enqueues task
3. Worker picks up task
4. Runtime loads workflow definition
5. Engine executes nodes in topological order
6. Each node:
   - Receives inputs from previous nodes
   - Executes (LLM call, tool, etc.)
   - Outputs to next nodes
7. Approval nodes pause for human input
8. Results stored, webhook triggered
```

## Configuration

### Layered Config (figment)

```
┌─────────────────┐
│   Environment   │  AIRLOCK__SERVER__PORT=9090
├─────────────────┤
│  config/*.toml  │  [server] port = 8080
├─────────────────┤
│    Defaults     │  Built-in defaults
└─────────────────┘
        ▼
   Final Config
```

### Example

```toml
# config/airlock.toml
[server]
host = "0.0.0.0"
port = 8080

[providers.openai]
base_url = "https://api.openai.com/v1"
api_key = "${OPENAI_API_KEY}"
timeout_ms = 30000

[ratelimit]
requests_per_second = 100
burst = 200

[filter]
pii_enabled = true
injection_detection = true
```

## Error Handling

### Error Types

```rust
pub enum Error {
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
    "type": "rate_limited",
    "message": "Too many requests",
    "retry_after": 1000
  }
}
```

## Observability

### Tracing

```rust
tracing::info!(
    request_id = %ctx.request_id,
    model = %req.model,
    provider = %provider.name(),
    latency_ms = %elapsed.as_millis(),
    "request completed"
);
```

### Metrics

- `airlock_requests_total` - Counter by status, provider
- `airlock_latency_seconds` - Histogram by provider
- `airlock_tokens_total` - Counter by direction (in/out)
- `nexus_workflow_runs_total` - Counter by status
- `nexus_node_executions_total` - Counter by type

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
