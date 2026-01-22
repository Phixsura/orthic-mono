# Orthic Gateway 请求流程

> 本文档描述 Orthic Gateway 的完整请求处理链路。

---

## 架构总览

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              CLIENT REQUEST                                  │
│                    POST /v1/chat/completions                                │
│                    Authorization: Bearer ak_xxx                             │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                           GATEWAY PROCESS                                    │
│  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐          │
│  │   TCP   │─▶│  HTTP   │─▶│ Gateway │─▶│  Proxy  │─▶│Enterprise│          │
│  │ Accept  │  │  Parse  │  │ Service │  │ Service │  │  Hooks  │          │
│  └─────────┘  └─────────┘  └─────────┘  └─────────┘  └─────────┘          │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                          PIPELINE PHASES (DAG)                               │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │ pre_request: Auth → Signature → Quota → Tokenizer → Billing         │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │ forward: Provider Selection → Load Balance → HTTP Forward           │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │ post_response: Usage → Billing → Credit → Audit                     │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼ (gRPC / Unix Socket)
┌─────────────────────────────────────────────────────────────────────────────┐
│                          SIDECAR PROCESS                                     │
│  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐  ┌─────────┐          │
│  │ Receive │─▶│ Decrypt │─▶│  Build  │─▶│   Add   │─▶│  HTTP   │          │
│  │  gRPC   │  │   Key   │  │ Request │  │Auth Hdr │  │ Forward │          │
│  └─────────┘  └─────────┘  └─────────┘  └─────────┘  └─────────┘          │
│                                                                              │
│  Note: 明文 API Key 仅在 Sidecar 进程内存中存在                              │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼ (HTTPS)
┌─────────────────────────────────────────────────────────────────────────────┐
│                         UPSTREAM PROVIDER                                    │
│              OpenAI / Anthropic / Azure / Google / etc.                     │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## 请求处理步骤

### 1. HTTP 接入

| 步骤 | 代码位置 | 说明 |
|------|----------|------|
| TCP Accept | `gateway.rs:482` | TcpListener 接受连接 |
| HTTP Parse | `hyper` | 解析 HTTP 请求 |
| GatewayService | `gateway.rs:150` | 入口服务 |
| ProxyService | `orthic-core/server/service.rs` | 代理服务 |

### 2. Pipeline 处理

Pipeline 采用 DAG 架构，分为多个 Phase：

```
pre_request_auth (sequential)
    └── AuthHandler: API Key 验证 + Route 解析

pre_request_security (parallel)
    ├── SignatureHandler: HMAC-SHA256 签名验证
    ├── InjectionHandler: 注入检测
    └── InputGuardrailHandler: 输入过滤

pre_request_quota_check (sequential)
    └── QuotaHandler: RPM/TPM/RPD/TPD 检查

pre_request_billing (sequential)
    └── BillingHandler: 信用检查

post_response_usage (sequential)
    └── UsageHandler: Token 统计

post_response_billing (sequential)
    └── BillingHandler: 扣费

post_response_audit (sequential)
    └── AuditHandler: 日志记录
```

### 3. 认证流程

```
Authorization: Bearer ak_ws123_xxxx
                          │
                          ▼
┌─────────────────────────────────────────────────────────────┐
│ 1. 提取 API Key                                              │
│    extract_api_key(headers) → "ak_ws123_xxxx"               │
└─────────────────────────────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────┐
│ 2. 哈希查找                                                  │
│    hash_key("ak_ws123_xxxx") → "sha256:abc..."              │
│    get_api_key_by_hash("sha256:abc...") → ApiKey            │
└─────────────────────────────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────┐
│ 3. 验证                                                      │
│    - 检查 enabled = true                                     │
│    - 检查 expires_at > now                                   │
└─────────────────────────────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────┐
│ 4. Route 解析                                                │
│    model = "gpt-4o" 或 "finance-bot:dev"                    │
│    解析 route_name + tag → RouteConfig                      │
└─────────────────────────────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────┐
│ 5. 构建认证上下文                                            │
│    RouteAuthContext { api_key, route, route_config, ... }   │
└─────────────────────────────────────────────────────────────┘
```

### 4. Sidecar 转发

Sidecar 模式将敏感的 Provider API Key 解密和转发隔离到独立进程：

```
Gateway Process                    Sidecar Process
┌─────────────┐                   ┌─────────────┐
│ 加密的      │    gRPC/Unix     │ 解密 Key    │
│ ProviderKey │ ───────────────▶ │ 构建请求    │
│ + 请求体    │                   │ 添加 Auth   │
└─────────────┘                   └──────┬──────┘
                                         │
                                         ▼ HTTPS
                                  ┌─────────────┐
                                  │  Provider   │
                                  │ (OpenAI等)  │
                                  └─────────────┘
```

**安全优势**：
- Gateway 进程永远不持有明文 Provider Key
- Sidecar 可以运行在更受限的环境中
- 即使 Gateway 被攻破，也无法获取 Provider Key

---

## 关键数据结构

### PipelineContext

```rust
pub struct PipelineContext {
    // 写一次的字段
    api_key: OnceLock<String>,
    auth: OnceLock<RouteAuthContext>,

    // 原子计数器
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    provider_cost: AtomicI64,

    // 扩展数据
    extensions: DashMap<&'static str, Arc<dyn Any>>,
}
```

### RouteAuthContext

```rust
pub struct RouteAuthContext {
    pub api_key: ApiKey,
    pub route: Route,
    pub route_config: RouteConfig,
    pub provider: Provider,
    pub provider_key: Option<ProviderKey>,
}
```

---

## 代码位置索引

| 模块 | 文件路径 |
|------|----------|
| Gateway 入口 | `crates/orthic-gateway/src/main.rs` |
| GatewayService | `crates/orthic-gateway/src/gateway.rs` |
| EnterpriseHooks | `crates/orthic-gateway/src/hooks/mod.rs` |
| Pipeline 处理器 | `crates/orthic-gateway/src/pipeline/pipeline_processor.rs` |
| Handler 实现 | `crates/orthic-gateway/src/pipeline/handlers/*.rs` |
| PipelineContext | `crates/orthic-gateway/src/pipeline/dag/context.rs` |
| ForwardService | `crates/orthic-gateway/src/hooks/forward.rs` |
| Sidecar | `crates/decryption-sidecar/src/` |
| ProxyService | `crates/orthic-core/src/server/service.rs` |

---

## 相关文档

- [架构总览](./README.md)
- [Orthic Gateway 架构分析](./gateway-analysis.md)
- [安全增强设计](../design/security-enhancements.md)
- [配额原子性设计](../design/quota-atomicity.md)
