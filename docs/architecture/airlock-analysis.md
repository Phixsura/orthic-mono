# Orthic Gateway 架构分析文档

## 目录

1. [概述](#1-概述)
2. [整体架构](#2-整体架构)
3. [核心组件分析](#3-核心组件分析)
4. [请求处理流程](#4-请求处理流程)
5. [数据库设计](#5-数据库设计)
6. [关键设计决策](#6-关键设计决策)
7. [问题与不足分析](#7-问题与不足分析)
8. [改进建议](#8-改进建议)

---

## 1. 概述

Orthic Gateway 是一个企业级 LLM API 网关，支持多模式部署：

- **Simple Mode**: 轻量级代理，无需数据库，适合开发和小规模部署
- **Enterprise Mode**: 完整企业功能，包括认证、配额、计费、审计等

### 1.1 核心特性

| 特性 | 描述 |
|------|------|
| 多提供商支持 | OpenAI、Anthropic、Azure、DeepSeek 等 |
| DAG 管道 | 灵活的请求处理管道 |
| 配额管理 | RPM/TPM/RPD/TPD 多维度限流 |
| 计费系统 | 支持 Platform 和 BYOK 模式 |
| 审计日志 | 完整的请求审计追踪 |
| 内容过滤 | PII 检测、注入检测、敏感词过滤 |

### 1.2 项目结构

```
crates/
├── orthic-core/        # 核心代理功能（开源）
├── orthic-gateway/     # 企业网关功能
├── orthic-providers/   # LLM 提供商适配器
├── orthic-storage/      # PostgreSQL 存储层
├── orthic-pipeline/     # 通用 DAG 管道框架
└── orthic-telemetry/    # 日志和遥测
```

---

## 2. 整体架构

### 2.1 架构图

```
┌─────────────────────────────────────────────────────────────────┐
│                     Client Request                               │
│                 POST /v1/chat/completions                        │
└─────────────────────────┬───────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────────┐
│                   GatewayService                                 │
│  ┌────────────────────────────────────────────────────────────┐ │
│  │                    Route Dispatch                          │ │
│  │    /api/v1/*  ──────► ManagementApi                       │ │
│  │    /v1/*      ──────► ProxyService<EnterpriseHooks>       │ │
│  └────────────────────────────────────────────────────────────┘ │
└─────────────────────────┬───────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────────┐
│              ProxyService<EnterpriseHooks>                       │
│  ┌──────────────────────────────────────────────────────────┐   │
│  │                    Hook Lifecycle                         │   │
│  │   on_request() ──► before_forward() ──► forward_chat()   │   │
│  │        │                  │                   │           │   │
│  │        ▼                  ▼                   ▼           │   │
│  │   Extract Key      DAG Pipeline        DynamicForwarder  │   │
│  │                                                           │   │
│  │   on_stream_chunk() ◄── (streaming) ──► after_response() │   │
│  └──────────────────────────────────────────────────────────┘   │
└─────────────────────────┬───────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────────┐
│                    DAG Pipeline                                  │
│  ┌────────────────────────────────────────────────────────────┐ │
│  │  Phase 1: Pre-Request (Sequential)                         │ │
│  │    AuthHandler → TokenizerHandler → QuotaHandler →         │ │
│  │    CreditHandler → FilterHandler → RateLimitHandler        │ │
│  ├────────────────────────────────────────────────────────────┤ │
│  │  Phase 2: Post-Response (Sequential)                       │ │
│  │    BillingHandler → UsageHandler → AuditHandler            │ │
│  ├────────────────────────────────────────────────────────────┤ │
│  │  Phase 3: Error Recovery (On Error)                        │ │
│  │    QuotaRollbackHandler → UsageErrorHandler                │ │
│  └────────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────────────────────┐
│                   External Services                              │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │ PostgreSQL  │  │    Redis    │  │   LLM Providers         │  │
│  │ - Config    │  │ - Quota     │  │ - OpenAI, Anthropic     │  │
│  │ - Usage     │  │   Counters  │  │ - Azure, DeepSeek, etc  │  │
│  │ - Credits   │  │             │  │                         │  │
│  └─────────────┘  └─────────────┘  └─────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### 2.2 部署模式对比

| 模式 | 配置源 | 依赖 | 功能 |
|------|--------|------|------|
| Simple | `ORTHIC_CONFIG_SOURCE=env` | 无 | 纯代理转发 |
| Enterprise | `ORTHIC_CONFIG_SOURCE=database` | PostgreSQL + Redis | 完整企业功能 |

---

## 3. 核心组件分析

### 3.1 orthic-core

核心代理层，提供：

**Hooks 系统** (`crates/orthic-core/src/hooks/mod.rs`)

```rust
pub trait Hooks: Send + Sync + 'static {
    async fn on_request(&self, ctx: &mut HookContext) -> Result<(), HookError>;
    async fn before_forward(&self, ctx: &mut HookContext, req: &mut ChatRequest) -> Result<(), HookError>;
    async fn on_stream_chunk(&self, ctx: &HookContext, chunk: &Bytes) -> Result<(), HookError>;
    async fn after_response(&self, ctx: &mut HookContext, usage: &Usage) -> Result<(), HookError>;
    async fn on_error(&self, ctx: &HookContext, error: &ProxyError);
    async fn forward_chat(...) -> Option<Result<ChatResponse, ProviderError>>;
}
```

**设计亮点**：
- 泛型化 `ProxyService<H: Hooks>` 允许灵活扩展
- Hook 扩展点覆盖请求全生命周期
- `forward_chat` hook 支持动态提供商选择

### 3.2 orthic-gateway

企业功能层：

| 组件 | 文件 | 职责 |
|------|------|------|
| GatewayService | `src/gateway.rs` | 组合 ProxyService + ManagementApi |
| EnterpriseHooks | `src/hooks.rs` | 实现 Hooks trait，集成 DAG 管道 |
| DynamicForwarder | `src/forwarder.rs` | 运行时提供商解析 |
| PipelineProcessor | `src/pipeline/pipeline_processor.rs` | DAG 管道编排 |

### 3.3 orthic-pipeline

通用 DAG 执行框架：

```
Pipeline<C>
  └── Phase<C>        (顺序/并行执行)
        └── Step<C>   (逻辑分组)
              └── Handler<C>  (处理单元)
```

**Handler 接口** (`crates/orthic-pipeline/src/handler.rs`):

```rust
#[async_trait]
pub trait Handler<C>: Send + Sync {
    fn name(&self) -> &'static str;
    async fn handle(&self, ctx: &mut C) -> Result<(), StepError>;
    fn required(&self) -> bool { true }
}
```

### 3.4 orthic-storage

PostgreSQL 存储层：

| 模块 | 职责 |
|------|------|
| Store | Provider/Endpoint/ApiKey CRUD |
| BillingStore | 定价查询、费用计算、余额扣减 |
| 连接池 | sqlx PgPool 管理 |

---

## 4. 请求处理流程

### 4.1 Enterprise Mode 完整流程

```
1. Client Request
   │
2. GatewayService::handle()
   ├── Route: /api/v1/* → ManagementApi
   └── Route: /v1/*     → ProxyService
   │
3. ProxyService::chat()
   │
4. on_request() Hook
   ├── 提取 API Key
   └── 创建 PipelineContext
   │
5. before_forward() Hook
   └── 执行 Pre-Request Phase:
       ├── AuthHandler      → 验证 Key，解析 Endpoint/Provider
       ├── TokenizerHandler → 计算输入 token 数
       ├── QuotaHandler     → 检查 RPM 限制
       ├── CreditHandler    → 检查余额（Platform 模式）
       ├── FilterHandler    → 内容过滤（PII/注入检测）
       └── RateLimitHandler → 滑动窗口限流
   │
6. forward_chat() Hook
   └── DynamicForwarder::chat()
       ├── 从 AuthContext 获取 Provider 配置
       ├── 构建请求（model 映射）
       └── 发送到 Provider API（带重试）
   │
7. after_response() Hook
   └── 执行 Post-Response Phase:
       ├── BillingHandler → 计算费用，扣减余额
       ├── UsageHandler   → 记录使用日志
       └── AuditHandler   → 写入审计日志
   │
8. 返回响应给 Client
```

### 4.2 配额检查双层机制

| 层级 | 时机 | 类型 | 存储 |
|------|------|------|------|
| Request | 转发前 | RPM | Redis |
| Response | 响应后 | TPM/TPD | Redis |

**Redis Key 格式**:
```
quota:key:{api_key_id}:rpm:{minute}
quota:ep:{endpoint_id}:tpm_monthly:{month}
```

---

## 5. 数据库设计

### 5.1 核心表结构

```sql
-- 提供商配置
CREATE TABLE model_providers (
    id VARCHAR(32) PRIMARY KEY,
    provider_type VARCHAR(64),     -- openai, anthropic, azure
    mode VARCHAR(32),              -- compatible, native, proxy
    base_url TEXT NOT NULL,
    api_key TEXT,                  -- 加密存储
    source VARCHAR(32),            -- platform, byok
    owner_id VARCHAR(64)
);

-- 端点配置
CREATE TABLE endpoints (
    id VARCHAR(32) PRIMARY KEY,
    model VARCHAR(255) NOT NULL,
    provider_id VARCHAR(32) REFERENCES model_providers(id),
    owner_id VARCHAR(64) NOT NULL,
    rpm_limit INT,
    tpm_limit INT,
    rpd_limit INT,
    tpd_limit BIGINT
);

-- API 密钥
CREATE TABLE api_keys (
    id VARCHAR(32) PRIMARY KEY,
    key_hash VARCHAR(64) UNIQUE,   -- SHA256 哈希
    key_prefix VARCHAR(16),        -- 显示用
    owner_id VARCHAR(64) NOT NULL,
    allowed_endpoint_ids TEXT[]
);

-- 使用记录
CREATE TABLE usage_records (
    id BIGSERIAL PRIMARY KEY,
    api_key_id VARCHAR(32),
    endpoint_id VARCHAR(32),
    input_tokens INT,
    output_tokens INT,
    provider_cost BIGINT,          -- 微分
    service_fee BIGINT,
    is_byok BOOLEAN
);

-- 信用账户
CREATE TABLE credit_accounts (
    id VARCHAR(32) PRIMARY KEY,
    owner_id VARCHAR(64) UNIQUE,
    balance BIGINT DEFAULT 0       -- 微分
);
```

### 5.2 设计决策

| 决策 | 原因 |
|------|------|
| 微分 (microcents) | 避免浮点精度问题 |
| Key 哈希存储 | 数据库泄露不暴露原始密钥 |
| PostgreSQL + Redis | 配置持久化 + 实时计数器 |

---

## 6. 关键设计决策

### 6.1 Hook-Based 扩展性

**决策**: 核心代理使用 Hook 接口而非硬编码

**优点**:
- 开源用户可自定义认证逻辑
- 企业功能通过 Hooks 实现，不修改核心代码
- 零成本抽象（Rust 泛型）

### 6.2 泛型 ProxyService

```rust
pub struct ProxyService<H: Hooks> {
    hooks: Arc<H>,
    // ...
}
```

**好处**:
- 编译期类型安全
- Simple/Enterprise 模式复用同一核心逻辑
- 无运行时开销

### 6.3 DAG 管道 vs 线性管道

**决策**: 使用 DAG 执行框架

**理由**:
- 支持复杂依赖关系
- 更好的错误处理语义
- 可在其他产品复用

### 6.4 动态 Provider 解析

**决策**: Provider 在运行时从数据库解析，而非静态注册

**实现**: `forward_chat` hook + `DynamicForwarder`

**好处**:
- 无需重启即可添加 Provider
- 支持 BYOK（用户自带密钥）

---

## 7. 问题与不足分析

### 7.1 架构层面问题

#### 7.1.1 上下文传递机制 (Context Sharing)

**问题**: `EnterpriseHooks` 使用 `RwLock<HashMap<String, PipelineContext>>` 在 hook 间共享上下文

**代码位置**: `crates/orthic-gateway/src/hooks.rs:36-71`

```rust
pub struct EnterpriseHooks {
    contexts: Arc<RwLock<HashMap<String, PipelineContext>>>,
    // ...
}
```

**问题分析**:
- 内存泄露风险：如果请求异常终止，context 可能不会被清理
- 性能瓶颈：RwLock 在高并发下可能成为争用点
- request_id 唯一性依赖：如果 ID 冲突会导致数据覆盖

**严重程度**: 🟠 中等

#### 7.1.2 错误处理不一致

**问题**: 各模块错误类型不统一

**示例**:
- `HookError` (`orthic-core/src/hooks/mod.rs`)
- `StepError` (`orthic-pipeline/src/error.rs`)
- `StorageError` (`orthic-storage/src/error.rs`)
- `ProviderError` (`orthic-providers`)

错误转换链路复杂，可能丢失上下文信息。

**严重程度**: 🟡 轻微

#### 7.1.3 配置热更新支持缺失

**问题**: 配置变更需要重启服务

**影响**:
- Provider 配置变更
- 配额限制调整
- 定价更新

**当前状态**: 数据库配置虽然动态加载，但缓存策略不清晰

**严重程度**: 🟠 中等

### 7.2 功能层面问题

#### 7.2.1 流式响应计费精度

**问题**: 流式响应的 token 计数依赖 chunk 解析

**代码位置**: `crates/orthic-gateway/src/hooks.rs:180-182`

```rust
async fn on_stream_chunk(&self, _ctx: &HookContext, _chunk: &Bytes) -> Result<(), HookError> {
    // TODO: 实现流式 token 统计
    Ok(())
}
```

**影响**:
- 流式请求可能无法准确计费
- 配额统计可能不准确

**严重程度**: 🔴 严重

#### 7.2.2 重试逻辑位置不当

**问题**: 重试逻辑在 `DynamicForwarder` 中，但配额已在重试前扣减

**代码位置**: `crates/orthic-gateway/src/forwarder.rs:65-150`

**影响**:
- 重试时不会重新检查配额
- 失败重试可能导致配额统计不准

**严重程度**: 🟠 中等

#### 7.2.3 缺少分布式锁

**问题**: 多实例部署时，配额检查存在竞态条件

**示例场景**:
1. 实例 A 检查配额 (999/1000)
2. 实例 B 检查配额 (999/1000)
3. 两者都允许请求
4. 实际超过限制

**当前实现**: 仅依赖 Redis INCR 原子性，无分布式锁

**严重程度**: 🟠 中等

#### 7.2.4 审计日志异步但无保证

**问题**: 审计日志写入可能丢失

**代码位置**: `crates/orthic-gateway/src/pipeline/handlers/audit.rs`

**影响**: 合规性风险，审计记录不完整

**严重程度**: 🟠 中等

### 7.3 安全层面问题

#### 7.3.1 API Key 明文传输

**问题**: Provider API Key 在内存中明文存在

**影响**: 内存转储可能泄露密钥

**建议**: 考虑使用 secrets manager 集成

**严重程度**: 🟡 轻微（生产环境）

#### 7.3.2 缺少请求签名验证

**问题**: 客户端请求无防篡改机制

**影响**: 中间人可能篡改请求内容

**严重程度**: 🟡 轻微（依赖 HTTPS）

### 7.4 可观测性问题

#### 7.4.1 指标暴露不完整

**问题**: 缺少 Prometheus 指标暴露

**缺失指标**:
- 请求延迟分布
- Provider 错误率
- 配额使用率
- 信用余额告警

**严重程度**: 🟠 中等

#### 7.4.2 分布式追踪支持有限

**问题**: 虽有 trace_id，但缺少 OpenTelemetry 集成

**影响**: 难以追踪跨服务调用链路

**严重程度**: 🟡 轻微

### 7.5 测试覆盖问题

#### 7.5.1 集成测试不足

**问题**: 大部分测试标记为 `#[ignore]`

**示例**: `crates/orthic-core/tests/trace_id_test.rs`

```rust
#[tokio::test]
#[ignore = "requires running server"]
async fn test_unique_trace_ids_integration() { ... }
```

**影响**: CI/CD 无法自动验证完整功能

**严重程度**: 🟠 中等

#### 7.5.2 缺少负载测试

**问题**: 无性能基准和压力测试

**影响**: 无法验证高并发场景表现

**严重程度**: 🟡 轻微

### 7.6 代码质量问题

#### 7.6.1 TODO/FIXME 未处理

多处代码有未完成标记：

```rust
// TODO: 实现流式 token 统计
// TODO: 添加重试计数器
```

**严重程度**: 🟡 轻微

#### 7.6.2 部分 Handler 实现为空

**示例**: `TokenizerHandler`, `CreditHandler` 等可能未完全实现

**严重程度**: 🟠 中等（取决于功能需求）

---

## 8. 改进建议

### 8.1 短期改进（1-2 周）

#### 8.1.1 修复上下文泄露

```rust
// 建议：使用 TTL 清理机制
impl EnterpriseHooks {
    fn cleanup_expired_contexts(&self) {
        let mut contexts = self.contexts.write().unwrap();
        let expired: Vec<_> = contexts.iter()
            .filter(|(_, ctx)| ctx.created_at.elapsed() > Duration::from_secs(300))
            .map(|(id, _)| id.clone())
            .collect();
        for id in expired {
            contexts.remove(&id);
        }
    }
}
```

#### 8.1.2 完善流式计费

```rust
async fn on_stream_chunk(&self, ctx: &HookContext, chunk: &Bytes) -> Result<(), HookError> {
    if let Some(pipeline_ctx) = self.get_context(&ctx.request_id) {
        // 解析 SSE chunk，累加 token
        if let Ok(parsed) = parse_sse_chunk(chunk) {
            pipeline_ctx.increment_output_tokens(parsed.tokens);
        }
    }
    Ok(())
}
```

#### 8.1.3 添加 Prometheus 指标

```rust
lazy_static! {
    static ref REQUEST_LATENCY: HistogramVec = register_histogram_vec!(
        "orthic_request_latency_seconds",
        "Request latency",
        &["provider", "model", "status"]
    ).unwrap();

    static ref QUOTA_USAGE: GaugeVec = register_gauge_vec!(
        "orthic_gateway_quota_usage_ratio",
        "Quota usage ratio",
        &["entity_type", "entity_id", "quota_type"]
    ).unwrap();
}
```

### 8.2 中期改进（1-2 月）

#### 8.2.1 引入分布式锁

```rust
// 使用 Redis Lua 脚本实现原子性检查
const CHECK_AND_INCREMENT: &str = r#"
    local current = redis.call('GET', KEYS[1]) or 0
    if tonumber(current) >= tonumber(ARGV[1]) then
        return 0
    end
    redis.call('INCR', KEYS[1])
    redis.call('EXPIRE', KEYS[1], ARGV[2])
    return 1
"#;
```

#### 8.2.2 统一错误类型

```rust
#[derive(Debug, thiserror::Error)]
pub enum Orthic GatewayError {
    #[error("Authentication failed: {0}")]
    Auth(#[from] AuthError),

    #[error("Quota exceeded: {0}")]
    Quota(#[from] QuotaError),

    #[error("Provider error: {0}")]
    Provider(#[from] ProviderError),

    #[error("Internal error: {0}")]
    Internal(#[from] anyhow::Error),
}
```

#### 8.2.3 配置热更新

```rust
// 定期刷新配置缓存
impl ConfigCache {
    async fn refresh_loop(self: Arc<Self>) {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            if let Ok(new_config) = self.store.load_config().await {
                *self.cache.write().await = new_config;
            }
        }
    }
}
```

### 8.3 长期改进（3-6 月）

#### 8.3.1 OpenTelemetry 集成

```rust
// tracing + opentelemetry
use tracing_opentelemetry::OpenTelemetryLayer;
use opentelemetry_otlp::WithExportConfig;

fn init_telemetry() -> Result<()> {
    let tracer = opentelemetry_otlp::new_pipeline()
        .tracing()
        .with_exporter(opentelemetry_otlp::new_exporter().tonic())
        .install_batch(opentelemetry::runtime::Tokio)?;

    tracing_subscriber::registry()
        .with(OpenTelemetryLayer::new(tracer))
        .init();
    Ok(())
}
```

#### 8.3.2 构建完整测试套件

```yaml
# .github/workflows/integration-tests.yml
jobs:
  integration:
    services:
      postgres:
        image: postgres:16
      redis:
        image: redis:7
    steps:
      - run: cargo test --test integration
```

#### 8.3.3 Secrets Manager 集成

```rust
#[async_trait]
pub trait SecretsManager: Send + Sync {
    async fn get_secret(&self, key: &str) -> Result<String>;
    async fn rotate_secret(&self, key: &str) -> Result<String>;
}

// AWS Secrets Manager / HashiCorp Vault 实现
```

---

## 9. 总结

### 9.1 架构评分

| 维度 | 评分 | 说明 |
|------|------|------|
| 可扩展性 | ⭐⭐⭐⭐⭐ | Hook 系统设计优秀 |
| 性能 | ⭐⭐⭐⭐ | 异步架构，但有优化空间 |
| 可靠性 | ⭐⭐⭐ | 错误处理和重试需改进 |
| 安全性 | ⭐⭐⭐⭐ | Key 哈希存储，但可增强 |
| 可观测性 | ⭐⭐⭐ | 基础日志有，指标待完善 |
| 可维护性 | ⭐⭐⭐⭐ | 代码结构清晰，文档待补充 |

### 9.2 优先级排序

| 优先级 | 问题 | 建议行动 |
|--------|------|----------|
| P0 | 流式计费不准确 | 实现 chunk token 统计 |
| P0 | 上下文内存泄露 | 添加 TTL 清理 |
| P1 | 缺少 Prometheus 指标 | 添加核心指标 |
| P1 | 分布式配额竞态 | Redis Lua 脚本 |
| P2 | 集成测试不足 | 构建测试套件 |
| P2 | 配置热更新 | 实现缓存刷新 |
| P3 | OpenTelemetry | 长期规划 |

### 9.3 整体评价

Orthic Gateway 是一个设计良好的企业级 LLM 网关：

**优点**:
- 分层架构清晰，core/gateway 分离
- Hook 系统提供极强的扩展性
- DAG 管道支持复杂业务逻辑
- 多租户和 BYOK 设计前瞻

**待改进**:
- 生产就绪性需要加强（监控、测试）
- 部分功能实现不完整
- 分布式场景考虑不足

整体而言，架构基础扎实，按照建议优先级逐步完善后可成为成熟的企业产品。

---

*文档版本: 1.0*
*生成日期: 2025-12-16*
*基于代码分支: feat/orthic-gateway-v2*
