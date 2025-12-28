# airlock-gateway

Enterprise LLM API Gateway - 企业级 LLM 代理网关

## 简介

airlock-gateway 是 Orthic 平台的核心服务，提供企业级 LLM API 代理功能。它扩展了 `airlock-core` 的基础能力，增加了认证、配额、计费、审计等企业特性。

## 核心功能

| 功能 | 说明 |
|------|------|
| API Key 认证 | 验证请求的 API Key，支持多租户 |
| 配额管理 | RPM/TPM/RPD/TPD 多维度配额限制 |
| 速率限制 | 滑动窗口算法的请求限流 |
| 计费系统 | 基于 Token 使用量的计费 |
| 审计日志 | 完整的请求审计追踪 |
| 安全过滤 | PII 检测、注入防护 |
| 多提供商 | 支持 OpenAI、Anthropic、DeepSeek 等 |
| 流式响应 | SSE 流式传输支持 |

## 系统架构

```
┌─────────────────────────────────────────────────────────────────┐
│                         Client                                   │
│              POST /v1/chat/completions                          │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                     airlock-gateway                              │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │                    Pipeline (DAG)                        │   │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌─────────┐ │   │
│  │  │   Auth   │─▶│  Filter  │─▶│  Quota   │─▶│ Billing │ │   │
│  │  └──────────┘  └──────────┘  └──────────┘  └─────────┘ │   │
│  └─────────────────────────────────────────────────────────┘   │
│                              │                                   │
│                              ▼                                   │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │              airlock-core (Proxy)                        │   │
│  └─────────────────────────────────────────────────────────┘   │
│                              │                                   │
│                              ▼                                   │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │           airlock-providers (Adapters)                   │   │
│  │  ┌────────┐  ┌──────────┐  ┌─────────┐  ┌────────────┐ │   │
│  │  │ OpenAI │  │ Anthropic│  │DeepSeek │  │   更多...   │ │   │
│  │  └────────┘  └──────────┘  └─────────┘  └────────────┘ │   │
│  └─────────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
                    ┌───────────────┐
                    │  LLM Provider │
                    └───────────────┘
```

## 快速开始

### 环境要求

- Rust 1.75+
- PostgreSQL 14+
- Redis 7+ (可选，用于配额和缓存)

### 编译

```bash
# 开发模式
cargo build -p airlock-gateway

# 生产模式
cargo build -p airlock-gateway --release
```

### 运行

```bash
# 简单模式 (环境变量配置)
AIRLOCK_MODE=simple \
OPENAI_API_KEY=sk-xxx \
./target/release/airlock-gateway

# 企业模式 (数据库配置)
DATABASE_URL=postgres://localhost:5432/airlock \
./target/release/airlock-gateway
```

### 健康检查

```bash
curl http://localhost:8080/health
# {"status":"ok"}
```

## API 端点

### LLM 代理

| 方法 | 路径 | 说明 |
|------|------|------|
| POST | /v1/chat/completions | Chat 补全 |
| POST | /v1/embeddings | 文本嵌入 |
| POST | /v1/images/generations | 图像生成 |
| GET | /v1/models | 模型列表 |

### 管理 API (企业模式)

| 方法 | 路径 | 说明 |
|------|------|------|
| GET/POST | /api/providers | 提供商管理 |
| GET/POST | /api/endpoints | 端点管理 |
| GET/POST | /api/keys | API Key 管理 |
| GET | /api/usage | 用量查询 |
| GET | /api/credits | 额度查询 |

## 配置

### 环境变量

```bash
# 运行模式
AIRLOCK_MODE=enterprise          # simple 或 enterprise

# 数据库 (企业模式)
DATABASE_URL=postgres://user:pass@localhost:5432/airlock

# Redis (可选)
REDIS_URL=redis://localhost:6379

# 服务器
AIRLOCK_SERVER__HOST=0.0.0.0
AIRLOCK_SERVER__PORT=8080

# 日志
RUST_LOG=info
```

### 配置文件 (YAML)

```yaml
mode: enterprise

server:
  host: "0.0.0.0"
  port: 8080

database:
  url: "postgres://localhost:5432/airlock"
  max_connections: 50

redis:
  url: "redis://localhost:6379"

quota:
  enabled: true
  default_rpm: 60
  default_tpm: 100000

billing:
  enabled: true
  mode: credit  # credit 或 postpaid
```

## 模块结构

```
airlock-gateway/
├── src/
│   ├── main.rs              # 入口
│   ├── config.rs            # 配置加载
│   ├── gateway.rs           # 网关服务
│   ├── hooks.rs             # 企业钩子
│   │
│   ├── api/                 # 管理 API
│   │   ├── providers.rs     # 提供商管理
│   │   ├── endpoints.rs     # 端点管理
│   │   ├── keys.rs          # API Key 管理
│   │   ├── usage.rs         # 用量查询
│   │   └── credits.rs       # 额度管理
│   │
│   ├── auth/                # 认证
│   │   ├── apikey.rs        # API Key 验证
│   │   └── rbac.rs          # 权限控制
│   │
│   ├── quota/               # 配额
│   │   ├── counter.rs       # 计数器
│   │   └── limiter.rs       # 限制器
│   │
│   ├── ratelimit/           # 速率限制
│   │   └── sliding_window.rs
│   │
│   ├── billing/             # 计费
│   │   └── processor.rs
│   │
│   ├── filter/              # 安全过滤
│   │   ├── pii.rs           # PII 检测
│   │   ├── injection.rs     # 注入防护
│   │   └── validators.rs    # 请求验证
│   │
│   ├── pipeline/            # 请求管道
│   │   ├── handlers/        # 处理器
│   │   └── dag/             # DAG 编排
│   │
│   ├── audit/               # 审计
│   │   ├── logger.rs        # 日志记录
│   │   └── writer.rs        # 异步写入
│   │
│   └── forwarder.rs         # 动态转发
│
├── config/
│   ├── airlock.example.yaml # 配置示例
│   └── providers.toml       # 提供商配置
│
└── Cargo.toml
```

## 依赖关系

```
airlock-gateway
├── airlock-core        # 核心代理
├── airlock-providers   # 提供商适配
├── orthic-common       # 公共类型
├── orthic-storage      # 数据存储
├── orthic-pipeline     # DAG 管道
├── orthic-settings     # 配置管理
└── orthic-telemetry    # 可观测性
```

## Features

| Feature | 说明 |
|---------|------|
| `redis-reload` | Redis 热重载支持 |

## 相关文档

- [配置参考](./configuration.md)
- [API 文档](./api.md)
- [部署指南](./deployment.md)

## 相关服务

| 服务 | 说明 |
|------|------|
| orthic-user | 用户认证服务 |
| orthic-console | API 管理服务 |
