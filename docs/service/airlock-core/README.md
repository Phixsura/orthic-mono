# orthic-core

High-Performance LLM Proxy Core - 高性能 LLM 代理核心

## 简介

orthic-core 是一个高性能、可扩展的 LLM 代理核心库。它提供了请求代理、流式响应、路由分发等基础能力，并通过可插拔的 Hook 系统支持灵活的扩展。

可单独使用（通过 TOML 配置），也可被 `orthic-gateway` 扩展以支持企业级特性。

## 核心功能

| 功能 | 说明 |
|------|------|
| HTTP 代理 | 高性能请求转发 |
| 流式响应 | SSE 流式传输支持 |
| Hook 系统 | 可扩展的请求生命周期钩子 |
| 路由分发 | 多提供商路由和负载均衡 |
| 故障转移 | 自动 fallback 和重试 |
| 中间件 | 日志、指标、超时等 |

## Hook 系统

orthic-core 的核心扩展机制是 Hook 系统，在请求生命周期的关键节点提供扩展点：

```
Request ──▶ on_request ──▶ before_forward ──▶ Provider
                                                  │
Response ◀── after_response ◀── on_stream_chunk ◀─┘
                                       │
                               on_error (异常时)
```

### Hook 接口

```rust
#[async_trait]
pub trait Hooks: Send + Sync {
    /// 请求到达时调用
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), HookError>;

    /// 转发前调用
    async fn before_forward(&self, ctx: &mut HookContext) -> Result<(), HookError>;

    /// 流式响应块处理
    async fn on_stream_chunk(&self, ctx: &mut HookContext, chunk: &[u8]) -> Result<Vec<u8>, HookError>;

    /// 响应完成后调用
    async fn after_response(&self, ctx: &mut HookContext, usage: Usage) -> Result<(), HookError>;

    /// 错误处理
    async fn on_error(&self, ctx: &mut HookContext, error: &ProxyError) -> Result<(), HookError>;
}
```

### 内置实现

- **NoopHooks**: 空实现，不做任何处理
- **EnterpriseHooks** (orthic-gateway): 企业级实现，包含认证、配额、计费等

## 快速开始

### 作为库使用

```rust
use orthic_core::{Server, Orthic GatewayConfig, NoopHooks};
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 加载配置
    let config = Orthic GatewayConfig::load("config/orthic.yaml")?;

    // 创建服务器
    let hooks = Arc::new(NoopHooks);
    let server = Server::new(config, hooks);

    // 启动
    server.run("0.0.0.0:8080").await?;

    Ok(())
}
```

### 自定义 Hooks

```rust
use orthic_core::{Hooks, HookContext, HookError, Usage};
use async_trait::async_trait;

struct MyHooks;

#[async_trait]
impl Hooks for MyHooks {
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), HookError> {
        // 自定义请求处理
        println!("Request: {:?}", ctx.request_id);
        Ok(())
    }

    async fn after_response(&self, ctx: &mut HookContext, usage: Usage) -> Result<(), HookError> {
        // 记录 token 使用量
        println!("Tokens: {} prompt, {} completion",
            usage.prompt_tokens, usage.completion_tokens);
        Ok(())
    }

    // ... 其他方法使用默认实现
}
```

## 配置

### TOML 配置格式

```toml
# config/orthic.yaml

[server]
host = "0.0.0.0"
port = 8080
timeout_secs = 120

[[providers]]
name = "openai"
base_url = "https://api.openai.com/v1"
api_key = "${OPENAI_API_KEY}"
models = ["gpt-4", "gpt-4-turbo", "gpt-3.5-turbo"]

[[providers]]
name = "anthropic"
base_url = "https://api.anthropic.com/v1"
api_key = "${ANTHROPIC_API_KEY}"
models = ["claude-3-opus", "claude-3-sonnet"]

[routing]
default_provider = "openai"
load_balance = "round_robin"  # round_robin, random, weighted

[retry]
max_attempts = 3
backoff_ms = 1000

[fallback]
enabled = true
providers = ["anthropic"]  # fallback 提供商顺序
```

## 模块结构

```
orthic-core/
├── src/
│   ├── lib.rs               # 库入口
│   ├── config.rs            # 配置加载
│   │
│   ├── hooks/               # Hook 系统
│   │   ├── mod.rs           # Trait 定义
│   │   ├── context.rs       # HookContext
│   │   ├── noop.rs          # 空实现
│   │   └── error.rs         # Hook 错误
│   │
│   ├── proxy/               # 代理核心
│   │   ├── mod.rs
│   │   ├── request.rs       # 请求处理
│   │   ├── response.rs      # 响应处理
│   │   └── streaming.rs     # 流式传输
│   │
│   ├── routing/             # 路由分发
│   │   ├── mod.rs
│   │   ├── router.rs        # 路由器
│   │   ├── balancer.rs      # 负载均衡
│   │   └── fallback.rs      # 故障转移
│   │
│   ├── server/              # HTTP 服务
│   │   ├── mod.rs
│   │   ├── handler.rs       # 请求处理器
│   │   └── service.rs       # 服务实现
│   │
│   └── middleware/          # 中间件
│       ├── logging.rs       # 日志
│       ├── metrics.rs       # 指标
│       └── timeout.rs       # 超时
│
└── Cargo.toml
```

## 公开 API

```rust
// 配置
pub use config::{Orthic GatewayConfig, ConfigError};

// Hook 系统
pub use hooks::{HookContext, HookError, Hooks, NoopHooks, ProxyError, Usage};

// 服务器
pub use server::{ProxyService, Server};
```

## 依赖关系

```
orthic-core
├── orthic-providers   # 提供商适配
├── orthic-common       # 公共类型
└── orthic-telemetry    # 可观测性
```

## 性能特点

- **零拷贝流式**: 流式响应直接转发，无中间缓冲
- **异步处理**: 全异步 I/O，高并发支持
- **连接复用**: HTTP 连接池，减少连接开销
- **轻量级**: 最小依赖，低内存占用

## 与 orthic-gateway 的关系

```
┌──────────────────────────────────────────┐
│         orthic-gateway (企业版)          │
│  ┌────────────────────────────────────┐  │
│  │       EnterpriseHooks              │  │
│  │  Auth, Quota, Billing, Audit, ...  │  │
│  └────────────────────────────────────┘  │
│                    │                      │
│                    ▼                      │
│  ┌────────────────────────────────────┐  │
│  │         orthic-core               │  │
│  │    Proxy, Routing, Streaming       │  │
│  └────────────────────────────────────┘  │
└──────────────────────────────────────────┘

┌──────────────────────────────────────────┐
│         独立使用 (开源版)                  │
│  ┌────────────────────────────────────┐  │
│  │           NoopHooks                │  │
│  └────────────────────────────────────┘  │
│                    │                      │
│                    ▼                      │
│  ┌────────────────────────────────────┐  │
│  │         orthic-core               │  │
│  │    Proxy, Routing, Streaming       │  │
│  └────────────────────────────────────┘  │
└──────────────────────────────────────────┘
```

## 相关服务

| Crate | 说明 |
|-------|------|
| orthic-gateway | 企业级网关，扩展 core |
| orthic-providers | 提供商适配器 |
