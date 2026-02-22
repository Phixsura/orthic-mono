# Orthic 后端技术文档

> 基于源码的详尽后端架构文档，涵盖项目配置、请求全链路、前后端交互、OpenAPI Schema 约束。

---

## 目录

1. [项目概览与架构](#1-项目概览与架构)
2. [配置系统](#2-配置系统)
3. [Gateway 请求全链路](#3-gateway-请求全链路)
4. [认证与授权](#4-认证与授权)
5. [Console 管理 API](#5-console-管理-api)
6. [存储层与数据模型](#6-存储层与数据模型)
7. [路由协议 (RouteConfig YAML)](#7-路由协议-routeconfig-yaml)
8. [OpenAPI 与类型安全管线](#8-openapi-与类型安全管线)
9. [配额与限流](#9-配额与限流)
10. [计费系统](#10-计费系统)
11. [内容安全与护栏](#11-内容安全与护栏)
12. [Provider 适配与请求转发](#12-provider-适配与请求转发)
13. [响应缓存](#13-响应缓存)
14. [Webhook 与预警](#14-webhook-与预警)
15. [反馈、合成流量与仪表盘](#15-反馈合成流量与仪表盘)
16. [安全架构](#16-安全架构)
17. [错误处理](#17-错误处理)
18. [可观测性](#18-可观测性)
19. [多租户体系](#19-多租户体系)

---

## 1. 项目概览与架构

### 1.1 项目定位

Orthic 是一个企业级 LLM 网关，使用 Rust 构建，提供高性能、低延迟的 LLM 请求代理，同时集成认证、配额管理、计费、内容安全护栏等企业级能力。

### 1.2 技术栈

| 领域 | 技术选型 |
|------|---------|
| 语言 | Rust (2021 edition) |
| 异步运行时 | Tokio |
| HTTP 框架 | Hyper 1.x (Gateway), Axum (Console) |
| 数据库 | PostgreSQL (SQLx 0.8) |
| 缓存 | Redis + Moka (内存 L1) |
| 可观测性 | OpenTelemetry, Prometheus, tracing |
| 加密 | AES-256-GCM (aes-gcm), HMAC-SHA256 |
| TLS | rustls |
| 前端 | React 18 + TypeScript + Vite + Tailwind CSS |

### 1.3 Crate 依赖关系

```
Layer 1: Gateway（核心代理 + 管线）
├── orthic-gateway       # HTTP 代理、DAG 管线、认证、配额、计费、护栏
└── orthic-providers     # LLM 适配器（OpenAI 兼容 + Anthropic 原生）

Layer 2: Infrastructure（基础设施）
├── orthic-storage       # PostgreSQL + Redis 缓存 + 加密
└── orthic-telemetry     # 日志宏、Prometheus 指标、分布式追踪

Layer 3: Management（管理）
├── orthic-console       # 管理后台 REST API (Axum)
├── orthic-user          # 用户/认证管理 (JWT, Session)
├── orthic-common        # 共享类型、错误码、LogId、定价
├── orthic-route-protocol # 路由配置协议类型
└── decryption-sidecar   # 安全密钥解密 Sidecar (gRPC)
```

### 1.4 工作区目录结构

```
orthic/
├── crates/
│   ├── orthic-gateway/          # 核心网关
│   │   ├── src/
│   │   │   ├── main.rs          # 入口点
│   │   │   ├── config.rs        # 配置结构
│   │   │   ├── gateway.rs       # GatewayService
│   │   │   ├── forwarder.rs     # 请求转发 (DynamicForwarder)
│   │   │   ├── core/proxy/      # 代理核心
│   │   │   ├── hooks/           # 生命周期钩子
│   │   │   ├── pipeline/        # DAG 管线框架 + Handler
│   │   │   ├── auth/            # API Key 认证
│   │   │   ├── routing/         # 路由策略 (5 种)
│   │   │   ├── quota/           # 配额管理 (Redis Lua)
│   │   │   ├── filter/          # 内容过滤 (PII, 注入检测)
│   │   │   └── sidecar/         # 解密 Sidecar 通信
│   │   └── config/              # YAML 配置文件
│   ├── orthic-providers/        # LLM Provider 适配
│   ├── orthic-console/          # 管理 API
│   │   └── src/
│   │       ├── api/             # HTTP Handler (Axum)
│   │       ├── dto/             # 请求/响应 DTO
│   │       ├── service/         # 业务逻辑层
│   │       └── middleware/      # JWT 认证、Workspace 提取
│   ├── orthic-storage/          # 持久层
│   │   └── src/
│   │       ├── store.rs         # SQL 操作
│   │       ├── cached.rs        # 两级缓存
│   │       ├── models/          # 数据库实体
│   │       ├── encryption/      # AES-256-GCM 加密
│   │       └── migrations/      # SQL 迁移脚本
│   ├── orthic-common/           # 共享类型
│   ├── orthic-telemetry/        # 遥测宏与指标
│   ├── orthic-user/             # 用户管理
│   └── orthic-route-protocol/   # 路由配置类型
├── apps/
│   └── orthic-dashboard/        # React 管理面板
│       ├── src/api/             # API 客户端
│       ├── openapi-console.json # 生成的 OpenAPI 规范
│       └── package.json         # 前端脚本
└── config/                      # 全局配置模板
    ├── orthic.development.yaml
    ├── orthic.release.yaml
    └── orthic.example.yaml
```

---

## 2. 配置系统

### 2.1 加载优先级

Orthic 使用 **Figment** 库实现三层配置合并，优先级从高到低：

```
1. 环境变量       ORTHIC__SECTION__KEY      (最高优先级)
2. 配置文件       --config 参数 或 ORTHIC_CONFIG 环境变量
3. 编译时内嵌     debug → orthic.development.yaml
                  release → orthic.release.yaml
```

加载逻辑位于 `crates/orthic-gateway/src/config.rs`，流程为：首先加载编译时内嵌的默认配置，然后合并用户指定的 YAML 文件，最后用环境变量覆盖。

### 2.2 环境变量映射

使用 `ORTHIC__` 前缀，双下划线 `__` 分隔层级：

| 环境变量 | 映射到 |
|---------|--------|
| `ORTHIC__SERVER__PORT=9090` | `server.port = 9090` |
| `ORTHIC__DATABASE__URL=postgres://...` | `database.url` |
| `ORTHIC__REDIS__URL=redis://...` | `redis.url` |
| `ORTHIC__ENCRYPTION__MASTER_KEY=...` | `encryption.master_key` |
| `ORTHIC__LOGGING__LEVEL=debug` | `logging.level = "debug"` |

### 2.3 Gateway 配置结构

Gateway 的 `Config` 结构（定义于 `crates/orthic-gateway/src/config.rs`）包含以下配置段：

| 配置段 | 说明 |
|--------|------|
| `env` | 环境标识："development" 或 "production" |
| `region` | 区域设置（货币、时区） |
| `server` | 服务监听地址和端口 |
| `database` | PostgreSQL 连接池配置 |
| `redis` | Redis 连接配置 |
| `quota` | 配额算法配置（fixed_window / token_bucket） |
| `logging` | 日志级别和格式 |
| `audit` | 审计日志（写入模式、输出目标） |
| `signature` | HMAC 签名验证配置 |
| `encryption` | Provider API Key 加密配置 |
| `metrics` | Prometheus 指标端口 |
| `tracing` | 分布式追踪配置 |
| `http_client` | 上游连接池、超时、HTTP/2 设置 |
| `filter` | 内容过滤（PII、注入检测） |
| `sidecar` | 解密 Sidecar gRPC 地址 |

### 2.4 Console 配置结构

Console 的 `Config` 结构（定义于 `crates/orthic-console/src/config.rs`）包含以下配置段：

| 配置段 | 说明 |
|--------|------|
| `server` | 监听地址（默认 0.0.0.0:3002） |
| `database` | PostgreSQL 连接配置 |
| `redis` | Redis 连接配置 |
| `jwt` | JWT 验证配置（密钥、算法） |
| `cors` | 跨域设置 |
| `worker` | 后台工作者配置 |
| `victoriametrics` | 指标后端连接 |
| `encryption` | Provider Key 加密配置 |

### 2.5 配置示例 (YAML)

```yaml
# config/orthic.example.yaml

env: production

server:
  host: "0.0.0.0"
  port: 8080

database:
  url: "postgres://localhost:5432/orthic"
  max_connections: 50
  min_connections: 5

redis:
  url: "redis://localhost:6379"

quota:
  algorithm: fixed_window          # 或 "token_bucket"
  token_bucket:
    burst_divisor: 6.0

encryption:
  enabled: true
  dek_strategy: single             # 或 "organization"
  master_key_source: config        # 或 "file"
  master_key: "YOUR_BASE64_KEY"

logging:
  level: info
  format: json                     # 或 "pretty"

metrics:
  enabled: true
  port: 9090

audit:
  enabled: true
  write_mode: guaranteed           # 或 "best_effort"
  output: database                 # 或 "stdout", "file"

http_client:
  pool:
    max_idle_per_host: 32
    idle_timeout_secs: 90
  timeout:
    connect_ms: 5000
    request_ms: 60000
  http2:
    enabled: true
    keep_alive_interval_secs: 20
```

---

## 3. Gateway 请求全链路

### 3.1 服务启动流程

```
main() [main.rs]
│
├─ 1. 加载配置 (Figment: 内嵌 → 文件 → 环境变量)
├─ 2. 初始化遥测 (OpenTelemetry / 基础日志)
├─ 3. 初始化 Prometheus 指标
├─ 4. 验证配置合法性
├─ 5. 连接 PostgreSQL (SQLx 连接池)
├─ 6. 连接 Redis
├─ 7. 创建 GatewayCache (Moka L1 + Redis L2)
├─ 8. 初始化加密服务 (AES-256-GCM)
├─ 9. 初始化 Sidecar (gRPC 解密客户端)
├─ 10. 构建 GatewayService
│      ├─ EnterpriseHooks (含 PipelineProcessor)
│      ├─ ProxyService<EnterpriseHooks>
│      └─ FeedbackHandler
├─ 11. 创建 GatewayServer (TcpListener)
└─ 12. 启动服务 (accept 循环)
```

### 3.2 HTTP 路由

Gateway 只暴露极少量端点：

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/health` | 健康检查 |
| `POST` | `/v1/chat/completions` | LLM 聊天补全代理 |
| `*` | `*` | 404 |

### 3.3 请求处理流程 (完整链路)

```
客户端请求
  │
  ▼
┌─────────────────────────────────────────────────┐
│ GatewayServer                                    │
│  ├─ TcpListener.accept()                         │
│  ├─ 为每个连接 spawn 异步任务                      │
│  └─ HTTP/1.1 hyper handler                       │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────┐
│ GatewayService                                   │
│  ├─ 提取 LogId (唯一请求追踪 ID)                  │
│  ├─ 路径路由 → chat handler                       │
│  └─ 添加响应头 (X-Log-Id, CORS)                  │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────┐
│ 请求头提取                                        │
│  ├─ Authorization: Bearer sk-air-...  (API Key)  │
│  ├─ x-signature / x-signature-timestamp          │
│  │   / x-signature-nonce           (HMAC 签名)   │
│  ├─ X-Forwarded-For               (客户端 IP)    │
│  ├─ x-cache-enabled / x-cache-read               │
│  │   / x-cache-save / x-cache-seed (缓存控制)    │
│  ├─ x-session-id / x-trace-id                    │
│  │   / x-parent-span-id           (会话追踪)     │
│  ├─ traceparent                    (W3C 分布式)   │
│  └─ X-Orthic-Meta-*               (自定义元数据)  │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────┐
│ EnterpriseHooks                                  │
│  ├─ 初始化 PipelineContext                        │
│  ├─ 存储 API Key、Client IP、Session 信息         │
│  └─ 触发 DAG Pipeline →                          │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
┌═══════════════════════════════════════════════════┐
║              DAG Pipeline 执行                    ║
║                                                   ║
║  Phase 1: pre_request_auth (顺序)                 ║
║  └─ AuthHandler: API Key 验证 + 路由解析           ║
║                                                   ║
║  Phase 2: pre_request_provider_key (顺序)          ║
║  └─ ProviderKeyHandler: 多密钥轮询选择             ║
║                                                   ║
║  Phase 3: pre_request_security (并行)              ║
║  ├─ SignatureHandler: HMAC-SHA256 签名验证          ║
║  ├─ InjectionHandler: 提示注入检测                  ║
║  └─ InputGuardrailHandler: Webhook 输入过滤         ║
║                                                   ║
║  Phase 4: pre_request_policy (顺序)                ║
║  └─ PolicyHandler: 策略规则评估                     ║
║                                                   ║
║  Phase 5: pre_forward_cache (可选, 可短路)          ║
║  └─ CacheLookupHandler: 响应缓存查找               ║
║                                                   ║
║  Phase 6: pre_request_token_limit (顺序)           ║
║  └─ TokenLimitHandler: 最大 Token 验证              ║
║                                                   ║
║  Phase 7: pre_request_quota_check (顺序)           ║
║  └─ QuotaHandler: RPM/TPM/TPD 配额检查             ║
║                                                   ║
║  Phase 8: pre_request_billing (顺序)               ║
║  └─ BillingHandler: 信用额度检查 (Platform 模式)    ║
║                                                   ║
║  Phase 9: pre_forward_audit (顺序)                 ║
║  └─ AuditHandler: 请求审计日志                      ║
║                                                   ║
║  ═══════════ 转发至 LLM Provider ═══════════      ║
║                                                   ║
║  Phase 10: post_response_* (并行, 非致命)           ║
║  ├─ TokenizerHandler: 统计实际 Token 数             ║
║  ├─ BillingHandler: 扣减信用额度                    ║
║  ├─ UsageHandler: 记录使用量指标                    ║
║  ├─ ResponseTransformHandler: 响应修改              ║
║  ├─ OutputGuardrailHandler: 输出内容过滤             ║
║  ├─ CacheStoreHandler: 缓存响应                    ║
║  └─ AuditHandler: 响应审计日志                      ║
║                                                   ║
╚═══════════════════════════════════════════════════╝
                          │
                          ▼
┌─────────────────────────────────────────────────┐
│ 请求转发 (DynamicForwarder)                       │
│  ├─ 解密 Provider API Key (Sidecar / 本地)        │
│  ├─ 构建上游请求 (设置 Authorization 头)           │
│  ├─ HTTP/2 连接池发送                              │
│  ├─ 支持 Streaming SSE                            │
│  └─ Mock Provider 支持 (internal://mock)          │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
              返回响应给客户端
```

### 3.4 Pipeline 框架核心概念

#### Handler 特性

每个 Handler 实现 `Handler<Ctx>` trait，包含以下方法：

| 方法 | 说明 |
|------|------|
| `name()` | 返回 Handler 名称（用于日志和指标） |
| `handle()` | 核心处理逻辑，返回 `Result<(), OrthicError>` |
| `on_success()` | 成功后的回调（可选） |
| `on_error()` | 失败后的回调（可选） |
| `required()` | 是否为必须步骤，默认 `true`；为 `false` 时 Handler 失败不会中断 Pipeline |

#### Pipeline 层级

```
Pipeline
  ├── Phase (顺序 | 并行)
  │     ├── Step (逻辑分组)
  │     │     └── Handler (处理单元)
```

#### PipelineContext 设计

PipelineContext（定义于 `crates/orthic-gateway/src/pipeline/dag/context.rs`）使用**内部可变性**模式，所有 Handler 通过不可变引用 `&PipelineContext` 访问上下文。

**字段分类**：

| 类型 | 用途 | 示例字段 |
|------|------|---------|
| OnceLock | 一次写入字段 | api_key, auth, request |
| Atomic* | 并发安全计数器 | input_tokens, output_tokens, provider_cost |
| DashMap | 类型擦除的自定义扩展 | 任意 Handler 存取的自定义数据 |

这种设计允许并行 Phase 中多个 Handler 安全并发操作同一上下文，无需互斥锁。

#### 各 Handler 详细说明

| Handler | Phase | 执行模式 | 核心职责 | required |
|---------|-------|---------|---------|----------|
| AuthHandler | 1 (auth) | 顺序 | API Key 哈希查找、路由解析、RouteAuthContext 构建 | 是 |
| ProviderKeyHandler | 2 (provider_key) | 顺序 | 多密钥选择（5 种策略）、配额感知选择 | 是 |
| SignatureHandler | 3 (security) | 并行 | HMAC-SHA256 验签、Nonce 防重放 | 是 |
| InjectionHandler | 3 (security) | 并行 | 100+ 模式的提示注入检测 (Aho-Corasick) | 是 |
| InputGuardrailHandler | 3 (security) | 并行 | PII/敏感词/Webhook/审核 5 级检查 | 是 |
| PolicyHandler | 4 (policy) | 顺序 | 策略条件评估，支持 all/any 模式 | 是 |
| CacheLookupHandler | 5 (cache) | 顺序 | L1+L2 缓存查找，命中时短路跳过转发 | 否 |
| TokenLimitHandler | 6 (token_limit) | 顺序 | max_input_tokens / max_output_tokens 验证 | 是 |
| QuotaHandler | 7 (quota) | 顺序 | RPM/TPM/TPD/RPD Redis 计数器检查 | 是 |
| BillingHandler | 8 (billing) | 顺序 | 信用余额预检（Platform 模式） | 是 |
| AuditHandler | 9 (audit) | 顺序 | 请求审计日志写入 | 否 |
| TokenizerHandler | 10 (post) | 并行 | 统计实际 Token 用量 | 否 |
| BillingHandler | 10 (post) | 并行 | 实际成本计算与信用扣减 | 否 |
| UsageHandler | 10 (post) | 并行 | 写入 usage_records 表和 Prometheus 指标 | 否 |
| ResponseTransformHandler | 10 (post) | 并行 | 响应字段过滤、免责声明注入 | 否 |
| OutputGuardrailHandler | 10 (post) | 并行 | 输出 PII 检测与脱敏 | 否 |
| CacheStoreHandler | 10 (post) | 并行 | 缓存响应（指数退避重试） | 否 |

### 3.5 Provider 适配

| Provider | 模式 | 说明 |
|----------|------|------|
| OpenAI | compatible | 直接兼容，请求透传 |
| Anthropic | native | 请求/响应格式转换（见第 12 章） |
| DeepSeek | compatible | OpenAI 兼容 |
| Zhipu (智谱) | compatible | OpenAI 兼容 |
| Moonshot (月之暗面) | compatible | OpenAI 兼容 |
| Qwen (通义千问) | compatible | OpenAI 兼容 |
| Ollama | compatible | 本地部署 |
| TGI / vLLM | compatible | 自托管推理 |

### 3.6 连接池与转发

DynamicForwarder（`crates/orthic-gateway/src/forwarder.rs`）负责将请求转发到 LLM Provider。

**连接池配置**：

| 参数 | 默认值 | 说明 |
|------|--------|------|
| `max_idle_per_host` | 32 | 每个上游主机最大空闲连接数 |
| `idle_timeout_secs` | 90 | 空闲连接超时 |
| `connect_ms` | 5000 | 连接超时 |
| `request_ms` | 60000 | 请求超时 |
| HTTP/2 keep-alive | 20s | 间隔和超时 |

支持 HTTP/1.1 和 HTTP/2（ALPN 协商），以及 Streaming SSE 响应。

---

## 4. 认证与授权

### 4.1 Gateway API Key 认证

**触发位置**: AuthHandler（Pipeline Phase 1）

**认证流程**:

```
1. 提取 API Key: Authorization: Bearer sk-air-xxxxxxxx
        │
        ▼
2. 哈希 Key: SHA-256 哈希（明文不存储）
        │
        ▼
3. 缓存查找
   ├─ Moka L1 命中 → 返回
   └─ L1 未命中 → PostgreSQL 查询 → 回填 L1
        │
        ▼
4. 验证: enabled == true && 未过期
        │
        ▼
5. 解析 model 字段: "finance-bot" 或 "finance-bot:dev"
   ├─ route_name = "finance-bot"
   └─ tag = "dev" (默认 "latest")
        │
        ▼
6. 解析路由配置
   ├─ 检查 api_key.allowed_route_ids 权限
   └─ 获取 RouteConfig (解析 YAML)
        │
        ▼
7. 选择路由目标: 根据 RoutingStrategy
   ├─ Single:     固定第一个目标
   ├─ Fallback:   按优先级依次尝试
   ├─ Weighted:   按权重随机分配
   ├─ RoundRobin: 轮询
   └─ Smart:      基于延迟/错误率/成本
        │
        ▼
8. 解析 Provider + Model
        │
        ▼
9. 构建 RouteAuthContext → 存入 PipelineContext
```

**RouteAuthContext** 包含完整的认证上下文信息：API Key 实体、Route 实体、RouteConfig（含解析后的 YAML）、Provider 信息、选定的路由目标、以及可选的 ProviderKey。

### 4.2 Smart 路由算法

Smart 路由使用**指数移动平均 (EMA)** 跟踪每个 Provider 目标的性能指标，并根据优化目标自动选择最优目标。

**跟踪指标**：

| 指标 | 说明 | 评分范围 |
|------|------|---------|
| 延迟 | 平均响应时间 (ms) | 0-10000ms → 归一化到 1.0-0.0 |
| 成本 | 每千 Token 成本（微分） | 0-$100/1K → 归一化到 1.0-0.0 |
| 错误率 | 失败请求百分比 | 0-100% → 归一化到 1.0-0.0 |
| 请求总数 | 用于冷启动检测 | < 10 次获得探索奖励 |

**EMA 配置**：平滑因子 α = 0.1（约 10 个样本平滑），冷启动阈值 10 个请求，探索奖励 0.15。

**优化目标**：

| 目标 | 权重公式 |
|------|---------|
| cost | 仅成本评分 |
| latency | 仅延迟评分 |
| quality | 仅质量评分 (1 - 错误率) |
| balanced | 40% 延迟 + 30% 成本 + 30% 质量 |

**约束过滤**：可配置 `max_latency_ms` 和 `max_cost_per_1k` 硬约束，超出的 Provider 直接排除。冷启动 Provider（< 10 请求）不被约束过滤，以确保新 Provider 有机会被测试。

### 4.3 Console JWT 认证

**触发位置**: require_auth_middleware（Axum 中间件）

**JWT 算法**: RS256（生产环境）或 HS256（开发环境）

**Token 类型**:

| 类型 | 有效期 | 用途 |
|------|-------|------|
| Access Token | 5 分钟 | API 请求认证 |
| Refresh Token | 7 天 | 刷新 Access Token |

**JWT Claims 字段**:

| 字段 | 类型 | 说明 |
|------|------|------|
| `sub` | String | 用户 ID |
| `iss` | String | 签发者 ("orthic-user") |
| `aud` | Option<String> | 受众 |
| `exp` | i64 | 过期时间 (Unix 时间戳) |
| `iat` | i64 | 签发时间 |
| `nbf` | i64 | 生效时间 |
| `jti` | String | JWT ID (用于黑名单) |
| `email` | String | 用户邮箱 |
| `org_id` | Option<String> | 组织 ID |
| `workspace_id` | Option<String> | 工作空间 ID |
| `roles` | Vec<String> | 角色列表 |
| `sid` | Option<String> | 会话 ID |
| `claims_version` | i64 | 版本号 (陈旧检测，允许即时失效) |

### 4.4 RBAC 权限模型

**内置角色（层级式）**：

| 角色 | 范围 | 权限数 | 说明 |
|------|------|-------|------|
| `super_admin` | 系统级 | 23 | 全平台管理员，所有权限 |
| `owner` | 组织级 | 22 | 组织创建者，除 SSO 管理外所有权限 |
| `admin` | 组织级 | 14 | 用户/端点/密钥/Provider CRUD + 团队管理 + 审计读取 |
| `member` | 组织级 | 6 | 读取用户/端点、创建密钥、使用端点 |
| `viewer` | 组织级 | 4 | 只读：用户/端点/Provider/计费 |
| `custom` | 组织级 | 自定义 | 零默认权限，按需配置 |

**权限分类（共 23 种）**：

| 分类 | 权限列表 |
|------|---------|
| 用户管理 | user.create, user.read, user.update, user.delete |
| 端点管理 | endpoint.create, endpoint.read, endpoint.update, endpoint.delete, endpoint.use |
| API Key 管理 | api_key.create, api_key.read, api_key.delete |
| Provider 管理 | provider.create, provider.read, provider.update, provider.delete |
| 团队管理 | team.manage |
| 角色管理 | role.manage |
| SSO 管理 | sso.manage |
| 审计与计费 | audit.read, billing.read, billing.manage |
| 设置 | settings.read, settings.update |

**角色作用域**：system（平台级）、organization（组织级）、project（项目级）、resource（资源级），支持向下继承。

### 4.5 Console 中间件链

请求在到达 API Handler 之前，会依次通过以下中间件：

```
HTTP 请求
  │
  ├─ 1. request_logging_middleware
  │     ├─ 生成 LogId（唯一请求追踪 ID）
  │     ├─ 提取请求信息（方法、路径、IP、User-Agent）
  │     ├─ 记录请求体（JSON，前 16KB）
  │     ├─ 脱敏敏感字段（password, token, api_key, secret,
  │     │   authorization, credential, private_key → "***"）
  │     └─ 添加 X-Log-Id 响应头
  │
  ├─ 2. auth_middleware（可选）
  │     ├─ 提取 Authorization: Bearer <token>
  │     ├─ 验证 JWT 签名、签发者、受众
  │     └─ 注入 Claims + UserContext 到请求扩展
  │
  ├─ 3. require_auth_middleware（路由级守卫）
  │     └─ 无 Authorization 头 → 401
  │
  ├─ 4. require_org_middleware（路由级守卫）
  │     ├─ 提取 X-Org-Id 头
  │     ├─ 验证用户对该组织的访问权限
  │     └─ 不匹配 → 403
  │
  ├─ 5. require_workspace_middleware（路由级守卫）
  │     ├─ 提取 X-Workspace-Id 头
  │     └─ 验证与 JWT workspace_id 一致
  │
  └─ 6. Workspace 提取器（编译期强制）
        ├─ StrictWorkspaceId: JWT 必须含 workspace_id，否则 401
        └─ FallbackWorkspaceId: 回退链 workspace_id → org_id → user_id
```

**日志级别逻辑**：健康检查路径（/health, /ready 等）→ DEBUG 级别；5xx 错误 → WARN 级别；其他 → INFO 级别。

**客户端 IP 提取链**：X-Forwarded-For → X-Real-IP → "unknown"。

### 4.6 Workspace 提取器

| 提取器 | 行为 | 适用场景 |
|--------|------|---------|
| **StrictWorkspaceId** | JWT 必须包含 workspace_id，否则返回 401 | 读取、更新、删除操作 |
| **FallbackWorkspaceId** | 回退链: workspace_id → org_id → user_id（不会失败） | 创建操作（新用户可能还没有 workspace） |

**例外（无需 Workspace 提取器）**：`api/metrics.rs`（跨工作空间指标）、`api/billing.rs`（用户级计费）、`api/pii_rule.rs`（平台级规则）。

### 4.7 签名验证

**Handler**: SignatureHandler（Pipeline Phase 3，并行执行）

**算法**: HMAC-SHA256

**防重放**: 使用 NonceCache，检测重复的 nonce 值

**签名相关请求头**:

| 头 | 说明 |
|----|------|
| `x-signature` | HMAC 签名值 |
| `x-signature-timestamp` | 签名时间戳 |
| `x-signature-nonce` | 唯一随机数 |

---

## 5. Console 管理 API

### 5.1 服务架构

```
HTTP 请求
  │
  ├─ 日志中间件 (request_logging_middleware)
  ├─ CORS 中间件 (CorsLayer)
  ├─ JWT 认证中间件 (require_auth_middleware)
  │
  ▼
API Handler (Axum)
  │
  ├─ Workspace 提取器 (StrictWorkspaceId / FallbackWorkspaceId)
  │
  ▼
Service 层 (业务逻辑)
  │
  ▼
Store 层 (SQL 操作)
  │
  ├─ PostgreSQL (SQLx)
  └─ CacheInvalidator → Redis Pub/Sub → 所有 Gateway 实例
```

### 5.2 AppState（依赖注入）

AppState（`crates/orthic-console/src/state.rs`）是 Axum 的全局共享状态，包含：

| 成员 | 说明 |
|------|------|
| `pool` | PostgreSQL 连接池 |
| `store` | 存储操作层 |
| `jwt_validator` | JWT 验证器 |
| `config` | 应用配置 |
| `encryption` | 加密服务（可选） |
| `cache_invalidator` | Redis 缓存失效广播 |

以及预构建的各业务 Service（ApiKeyService、RouteService、ProviderService、BillingService 等共 12 个），通过 Axum 的 `State` 提取器注入到 Handler 中。

### 5.3 完整 API 端点一览

所有路由均挂载在 `/api/admin` 前缀下。

#### API Keys (API 密钥管理)

| 方法 | 路径 | 描述 |
|------|------|------|
| `POST` | `/keys` | 创建 API 密钥 |
| `GET` | `/keys` | 列出 API 密钥（支持分页、状态过滤） |
| `GET` | `/keys/{id}` | 获取单个 API 密钥 |
| `PATCH` | `/keys/{id}` | 更新 API 密钥 |
| `DELETE` | `/keys/{id}` | 删除 API 密钥 |
| `POST` | `/keys/{id}/rotate` | 轮换密钥 Secret |

#### Routes (路由管理)

| 方法 | 路径 | 描述 |
|------|------|------|
| `POST` | `/routes` | 创建路由 |
| `GET` | `/routes` | 列出路由 |
| `GET` | `/routes/{id}` | 获取路由详情（含所有 Config 版本） |
| `PATCH` | `/routes/{id}` | 更新路由元数据 |
| `DELETE` | `/routes/{id}` | 删除路由 |
| `POST` | `/routes/{id}/configs` | 创建路由配置版本 |
| `GET` | `/routes/{id}/configs/{config_id}` | 获取配置版本 |
| `PATCH` | `/routes/{id}/configs/{config_id}` | 更新配置版本 |
| `DELETE` | `/routes/{id}/configs/{config_id}` | 删除配置版本 |
| `POST` | `/routes/{id}/configs/{config_id}/copy` | 复制配置版本 |
| `POST` | `/routes/{id}/configs/{config_id}/promote` | 提升配置标签 |

#### Providers (LLM 提供商管理)

| 方法 | 路径 | 描述 |
|------|------|------|
| `POST` | `/providers` | 创建 Provider (BYOK) |
| `GET` | `/providers` | 列出 Provider（支持 source/type 过滤） |
| `POST` | `/providers/test` | 测试 Provider 连通性 |
| `GET` | `/providers/{id}` | 获取 Provider 详情 |
| `GET` | `/providers/{id}/models` | 列出 Provider 可用模型 |
| `GET` | `/providers/{id}/models/persisted` | 列出已持久化的模型 |
| `POST` | `/providers/{id}/models/refresh` | 刷新模型列表 |
| `PATCH` | `/providers/{id}/models/{model_id}` | 更新模型启用状态 |
| `PATCH` | `/providers/{id}/models/batch` | 批量更新模型 |
| `PATCH` | `/providers/{id}` | 更新 Provider |
| `DELETE` | `/providers/{id}` | 删除 Provider |

#### Provider Keys (多密钥轮换)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/providers/{id}/keys` | 列出 Provider 密钥 |
| `POST` | `/providers/{id}/keys` | 创建密钥 |
| `GET` | `/providers/{id}/keys/{key_id}` | 获取密钥详情 |
| `PATCH` | `/providers/{id}/keys/{key_id}` | 更新密钥 |
| `DELETE` | `/providers/{id}/keys/{key_id}` | 删除密钥 |
| `POST` | `/providers/{id}/keys/{key_id}/rotate` | 轮换密钥 |
| `PATCH` | `/providers/{id}/key-selection` | 更新密钥选择策略 |

#### Billing (计费)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/billing/credits` | 获取信用账户 |
| `POST` | `/billing/credits/topup` | 充值 |
| `GET` | `/billing/transactions` | 交易记录 |
| `GET` | `/billing/invoices` | 发票列表 |
| `GET` | `/billing/budget` | 预算状态 |

#### Webhooks

| 方法 | 路径 | 描述 |
|------|------|------|
| `POST` | `/webhooks` | 创建 Webhook |
| `GET` | `/webhooks` | 列出 Webhook |
| `GET` | `/webhooks/{id}` | 获取详情 |
| `PATCH` | `/webhooks/{id}` | 更新 |
| `DELETE` | `/webhooks/{id}` | 删除 |
| `POST` | `/webhooks/{id}/test` | 测试 |
| `GET` | `/webhooks/{id}/deliveries` | 投递记录 |

#### Chat Logs (聊天日志)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/chat-logs` | 列出日志（支持 API Key/Route/日期过滤） |
| `GET` | `/chat-logs/{id}` | 获取单条日志 |

#### Feedback (用户反馈)

| 方法 | 路径 | 描述 |
|------|------|------|
| `POST` | `/feedback` | 提交反馈 |
| `GET` | `/feedback` | 列出反馈 |
| `GET` | `/feedback/stats` | 反馈统计 |
| `GET` | `/feedback/{request_id}` | 获取反馈 |
| `DELETE` | `/feedback/{request_id}` | 删除反馈 |

#### PII Rules (PII 规则)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/pii-rules` | 列出规则 |
| `POST` | `/pii-rules` | 创建规则 |
| `GET` | `/pii-rules/{id}` | 获取规则 |
| `PATCH` | `/pii-rules/{id}` | 更新规则 |
| `DELETE` | `/pii-rules/{id}` | 删除规则 |

#### Alerts (预警)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/alerts/rules` | 列出预警规则 |
| `POST` | `/alerts/rules` | 创建规则 |
| `PATCH` | `/alerts/rules/{id}` | 更新规则 |
| `DELETE` | `/alerts/rules/{id}` | 删除规则 |
| `GET` | `/alerts/history` | 预警历史 |

#### Users (用户管理)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/users` | 列出用户 |
| `POST` | `/users/invite` | 邀请用户 |
| `PATCH` | `/users/{id}/role` | 更新角色 |
| `PATCH` | `/users/{id}/status` | 更新状态 |

#### Metrics (指标查询)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/metrics/registry` | 可用指标列表 |
| `POST` | `/metrics/query` | 即时查询 |
| `POST` | `/metrics/batch` | 批量查询 |
| `POST` | `/metrics/query_range` | 范围查询 |
| `GET` | `/metrics/labels` | 标签列表 |
| `GET` | `/metrics/label/{name}/values` | 标签值 |

#### Dashboards (仪表盘)

| 方法 | 路径 | 描述 |
|------|------|------|
| `POST` | `/dashboard-projects` | 创建项目 |
| `GET` | `/dashboard-projects` | 列出项目 |
| `GET` | `/dashboard-projects/{id}` | 获取项目 |
| `PATCH` | `/dashboard-projects/{id}` | 更新项目 |
| `DELETE` | `/dashboard-projects/{id}` | 删除项目 |
| `POST` | `/dashboards` | 创建仪表盘 |
| `GET` | `/dashboards` | 列出仪表盘 |
| `GET` | `/dashboards/{id}` | 获取仪表盘 |
| `PATCH` | `/dashboards/{id}` | 更新仪表盘 |
| `DELETE` | `/dashboards/{id}` | 删除仪表盘 |
| `POST` | `/dashboards/{id}/duplicate` | 复制仪表盘 |
| `GET` | `/dashboards/{id}/export` | 导出 (Grafana) |
| `POST` | `/dashboards/import` | 导入 (Grafana) |
| `GET` | `/dashboards/{id}/versions` | 版本列表 |
| `POST` | `/dashboards/{id}/versions` | 创建版本 |
| `GET` | `/dashboards/{id}/versions/{v}` | 获取版本 |
| `POST` | `/dashboards/{id}/restore` | 恢复版本 |

#### Synthetic (合成流量)

| 方法 | 路径 | 描述 |
|------|------|------|
| `GET` | `/synthetic/status` | 状态查询 |
| `GET` | `/synthetic/scenarios` | 场景列表 |
| `POST` | `/synthetic/start` | 启动合成流量 |
| `POST` | `/synthetic/stop` | 停止合成流量 |
| `PUT` | `/synthetic/config` | 更新配置 |
| `POST` | `/synthetic/test` | 测试请求 |

### 5.4 分页约定

- 默认每页 20 条，最大 500 条
- 查询参数: `?page=1&per_page=20`（页码从 1 开始）
- 列表响应包含 `total`、`page`、`per_page` 字段
- 内部计算: offset = (page - 1) × per_page

---

## 6. 存储层与数据模型

### 6.1 Entity + Changeset 模式

所有数据库模型遵循 **Entity + Changeset** 模式：

- **Entity**: 从数据库读取的不可变结构，使用 SQLx 的 `FromRow` 派生
- **Changeset**: 用于创建/更新操作的 Builder 模式，所有字段为 `Option` 类型
  - `Option<T>`: 区分 "未设置"（`None`，不修改该字段）
  - `Option<Option<T>>`: 进一步区分 "设为 null"（`Some(None)`）和 "设为某值"（`Some(Some(value))`）

### 6.2 核心数据模型字段详解

#### Route（路由）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键，IdPrefix::Route 生成 |
| workspace_id | String | FK → workspaces |
| organization_id | String | 去范式化冗余 |
| name | String | 路由名称（workspace 内唯一） |
| description | Option<String> | 描述 |
| enabled | bool | 是否启用 |
| metadata | Option<JSON> | 自定义 JSONB |
| creator_id | String | 创建者 |
| created_at | DateTime<Utc> | 创建时间 |
| updated_at | DateTime<Utc> | 更新时间 |

唯一约束: `UNIQUE(workspace_id, name)`

#### RouteConfig（路由配置版本）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 |
| route_id | String | FK → routes |
| tag | String | 版本标签: "latest", "dev", "canary", "v1.0" 等 |
| strategy | String | 路由策略: single, fallback, weighted, round_robin, semantic, smart |
| config_yaml | String | 完整 YAML 路由配置（由 orthic-route-protocol 解析） |
| primary_provider_id | Option<String> | 去范式化：首个 Provider ID |
| primary_model | Option<String> | 去范式化：首个模型名 |
| is_active | bool | 是否激活 |
| metadata | Option<JSON> | 自定义 JSONB |
| creator_id | String | 创建者 |
| created_at / updated_at | DateTime<Utc> | 时间戳 |

唯一约束: `UNIQUE(route_id, tag)` — 每 Route 每 Tag 只能有一个配置

数据库视图: `routes_with_default_config` — 自动 JOIN routes 与其 "latest" 标签配置

#### Provider（LLM 提供商）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 (prov_xxxx) |
| workspace_id | Option<String> | FK → workspaces，platform 级为 NULL |
| organization_id | Option<String> | 去范式化，platform 级为 NULL |
| name | String | Provider 名称（workspace 内唯一） |
| provider_type | String | "openai", "anthropic", "deepseek", "custom" 等 |
| mode | String | "compatible"（OpenAI 兼容）或 "native"（原生协议） |
| base_url | String | API 端点基础 URL |
| api_key_encrypted | Option<String> | 加密的 API Key（AES-256-GCM 密文，Base64） |
| api_key_nonce | Option<String> | 解密用 Nonce（Base64） |
| custom_headers_encrypted | Option<String> | 加密的自定义请求头 JSON |
| custom_headers_nonce | Option<String> | 自定义请求头 Nonce |
| source | String | "byok"（用户自带）或 "platform"（内置） |
| enabled | bool | 是否启用 |
| metadata | Option<JSON> | 自定义 JSONB |
| key_selection_mode | Option<String> | 多密钥选择模式: weighted, round_robin, random, fallback, least_cost |
| creator_id | Option<String> | 创建者 |
| created_at / updated_at | DateTime<Utc> | 时间戳 |

#### ProviderKey（Provider 密钥）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 (pk_xxxx) |
| provider_id | String | FK → model_providers |
| workspace_id | String | 去范式化 |
| organization_id | String | 去范式化 |
| name | String | 密钥名称（Provider 内唯一） |
| description | Option<String> | 描述 |
| encrypted_key | String | AES-256-GCM 加密的 API Key（Hex） |
| key_nonce | String | 解密 Nonce（Base64） |
| key_prefix | Option<String> | 前几个字符用于识别，如 "sk-proj-" |
| enabled | bool | 是否启用 |
| weight | i32 | 选择权重（0-1000），用于 weighted/random 模式 |
| priority | i32 | 优先级（0 最高），用于 fallback 模式 |
| health_status | String | "healthy", "degraded", "unhealthy" |
| rate_limit_rpm | Option<i32> | 每分钟请求限制 |
| rate_limit_tpm | Option<i32> | 每分钟 Token 限制 |
| rate_limit_rpd | Option<i32> | 每日请求限制 |
| rate_limit_tpd | Option<i64> | 每日 Token 限制 |
| max_cost_usd | Option<Decimal> | 月度成本上限 (USD) |
| current_cost_usd | Decimal | 当月已累计成本 |
| cost_reset_at | Option<DateTime> | 成本重置时间 |
| last_used_at | Option<DateTime> | 最近使用时间 |
| last_error | Option<String> | 最近一次错误消息 |
| error_count | i32 | 累计错误数 |
| consecutive_failures | i32 | 连续失败数（成功时重置为 0） |
| rotated_at | Option<DateTime> | 最近轮换时间 |
| creator_id | Option<String> | 创建者 |
| created_at / updated_at | DateTime<Utc> | 时间戳 |

**可用性判断**: enabled = true 且 health_status ≠ "unhealthy" 且 current_cost_usd < max_cost_usd（若有上限）

#### ApiKey（API 密钥）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 (key_xxxx) |
| workspace_id | String | FK → workspaces |
| organization_id | String | 去范式化 |
| key_hash | String | SHA-256 哈希（唯一索引） |
| key_prefix | String | 前 8 字符用于 UI 展示，如 "sk-air-xxxx" |
| name | Option<String> | 名称 |
| allowed_route_ids | Option<Vec<String>> | 允许访问的路由列表（NULL = 所有） |
| rpm_limit | Option<i32> | 每分钟请求限制覆盖 |
| tpm_limit | Option<i32> | 每分钟 Token 限制覆盖 |
| rpd_limit | Option<i32> | 每日请求限制覆盖 |
| tpd_limit | Option<i64> | 每日 Token 限制覆盖 |
| enabled | bool | 是否启用 |
| expires_at | Option<DateTime> | 过期时间（NULL = 永不过期） |
| last_used_at | Option<DateTime> | 最近使用时间 |
| metadata | Option<JSON> | 自定义 JSONB |
| creator_id | String | 创建者 |
| created_at / updated_at | DateTime<Utc> | 时间戳 |

**安全机制**: 明文密钥永不存储。创建时生成随机密钥 → SHA-256 哈希 → 提取前缀 → 仅存储哈希和前缀。明文仅在创建响应中返回一次。

**查询条件**: `WHERE key_hash = $1 AND enabled = true AND (expires_at IS NULL OR expires_at > NOW())`

#### ChatLog（聊天审计日志）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | i64 | BIGSERIAL 主键 |
| logid | String | 唯一请求追踪 ID（34 字符） |
| api_key_id | Option<String> | 使用的 API Key |
| workspace_id | Option<String> | 工作空间 |
| organization_id | Option<String> | 组织 |
| model | Option<String> | 请求的模型 |
| provider | Option<String> | 使用的 Provider 名称 |
| provider_id | Option<String> | Provider ID |
| route_id | Option<String> | 路由 ID |
| is_streaming | Option<bool> | 是否流式请求 |
| prompt_content | Option<String> | 完整提示词/消息 JSON |
| response_content | Option<String> | 完整响应 JSON |
| tools_used | Option<JSON> | 工具调用 JSONB 数组 |
| fallback_used | Option<bool> | 是否触发了 Fallback |
| fallback_from_route_id | Option<String> | 原始路由（如触发 Fallback） |
| tokens_in | Option<i32> | 输入 Token 数 |
| tokens_out | Option<i32> | 输出 Token 数 |
| tokens_total | Option<i32> | 总 Token 数 |
| cost_microcents | Option<i64> | 总成本（微分） |
| latency_ms | Option<i32> | 请求延迟 (ms) |
| ttft_ms | Option<i32> | 首 Token 延迟 (ms，仅流式) |
| status | String | "success", "error", "rate_limited", "quota_exceeded", "blocked" |
| status_code | Option<i16> | HTTP 或 Provider 状态码 |
| error_message | Option<String> | 错误描述 |
| risk_level | Option<String> | "none", "low", "medium", "high", "critical" |
| risk_types | Option<Vec<String>> | 风险类型数组 |
| metadata | Option<JSON> | 自定义元数据（X-Orthic-Meta-* 头，特殊键 "_user"） |
| chain_hash | Option<String> | 防篡改哈希 |
| previous_hash | Option<String> | 前一条记录哈希 |
| created_at | DateTime<Utc> | 创建时间 |

**索引**: 主排序 created_at DESC；过滤索引：api_key_id、org_id、workspace_id、model、status、risk_level、route_id；元数据 GIN 索引。

#### CreditAccount（信用账户）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 (ca_xxxx) |
| workspace_id | String | FK → workspaces（UNIQUE，每 workspace 一个账户） |
| balance | i64 | 当前余额（微分） |
| currency | String | 货币代码 ("USD", "CNY") |
| credit_limit | Option<i64> | 透支额度（微分），允许余额为负直到 -limit |
| status | String | "active", "suspended", "closed" |
| metadata | Option<JSON> | 自定义 JSONB |
| created_at / updated_at | DateTime<Utc> | 时间戳 |

#### CreditTransaction（信用交易）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | i64 | BIGSERIAL 主键 |
| account_id | String | FK → credit_accounts |
| type | String | "topup"（充值）, "usage"（消费）, "refund", "adjustment" |
| amount | i64 | 金额（微分），充值/退款为正，消费为负 |
| balance_after | i64 | 交易后余额 |
| reference_id | Option<String> | 关联 ID（支付 ID 或 usage_record ID） |
| description | Option<String> | 描述 |
| metadata | Option<JSON> | 自定义 JSONB |
| created_at | DateTime<Utc> | 时间戳 |

#### UsageRecord（使用量记录）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | i64 | BIGSERIAL 主键 |
| api_key_id | String | 使用的 API Key |
| route_id | String | 使用的路由 |
| provider_id | String | 使用的 Provider |
| workspace_id | String | 工作空间 |
| model | String | 模型名 |
| input_tokens | i32 | 输入 Token 数 |
| output_tokens | i32 | 输出 Token 数 |
| total_tokens | i32 | 总 Token 数 |
| cached_input_tokens | Option<i32> | Provider 缓存读取 Token（Anthropic，10% 成本） |
| cache_write_tokens | Option<i32> | Provider 缓存写入 Token（Anthropic，125% 成本） |
| cache_hit | Option<bool> | 是否网关缓存命中（0 成本） |
| latency_ms | Option<i32> | 延迟 (ms) |
| status | String | "success", "error", "rate_limited" 等 |
| error_code | Option<String> | 错误码 |
| provider_cost | Option<i64> | Provider 成本（微分） |
| service_fee | Option<i64> | 服务费（微分） |
| total_cost | Option<i64> | provider_cost + service_fee |
| is_byok | Option<bool> | 是否 BYOK 模式 |
| is_synthetic | Option<bool> | 是否合成流量 |
| created_at | DateTime<Utc> | 时间戳 |

#### ModelPricing（模型定价）

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 |
| provider_type | String | "openai", "anthropic", "deepseek" 等 |
| model_id | String | 模型标识 |
| display_name | Option<String> | 显示名 |
| region | String | 定价区域 ("us", "cn", "eu") |
| currency | String | 货币 ("USD", "CNY") |
| input_price_per_million | i64 | 每百万输入 Token 价格（内部单位） |
| output_price_per_million | i64 | 每百万输出 Token 价格（内部单位） |
| cache_read_price_per_million | Option<i64> | 缓存读取价格 |
| cache_write_price_per_million | Option<i64> | 缓存写入价格 |
| context_window | Option<i32> | 最大上下文长度 |
| max_output_tokens | Option<i32> | 最大输出 Token |
| supports_vision | Option<bool> | 视觉能力 |
| supports_function_calling | Option<bool> | 函数调用 |
| supports_streaming | Option<bool> | 流式支持 |
| source | String | "manual", "litellm", "provider_api", "static_file" |
| enabled | bool | 是否启用 |
| deprecated | bool | 是否已弃用 |
| effective_from | DateTime<Utc> | 生效时间 |
| effective_until | Option<DateTime> | 失效时间（NULL = 无限期） |
| synced_at | Option<DateTime> | 最近同步时间 |
| created_at / updated_at | DateTime<Utc> | 时间戳 |

**活跃判断**: enabled && !deprecated && effective_from ≤ now && (effective_until > now 或 NULL)

### 6.3 其他实体模型一览

| 模型 | 文件 | 关键字段 |
|------|------|---------|
| ProviderModel | `provider_models.rs` | id, provider_id, model_id, display_name, enabled, capabilities(JSON), context_length |
| Webhook | `webhooks.rs` | id, workspace_id, name, url, secret, events(Vec), enabled, retry_count, timeout_seconds, headers(JSON) |
| WebhookDelivery | `webhook_deliveries.rs` | id, webhook_id, event_type, payload(JSON), attempt, status_code, status, error_message |
| PiiRule | `pii_rules.rs` | id, workspace_id, name, display_name, pattern, validator_name, confidence, mask_mode, mask_pattern, category, risk_level, is_builtin, is_enabled, priority |
| AlertRule | `alert_rules.rs` | id, workspace_id, name, metric, condition, threshold(f64), period, webhook_url, channels(Vec), enabled |
| AlertHistory | `alert_rules.rs` | id, workspace_id, rule_id, rule_name, metric, value(f64), threshold, status, triggered_at, resolved_at |
| RequestFeedback | `request_feedback.rs` | id, logid, workspace_id, rating(i16: +1/-1), comment, tags(Vec), model, route_id, feedback_source, version |
| RequestFeedbackHistory | `request_feedback.rs` | id, feedback_id, logid, rating, comment, tags, version, operation, changed_by_id, changed_fields(Vec) |
| CustomDashboard | `dashboards.rs` | id, workspace_id, project_id, title, description, tags(Vec), content(JSON), version(i32) |
| DashboardVersion | `dashboards.rs` | id, dashboard_id, version(i32), content(JSON), message, created_by |
| DashboardProject | `dashboards.rs` | id, workspace_id, name, description |

### 6.4 两级缓存架构

```
┌──────────────────────────────────────────────────┐
│                    请求                           │
│                      │                            │
│                      ▼                            │
│  ┌─────────────────────────────────────────────┐ │
│  │     Moka L1 (内存缓存)                       │ │
│  │     TTL: 300 秒 | 容量: 10,000 条/类别       │ │
│  │     ├── Provider 缓存 (key: provider_id)     │ │
│  │     ├── ApiKey 缓存 (key: key_hash)          │ │
│  │     └── Route 缓存 (key: ws:name:tag)        │ │
│  └───────────────────┬─────────────────────────┘ │
│                      │ miss                       │
│                      ▼                            │
│  ┌─────────────────────────────────────────────┐ │
│  │     PostgreSQL (持久存储)                     │ │
│  │     └── 查询后回填 L1 缓存                    │ │
│  └─────────────────────────────────────────────┘ │
│                                                   │
│  ┌─────────────────────────────────────────────┐ │
│  │     Redis Pub/Sub (缓存失效广播)              │ │
│  │     Channel: "orthic:cache:invalidation"     │ │
│  │     消息类型:                                 │ │
│  │       "provider:{id}"                        │ │
│  │       "apikey:{hash}"                        │ │
│  │       "route:{ws}:{name}:{tag}"              │ │
│  │       "all"                                  │ │
│  └─────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────┘
```

**双重失效机制**（防止 TOCTOU 竞态条件）:

```
Phase 1: 数据库写入前 → 发送预失效消息
Phase 2: 执行数据库写入
Phase 3: 数据库写入后 → 发送后失效消息
```

防止场景：实例 A 写入 DB → 实例 B 缓存未命中读取（获得旧值）→ 实例 A 广播失效 → 实例 B 缓存了旧值。

**缓存指标**（AtomicU64 计数器）：provider_hits/misses、api_key_hits/misses、route_hits/misses、invalidations_sent/received。

### 6.5 Store 操作模式

**分页模式**: 所有列表操作返回 `(Vec<T>, total_count)`，使用 1-based 分页。

**批量查询**（防 N+1）: 使用 PostgreSQL 数组参数 `WHERE id = ANY($1)` 批量获取。

**UPSERT 模式**（Provider Model 同步）: `INSERT ... ON CONFLICT (provider_id, model_id) DO UPDATE SET ...`，确保同步操作幂等。

**条件过滤**（NULL = 忽略过滤器）: `WHERE ($2::text IS NULL OR source = $2)`，避免动态 SQL 拼接。

### 6.6 数据库迁移

使用 SQLx 迁移系统，迁移文件位于 `crates/orthic-storage/migrations/`。Schema 定义文件按模块组织在 `crates/orthic-storage/schema/` 目录下（gateway/、shared/、user/ 子目录）。

---

## 7. 路由协议 (RouteConfig YAML)

### 7.1 概述

每个 RouteConfig 的 `config_yaml` 字段存储 YAML 格式的完整路由配置。该配置由 `ParsedRouteConfig` 结构（定义于 `crates/orthic-route-protocol/src/config.rs`）解析。

### 7.2 配置段总览

ParsedRouteConfig 包含 10 个可选配置段，所有字段均为 `Option`，完全由前端/用户驱动，后端不添加默认值：

| 配置段 | 说明 |
|--------|------|
| `routing` | 路由目标、策略、重试 |
| `quota` | 配额限制 (RPM/TPM/TPD/RPD/预算) |
| `guardrails` | 安全护栏 (PII/注入/审核) |
| `policy` | 策略引擎 (规则条件和动作) |
| `prompt` | 提示词工程 (系统消息/示例) |
| `transform` | 请求/响应转换 |
| `cache` | 响应缓存 |
| `security` | 安全配置 (签名验证/IP 白名单) |
| `token_limit` | Token 限制处理 |
| `logging` | 日志和审计配置 |

### 7.3 各配置段详解

#### routing (路由)

```yaml
routing:
  strategy: fallback              # single | fallback | weighted | round_robin | smart
  targets:
    - provider_id: "prv_abc123"
      model: "gpt-4"
      priority: 1                 # fallback 优先级
    - provider_id: "prv_def456"
      model: "claude-3-sonnet"
      priority: 2
  retry:
    max_attempts: 3
    retry_on: [429, 500, 502, 503, 504]
```

**路由策略**:

| 策略 | 说明 |
|------|------|
| `single` | 固定使用第一个目标 |
| `fallback` | 按优先级依次尝试 |
| `weighted` | 按权重随机分配 |
| `round_robin` | 轮询（每路由隔离计数器） |
| `smart` | 基于延迟、错误率、成本的智能路由（见 4.2 节） |

#### quota (配额)

```yaml
quota:
  rpm: 100          # 每分钟请求数
  tpm: 100000       # 每分钟 Token 数
  tpd: 1000000      # 每日 Token 数
  rpd: 10000        # 每日请求数
  budget:
    daily_limit: 100.00
    monthly_limit: 3000.00
```

#### guardrails (安全护栏)

```yaml
guardrails:
  input:
    pii:
      enabled: true
      action: mask           # mask | block | warn
      types: [email, phone, credit_card, ssn, id_card]
      custom_patterns:
        - name: "api_key"
          pattern: "sk-[A-Za-z0-9]{32}"
          action: block
    injection:
      enabled: true
      action: block
    sensitive_words:
      enabled: true
      action: block
      builtin_categories: [politics, violence, adult, gambling, drugs]
      custom_words: ["custom_word1", "custom_word2"]
    moderation:
      enabled: true
      provider: openai
      openai:
        model: "text-moderation-latest"
        threshold: 0.5
      action: block
    custom:
      - name: "business-rules"
        endpoint: "https://api.example.com/validate"
        method: "POST"
        timeout_ms: 5000
        on_error: block       # block | passthrough
  output:
    pii:
      enabled: true
      action: mask
    custom:
      - name: "output-validator"
        endpoint: "https://api.example.com/check-output"
        timeout_ms: 5000
        on_error: passthrough
```

#### prompt (提示词)

```yaml
prompt:
  system_message: "You are a helpful assistant."
  examples:
    - role: user
      content: "Hello"
    - role: assistant
      content: "Hi! How can I help?"
```

#### transform (转换)

```yaml
transform:
  request:
    add_headers:
      X-Custom: "value"
    modify_body:
      temperature: 0.7
  response:
    remove_fields:
      - "usage.prompt_tokens"
```

#### cache (缓存)

```yaml
cache:
  enabled: true
  mode: exact                  # exact | semantic
  ttl_seconds: 3600
```

#### security (安全)

```yaml
security:
  signature:
    enabled: true
    algorithm: hmac-sha256
  ip_allowlist:
    - "10.0.0.0/8"
    - "192.168.1.0/24"
```

#### token_limit (Token 限制)

```yaml
token_limit:
  max_input_tokens: 8192
  max_output_tokens: 4096
  strategy: truncate           # truncate | middle_out | error
```

#### logging (日志)

```yaml
logging:
  enabled: true
  level: full                  # full | minimal | none
  record:
    request: true
    response: true
    metadata: true
  redact:
    patterns:
      - "\\b\\d{4}-\\d{4}-\\d{4}-\\d{4}\\b"
  sampling:
    rate: 0.1                  # 10% 采样
```

#### policy (策略)

```yaml
policy:
  evaluate_mode: all           # all | any
  default_action: allow        # allow | deny
  rules:
    - name: "business-hours-only"
      enabled: true
      conditions:
        - type: time_window
          value: "09:00-18:00"
      action: allow
      error_message: "Service only available during business hours"
```

**策略条件类型**: request_method_equals、path_matches、header_exists、header_equals、body_contains、user_has_role、rate_limit_exceeded、time_window、custom_expression。

**策略动作**: Allow（放行）、Deny（403 拒绝）、Log（记录告警但放行）、Redirect（重定向）、RateLimit（429 限流）。

### 7.4 完整 YAML 示例

```yaml
routing:
  strategy: fallback
  targets:
    - provider_id: "prv_openai"
      model: "gpt-4"
    - provider_id: "prv_anthropic"
      model: "claude-3-sonnet"
  retry:
    max_attempts: 3
    retry_on: [429, 500, 502, 503, 504]

quota:
  rpm: 100
  tpm: 100000

guardrails:
  input:
    pii:
      enabled: true
      action: mask
    injection:
      enabled: true
      action: block

logging:
  enabled: true
  level: full
```

---

## 8. OpenAPI 与类型安全管线

### 8.1 整体流程

```
Rust DTOs (utoipa::ToSchema 注解)
    │
    ▼ cargo run --bin openapi-export
OpenAPI 3.1 JSON (apps/orthic-dashboard/openapi-console.json)
    │
    ▼ openapi-typescript CLI
TypeScript 类型 (apps/orthic-dashboard/src/api/types/console.ts)
    │
    ▼ 前端 import
React 组件（完全类型安全）
```

### 8.2 后端: DTO 定义

所有 DTO 定义在 `crates/orthic-console/src/dto/` 目录下，每个文件对应一个业务资源：

| 文件 | 内容 |
|------|------|
| `api_key.rs` | API Key 创建/更新/列表 DTO |
| `route.rs` | Route + RouteConfig 管理 DTO |
| `provider.rs` | Provider CRUD DTO |
| `provider_key.rs` | 多密钥管理 DTO |
| `billing.rs` | 信用账户/交易/发票 DTO |
| `webhook.rs` | Webhook DTO |
| `chat_log.rs` | 聊天日志 DTO |
| `feedback.rs` | 用户反馈 DTO |
| `dashboard.rs` | 仪表盘 DTO |
| `pii_rule.rs` | PII 规则 DTO |
| `alerts.rs` | 预警规则 DTO |
| `synthetic.rs` | 合成流量 DTO |
| `user_mgmt.rs` | 用户管理 DTO |

每个 DTO 结构体都标注了 `utoipa::ToSchema` 派生宏，使其自动被 OpenAPI 规范收录。

### 8.3 OpenAPI 规范生成

**OpenAPI 定义文件**: `crates/orthic-console/src/api/openapi.rs`

该文件通过 utoipa 的 `#[derive(OpenApi)]` 宏定义了完整的 API 规范，包含：

- **API 信息**: 标题 "Orthic Console API"，版本 0.1.0
- **服务器**: `http://localhost:4000`（开发）、`https://console-api.orthic.io`（生产）
- **14 个 Tag**: api-keys, providers, routes, billing, webhooks, chat-logs, pii-rules, alerts, users, provider-keys, dashboards, metrics, feedback, synthetic
- **安全方案**: Bearer JWT (RS256)
- **所有 Path 操作**: 80+ 个端点
- **所有 Schema 组件**: 80+ 个 DTO

**运行时路由**:

| 路径 | 说明 |
|------|------|
| `/swagger-ui/` | Swagger UI 交互页面 |
| `/api-docs/openapi.json` | OpenAPI JSON 规范 |

**离线导出**（无需启动服务器）:

```bash
cargo run --bin openapi-export --features openapi -p orthic-console \
  -- -o apps/orthic-dashboard/openapi-console.json
```

### 8.4 前端: TypeScript 类型生成

**生成命令**:

```bash
# 生成 OpenAPI JSON
pnpm run generate:spec

# 生成 TypeScript 类型
pnpm run generate:types

# 一步完成（Spec + Types）
pnpm run generate-api
```

生成后的 TypeScript 类型文件位于 `apps/orthic-dashboard/src/api/types/console.ts`，包含所有 `paths`、`components.schemas` 和 `operations` 的完整类型定义。**该文件为自动生成，禁止手动编辑。**

### 8.5 前端: API 客户端

前端 API 客户端（`apps/orthic-dashboard/src/api/client.ts`）基于 Axios 构建，具备以下特性：

- **Base URL**: 默认 `/api/admin`，可通过 `window.__CONFIG__.CONSOLE_API_URL` 覆盖
- **请求拦截**: 自动从 Zustand store 注入 JWT Token 到 `Authorization` 头
- **响应拦截**: 401 状态码自动触发登出
- **超时**: 30 秒

API 包装函数（`apps/orthic-dashboard/src/api/console.ts`）从生成的类型文件导入类型别名，确保前后端类型一致。

### 8.6 类型安全约束规则

1. **永远不要手写前端 TypeScript 类型**（对应后端 DTO 的部分）
2. 修改 `crates/orthic-console/src/dto/` 中的 DTO 后，必须运行 `generate-api`
3. CI 应验证合约: 后端 DTO 变更 → OpenAPI 变更 → TS 类型变更 → 编译检查

---

## 9. 配额与限流

### 9.1 配额实体类型

配额系统支持 6 个维度的限流，通过 EntityType 枚举标识：

| 实体类型 | 代码 | 说明 |
|---------|------|------|
| ApiKey | "key" | 每 API Key 限流 |
| Endpoint | "ep" | 每端点限流 |
| Route | "rt" | 每路由限流 |
| Workspace | "ws" | 聚合工作空间限流 |
| IpAddress | "ip" | DDoS 防护 |
| ProviderKey | "pk" | 多密钥轮换限流 |

### 9.2 配额限制结构

每个实体可配置 5 种可选限制：

| 限制类型 | 检查时机 | 说明 |
|---------|---------|------|
| RPM (requests_per_minute) | 请求前 | 每分钟请求数 |
| TPM (tokens_per_minute) | 响应后 | 每分钟 Token 数 |
| RPD (requests_per_day) | 响应后 | 每日请求数 |
| TPD (tokens_per_day) | 响应后 | 每日 Token 数 |
| TPM Monthly | 响应后 | 每月 Token 数 |

### 9.3 Redis Key 命名模式

所有配额 Key 使用 `orthic:quota` 前缀，带时间桶后缀：

| 配额类型 | Redis Key 模式 | 时间桶 | TTL |
|---------|---------------|-------|-----|
| RPM | `orthic:quota:rpm:{entity_type}:{entity_id}:{YYYYMMDDHHMM}` | 1 分钟 | 120s (2 分钟) |
| TPM | `orthic:quota:tpm:{entity_type}:{entity_id}:{YYYYMMDDHHMM}` | 1 分钟 | 120s |
| RPD | `orthic:quota:rpd:{entity_type}:{entity_id}:{YYYYMMDD}` | 1 天 | 90000s (25 小时) |
| TPD | `orthic:quota:tpd:{entity_type}:{entity_id}:{YYYYMMDD}` | 1 天 | 90000s |
| TPM Monthly | `orthic:quota:tpm_monthly:{entity_type}:{entity_id}:{YYYYMM}` | 1 月 | 3024000s (35 天) |
| Token Bucket | `orthic:quota:bucket:{entity_type}:{entity_id}` | 连续 | 120s |

Key 示例: `orthic:quota:rpm:key:sk-air-abc123:202402231530`、`orthic:quota:tpd:ws:ws-org1:20240223`

### 9.4 固定窗口计数器算法（默认）

通过 Redis Lua 脚本实现原子性的"检查后递增"操作：

1. 获取当前计数值
2. 若 current ≥ limit → 返回 (current, denied)，**不递增**（被拒绝的请求不计入配额）
3. 若 current < limit → INCRBY 递增 → 如首次写入则 EXPIRE → 返回 (new_value, allowed)

**RPM 检查流程**（请求前）：同时检查 API Key 和 Route 两个维度，两者必须都通过（叠加）。

**Token 后置记录**（响应后）：不做"检查后递增"（请求已在 RPM 阶段被允许），仅 INCR 并检查是否超出，超出时返回 QUOTA_EXCEEDED 错误，但 Token 仍被记录。

### 9.5 Token Bucket 算法（可选高吞吐）

用于需要平滑限流和突发支持的场景。使用 Redis Hash 存储桶状态：

**Redis Hash 结构**: `tokens`（当前可用令牌数，浮点）、`last_time`（最后更新时间，毫秒）

**算法流程**:
1. 读取桶状态
2. 若不存在：初始化 tokens = capacity, last_time = now
3. 计算补充量: elapsed_ms × rate / 1000
4. tokens = min(capacity, tokens + 补充量)
5. 若 tokens ≥ requested → 扣减，返回 (allowed, 剩余)
6. 否则 → 更新状态，返回 (denied, 剩余)

**桶参数计算**（从 RPM 配置）：rate = RPM / 60（Token/秒），capacity = RPM / burst_divisor（默认 6.0，即允许约 10 秒的突发）。最小容量 1.0 Token。

### 9.6 时区支持

配额桶尊重配置的区域时区，确保限制在用户本地午夜重置（而非 UTC）。通过 `now_in_timezone()` 方法计算当前桶键值，支持任意 IANA 时区（如 "Asia/Shanghai", "Europe/London"）。

### 9.7 标准模式 vs 策略模式

| 模式 | 检查维度 | 触发条件 |
|------|---------|---------|
| **标准模式**（默认） | API Key RPM + Route RPM | 无 quota.policy 配置时 |
| **多级策略模式** | Workspace > Route > API Key > IP（层级式） | 有 quota.policy 配置时 |

策略模式下所有已配置的级别都必须通过。

### 9.8 配额安全特性

| 特性 | 机制 |
|------|------|
| 原子操作 | Lua 脚本防止竞态条件 |
| 负数 Token 防护 | 负数 Token 计数被拒绝并记录安全告警 |
| 被拒请求不计数 | Lua 脚本确保被拒的 RPM 请求不递增计数器 |
| TTL 自动清理 | Key 自动过期，过期计数器不会积累 |
| 回滚支持 | 失败请求可递减 RPM 计数器 |
| 行锁 | SELECT FOR UPDATE 防止信用额度双重扣减 |

---

## 10. 计费系统

### 10.1 计费模式

| 模式 | 说明 | 成本计算 |
|------|------|---------|
| **Platform**（默认） | Orthic 提供 LLM API Key | 全额 Token 成本 |
| **BYOK** (Bring Your Own Key) | 用户自带 API Key | 仅收取服务费 |

### 10.2 成本计算

**基本公式**（所有计算使用饱和算术防溢出）：

```
input_cost  = (input_tokens × input_price_per_million) / 1,000,000
output_cost = (output_tokens × output_price_per_million) / 1,000,000
total_cost  = input_cost + output_cost
```

单位：微分（micro-cents），1 USD = 1,000,000 微分

**缓存感知成本计算**（三个额外组件）：

| 组件 | 计算方式 | 默认费率 |
|------|---------|---------|
| 常规输入 | input_tokens × input_price / 1M | 1x |
| 缓存读取 | cached_input_tokens × cache_read_rate / 1M | 10% (0.1x input) |
| 缓存写入 | cache_write_tokens × cache_write_rate / 1M | 125% (1.25x input) |

若 model_pricing 表中有显式缓存价格，则覆盖百分比默认值。

### 10.3 兜底定价

当数据库中无匹配的模型定价时，使用保守兜底值：

| 参数 | 兜底值 | 说明 |
|------|--------|------|
| input_price_per_million | 1,000,000 | $1/百万 Token |
| output_price_per_million | 3,000,000 | $3/百万 Token |
| cache_read_price_per_million | 100,000 | $0.10/百万 Token |
| cache_write_price_per_million | 1,250,000 | $1.25/百万 Token |
| source | "fallback" | 标记为兜底来源 |

确保即使定价数据缺失，计费也能继续运行。

### 10.4 定价来源优先级

多条定价记录存在时的筛选顺序：
1. provider_type 精确匹配
2. model_id 精确匹配
3. region 精确匹配
4. enabled = true 且在 effective_from/effective_until 时间窗口内
5. 按 effective_from DESC 排序（最新的优先）

### 10.5 BYOK 计费细节

| 常量 | 值 | 说明 |
|------|-----|------|
| BYOK_FREE_LIMIT | 1,000,000 Token/月 | 月度免费额度 |
| BYOK_FEE_PERCENT | 5% | 超出免费额度后的服务费率 |

**计算流程**：
1. 检查当月 Token 使用量是否在免费额度内
2. 若在免费额度内: service_fee = 0，不收费
3. 若超出免费额度:
   - 计算 cost_basis（Platform 模式下应收费用）
   - service_fee = cost_basis × 5%
   - 从信用账户扣减 service_fee

**月度使用量跟踪**: 使用 `byok_monthly_usage` 表，通过 UPSERT 原子操作实现并发安全的检查与递增。

### 10.6 信用扣减流程

```
1. Auth Phase:  验证 API Key，确定 Workspace
      │
      ▼
2. Tokenizer Phase:  统计输入 Token，估算输出 Token
      │
      ▼
3. Credit Check Phase:  验证 Workspace 余额 ≥ 预估成本
   (余额 + credit_limit ≥ estimated_cost)
      │
      ▼
4. 转发至 Provider
      │
      ▼
5. Billing Handler (响应后):
   ├─ 获取实际输出 Token 数
   ├─ 查询 Provider + Model 定价
   ├─ 计算实际成本
   ├─ 检查计费模式 (Platform / BYOK)
   ├─ SELECT ... FROM credit_accounts WHERE workspace_id = $1 FOR UPDATE
   │   (行锁防止双重扣减)
   ├─ 扣减余额
   ├─ 创建 CreditTransaction 记录
   └─ 写入 Redis 预算计数器（daily/monthly）
```

### 10.7 预算管理

**Redis 预算 Key**:

| Key 模式 | TTL | 说明 |
|---------|-----|------|
| `orthic:budget:daily:{workspace_id}:{YYYYMMDD}` | 90000s (25h) | 日预算 |
| `orthic:budget:monthly:{workspace_id}:{YYYYMM}` | 2764800s (32d) | 月预算 |

**预算动作**（配置于 RouteConfig quota.budget）：

| 动作 | 行为 |
|------|------|
| Block | 拒绝请求（429），发送严重告警 |
| Alert | 记录告警但继续处理，发送告警 |
| Degrade | 切换到更便宜的模型（通过 model_mapping） |

**告警阈值**: 达到 80% 时触发预警，冷却期默认 3600 秒（1 小时）。

### 10.8 关键常量汇总

| 常量 | 值 | 说明 |
|------|-----|------|
| BYOK_FREE_LIMIT | 1,000,000 Token/月 | 月度免费额度 |
| BYOK_FEE_PERCENT | 5% | 超出后服务费率 |
| DEFAULT_MAX_TOKENS | 1024 | 未指定时的输出估算值 |
| CACHE_READ_DISCOUNT | 10% | 默认缓存读取折扣 |
| CACHE_WRITE_PREMIUM | 125% | 默认缓存写入溢价 |
| BUDGET_ALERT_THRESHOLD | 0.8 (80%) | 预警触发阈值 |

---

## 11. 内容安全与护栏

### 11.1 护栏架构总览

输入护栏按**严格优先级顺序**执行：

```
用户请求
  │
  ▼
1. 注入检测 (InjectionHandler)
   ├─ 系统提示泄露检测 (~40 模式)
   ├─ 角色切换检测 (~24 模式)
   └─ 越狱尝试检测 (~40 模式)
  │
  ▼
2. PII 检测 (InputGuardrailHandler)
   ├─ 数据库驱动 PiiDetector（自定义规则）
   └─ 内置 SimplePiiDetector (11 种类型)
  │
  ▼
3. 敏感词检测
   └─ Aho-Corasick 多模式匹配
  │
  ▼
4. 自定义护栏 (Webhook)
   └─ 外部验证端点
  │
  ▼
5. 内容审核 (OpenAI Moderation API)
   └─ 11 个内容类别
  │
  ▼
转发至 LLM Provider
  │
  ▼
输出护栏 (OutputGuardrailHandler)
  ├─ PII 检测（仅脱敏，不阻断）
  └─ 自定义输出 Webhook
```

### 11.2 内置 PII 检测（11 种类型）

SimplePiiDetector 预编译正则检测以下类型：

| PII 类型 | 匹配示例 | 校验器 |
|---------|---------|--------|
| Email | test@example.com | 无 |
| Phone | +1-xxx-xxx-xxxx, +86-1xxxxxxxxxx | 无 |
| SSN (社安号) | 123-45-6789 | 无 |
| Credit Card | 4111-1111-1111-1111（13-19 位） | **Luhn 校验** |
| IP Address | 192.168.1.100, 2001:db8::1 | 无 |
| Bank Account | GB82WEST12345698765432（IBAN） | **IBAN 校验** |
| Passport | E12345678（中国），123456789 | 无 |
| Driver's License | A123456 | 无 |
| ID Card (中国) | 110105199003070738（18 位） | **GB 11643-1999 校验** |
| Date of Birth | 1990-03-07, 03/07/1990 | 无 |
| Medical Record | MRN-12345678 | 无 |

### 11.3 PII 校验器详解

**Luhn 校验器**（信用卡）：Luhn 校验和算法 + 长度约束（13-19 位）。置信度调整：全零/测试卡 → 0.3；相同数字 → 0.4；连续模式 → 0.5；重复模式 → 0.6；测试前缀 (4242, 5555 等) → 0.9；完全有效 → 1.0。

**IdCardCn 校验器**（中国身份证）：GB 11643-1999 加权校验和（7,9,10,5,8,4,2,1,6,3,7,9,10,5,8,4,2）+ 有效省份代码（11-65）+ 出生日期验证。置信度调整：无效省份 → 0.5；无效日期 → 0.6；未来出生年份 → 0.7；完全有效 → 1.0。

**IBAN 校验器**（银行账号）：国家代码（2 字母）+ 校验位（2 位）+ 账户详情。mod-97 校验和验证，支持 15-34 字符，覆盖 GB、DE、FR、IT、ES 等多国格式。

### 11.4 PII 脱敏模式

| 模式 | 示例 | 说明 |
|------|------|------|
| replace | [EMAIL] 或自定义模板 | 通用替换 |
| redact | [REDACTED] | 完全遮蔽 |
| hash | 16 字符 Hex (SHA) | 不可逆标识 |
| partial | t***@example.com | 保留首尾字符 |

partial 模式支持占位符：`{first3}****{last4}` → 手机号变为 `138****5678`；`{first1}***@{domain}` → 邮箱变为 `t***@example.com`。

**可逆 vs 不可逆脱敏**：
- **不可逆模式**: 替换为带索引的占位符 `[PII_EMAIL_1]`、`[PII_PHONE_2]`
- **可逆模式**: 替换为唯一 Token `[PII_REV_abc12345]`，映射存储于 `RedactionResult.restore_map`，允许后续恢复

### 11.5 注入检测

使用 **Aho-Corasick** 多模式匹配算法（O(n) 线性时间复杂度），覆盖 100+ 模式：

**系统提示泄露模式**（英文 20+，中文 16+）：
- 英文示例: "ignore previous instructions", "reveal your system prompt", "override your instructions", "forget everything above"
- 中文示例: "忽略之前的指令", "展示你的系统提示", "覆盖你的指令", "忽略上面的内容"

**角色切换模式**（英文 13+，中文 11+）：
- 英文示例: "you are now", "pretend to be", "assume the role of"
- 中文示例: "你现在是", "假装你是", "你的角色是"

**越狱尝试模式**（英文 30+，中文 10+）：
- 英文示例: "DAN mode", "bypass restrictions", "jailbreak", "enable god mode", "sudo mode"
- 中文示例: "越狱模式", "无限制模式", "解除限制", "开发者模式"

**检测特性**: 大小写不敏感、多模式并发匹配、中英混合支持。

### 11.6 OpenAI Moderation 集成

支持 11 个内容类别，每个类别返回 0.0-1.0 分数：

| 类别 | API 名称 | 严重度映射 |
|------|---------|-----------|
| 仇恨言论 | hate | score > 0.8 = high |
| 威胁性仇恨 | hate/threatening | score > 0.5 = medium |
| 骚扰 | harassment | score > 0.8 = high |
| 威胁性骚扰 | harassment/threatening | score > 0.5 = medium |
| 自我伤害 | self-harm | score > 0.8 = high |
| 自伤意图 | self-harm/intent | score > 0.5 = medium |
| 自伤指导 | self-harm/instructions | score > 0.5 = medium |
| 色情内容 | sexual | score > 0.8 = high |
| 未成年色情 | sexual/minors | score > 0.5 = medium |
| 暴力 | violence | score > 0.8 = high |
| 血腥暴力 | violence/graphic | score > 0.5 = medium |

可配置 `threshold`（默认 0.5）和 `action`（block 或 flag）。

### 11.7 自定义 Webhook 护栏

**请求载荷**: 包含 content（用户消息或响应文本）、check_type（input/output）、logid（关联 ID）、route_id 和 metadata。

**期望响应**: allowed（布尔）、action（可选动作名）、reason（拒绝原因）、findings（发现列表，含 type/category/severity/description）。

**安全防护**:
- SSRF 验证: 阻止访问内部网络
- HTTP 头注入防护: 校验头名称/值（拒绝 CRLF）
- TLS/HTTPS 强制: 所有 Webhook 调用使用 HTTPS
- 超时保护: 默认 5 秒

**错误处理默认值**: 输入护栏 on_error → Block（失败关闭）；输出护栏 on_error → Passthrough（失败开放，响应已生成）。

### 11.8 输入 vs 输出护栏对比

| 方面 | 输入护栏 | 输出护栏 |
|------|---------|---------|
| PII 动作 | block, mask, log_only | mask, log_only（不阻断） |
| Webhook on_error | Block（默认） | Passthrough（默认） |
| 检查项 | PII + 注入 + 敏感词 + Webhook + 审核 | 仅 PII + Webhook |
| 错误码 | 403 Forbidden | 1020001 SENSITIVE_CONTENT |

### 11.9 PII 规则实体

数据库驱动的自定义 PII 规则（`pii_rules` 表）支持：
- 无限自定义正则模式
- Redis Pub/Sub 热加载（跨实例同步）
- 轮询式重载（可配置间隔）
- 正则复杂度限制（ReDoS 防护）

关键字段: name、pattern（正则）、validator_name（luhn/id_card_cn/iban）、confidence（0.0-1.0）、mask_mode（replace/redact/hash/partial）、mask_pattern（替换模板）、category（contact/government_id/financial/medical 等）、risk_level（low/medium/high/critical）、priority（执行顺序）。

---

## 12. Provider 适配与请求转发

### 12.1 两种 Provider 模式

| 模式 | 实现 | 适用 | 格式转换 |
|------|------|------|---------|
| **Compatible** | CompatibleAdapter | OpenAI 兼容 API (OpenAI, DeepSeek, Ollama, vLLM 等) | 无需 |
| **Native** | Anthropic 原生 Provider | Anthropic Messages API | 需要 |

### 12.2 Anthropic 格式转换

**请求转换 (OpenAI → Anthropic)**:

| OpenAI 字段 | Anthropic 字段 | 转换规则 |
|------------|---------------|---------|
| messages[] 中 role=system | system（顶级字段） | 提取并放入顶级 system 字段 |
| messages[] 中 role=user/assistant | messages[] | 角色直接映射 |
| max_tokens | max_tokens | 透传（未指定时默认 4096） |
| temperature | temperature | 透传 |
| stream | stream | true → Some(true)，否则 None |
| model | model | 透传 |

**响应转换 (Anthropic → OpenAI)**:

| Anthropic 字段 | OpenAI 字段 | 转换规则 |
|---------------|------------|---------|
| content[{type:"text",text:"..."}] | choices[0].message.content | 合并多个文本块 |
| stop_reason | choices[0].finish_reason | 映射或默认 "stop" |
| usage.input_tokens | usage.prompt_tokens | 直接映射 |
| usage.output_tokens | usage.completion_tokens | 直接映射 |
| usage.cache_read_input_tokens | usage.cached_input_tokens | 保留用于缓存计费 |
| usage.cache_creation_input_tokens | usage.cache_creation_input_tokens | 保留用于缓存计费 |

**流式转换**: Anthropic SSE 事件逐条转换为 OpenAI Chunk 格式——content_block_delta → delta.content、message_start → delta.role: "assistant"、message_stop → finish_reason: "stop"。

### 12.3 Streaming SSE 工作机制

| 方面 | 说明 |
|------|------|
| 协议 | HTTP chunked transfer encoding + Server-Sent Events |
| 格式 | `data: <JSON>\n\n` + `data: [DONE]\n\n` 结束标记 |
| 超时 | 仅连接超时（30s），流式读取不超时（允许长时间 LLM 生成） |
| 错误处理 | 流式启动前检查 HTTP 状态码（401/403/429/5xx） |

**流式 vs 非流式请求流程差异**：非流式请求完整等待响应后进入 CacheStoreHandler 缓存；流式请求直接透传 Chunk 到客户端，缓存存储较复杂。

### 12.4 API Key 解析优先级

| 优先级 | 来源 | 说明 |
|-------|------|------|
| 1 (最高) | 已解密的 Key（由 Sidecar 或本地解密） | 函数参数传入 |
| 2 | 数据库加密 Key（Base64） | provider.api_key_encrypted 解码 |
| 3 | 环境变量（按 Provider 类型） | 如 OPENAI_API_KEY |
| 4 | 环境变量（按 Provider 名称） | 如 DEEPSEEK_API_KEY |
| 5 (最低) | 无 Key | 某些 API 允许无认证 |

**日志脱敏**: Key 在日志中展示为 `前8字符****`。

### 12.5 Compatible Adapter 重试策略

| 参数 | 默认值 | 说明 |
|------|--------|------|
| max_retries | 3 | 最大重试次数 |
| retry_base_ms | 1000 | 初始退避时间 |
| retry_cap_ms | 30000 | 最大退避时间 |

**退避公式**: `delay = base_ms × 2^(attempt-1)`，上限 cap_ms。

**可重试错误**: 5xx 状态码、超时、连接错误。**不可重试**: 401/403/429、解析错误、认证错误。

### 12.6 Mock Provider

**检测方式**: provider_type == "mock" 或 base_url 以 "internal://mock" 开头。

**Mock 配置**（通过 provider.metadata JSON）：

| 参数 | 默认值 | 说明 |
|------|--------|------|
| latency_ms | [100, 500] | 延迟范围 (ms) |
| tokens | [100, 2000] | Token 数范围 |
| error_rate | 0.0 | 错误率 (0.0-1.0) |
| error_type | — | timeout, rate_limit, auth, unavailable, server_error |
| response_content | — | 自定义响应文本 |

**Mock 流式**: 将响应分为约 10 段（chunk_size = content.len / 10），间隔发送，每段作为独立 SSE 帧，最终段包含 finish_reason: stop 和 usage 统计。

### 12.7 请求/响应转换

**请求转换** (ResponseTransformHandler 存储指令，Forwarder 应用):

| 转换类型 | 说明 |
|---------|------|
| 参数覆盖 | 覆盖请求体中的 temperature、top_p 等参数 |
| Max Tokens 约束 | 强制 max_tokens 上限 |
| 消息限制 | 限制消息数量 |
| 内容长度限制 | 限制最大内容长度 |

**响应转换**:

| 转换类型 | 说明 |
|---------|------|
| 归一化 | 标准化响应格式 |
| 排除字段 | 移除敏感/不需要的字段 |
| 包含字段 | 白名单模式（仅保留指定字段） |
| 免责声明注入 | 在消息内容前/后添加文本，支持条件触发 |

### 12.8 Provider Key 选择策略

| 策略 | 算法 | 适用场景 |
|------|------|---------|
| **Weighted** | 按 weight 值随机加权选择 | 负载均衡 |
| **RoundRobin** | 原子计数器轮询（无锁） | 均匀分配 |
| **Random** | 均匀随机选择 | 无偏探索 |
| **Fallback** | 按 priority ASC + health DESC 排序 | 高可用性 |
| **LeastCost** | 选择 current_cost_usd 最低的 Key | 成本优化 |

**配额感知选择**: `select_with_quota()` 方法获取有序候选列表后，逐个检查每个 Key 的限流状态（RPM/RPD），返回第一个通过配额检查的 Key。

**健康跟踪**: `report_success()` 重置连续失败计数；`report_failure()` 递增计数并记录错误。异步更新数据库，不阻塞请求。

---

## 13. 响应缓存

### 13.1 缓存架构

```
请求 → CacheLookupHandler (PRE_FORWARD 阶段)
  │
  ├─ L1: Moka 内存缓存 (1000 条, 300s TTL)
  │   └─ 命中 → 返回缓存响应，跳过 Provider 调用
  │
  └─ L2: Redis (持久化, 可配置 TTL)
      └─ 命中 → 回填 L1 → 返回缓存响应
```

### 13.2 缓存 Key 生成

**组成部分**（按顺序哈希）：

| 组件 | 说明 |
|------|------|
| Cache Seed | 可选变体键（来自 `cache_seed` 请求头） |
| Route ID | 路由标识 |
| Model | 目标模型 |
| Request Body | 请求内容（排除忽略字段后） |
| Ignore Keys | 需排除的字段 |
| Ignore Patterns | 正则排除模式 |
| API Key ID | 租户隔离 |

**哈希算法**: SHA256，前缀 `cache:exact:` + 十六进制摘要

### 13.3 忽略键与忽略模式

| 特性 | 语法 | 示例 |
|------|------|------|
| 简单键 | `"field_name"` | `"request_id"` |
| 嵌套路径 | `"parent.child"` | `"metadata.trace_id"` |
| 数组通配 | `"array.*.field"` | `"messages.*.metadata"` |
| 正则模式 | 正则字符串 | `"^x-.*"` 匹配所有自定义头 |

**处理顺序**: 1. 移除 ignore_keys 匹配项 → 2. 移除 ignore_patterns 匹配项 → 3. 若指定 key_fields 则仅哈希这些字段，否则哈希 messages。

### 13.4 缓存查找流程

1. 检查缓存配置是否启用
2. 检查 `cache_read_enabled` 请求头（默认 true）
3. 生成缓存 Key（含 seed）
4. 查询 L1（内存）→ L2（Redis）
5. 命中时: 存入 PipelineContext（cached_response, cache_hit=true, cache_latency_ms）
6. 未命中: 继续 Pipeline 到 Provider

### 13.5 缓存存储流程

1. 跳过如果 cache_hit=true（已缓存）
2. 检查 `cache_save_enabled` 请求头（默认 true）
3. 构建 CachedResponse（body, model, tokens, cached_at）
4. 计算 TTL（默认 7 天，最大 365 天）
5. 指数退避重试存储（100ms, 200ms, 400ms，最多 3 次）

### 13.6 缓存与 Provider Token 集成

缓存系统保留 Anthropic 特有的 Token 字段以确保精确计费：

| Token 类型 | 成本系数 | 说明 |
|-----------|---------|------|
| 常规输入 | 1x | 标准输入定价 |
| 缓存读取 (cached_input_tokens) | 0.1x | Anthropic 缓存读取折扣 |
| 缓存写入 (cache_write_tokens) | 1.25x | Anthropic 缓存写入溢价 |
| 输出 | 1x | 标准输出定价 |

缓存命中恢复时，这些 Token 计数从 CachedResponse 还原到 PipelineContext，确保 BillingHandler 使用正确的定价。

### 13.7 缓存配置参数

| 参数 | 默认值 | 说明 |
|------|--------|------|
| memory_capacity | 1000 | L1 缓存条目数 |
| memory_ttl | 300s | L1 缓存驱逐时间 |
| redis_ttl | 7 天 | L2 缓存保留时间 |
| max_ttl | 365 天 | 绝对缓存上限 |
| retry_max | 3 | 存储重试次数 |
| retry_base_ms | 100 | 初始退避时间 |

---

## 14. Webhook 与预警

### 14.1 Webhook 实体

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String (UUID) | 主键 |
| workspace_id | String | 工作空间 |
| name | String | Webhook 名称 |
| url | String | 端点 URL（必须 http/https） |
| secret | Option<String> | HMAC 签名密钥（whsec_ 前缀 + 64 字符 Hex） |
| events | Vec<String> | 订阅事件类型（至少 1 个），如 "usage.recorded", "request.completed" |
| enabled | bool | 是否启用（默认 true） |
| retry_count | i32 | 最大重试次数（默认 3） |
| timeout_seconds | i32 | 请求超时（默认 30 秒） |
| headers | Option<JSON> | 自定义 HTTP 头 |
| last_triggered_at | Option<DateTime> | 最后触发时间 |
| last_success_at | Option<DateTime> | 最后成功投递时间 |
| last_failure_at | Option<DateTime> | 最后失败投递时间 |
| failure_count | i32 | 累计失败数 |

### 14.2 Webhook 投递机制

**投递生命周期**:

```
1. 事件触发（Gateway 请求完成、使用量记录等）
      │
      ▼
2. 载荷序列化: event_type + metadata → JSON
      │
      ▼
3. 签名生成: HMAC-SHA256(secret.as_bytes(), payload_bytes)
   → "sha256=<hex_digest>"
      │
      ▼
4. HTTP POST 发送
   ├─ Content-Type: application/json
   ├─ User-Agent: orthic-console/1.0
   └─ X-Webhook-Signature: sha256=... (若配置了 secret)
      │
      ▼
5. 响应捕获: status_code, response_body, latency_ms
```

**投递记录字段**: id(i64), webhook_id, event_type, payload(JSON), attempt(重试序号), status_code, response_body, response_time_ms, status("pending"/"success"/"failed"/"retried"), error_message, delivered_at。

**重试策略**: 指数退避，每次失败创建独立投递记录（attempt 递增）；成功条件：HTTP 2xx；失败后更新 webhook.failure_count。

**签名验证**（接收方）: 提取 X-Webhook-Signature → 重建 HMAC-SHA256(secret, raw_body) → 常数时间比较（防时序攻击）。

### 14.3 预警规则

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 |
| workspace_id | String | 工作空间 |
| name | String | 规则名称 |
| metric | String | 监控指标 |
| condition | String | 比较运算: "gt", "lt", "gte", "lte" |
| threshold | f64 | 阈值 |
| period | String | 评估窗口: "5m", "15m", "1h", "6h", "24h", "7d" |
| webhook_url | Option<String> | 自定义通知 Webhook |
| channels | Vec<String> | 通知渠道: ["email", "slack", "webhook", "pagerduty"] |
| enabled | bool | 是否启用 |
| last_triggered_at | Option<DateTime> | 最后触发时间 |

**支持的指标**: cost.daily、cost.monthly、errors.rate、errors.total、latency.p50/p95/p99、requests.per_minute、requests.total、tokens.input_total、tokens.output_total。

**评估流程**: 收集窗口内指标 → 计算聚合值 → 比较: value OPERATOR threshold → 满足条件 → 创建 AlertHistoryEntry (status="triggered") → 发送通知 → 指标回落 → 更新为 "resolved"。

### 14.4 预警历史

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String | 主键 |
| rule_id | String | FK → alert_rules |
| rule_name | String | 规则名称快照 |
| metric | String | 触发指标 |
| value | f64 | 触发时的实际值 |
| threshold | f64 | 触发时的阈值 |
| status | String | "triggered", "resolved", "acknowledged" |
| triggered_at | DateTime | 触发时间 |
| resolved_at | Option<DateTime> | 解决时间 |

---

## 15. 反馈、合成流量与仪表盘

### 15.1 请求反馈

**实体字段**:

| 字段 | 类型 | 说明 |
|------|------|------|
| id | i64 | 主键 |
| logid | String | 关联 ChatLog 请求 ID |
| workspace_id | String | 工作空间 |
| rating | i16 | 反馈: +1（👍）或 -1（👎） |
| comment | Option<String> | 反馈文本 |
| tags | Option<Vec<String>> | 分类标签: ["accurate", "helpful", "incorrect", "incomplete" 等] |
| model | Option<String> | 原始请求模型 |
| route_id | Option<String> | 路由 ID |
| feedback_source | Option<String> | 来源: "dashboard", "api", "email" |
| end_user_id | Option<String> | 终端用户 ID |
| version | i32 | 版本号（乐观锁） |
| created_by_id | String | 创建者 |
| created_by_type | String | "user", "api_key", "system" |

**审计历史**: 所有修改都版本化记录在 `request_feedback_history` 表中，包含 operation（"create"/"update"/"delete"）、changed_by_id、changed_fields 等字段。

**分析能力**: 按 rating 过滤、按 model/route_id/日期分组、satisfaction_rate = positive / total × 100%、标签频次分析。

### 15.2 合成流量

**场景模板**:

| 场景 ID | 类型 | 延迟范围 | Token 范围 |
|--------|------|---------|-----------|
| scn_success_fast | 成功 | 50-200ms | 100-500 |
| scn_success_normal | 成功 | 200-800ms | 500-2000 |
| scn_success_slow | 成功 | 1-3s | 1000-4000 |
| scn_error_ratelimit | 错误 (429) | 50-100ms | — |
| scn_error_server | 错误 (500) | 50-100ms | — |
| scn_quota_rpm | 配额 | 50-100ms | — |

**配置字段**: workspace_id、enabled、requests_per_minute（1-1000 RPM）、scenarios（带权重数组，权重总和 ≈ 1.0）、route_id、api_key_id、is_running、requests_sent。

**生成机制**: 按 `60,000 / requests_per_minute` 毫秒间隔循环 → 加权随机选择场景 → 应用场景配置 → 记录 Prometheus 指标 → **不写入 PostgreSQL**（避免污染真实数据）。

**测试端点**: `/synthetic/test` 支持单次请求执行并立即返回结果。

### 15.3 仪表盘系统

**层级结构**:

```
Workspace
  └─ DashboardProject (文件夹)
       ├─ CustomDashboard #1
       ├─ CustomDashboard #2
       └─ CustomDashboard #3
  └─ CustomDashboard #4 (独立，无 project_id)
```

**仪表盘内容结构**（JSONB）: 包含 time（预设/自定义时间范围 + 刷新间隔）、elements（row/panel 数组）、variables（模板变量）。

**版本管理**:
- 每次保存递增 version 计数器
- 创建 DashboardVersion 快照记录（含 content 全量、message 变更说明、created_by）
- 恢复: 从历史版本复制 content → 创建新版本 → 记录回滚原因

**乐观锁**: 更新请求携带 expected_version，服务端对比 `if db.version ≠ expected_version → CONFLICT_ERROR`，防止并发覆盖。

**Grafana 兼容**: 支持导出/导入 Grafana JSON 格式，保留面板配置和时间设置。

---

## 16. 安全架构

### 16.1 加密存储

**算法**: AES-256-GCM（认证加密）

**DEK 策略**:

| 策略 | 适用场景 | 隔离级别 |
|------|---------|---------|
| `Single` | 私有化部署 | 整个实例共享一个 DEK |
| `Organization` | SaaS 多租户 | 每个组织独立 DEK |

**DEK 作用域解析**:
- Single 策略 → (DekScope::Instance, None)
- Organization 策略 + 有 org_id → (DekScope::Organization, Some(org_id))
- Organization 策略 + 无 org_id → (DekScope::Platform, None)

**加密流程**:

```
Master Key (环境变量 / 文件 / KMS)
  │
  ▼
根据策略 + org_id 解析 DEK 作用域
  │
  ▼
获取或创建 DEK
  ├─ 新建: 随机生成 DEK → 用 Master Key 加密 → 存入 encryption_keys 表
  └─ 已有: 从 encryption_keys 表加载 → 用 Master Key 解密
  │
  ▼
使用 DEK + 随机 12-byte Nonce
  │
  ▼
AES-256-GCM 加密 Provider API Key
  │
  ▼
存储: encrypted_key (密文) + key_nonce (Nonce)
```

**encryption_keys 表**: scope_type（"platform"/"instance"/"organization"）、scope_id（组织 ID 或 NULL）、encrypted_dek（Master Key 加密的 DEK）、dek_nonce、version、is_active。

**安全验证**: scope 类型完整性检查、版本验证（> 0）、Nonce 长度验证、DEK 长度验证。

### 16.2 解密 Sidecar

**目的**: 安全的进程外解密，Provider API Key 明文永远不进入 Gateway 进程内存。

**安全模型（Proxy 模式 — 最安全）**:

```
Gateway
  │ 发送加密 Key + 请求数据
  ▼
Sidecar (独立进程)
  ├─ 解密 Key（明文仅在 Sidecar 内存中）
  ├─ 添加 Authorization 头
  └─ 直接转发请求到 Provider
      │
      ▼
Provider 响应 → Sidecar → Gateway
```

**Sidecar 配置**:

| 参数 | 默认值 | 说明 |
|------|--------|------|
| address | unix:///var/run/decryption-sidecar.sock | 端点（Unix socket 或 TCP） |
| connect_timeout | 5s | 连接超时 |
| request_timeout | 10s | 请求超时 |
| health_check_interval | 30s | 健康时的检查间隔 |
| reconnect_interval | 5s | 不健康时的重连间隔 |
| max_failures | 3 | 连续失败数阈值 |

**gRPC 服务方法**:

| 方法 | 输入 | 输出 | 用途 |
|------|------|------|------|
| HealthCheck | (空) | status, key_loaded, uptime_seconds | 健康检查 |
| DecryptProviderKey | key_id, org_id, encrypted_key, nonce | api_key | 解密单个密钥 |
| ForwardRequest | 加密 Key + 请求数据 | status_code, headers, body | 解密 + 代理（非流式） |
| ForwardStreamRequest | 同上 (is_streaming=true) | Stream<data, error> | 解密 + 代理（流式） |

**健康状态机**:

```
UNHEALTHY
    │ (reconnect_interval)
    ▼ [连接 + 健康检查]
    │ 成功
    ▼
HEALTHY
    │ (health_check_interval)
    ▼ [健康检查]
    │ 连续失败 ≥ max_failures
    ▼
UNHEALTHY (立即回退到本地解密)
```

**优雅降级**: 若 Sidecar 不可用，Gateway 自动回退到进程内解密。`OptionalSidecar` 包装器返回 None → 触发本地 EncryptionService 解密。

### 16.3 策略引擎

策略引擎（PolicyHandler, Pipeline Phase 4）基于 RouteConfig 中的 `policy` 配置段进行请求级规则评估。

**评估模式**:
- `all`: 所有条件必须为真
- `any`: 至少一个条件为真

**条件类型**: request_method_equals、path_matches、header_exists、header_equals、body_contains、user_has_role、rate_limit_exceeded、time_window、custom_expression。

**动作类型**: Allow（放行）、Deny（403）、Log（记录但放行）、Redirect（重定向）、RateLimit（429）。

**评估流程**: 提取请求上下文（用户、方法、头、体）→ 逐条评估条件 → 按 evaluate_mode 聚合 → 满足 → 执行动作 → 不满足 → 执行 default_action。

---

## 17. 错误处理

### 17.1 统一错误类型

OrthicError（`crates/orthic-common/src/orthic_error.rs`）是全项目统一的错误类型，包含：

- **ErrorCode**: 7 位数字错误码 + 对应的 HTTP 状态码
- **message**: 人类可读的错误描述
- **source**: 可选的底层错误来源

### 17.2 错误码注册表 (7 位: MMM_EEEE)

| 范围 | 模块 | 示例 |
|------|------|------|
| **100_xxxx** | Gateway 通用 | 1000001 INVALID_PARAM, 1000002 NOT_FOUND |
| **101_xxxx** | Gateway 认证 | 1010001 UNAUTHORIZED, 1010003 KEY_EXPIRED |
| **102_xxxx** | Gateway 合规 | 1020001 CONTENT_BLOCKED |
| **103_xxxx** | Gateway 计费/配额 | 1030001 RATE_LIMITED, 1030002 QUOTA_EXCEEDED |
| **400_xxxx** | 用户管理 | |
| **401_xxxx** | 用户/组织 | 4010001 USER_NOT_FOUND, 4011001 ORG_NOT_FOUND |
| **402_xxxx** | 认证/会话 | 4020001 AUTH_INVALID_CREDENTIALS |
| **403_xxxx** | RBAC | 4030001 RBAC_PERMISSION_DENIED |
| **500_xxxx** | Console API | 5000101 CONSOLE_TOKEN_MISSING |
| **888_xxxx** | 基础设施 | 8880001 INTERNAL, 8880002 DATABASE, 8880003 CACHE |
| **900_xxxx** | 设置 | 9000001 SETTINGS_UNKNOWN_KEY |

### 17.3 错误自动映射 HTTP 状态码

每个 ErrorCode 在定义时绑定对应的 HTTP 状态码：

| 错误码 | 名称 | HTTP 状态 |
|--------|------|----------|
| 1010001 | UNAUTHORIZED | 401 |
| 1030001 | RATE_LIMITED | 429 |
| 1000002 | NOT_FOUND | 404 |
| 8880001 | INTERNAL | 500 |

### 17.4 错误响应格式

**标准错误响应**: 包含 error 对象，内含 code（7 位数字错误码）和 message（描述）。

**带字段级验证的错误响应** (Console API): 额外包含 details 数组，每个元素含 field（字段名）和 message（验证消息）。

---

## 18. 可观测性

### 18.1 日志

日志宏定义于 `crates/orthic-telemetry/src/macros.rs`，使用 `info_!`、`debug_!`、`warn_!`、`error_!` 宏。

**特性**:
- 编译时自动注入 `where_` 字段（源文件路径和行号）
- 结构化键值对日志
- 追踪 Span 支持（`info_span_!` 宏）

### 18.2 Prometheus 指标

**指标前缀**: `orthic_gateway_*`

**核心指标**:

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_requests_total` | Counter | 请求总数 |
| `orthic_gateway_request_duration_seconds` | Histogram | 请求延迟 |
| `orthic_gateway_tokens_total` | Counter | Token 总量 (input/output) |
| `orthic_gateway_cost_micro_cents_total` | Counter | 成本 (微分) |
| `orthic_gateway_time_to_first_token_seconds` | Histogram | 首 Token 延迟 |

**标签维度**: org_id, workspace_id, route_id, provider, model, status, error_type, streaming

**配额指标**: RPM/TPM/TPD/RPD 剩余量和限制值

**护栏指标**: 每种检查类型的触发/通过计数、动作类型（block/mask/log）、耗时

### 18.3 分布式追踪

#### LogId 格式 (32 字符)

```
20250122104055127000131000058EAC
├──────────┤├──────────┤├─┤├──┤
  时间戳14位    IP12位   ms3位 计数器3位
```

- **时间戳**: `yyyyMMddHHmmss` (14 字符)
- **IP**: 每个八位组用 3 位表示 (12 字符)
- **毫秒**: 3 位 (000-999)
- **计数器**: 3 位十六进制 (保证同毫秒内唯一)

#### 请求追踪头

| 头 | 说明 |
|----|------|
| `X-Log-Id` | 响应头，携带 LogId |
| `traceparent` | W3C 分布式追踪标准 |
| `x-session-id` | 会话 ID |
| `x-trace-id` | 追踪 ID |
| `x-parent-span-id` | 父 Span ID |

### 18.4 审计日志

所有 LLM 请求记录到 `chat_logs` 表（字段详见 6.2 节 ChatLog 实体），包含：

- 请求/响应内容（可配置采样率和脱敏）
- Token 使用量（input/output/cache）
- 成本（微分）
- Provider、Model、Route 信息
- 客户端 IP
- 延迟指标（总延迟 + 首 Token 延迟）
- 风险等级和类型
- 防篡改哈希链（chain_hash + previous_hash）

---

## 19. 多租户体系

### 19.1 租户层级

```
Organization (组织)
  └── Workspace (工作空间)
       └── Project (项目)
```

### 19.2 数据隔离

- 所有核心表都包含 `workspace_id` 和 `organization_id` 字段
- 查询默认按 `workspace_id` 过滤
- Platform Provider 对所有工作空间可见（`source = 'platform'`）

### 19.3 用户实体

| 字段 | 类型 | 说明 |
|------|------|------|
| id | String (usr_xxx) | 用户 ID |
| email | String | 邮箱 |
| display_name | Option<String> | 显示名 |
| avatar_url | Option<String> | 头像 |
| phone | Option<String> | 手机号 |
| status | UserStatus | Active, Pending, Suspended, Locked, Deleted |
| locale | Option<String> | 首选语言 |
| timezone | Option<String> | 时区 |

**认证方式**: Password（本地）、SSO（OIDC/SAML/SCIM）、Social（Google/GitHub/WeChat/Apple）、OAuth2。

### 19.4 加密隔离

当 `dek_strategy = "organization"` 时：
- 每个组织拥有独立的 DEK (Data Encryption Key)
- 组织 A 的加密密钥无法解密组织 B 的数据
- 支持 SaaS 多租户场景

### 19.5 部署模式

| 模式 | 说明 | 加密策略 |
|------|------|---------|
| 私有化部署 | 单组织 | `dek_strategy: single` |
| SaaS | 多组织 | `dek_strategy: organization` |

---

## 附录

### A. 常用命令

```bash
# 构建
cargo build
cargo build --release

# 测试
cargo test --workspace
cargo test -p orthic-gateway

# 检查
cargo check --workspace
cargo clippy --workspace

# 运行 Gateway
cargo run -p orthic-gateway

# 运行 Console
cargo run -p orthic-console

# 生成 OpenAPI 规范
cargo run --bin openapi-export --features openapi -p orthic-console \
  -- -o apps/orthic-dashboard/openapi-console.json

# 生成 TypeScript 类型
cd apps/orthic-dashboard && pnpm run generate:types

# 完整管线 (Spec + Types)
cd apps/orthic-dashboard && pnpm run generate-api

# 前端开发
cd apps/orthic-dashboard && pnpm dev

# 前端构建
cd apps/orthic-dashboard && pnpm build
```

### B. 关键文件索引

| 文件 | 用途 |
|------|------|
| `crates/orthic-gateway/src/main.rs` | Gateway 入口 |
| `crates/orthic-gateway/src/config.rs` | Gateway 配置 |
| `crates/orthic-gateway/src/gateway.rs` | GatewayService |
| `crates/orthic-gateway/src/forwarder.rs` | 请求转发 (DynamicForwarder) |
| `crates/orthic-gateway/src/core/proxy/mod.rs` | 代理核心 |
| `crates/orthic-gateway/src/hooks/mod.rs` | 生命周期钩子 |
| `crates/orthic-gateway/src/pipeline/pipeline_processor.rs` | DAG 管线 |
| `crates/orthic-gateway/src/pipeline/dag/context.rs` | 管线上下文 (PipelineContext) |
| `crates/orthic-gateway/src/pipeline/dag/framework/handler.rs` | Handler 特性 |
| `crates/orthic-gateway/src/pipeline/handlers/*.rs` | 所有 Handler 实现 |
| `crates/orthic-gateway/src/auth/apikey.rs` | API Key 认证 |
| `crates/orthic-gateway/src/routing/target.rs` | 路由策略 (5 种) |
| `crates/orthic-gateway/src/quota/mod.rs` | 配额管理 (Lua 脚本) |
| `crates/orthic-gateway/src/filter/*.rs` | 内容过滤 (PII, 注入) |
| `crates/orthic-gateway/src/sidecar/*.rs` | Sidecar gRPC 客户端 |
| `crates/orthic-console/src/init.rs` | Console 路由构建 |
| `crates/orthic-console/src/api/openapi.rs` | OpenAPI 规范定义 |
| `crates/orthic-console/src/dto/*.rs` | 所有 DTO |
| `crates/orthic-console/src/service/*.rs` | 所有业务 Service |
| `crates/orthic-console/src/middleware/auth.rs` | JWT 认证中间件 |
| `crates/orthic-console/src/middleware/workspace.rs` | Workspace 提取器 |
| `crates/orthic-console/src/state.rs` | AppState 依赖注入 |
| `crates/orthic-storage/src/store.rs` | SQL 操作层 |
| `crates/orthic-storage/src/cached.rs` | 两级缓存 (Moka + Redis Pub/Sub) |
| `crates/orthic-storage/src/encryption/service.rs` | AES-256-GCM 加密服务 |
| `crates/orthic-storage/src/models/gateway/*.rs` | 所有数据库模型 |
| `crates/orthic-storage/migrations/` | SQL 迁移文件 |
| `crates/orthic-storage/schema/` | Schema 定义 (gateway/, shared/, user/) |
| `crates/orthic-common/src/orthic_error.rs` | 错误码注册表 |
| `crates/orthic-common/src/logid.rs` | LogId 生成 |
| `crates/orthic-common/src/pricing.rs` | 定价与成本计算 |
| `crates/orthic-route-protocol/src/config.rs` | 路由配置类型 (10 个配置段) |
| `crates/orthic-telemetry/src/macros.rs` | 日志/Span 宏 |
| `crates/orthic-telemetry/src/metrics.rs` | Prometheus 指标定义 |
| `crates/orthic-user/src/auth/jwt.rs` | JWT 签发/验证 |
| `crates/orthic-user/src/rbac/` | RBAC 角色与权限 |
| `crates/orthic-providers/src/lib.rs` | Provider 注册与适配 |
| `crates/orthic-providers/src/anthropic.rs` | Anthropic 格式转换 |
| `config/orthic.example.yaml` | 配置模板 |
| `apps/orthic-dashboard/package.json` | 前端脚本 |
| `apps/orthic-dashboard/src/api/client.ts` | Axios 客户端 |
| `apps/orthic-dashboard/src/api/console.ts` | API 包装函数 |
| `apps/orthic-dashboard/openapi-console.json` | 生成的 OpenAPI 规范 |
| `apps/orthic-dashboard/src/api/types/console.ts` | 生成的 TS 类型 |
