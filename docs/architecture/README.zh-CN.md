# Orthic 架构设计

## 概述

Orthic 是一个企业级 LLM 网关，提供高性能代理、安全、可观测性和多租户功能。

```
┌─────────────────────────────────────────────────────────────────┐
│                        Orthic 平台                              │
├─────────────────────────────────────────────────────────────────┤
│                         Orthic Gateway                                 │
│                        LLM 网关                                 │
│                                                                 │
│  • 路由            • 安全            • 多租户                   │
│  • 缓存            • 可观测性        • 计费                     │
└─────────────────────────────────────────────────────────────────┘
                              │
                ┌─────────────┴─────────────┐
                │         共享基础层         │
                │  orthic-common            │
                │  orthic-storage           │
                │  orthic-telemetry         │
                └───────────────────────────┘
```

## Crate 依赖图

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

## 请求流程

```
客户端请求
      │
      ▼
┌─────────────────────────────────────────────────────────┐
│                    HTTP 服务器 (Hyper)                   │
│                   orthic-core/server                   │
└──────────────────────────┬──────────────────────────────┘
                           │
      ┌────────────────────┼────────────────────┐
      ▼                    ▼                    ▼
┌───────────┐       ┌───────────┐        ┌───────────┐
│   认证    │       │   限流    │        │   配额    │
│   阶段    │──────▶│   阶段    │───────▶│   阶段    │
└───────────┘       └───────────┘        └───────────┘
      │                                        │
      │              处理管道                   │
      └────────────────┬───────────────────────┘
                       ▼
              ┌─────────────────┐
              │   内容过滤器    │
              │  (PII, 注入)    │
              └────────┬────────┘
                       ▼
              ┌─────────────────┐
              │     路由器      │
              │ (模型 → 提供商) │
              └────────┬────────┘
                       ▼
              ┌─────────────────┐
              │   负载均衡器    │
              └────────┬────────┘
                       ▼
      ┌────────────────┼────────────────┐
      ▼                ▼                ▼
┌───────────┐   ┌───────────┐   ┌───────────┐
│   原生    │   │   兼容    │   │   代理    │
│  OpenAI   │   │  DeepSeek │   │  透传     │
│ Anthropic │   │  智谱...  │   │  转换     │
└───────────┘   └───────────┘   └───────────┘
```

## Provider 三种模式

| 模式 | 使用场景 | 协议 |
|------|----------|------|
| **Native** | 直接集成提供商 SDK | 提供商特定 |
| **Compatible** | OpenAI 兼容 API | OpenAI 格式 |
| **Proxy** | 原始转发或自定义转换 | 透传 |

## 核心组件

- **ProxyService** (`server/service.rs`): 主请求处理器
- **Pipeline** (`pipeline/pipeline_processor.rs`): DAG 处理管道
- **Router** (`routing/router.rs`): 模型 → 提供商映射
- **LoadBalancer** (`routing/balancer.rs`): 轮询、加权
- **ProviderRegistry** (`providers/registry.rs`): 提供商管理

## 数据流

### Chat Completion 请求

```
1. 客户端发送 POST /v1/chat/completions
2. 认证中间件验证 API Key
3. 限流器检查请求配额
4. 内容过滤器扫描 PII/注入
5. 路由器解析 模型 → 提供商
6. 负载均衡器选择端点
7. Provider 适配器发送请求
8. 响应通过管道返回
9. 审计日志记录请求
```

## 配置

### 分层配置 (figment)

```
┌─────────────────┐
│    环境变量     │  ORTHIC__SERVER__PORT=9090
├─────────────────┤
│  config/*.yaml  │  server.port: 8080
├─────────────────┤
│    默认值       │  内置默认值
└─────────────────┘
        ▼
    最终配置
```

### 示例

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

## 错误处理

### 错误类型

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

### 错误响应格式

```json
{
  "error": {
    "code": 1010001,
    "type": "unauthorized",
    "message": "无效的 API Key"
  }
}
```

## 可观测性

### 追踪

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

### 指标

- `orthic_gateway_requests_total` - 按状态、提供商计数
- `orthic_latency_seconds` - 按提供商的延迟直方图
- `orthic_tokens_total` - 按方向 (in/out) 计数

### 审计日志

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

## 安全

### 认证

1. **API Key** - Authorization header 中的 Bearer token
2. **RBAC** - 基于角色的资源权限

### 内容安全

1. **PII 检测** - 邮箱、手机、身份证等模式
2. **注入检测** - Prompt 注入模式
3. **敏感词** - Aho-Corasick 多模式匹配

### 最佳实践

- 定期轮换 API Key
- 每个环境使用独立 Key
- 生产环境启用审计日志
- 设置合适的限流阈值
