# Orthic Development Roadmap

## Phase 1: Foundation (MVP)

### Milestone 1.1: Airlock Core
**Goal:** Basic LLM proxy with routing

- [ ] HTTP server (Hyper) with `/v1/chat/completions`
- [ ] Provider trait and registry
- [ ] Native providers: OpenAI, Anthropic
- [ ] Compatible providers: DeepSeek, Zhipu, Moonshot, Qwen
- [ ] Basic routing (model → provider)
- [ ] Health check endpoint
- [ ] Configuration loading (figment)
- [ ] Structured logging (tracing)

**Deliverable:** Can proxy requests to multiple LLM providers

### Milestone 1.2: Enterprise Gateway
**Goal:** Security and observability

- [ ] API key authentication
- [ ] Rate limiting (sliding window)
- [ ] Quota management
- [ ] Sensitive word filtering (Aho-Corasick)
- [ ] PII detection
- [ ] Prompt injection detection
- [ ] Audit logging
- [ ] Metrics export (Prometheus)

**Deliverable:** Production-ready gateway with security controls

### Milestone 1.3: Advanced Routing
**Goal:** Intelligent traffic management

- [ ] Load balancing (round-robin, weighted)
- [ ] Failover and circuit breaker
- [ ] Retry with backoff
- [ ] Request/response caching (exact match)
- [ ] Streaming SSE support

**Deliverable:** High-availability proxy with caching

## Phase 2: Nexus Platform

### Milestone 2.1: Workflow Engine
**Goal:** Basic workflow execution

- [ ] Workflow definition DSL
- [ ] Node types: Start, End, LLM, Condition
- [ ] Edge conditions
- [ ] Execution runtime
- [ ] Task scheduler and queue
- [ ] REST API (Axum)

**Deliverable:** Can define and run simple workflows

### Milestone 2.2: Integrations
**Goal:** External framework support

- [ ] Dify workflow import/export
- [ ] n8n workflow import/export
- [ ] Docker containerized execution
- [ ] LangChain tool bridge

**Deliverable:** Can import existing workflows from other platforms

### Milestone 2.3: Platform Features
**Goal:** Enterprise platform capabilities

- [ ] Multi-tenant workspaces
- [ ] Human approval nodes
- [ ] Workflow versioning
- [ ] Canary deployments
- [ ] Cost tracking and billing
- [ ] Internal marketplace

**Deliverable:** Full-featured workflow platform

## Phase 3: Helix Framework

### Milestone 3.1: Agent Core
**Goal:** Agent definition and lifecycle

- [ ] Agent trait definition
- [ ] Memory systems (short-term, long-term)
- [ ] Planning and reasoning
- [ ] Goal decomposition

**Deliverable:** Basic agent framework

### Milestone 3.2: Tool Ecosystem
**Goal:** Rich tool support

- [ ] Tool trait and registry
- [ ] Built-in tools (web, code, file)
- [ ] MCP protocol support
- [ ] Tool composition

**Deliverable:** Extensible tool system

### Milestone 3.3: Python Bindings
**Goal:** Python-native development

- [ ] PyO3 bindings for helix-core
- [ ] Python agent definition
- [ ] Integration with LangChain/CrewAI
- [ ] pip package

**Deliverable:** Python SDK for agent development

## Development Workflow

### Getting Started

```bash
# Clone
git clone https://github.com/orthic/orthic.git
cd orthic

# Build
make build

# Test
make test

# Run Airlock
make run-airlock
```

### Branch Strategy

```
main           # Stable releases
├── develop    # Integration branch
│   ├── feat/airlock-streaming
│   ├── feat/nexus-approval
│   └── fix/provider-timeout
```

### Release Process

1. Feature branches merge to `develop`
2. Release cut from `develop` to `main`
3. Tag with semver: `v0.1.0`, `v0.2.0`
4. Changelog generated from commits

### Development Cycle

```
┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐
│  Issue  │───▶│  Branch │───▶│   PR    │───▶│  Merge  │
│ Created │    │ Created │    │ Review  │    │ develop │
└─────────┘    └─────────┘    └─────────┘    └─────────┘
                    │
                    ▼
              ┌───────────┐
              │   Tests   │
              │   Pass    │
              └───────────┘
```

## Priority Matrix

| Task | Impact | Effort | Priority |
|------|--------|--------|----------|
| OpenAI provider | High | Low | P0 |
| Rate limiting | High | Medium | P0 |
| Streaming SSE | High | Medium | P1 |
| Caching | High | High | P1 |
| Workflow engine | High | High | P2 |
| Python SDK | Medium | Medium | P2 |
| Agent framework | Medium | High | P3 |

## Tech Debt Tracker

- [ ] Add comprehensive error types
- [ ] Implement proper shutdown handling
- [ ] Add integration tests
- [ ] Benchmark hot paths
- [ ] Document all public APIs

## Success Metrics

### Airlock
- Latency: p99 < 10ms overhead
- Throughput: > 10K req/s
- Memory: < 50MB baseline

### Nexus
- Workflow execution: < 100ms overhead per node
- API latency: p99 < 50ms

### Helix
- Agent response: < 500ms for simple tasks
- Memory footprint: < 100MB per agent
