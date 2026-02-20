# Orthic

Enterprise LLM Gateway.

## Features

- **Sub-3ms latency** - Hyper-based, zero-copy design
- **Multi-provider** - OpenAI, Anthropic, DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM
- **Three provider modes** - Native, Compatible (OpenAI-like), Proxy (passthrough/transform)
- **Security** - API key auth, RBAC, rate limiting, quota management
- **Content filtering** - Sensitive words, PII detection, prompt injection detection
- **Observability** - Structured logging, metrics, audit trail
- **Multi-tenant** - Organization/Workspace isolation
- **Billing** - Per-tenant, per-model cost tracking

## Quick Start

```bash
# Build
cargo build --release

# Run Gateway
./target/release/orthic-gateway

# Health check
curl http://localhost:8080/health
```

## Project Structure

```
orthic/
├── crates/
│   ├── orthic-common/        # Shared types, errors
│   ├── orthic-telemetry/     # Logging, tracing
│   ├── orthic-storage/       # Database models, caching
│   ├── orthic-pipeline/      # DAG-based pipeline framework
│   │
│   ├── orthic-core/         # Proxy core (Hyper)
│   ├── orthic-providers/    # LLM providers (3 modes)
│   ├── orthic-gateway/      # Enterprise gateway
│   │
│   ├── orthic-console/       # Admin console API
│   └── orthic-user/          # User management, RBAC
│
├── apps/
│   ├── orthic-dashboard/     # Admin dashboard (React)
│   └── orthic-docs/          # Documentation site
│
├── deploy/
│   ├── docker/               # Docker Compose
│   └── helm/                 # Kubernetes Helm charts
│
└── python/
    └── orthic/               # Python SDK
```

## Provider Modes

Orthic Gateway supports three provider integration modes:

| Mode | Description | Examples |
|------|-------------|----------|
| **Native** | Direct SDK integration | OpenAI, Anthropic |
| **Compatible** | OpenAI-compatible API | DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM |
| **Proxy** | Raw forwarding with optional transform | Custom backends |

## Configuration

```toml
# config/orthic.yaml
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
ORTHIC__SERVER__PORT=9090 ./target/release/orthic-gateway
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
