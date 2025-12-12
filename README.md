# Orthic

Enterprise AI Infrastructure Platform.

## Products

### Airlock - LLM Gateway

High-performance LLM proxy with enterprise features.

- **Sub-3ms latency** - Hyper-based, zero-copy design
- **Multi-provider** - OpenAI, Anthropic, DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM
- **Three provider modes** - Native, Compatible (OpenAI-like), Proxy (passthrough/transform)
- **Security** - API key auth, RBAC, rate limiting, quota management
- **Content filtering** - Sensitive words, PII detection, prompt injection detection
- **Observability** - Structured logging, metrics, audit trail

### Nexus - Agent OS

Workflow orchestration and agent control center.

- **Visual workflow builder** - Drag-and-drop node editor
- **Import/Export** - Dify, n8n format support
- **Multi-tenant** - Workspace isolation, RBAC
- **Human-in-the-loop** - Approval nodes for critical decisions
- **Versioning** - Canary deployments, traffic splitting
- **Cost tracking** - Per-tenant, per-model billing analytics

### Helix - Agent Framework (Phase 3)

Python-native agent development framework.

- **Memory systems** - Short-term, long-term, episodic
- **Tool ecosystem** - MCP protocol, built-in tools
- **Multi-agent** - Coordination, delegation, consensus

## Quick Start

```bash
# Build
cargo build --release

# Run Airlock
./target/release/airlock

# Health check
curl http://localhost:8080/health
```

## Project Structure

```
orthic/
├── crates/
│   ├── orthic-common/        # Shared types, errors
│   ├── orthic-config/        # Configuration (figment)
│   ├── orthic-telemetry/     # Logging, tracing
│   │
│   ├── airlock-core/         # Proxy core (Hyper)
│   ├── airlock-providers/    # LLM providers (3 modes)
│   ├── airlock-gateway/      # Enterprise features
│   │
│   ├── nexus-core/           # Workflow engine (Axum)
│   ├── nexus-adapters/       # Framework integrations
│   ├── nexus-platform/       # Platform features
│   │
│   ├── helix-core/           # Agent framework
│   ├── helix-tools/          # Tool system
│   └── helix-python/         # Python bindings
│
├── apps/
│   ├── dashboard/            # Control panel (React)
│   ├── docs/                 # Documentation
│   └── landing/              # Website
│
├── python/
│   └── nexus/                # Python SDK
│
├── deploy/
│   ├── docker/
│   ├── helm/
│   └── terraform/
│
└── tests/
    ├── integration/
    └── e2e/
```

## Provider Modes

Airlock supports three provider integration modes:

| Mode | Description | Examples |
|------|-------------|----------|
| **Native** | Direct SDK integration | OpenAI, Anthropic |
| **Compatible** | OpenAI-compatible API | DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM |
| **Proxy** | Raw forwarding with optional transform | Custom backends |

## Configuration

```toml
# config/airlock.toml
[server]
host = "0.0.0.0"
port = 8080

[providers.openai]
api_key = "${OPENAI_API_KEY}"

[providers.deepseek]
api_key = "${DEEPSEEK_API_KEY}"
```

Environment variables override config:

```bash
AIRLOCK__SERVER__PORT=9090 ./target/release/airlock
```

## Development

```bash
# Check
cargo check

# Test
cargo test

# Format
cargo fmt

# Lint
cargo clippy
```

See [CONTRIBUTING.md](./CONTRIBUTING.md) for guidelines.

## License

BSL-1.1 (Business Source License)

Copyright 2025 Orthic (Lyphixia Wang)
