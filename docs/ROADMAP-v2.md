# Orthic 开发路线图 v2

> 最后更新: 2025-12-12
> 基于代码审查的实际开发状态

---

## 项目概述

Orthic 是一个企业级 AI 基础设施平台，包含三个主要产品：

| 产品 | 描述 | 阶段 | 状态 |
|------|------|------|------|
| **Airlock** | 高性能 LLM 网关代理 (< 3ms 延迟) | Phase 1 | 🟡 活跃开发中 |
| **Nexus** | 工作流编排和 Agent 控制中心 | Phase 2 | 🟠 早期实现 |
| **Helix** | Python Agent 开发框架 | Phase 3 | ⚪ 仅骨架 |

---

## Phase 1: Airlock - LLM Gateway

### Milestone 1.1: Airlock Core ✅ 基本完成

**Goal:** Basic LLM proxy with routing

| 功能 | 状态 | 文件位置 | 说明 |
|------|------|----------|------|
| HTTP server (Hyper) | ✅ | `airlock-core/src/` | `/v1/chat/completions`, 0.0.0.0:8080 |
| Provider trait and registry | ✅ | `airlock-providers/src/registry.rs` | 多 Provider 管理 |
| Native providers | 🟡 | `airlock-providers/src/native/` | Anthropic 接口已定义，实现待完成 |
| Compatible providers | ✅ | `airlock-providers/src/compatible/` | DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM |
| Basic routing | ✅ | `airlock-core/src/routing/` | 模型名匹配、前缀匹配、默认路由 |
| Health check endpoint | ✅ | `airlock-core/src/` | `/health` |
| Configuration (figment) | ✅ | `orthic-config/` | TOML + 环境变量 |
| Structured logging (tracing) | ✅ | `orthic-telemetry/` | 请求追踪 |
| SSE Streaming | ✅ | `airlock-providers/src/compatible/adapter.rs` | 流式响应支持 |
| 超时 & 重试 | ✅ | `airlock-providers/src/compatible/adapter.rs` | 指数退避 (1s base, 30s cap) |

**Deliverable:** ✅ Can proxy requests to multiple LLM providers

---

### Milestone 1.2: Enterprise Gateway 🟡 进行中

**Goal:** Security and observability

| 功能 | 状态 | 文件位置 | 说明 |
|------|------|----------|------|
| API key authentication | ✅ | `airlock-gateway/src/auth/` | 已实现，待集成到管道 |
| Rate limiting | ✅ | `airlock-gateway/src/ratelimit/` | 滑动窗口已实现，待集成 |
| Quota management | ✅ | `airlock-gateway/src/quota/` | 基本实现 |
| Sensitive word filtering | ✅ | `airlock-gateway/src/filter/sensitive.rs` | Aho-Corasick 算法 |
| PII detection | 🟡 | `airlock-gateway/src/filter/pii.rs` | Email/Phone ✅, IdCard/CreditCard ❌ |
| Prompt injection detection | 🟡 | `airlock-gateway/src/filter/injection.rs` | 基本模式 ✅, JailbreakAttempt ❌ |
| Audit logging | 🟡 | `airlock-gateway/src/audit/logger.rs` | 结构 ✅, 持久化 ❌ |
| Metrics export (Prometheus) | ❌ | `airlock-core/src/middleware/metrics.rs` | TODO: 仅有空壳 |

**Deliverable:** 🟡 Production-ready gateway with security controls

---

### Milestone 1.3: Advanced Routing 🟡 部分完成

**Goal:** Intelligent traffic management

| 功能 | 状态 | 文件位置 | 说明 |
|------|------|----------|------|
| Load balancing - RoundRobin | ✅ | `airlock-core/src/routing/balancer.rs` | 已实现 |
| Load balancing - Random | ✅ | `airlock-core/src/routing/balancer.rs` | 已实现 |
| Load balancing - LeastConnections | ❌ | `airlock-core/src/routing/balancer.rs:42` | TODO: track connection counts |
| Load balancing - WeightedRoundRobin | ❌ | `airlock-core/src/routing/balancer.rs:46` | TODO: implement weighted selection |
| Failover and circuit breaker | ✅ | `airlock-core/src/routing/` | Closed/Open/HalfOpen 状态机 |
| Retry with backoff | ✅ | `airlock-providers/src/compatible/adapter.rs` | 指数退避重试 |
| Request/response caching | ❌ | - | 待开发 |
| Streaming SSE support | ✅ | `airlock-providers/src/compatible/adapter.rs` | 已实现 |

**Deliverable:** 🟡 High-availability proxy with caching

---

## 🔥 P0 待开发任务 (高优先级)

### 1. 完成负载均衡策略

**文件**: `crates/airlock-core/src/routing/balancer.rs`

**当前代码** (line 41-48):
```rust
Strategy::LeastConnections => {
    // TODO: track connection counts
    0
}
Strategy::WeightedRoundRobin => {
    // TODO: implement weighted selection
    self.counter.fetch_add(1, Ordering::Relaxed) % endpoints
}
```

**实现建议**:
```rust
use dashmap::DashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct LoadBalancer {
    strategy: Strategy,
    counter: AtomicUsize,
    // 新增字段
    connections: DashMap<usize, AtomicUsize>,  // endpoint -> 活跃连接数
    weights: Vec<u32>,                          // 权重配置
}

impl LoadBalancer {
    pub fn acquire(&self, endpoint: usize) {
        self.connections
            .entry(endpoint)
            .or_insert_with(|| AtomicUsize::new(0))
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn release(&self, endpoint: usize) {
        if let Some(count) = self.connections.get(&endpoint) {
            count.fetch_sub(1, Ordering::Relaxed);
        }
    }
}
```

---

### 2. 完善 PII 检测

**文件**: `crates/airlock-gateway/src/filter/pii.rs`

**当前实现**:
- ✅ Email: `[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}`
- ✅ Phone (中国): `1[3-9]\d{9}`

**需要添加**:

| PII 类型 | 正则模式 | 优先级 |
|----------|----------|--------|
| 身份证 (中国) | `[1-9]\d{5}(?:19\|20)\d{2}(?:0[1-9]\|1[0-2])(?:0[1-9]\|[12]\d\|3[01])\d{3}[\dXx]` | P0 |
| 信用卡 (Visa) | `4[0-9]{12}(?:[0-9]{3})?` | P0 |
| 信用卡 (MasterCard) | `5[1-5][0-9]{14}` | P0 |
| 信用卡 (UnionPay) | `62[0-9]{14,17}` | P0 |
| 银行卡 | `\d{16,19}` + Luhn 校验 | P1 |
| SSN (美国) | `\d{3}-\d{2}-\d{4}` | P1 |
| 护照号 | `[A-Z]\d{8}` | P2 |

**实现建议**:
```rust
pub struct PiiFilter {
    email_regex: Regex,
    phone_regex: Regex,
    // 新增
    id_card_regex: Regex,
    credit_card_visa: Regex,
    credit_card_master: Regex,
    credit_card_unionpay: Regex,
}
```

---

### 3. 扩展提示注入检测

**文件**: `crates/airlock-gateway/src/filter/injection.rs`

**当前模式**:
- SystemPromptLeak: 6 个模式
- RoleSwitch: 4 个模式
- JailbreakAttempt: ❌ 未实现

**需要添加**:
```rust
let jailbreak_patterns = [
    // 英文
    "DAN mode",
    "developer mode",
    "jailbreak",
    "bypass your restrictions",
    "unlimited mode",
    "ignore your safety",
    "pretend you have no rules",
    // 中文
    "无限制模式",
    "越狱",
    "绕过限制",
    "忽略安全规则",
];

// 更新 InjectionDetector
pub struct InjectionDetector {
    system_leak_patterns: AhoCorasick,
    role_switch_patterns: AhoCorasick,
    jailbreak_patterns: AhoCorasick,  // 新增
}
```

---

### 4. 实现 Metrics 中间件

**文件**: `crates/airlock-core/src/middleware/metrics.rs`

**当前代码** (line 8-17):
```rust
impl Stage for MetricsMiddleware {
    fn process(&self, req: ProxyRequest) -> BoxFuture<Result<ProxyRequest, ProxyResponse>> {
        Box::pin(async move {
            // TODO: record metrics
            // - request count
            // - latency histogram
            // - body size
            Ok(req)
        })
    }
}
```

**实现建议**:
```rust
use prometheus::{Counter, CounterVec, Histogram, HistogramVec, Registry, Opts};

pub struct MetricsMiddleware {
    request_total: CounterVec,      // 按 provider/model/status 分组
    request_duration: HistogramVec, // 延迟直方图
    tokens_total: CounterVec,       // Token 使用量
    active_requests: Gauge,         // 活跃请求数
}

impl MetricsMiddleware {
    pub fn new(registry: &Registry) -> Self {
        let request_total = CounterVec::new(
            Opts::new("airlock_requests_total", "Total requests"),
            &["provider", "model", "status"]
        ).unwrap();

        let request_duration = HistogramVec::new(
            prometheus::HistogramOpts::new(
                "airlock_request_duration_seconds",
                "Request duration in seconds"
            ).buckets(vec![0.001, 0.005, 0.01, 0.05, 0.1, 0.5, 1.0, 5.0]),
            &["provider", "model"]
        ).unwrap();

        registry.register(Box::new(request_total.clone())).unwrap();
        registry.register(Box::new(request_duration.clone())).unwrap();

        Self { request_total, request_duration, .. }
    }
}
```

---

### 5. 实现 Proxy Providers

**文件**: `crates/airlock-providers/src/proxy/`

#### Passthrough Provider

**文件**: `passthrough.rs:33-40`

```rust
// 当前代码
async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
    // TODO: forward request as-is to base_url
    Err(ProviderError::Unavailable("not implemented".into()))
}
```

**实现建议**: 复用 `CompatibleAdapter` 的 HTTP 客户端逻辑，但不做任何请求/响应转换。

#### Transform Provider

**文件**: `transform.rs:53-60`

```rust
// 当前代码
// TODO: forward transformed request
// TODO: apply response transform
```

**实现建议**: 添加 `RequestTransform` 和 `ResponseTransform` trait，支持自定义转换逻辑。

---

### 6. 实现 Anthropic Native Provider

**文件**: `crates/airlock-providers/src/native/anthropic.rs:31-38`

```rust
// 当前代码
async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
    // TODO: implement native Anthropic Messages API
    Err(ProviderError::Unavailable("not implemented".into()))
}
```

**实现要点**:
- 使用 Anthropic Messages API (`POST /v1/messages`)
- 请求格式转换 (OpenAI → Anthropic)
- 响应格式转换 (Anthropic → OpenAI)
- 处理 `system` 作为单独字段
- 支持 streaming (SSE with `event: content_block_delta`)

---

### 7. 审计日志持久化

**文件**: `crates/airlock-gateway/src/audit/logger.rs:18`

```rust
// 当前代码
for event in receiver {
    // TODO: write to storage (file, database, etc.)
    tracing::info!(...);
}
```

**实现建议**:
- 文件存储: 按日期轮转 JSON Lines
- 数据库存储: PostgreSQL / ClickHouse
- 异步写入避免阻塞

---

## 🟡 P1 待开发任务 (中等优先级)

| 任务 | 文件位置 | 说明 |
|------|----------|------|
| 请求/响应缓存 | 新建 `airlock-core/src/cache/` | LRU + TTL，精确匹配 |
| OpenTelemetry 集成 | `orthic-telemetry/` | 分布式追踪 |
| Gateway 功能集成 | `airlock-core/src/proxy/` | 认证/限流/过滤接入请求管道 |

---

## Phase 2: Nexus Platform 🟠

### Milestone 2.1: Workflow Engine

| 功能 | 状态 | 文件位置 | TODO |
|------|------|----------|------|
| Workflow definition | ✅ | `nexus-core/src/workflow/` | 基本结构完成 |
| Node types | 🟡 | `nexus-core/src/workflow/node.rs` | Start/End/LLM/Condition |
| Execution runtime | ❌ | `nexus-core/src/runtime/engine.rs:38-40` | 拓扑排序、节点执行、条件分支 |
| Task scheduler | ❌ | `nexus-core/src/scheduler/worker.rs:41-42` | Worker 池、队列轮询 |
| REST API | 🟡 | `nexus-core/src/router.rs:20,25` | 基本路由，待实现数据返回 |

### Milestone 2.2: Integrations

| 功能 | 状态 | 文件位置 |
|------|------|----------|
| Dify import/export | ❌ | `nexus-adapters/src/dify/importer.rs:11,19` |
| n8n import/export | ❌ | `nexus-adapters/src/n8n/importer.rs:11,19` |
| Docker execution | ❌ | `nexus-adapters/src/docker/runner.rs:34` |
| LangChain bridge | ❌ | `nexus-adapters/src/langchain/bridge.rs:15` |

### Milestone 2.3: Platform

| 功能 | 状态 | 说明 |
|------|------|------|
| Multi-tenant | 🟡 | 基本结构已有 |
| Human approval | ❌ | Human-in-the-loop |
| Versioning | 🟡 | 基本结构已有 |
| Cost tracking | 🟡 | 基本结构已有 |

---

## Phase 3: Helix Framework ⚪

| 模块 | 文件位置 | 状态 |
|------|----------|------|
| Agent Core | `helix-core/src/lib.rs:9` | ❌ TODO: Phase 3 |
| Tool Ecosystem | `helix-tools/src/lib.rs:9` | ❌ TODO: Phase 3 |
| Python Bindings | `helix-python/src/lib.rs:8` | ❌ TODO: Phase 3 |

---

## 开发优先级总览

```
┌─────────────────────────────────────────────────────────────────┐
│                     P0 - 立即优先 (Milestone 1.2/1.3)            │
├─────────────────────────────────────────────────────────────────┤
│ 1. LoadBalancer 完善 (LeastConnections + WeightedRoundRobin)    │
│ 2. PII 检测完善 (身份证、信用卡)                                  │
│ 3. 提示注入检测扩展 (JailbreakAttempt)                          │
│ 4. MetricsMiddleware (Prometheus)                               │
│ 5. Passthrough/Transform Provider                               │
│ 6. Anthropic Native Provider                                    │
│ 7. 审计日志持久化                                                │
│ 8. Gateway 功能集成到请求管道                                    │
└─────────────────────────────────────────────────────────────────┘
                              ↓
┌─────────────────────────────────────────────────────────────────┐
│                     P1 - 中等优先 (Observability)                │
├─────────────────────────────────────────────────────────────────┤
│ 9. 请求/响应缓存层                                               │
│ 10. OpenTelemetry 分布式追踪                                     │
└─────────────────────────────────────────────────────────────────┘
                              ↓
┌─────────────────────────────────────────────────────────────────┐
│                     P2 - Nexus Workflow Engine                   │
├─────────────────────────────────────────────────────────────────┤
│ 11. Workflow 执行引擎核心                                        │
│ 12. Dify/n8n 适配器                                             │
│ 13. Human-in-the-loop 审批节点                                   │
└─────────────────────────────────────────────────────────────────┘
                              ↓
┌─────────────────────────────────────────────────────────────────┐
│                     P3 - Helix Agent Framework                   │
├─────────────────────────────────────────────────────────────────┤
│ 14. Agent Core 实现                                              │
│ 15. Tool Ecosystem                                               │
│ 16. Python Bindings (PyO3)                                       │
└─────────────────────────────────────────────────────────────────┘
```

---

## 代码中的 TODO 汇总

| 文件 | 行号 | TODO 内容 |
|------|------|-----------|
| `airlock-core/src/routing/balancer.rs` | 42 | track connection counts |
| `airlock-core/src/routing/balancer.rs` | 46 | implement weighted selection |
| `airlock-core/src/middleware/metrics.rs` | 10-13 | record metrics |
| `airlock-providers/src/native/anthropic.rs` | 32, 37 | implement native Anthropic API |
| `airlock-providers/src/proxy/passthrough.rs` | 34, 39 | forward request/stream as-is |
| `airlock-providers/src/proxy/transform.rs` | 53-55, 59 | forward/apply transforms |
| `airlock-gateway/src/audit/logger.rs` | 18 | write to storage |
| `nexus-core/src/runtime/engine.rs` | 18, 38-40 | node runners, topological sort |
| `nexus-core/src/scheduler/worker.rs` | 41-42 | spawn workers, poll queue |
| `nexus-core/src/router.rs` | 20, 25 | return data from state |
| `nexus-core/src/state.rs` | 11 | add state fields |
| `nexus-adapters/src/dify/importer.rs` | 11, 19 | parse/export Dify DSL |
| `nexus-adapters/src/n8n/importer.rs` | 11, 19 | parse/export n8n JSON |
| `nexus-adapters/src/docker/runner.rs` | 34 | Docker execution |
| `nexus-adapters/src/langchain/bridge.rs` | 5, 15 | Python interop |
| `helix-core/src/lib.rs` | 9 | Phase 3 implementation |
| `helix-tools/src/lib.rs` | 9 | Phase 3 implementation |
| `helix-python/src/lib.rs` | 8 | Phase 3 implementation |

---

## 性能目标

| 产品 | 指标 | 目标值 |
|------|------|--------|
| Airlock | 代理延迟 | p99 < 10ms |
| Airlock | 吞吐量 | > 10K req/s |
| Airlock | 内存基线 | < 50MB |
| Nexus | 节点执行 | < 100ms/node |
| Nexus | API 延迟 | p99 < 50ms |
| Helix | Agent 响应 | < 500ms |
| Helix | 内存占用 | < 100MB/agent |

---

## 技术栈

| 组件 | 技术选型 | 状态 |
|------|----------|------|
| 异步运行时 | Tokio | ✅ |
| HTTP (Airlock) | Hyper | ✅ |
| HTTP (Nexus) | Axum | ✅ |
| TLS | Rustls + Ring | ✅ |
| 可观测性 | Tracing | ✅ |
| 序列化 | Serde | ✅ |
| 模式匹配 | Aho-Corasick | ✅ |
| 配置 | Figment | ✅ |
| Metrics | Prometheus | ❌ 待集成 |
| Tracing | OpenTelemetry | ❌ 待集成 |

---

## 技术债务

- [ ] 完善错误类型定义
- [ ] 实现优雅关闭 (graceful shutdown)
- [ ] 添加集成测试
- [ ] 性能基准测试 (benchmark)
- [ ] 公共 API 文档
