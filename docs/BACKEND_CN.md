# Orthic 后端技术文档

> 基于源码的详尽后端架构文档，涵盖项目配置、请求全链路、前后端交互、OpenAPI Schema 约束。

---

## 目录

1. [项目概览与架构](#1-项目概览与架构)
2. [配置系统](#2-配置系统)
3. [Gateway 请求全链路](#3-gateway-请求全链路)
4. [认证与授权](#4-认证与授权)
5. [Console 管理 API](#5-console-管理-api)
6. [存储层](#6-存储层)
7. [路由协议 (RouteConfig YAML)](#7-路由协议-routeconfig-yaml)
8. [OpenAPI 与类型安全管线](#8-openapi-与类型安全管线)
9. [错误处理](#9-错误处理)
10. [可观测性](#10-可观测性)
11. [多租户体系](#11-多租户体系)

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
│   │   │   ├── forwarder.rs     # 请求转发
│   │   │   ├── core/proxy/      # 代理核心
│   │   │   ├── hooks/           # 生命周期钩子
│   │   │   ├── pipeline/        # DAG 管线框架 + Handler
│   │   │   ├── auth/            # API Key 认证
│   │   │   ├── routing/         # 路由策略
│   │   │   ├── quota/           # 配额管理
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

**加载逻辑** (`crates/orthic-gateway/src/config.rs`):

```rust
pub fn load(config_path: Option<&str>, env_prefix: &str) -> Result<Config, ConfigError> {
    let mut figment = Figment::new()
        .merge(Yaml::string(EMBEDDED_CONFIG));      // 内嵌默认值

    if let Some(p) = path {
        figment = figment.merge(Yaml::file(p));      // 文件覆盖
    }

    figment = figment.merge(
        Env::prefixed(&format!("{}_", env_prefix))   // 环境变量覆盖
            .split("__")
    );

    figment.extract()
}
```

### 2.2 环境变量映射

使用 `ORTHIC__` 前缀，双下划线 `__` 分隔层级：

```bash
ORTHIC__SERVER__PORT=9090              # → server.port = 9090
ORTHIC__DATABASE__URL=postgres://...   # → database.url = "postgres://..."
ORTHIC__REDIS__URL=redis://...         # → redis.url = "redis://..."
ORTHIC__ENCRYPTION__MASTER_KEY=...     # → encryption.master_key = "..."
ORTHIC__LOGGING__LEVEL=debug           # → logging.level = "debug"
```

### 2.3 Gateway 配置结构

```rust
// crates/orthic-gateway/src/config.rs
pub struct Config {
    pub env: String,                    // "development" | "production"
    pub region: RegionConfig,           // 区域设置（货币、时区）
    pub server: ServerConfig,           // 服务监听地址
    pub database: DatabaseConfig,       // PostgreSQL 连接
    pub redis: RedisConfig,             // Redis 缓存
    pub quota: QuotaConfig,             // 配额算法配置
    pub logging: LoggingConfig,         // 日志级别
    pub audit: AuditConfig,             // 审计日志
    pub signature: SignatureConfig,     // HMAC 签名
    pub encryption: EncryptionConfig,   // 加密设置
    pub metrics: MetricsConfig,         // Prometheus 指标
    pub tracing: TracingConfig,         // 分布式追踪
    pub http_client: HttpClientConfig,  // 连接池、超时
    pub filter: FilterConfig,           // 内容过滤
    pub sidecar: SidecarConfigYaml,     // 解密 Sidecar
}
```

### 2.4 Console 配置结构

```rust
// crates/orthic-console/src/config.rs
pub struct Config {
    pub env: String,
    pub server: ServerConfig,                     // host:port (默认 0.0.0.0:3002)
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub jwt: JwtConfig,                           // JWT 验证配置
    pub logging: LoggingConfig,
    pub cors: CorsConfig,
    pub worker: WorkerConfig,                     // 后台工作者
    pub victoriametrics: VictoriaMetricsConfig,   // 指标后端
    pub encryption: EncryptionConfig,
}
```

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

| 方法 | 路径 | 处理函数 | 描述 |
|------|------|---------|------|
| `GET` | `/health` | `health()` | 健康检查 |
| `POST` | `/v1/chat/completions` | `chat()` | LLM 聊天补全代理 |
| `*` | `*` | `not_found()` | 404 |

### 3.3 请求处理流程 (完整链路)

```
客户端请求
  │
  ▼
┌─────────────────────────────────────────────────┐
│ GatewayServer::run()                             │
│  ├─ TcpListener.accept()                         │
│  ├─ Spawn async task per connection              │
│  └─ HTTP/1.1 hyper handler                       │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────┐
│ GatewayService::handle()                         │
│  ├─ 提取 LogId (唯一请求追踪 ID)                  │
│  ├─ 路径路由 → chat()                             │
│  └─ 添加响应头 (X-Log-Id, CORS)                  │
└─────────────────────────┬───────────────────────┘
                          │
                          ▼
┌─────────────────────────────────────────────────┐
│ ProxyService::handle()                           │
│  ├─ 创建 info_span (带 logid 的追踪 span)        │
│  └─ 调用 chat handler                            │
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
│ EnterpriseHooks::on_request()                    │
│  ├─ 初始化 PipelineContext                        │
│  ├─ 存储 API Key、Client IP、Session 信息         │
│  ├─ 存储 Context 到 ContextStore (带 TTL)         │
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

### 3.4 Pipeline 框架核心组件

#### Handler 特性

```rust
// crates/orthic-gateway/src/pipeline/dag/framework/handler.rs
#[async_trait]
pub trait Handler<Ctx>: Send + Sync {
    fn name(&self) -> &'static str;
    async fn handle(&self, ctx: &Ctx) -> Result<(), OrthicError>;
    async fn on_success(&self, ctx: &Ctx) {}           // 成功回调
    async fn on_error(&self, ctx: &Ctx, error: &OrthicError) {} // 失败回调
    fn required(&self) -> bool { true }                // 是否必须成功
}
```

#### Pipeline 层级

```
Pipeline
  ├── Phase (顺序 | 并行)
  │     ├── Step (逻辑分组)
  │     │     └── Handler (处理单元)
```

#### PipelineContext（内部可变性）

```rust
// crates/orthic-gateway/src/pipeline/dag/context.rs
pub struct PipelineContext {
    pub logid: String,

    // 一次写入字段 (OnceLock)
    api_key: OnceLock<String>,
    auth: OnceLock<RouteAuthContext>,
    request: OnceLock<ChatRequest>,

    // 原子计数器 (并发安全)
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    provider_cost: AtomicI64,
    is_byok: AtomicBool,
    is_synthetic: AtomicBool,

    // 类型擦除扩展 (DashMap)
    extensions: DashMap<&'static str, Arc<dyn Any>>,
}
```

**设计原理**：所有 Handler 接收 `&PipelineContext`（不可变引用），通过 `OnceLock`、`Atomic*`、`DashMap` 实现内部可变性，允许并行 Phase 中多个 Handler 安全并发操作同一上下文。

### 3.5 Provider 适配

```rust
// crates/orthic-providers/src/lib.rs
// OpenAI 兼容: OpenAI, DeepSeek, Zhipu, Moonshot, Qwen, Ollama, TGI, vLLM
// 原生适配: Anthropic (需要格式转换)
```

支持的 Provider 类型：

| Provider | 模式 | 说明 |
|----------|------|------|
| OpenAI | openai | 直接兼容 |
| Anthropic | anthropic | 请求/响应格式转换 |
| DeepSeek | openai | OpenAI 兼容 |
| Zhipu (智谱) | openai | OpenAI 兼容 |
| Moonshot (月之暗面) | openai | OpenAI 兼容 |
| Qwen (通义千问) | openai | OpenAI 兼容 |
| Ollama | openai | 本地部署 |
| TGI / vLLM | openai | 自托管推理 |

### 3.6 连接池与转发

```rust
// crates/orthic-gateway/src/forwarder.rs
pub struct DynamicForwarder {
    client: Arc<HttpClient>,        // hyper Client (连接池)
    request_timeout: Duration,
    connect_timeout: Duration,
}
```

**连接池配置**：
- `max_idle_per_host`: 每个上游主机最大空闲连接数（默认 32）
- `idle_timeout_secs`: 空闲连接超时（默认 90s）
- HTTP/2 keep-alive: 20s 间隔 / 20s 超时
- 支持 HTTP/1.1 和 HTTP/2 (ALPN 协商)

---

## 4. 认证与授权

### 4.1 Gateway API Key 认证

**触发位置**: `AuthHandler`（Pipeline Phase 1）

**认证流程**:

```
1. 提取 API Key: Authorization: Bearer sk-air-xxxxxxxx
        │
        ▼
2. 哈希 Key: hash_key(api_key) → SHA-256 哈希
        │
        ▼
3. 缓存查找: GatewayCache.get_api_key_by_hash(hash)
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
6. 解析路由: resolve_route(workspace_id, route_name, tag)
   ├─ 检查 api_key.allowed_route_ids 是否包含此路由
   └─ 获取 RouteConfig (YAML 解析)
        │
        ▼
7. 选择路由目标: 根据 RoutingStrategy
   ├─ Single:     第一个目标
   ├─ Fallback:   第一个目标 (失败后依次尝试)
   ├─ Weighted:   按权重随机
   ├─ RoundRobin: 轮询 (每路由隔离计数器)
   └─ Smart:      基于延迟/错误率/成本的智能选择
        │
        ▼
8. 解析 Provider + Model
        │
        ▼
9. 构建 RouteAuthContext → 存入 PipelineContext
```

**RouteAuthContext 结构**:

```rust
pub struct RouteAuthContext {
    pub api_key: ApiKey,
    pub route: Route,
    pub route_config: RouteConfig,
    pub parsed_config: ParsedRouteConfig,
    pub provider: Provider,
    pub target: ResolvedTarget,
    pub selected_provider_key: Option<ProviderKey>,
}
```

### 4.2 Console JWT 认证

**触发位置**: `require_auth_middleware`（Axum 中间件）

**JWT 算法**: RS256（生产环境）或 HS256（开发环境）

**Token 类型**:

| 类型 | 有效期 | 用途 |
|------|-------|------|
| Access Token | 5 分钟 | API 请求认证 |
| Refresh Token | 7 天 | 刷新 Access Token |

**Claims 结构**:

```rust
pub struct Claims {
    pub sub: String,             // 用户 ID
    pub iss: String,             // 签发者 ("orthic-user")
    pub aud: Option<String>,     // 受众
    pub exp: i64,                // 过期时间 (Unix 时间戳)
    pub iat: i64,                // 签发时间
    pub nbf: i64,                // 生效时间
    pub jti: String,             // JWT ID (用于黑名单)
    pub email: String,           // 用户邮箱
    pub org_id: Option<String>,  // 组织 ID
    pub workspace_id: Option<String>, // 工作空间 ID
    pub roles: Vec<String>,      // 角色列表
    pub sid: Option<String>,     // 会话 ID
    pub claims_version: i64,     // 版本号 (陈旧检测)
}
```

### 4.3 Workspace 提取器

Console API 使用编译期强制的 Workspace 上下文提取：

```rust
// 严格模式: JWT 必须包含 workspace_id，否则返回 401
pub struct StrictWorkspaceId(pub String);
// 用于: 读取、更新、删除操作

// 回退模式: workspace_id → org_id → user_id（不会失败）
pub struct FallbackWorkspaceId(pub String);
// 用于: 创建操作（新用户可能还没有 workspace）
```

### 4.4 签名验证

**Handler**: `SignatureHandler`（Pipeline Phase 3，并行）

**算法**: HMAC-SHA256

**防重放**: 使用 Nonce 缓存（`NonceCache`），检测重复的 `x-signature-nonce`

**签名头**:
- `x-signature`: HMAC 签名值
- `x-signature-timestamp`: 签名时间戳
- `x-signature-nonce`: 唯一随机数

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

```rust
pub struct AppState {
    pub pool: PgPool,
    pub store: Store,
    pub jwt_validator: Arc<JwtValidator>,
    pub config: Arc<Config>,
    pub encryption: Option<Arc<EncryptionService>>,
    pub cache_invalidator: CacheInvalidator,

    // 预构建服务（依赖注入）
    pub api_key_service: ApiKeyService,
    pub route_service: RouteService,
    pub provider_service: ProviderService,
    pub provider_key_service: ProviderKeyService,
    pub billing_service: BillingService,
    pub webhook_service: WebhookService,
    pub chat_log_service: ChatLogService,
    pub feedback_service: FeedbackService,
    pub pii_rule_service: PiiRuleService,
    pub dashboard_service: DashboardService,
    pub user_mgmt_service: UserMgmtService,
    pub alert_service: AlertService,
}
```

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

```rust
pub const DEFAULT_PER_PAGE: i64 = 20;     // 默认每页条数
pub const MAX_PER_PAGE: i64 = 500;        // 最大每页条数

// 查询参数:
// ?page=1&per_page=20
```

**响应格式** (以 API Key 列表为例)：

```json
{
  "keys": [...],
  "total": 42,
  "page": 1,
  "per_page": 20
}
```

---

## 6. 存储层

### 6.1 Entity + Changeset 模式

所有数据库模型遵循 **Entity + Changeset** 模式：

```rust
// Entity: 从数据库读取的不可变结构
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: String,
    pub workspace_id: String,
    pub organization_id: String,
    pub key_hash: String,            // 永不存储明文
    pub key_prefix: String,          // 显示用 (如 "sk-...")
    pub name: Option<String>,
    pub allowed_route_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub enabled: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub metadata: Option<serde_json::Value>,
    pub creator_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// Changeset: 用于创建/更新的 Builder
#[derive(Debug, Clone, Default)]
pub struct ApiKeyChangeset {
    pub workspace_id: Option<String>,
    pub name: Option<Option<String>>,     // Option<Option<T>> 区分 "未设置" 和 "设为 null"
    pub enabled: Option<bool>,
    // ...
}

impl ApiKeyChangeset {
    pub fn new() -> Self { Self::default() }
    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(Some(v.into()));
        self
    }
}
```

### 6.2 核心数据模型

| 模型 | 文件 | 说明 |
|------|------|------|
| `ApiKey` | `models/gateway/api_keys.rs` | API 密钥 (哈希存储) |
| `Route` | `models/gateway/routes.rs` | 路由元数据 |
| `RouteConfig` | `models/gateway/routes.rs` | 路由配置版本 (YAML) |
| `Provider` | `models/gateway/model_providers.rs` | LLM 提供商 |
| `ProviderKey` | `models/gateway/provider_keys.rs` | 提供商密钥 (多密钥轮换) |
| `ProviderModel` | `models/gateway/provider_models.rs` | 提供商模型 |
| `ChatLog` | `models/gateway/chat_logs.rs` | 审计日志 |
| `CreditAccount` | `models/gateway/credit_accounts.rs` | 信用账户 |
| `CreditTransaction` | `models/gateway/credit_transactions.rs` | 信用交易 |
| `Webhook` | `models/gateway/webhooks.rs` | Webhook 配置 |
| `WebhookDelivery` | `models/gateway/webhook_deliveries.rs` | Webhook 投递记录 |
| `PiiRule` | `models/gateway/pii_rules.rs` | PII 检测规则 |
| `AlertRule` | `models/gateway/alert_rules.rs` | 预警规则 |
| `RequestFeedback` | `models/gateway/request_feedback.rs` | 用户反馈 |
| `Dashboard` | `models/gateway/dashboards.rs` | 自定义仪表盘 |
| `ModelPricing` | `models/gateway/model_pricing.rs` | 模型定价 |

### 6.3 两级缓存架构

```
┌──────────────────────────────────────────────────┐
│                    请求                           │
│                      │                            │
│                      ▼                            │
│  ┌─────────────────────────────────────────────┐ │
│  │     Moka L1 (内存缓存, TTL 300s)             │ │
│  │     ├── Provider 缓存                        │ │
│  │     ├── ApiKey 缓存 (哈希查找)               │ │
│  │     └── Route 缓存                           │ │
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
│  │     ├── Channel: INVALIDATION_CHANNEL        │ │
│  │     └── 消息: Provider(id) | ApiKey(hash)    │ │
│  │              | Route(id) | All               │ │
│  └─────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────┘
```

**失效流程**:

```
Console 更新配置
  │
  ▼
CacheInvalidator.invalidate(InvalidationMessage::Route(route_id))
  │
  ▼
Redis PUBLISH "INVALIDATION_CHANNEL" message
  │
  ▼
所有 Gateway 实例订阅该 Channel
  │
  ▼
收到消息 → 清除对应 Moka L1 缓存条目
  │
  ▼
下次请求 → L1 未命中 → 从 PostgreSQL 重新加载
```

**效果**: 配置更新在毫秒级传播到所有实例。

### 6.4 加密存储

**算法**: AES-256-GCM

**DEK 策略**:

| 策略 | 适用场景 | 说明 |
|------|---------|------|
| `Single` | 私有化部署 | 整个实例共享一个 DEK |
| `Organization` | SaaS 多租户 | 每个组织独立 DEK |

**加密流程**:

```
Master Key (环境变量 / 文件)
  │
  ▼
获取或创建 DEK (按组织隔离)
  │
  ▼
DEK 用 Master Key 加密后存入 encryption_keys 表
  │
  ▼
使用 DEK + 随机 12-byte nonce
  │
  ▼
AES-256-GCM 加密 Provider API Key
  │
  ▼
存储: api_key_encrypted (密文) + api_key_nonce (nonce)
```

**解密**: 仅在请求转发时解密，明文永远不写入数据库。支持 Sidecar 模式（gRPC 远程解密，明文不离开 Sidecar 进程）。

### 6.5 数据库迁移

使用 SQLx 迁移系统：

```
crates/orthic-storage/migrations/
├── 001_add_provider_key_selection.sql
├── 20260126_cleanup_dashboard_legacy_fields.sql
├── 20260126_migrate_dashboard_to_elements.sql
├── 20260213_add_alert_tables.sql
└── ...
```

Schema 定义在 `crates/orthic-storage/schema/` 目录下。

---

## 7. 路由协议 (RouteConfig YAML)

### 7.1 概述

每个 `RouteConfig` 的 `config_yaml` 字段存储 YAML 格式的完整路由配置。该配置由 `ParsedRouteConfig` 结构解析。

### 7.2 ParsedRouteConfig 结构

```rust
// crates/orthic-route-protocol/src/config.rs
pub struct ParsedRouteConfig {
    pub routing: Option<RoutingConfig>,         // 路由目标 + 策略
    pub quota: Option<QuotaConfig>,             // 配额限制
    pub guardrails: Option<GuardrailsConfig>,   // 安全护栏
    pub policy: Option<PolicyConfig>,           // 策略引擎
    pub prompt: Option<PromptConfig>,           // 提示词工程
    pub transform: Option<TransformConfig>,     // 请求/响应转换
    pub cache: Option<CacheConfig>,             // 响应缓存
    pub security: Option<SecurityConfig>,       // 安全配置
    pub token_limit: Option<TokenLimitConfig>,  // Token 限制
    pub logging: Option<LoggingConfig>,         // 日志配置
}
```

所有字段均为 `Option`，完全由前端/用户驱动，后端不添加默认值。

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
| `smart` | 基于延迟、错误率、成本的智能路由 |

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
    injection:
      enabled: true
      action: block
    moderation:
      enabled: true
      webhook_id: "wh_xxx"
  output:
    pii:
      enabled: true
      action: mask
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
      - "\\b\\d{4}-\\d{4}-\\d{4}-\\d{4}\\b"  # 信用卡号
  sampling:
    rate: 0.1                  # 10% 采样
```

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
Rust DTOs (带 #[derive(utoipa::ToSchema)])
    │
    ▼ cargo run --bin openapi-export
OpenAPI 3.1 JSON (apps/orthic-dashboard/openapi-console.json)
    │
    ▼ openapi-typescript
TypeScript 类型 (apps/orthic-dashboard/src/api/types/console.ts)
    │
    ▼ 前端 import
React 组件（完全类型安全）
```

### 8.2 后端: DTO 定义 + utoipa 注解

**DTO 文件位置**: `crates/orthic-console/src/dto/`

```
dto/
├── api_key.rs          # API Key 创建/更新/列表 DTO
├── route.rs            # Route + RouteConfig DTO
├── provider.rs         # Provider CRUD DTO
├── provider_key.rs     # 多密钥管理 DTO
├── billing.rs          # 信用账户/交易/发票 DTO
├── webhook.rs          # Webhook DTO
├── chat_log.rs         # 聊天日志 DTO
├── feedback.rs         # 用户反馈 DTO
├── dashboard.rs        # 仪表盘 DTO
├── pii_rule.rs         # PII 规则 DTO
├── alerts.rs           # 预警规则 DTO
├── synthetic.rs        # 合成流量 DTO
├── user_mgmt.rs        # 用户管理 DTO
└── mod.rs              # 模块导出 + 分页工具
```

**DTO 示例**:

```rust
// crates/orthic-console/src/dto/api_key.rs

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CreateApiKeyRequest {
    pub name: Option<String>,
    pub allowed_route_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ApiKeyResponse {
    pub id: String,
    pub name: Option<String>,
    pub key_prefix: String,
    pub enabled: bool,
    pub allowed_route_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    // ...
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ApiKeyWithSecretResponse {
    #[serde(flatten)]
    pub key: ApiKeyResponse,
    pub secret: String,    // 仅在创建/轮换时返回
}
```

### 8.3 OpenAPI 规范生成

**OpenAPI 定义**: `crates/orthic-console/src/api/openapi.rs`

```rust
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Orthic Console API",
        version = "0.1.0",
        description = "Management console API for Orthic platform..."
    ),
    servers(
        (url = "http://localhost:4000", description = "Local development"),
        (url = "https://console-api.orthic.io", description = "Production")
    ),
    tags(
        (name = "api-keys", description = "API Key management"),
        (name = "providers", description = "LLM Provider management"),
        (name = "routes", description = "Endpoint management"),
        (name = "billing", description = "Billing and credits"),
        (name = "webhooks", description = "Webhook management"),
        (name = "chat-logs", description = "Chat log queries"),
        (name = "pii-rules", description = "PII detection rules"),
        (name = "alerts", description = "Alert rules and budget management"),
        (name = "users", description = "User management"),
        (name = "provider-keys", description = "Provider key management"),
        (name = "dashboards", description = "Custom dashboard management"),
        (name = "metrics", description = "Metrics query and registry"),
        (name = "feedback", description = "User feedback on LLM responses"),
        (name = "synthetic", description = "Synthetic traffic management")
    ),
    paths(...),       // 所有端点
    components(
        schemas(...)  // 所有 DTO Schema
    ),
    modifiers(&SecurityAddon)  // Bearer JWT 安全方案
)]
pub struct ApiDoc;
```

**安全方案**:

```rust
SecurityScheme::Http(
    HttpBuilder::new()
        .scheme(HttpAuthScheme::Bearer)
        .bearer_format("JWT")
        .description(Some("JWT Bearer token from orthic-user login"))
        .build(),
)
```

**运行时路由**:

- `GET /swagger-ui/` → Swagger UI 交互页面
- `GET /api-docs/openapi.json` → OpenAPI JSON 规范

**离线导出** (无需启动服务器):

```bash
cargo run --bin openapi-export --features openapi -p orthic-console \
  -- -o apps/orthic-dashboard/openapi-console.json
```

### 8.4 前端: TypeScript 类型生成

**package.json 脚本**:

```json
{
  "scripts": {
    "generate:spec": "cd ../../ && cargo run --bin openapi-export --features openapi -p orthic-console -- -o apps/orthic-dashboard/openapi-console.json",
    "generate:types": "openapi-typescript openapi-console.json -o src/api/types/console.ts",
    "generate:user-types": "openapi-typescript http://localhost:3000/api-docs/openapi.json -o src/api/types/user.ts",
    "generate-api": "npm run generate:spec && npm run generate:types"
  }
}
```

**生成的 TypeScript 类型** (`src/api/types/console.ts`):

```typescript
// 自动生成 - 请勿手动编辑

export interface paths {
  "/keys": {
    get: operations["list_api_keys"];
    post: operations["create_api_key"];
  };
  "/keys/{id}": {
    get: operations["get_api_key"];
    patch: operations["update_api_key"];
    delete: operations["delete_api_key"];
  };
  // ... 所有端点
}

export interface components {
  schemas: {
    CreateApiKeyRequest: {
      name?: string;
      allowed_route_ids?: string[];
      rpm_limit?: number;
      // ...
    };
    ApiKeyResponse: {
      id: string;
      name?: string;
      key_prefix: string;
      enabled: boolean;
      // ...
    };
    // ... 所有 DTO
  };
}
```

### 8.5 前端: API 客户端

**Axios 客户端** (`apps/orthic-dashboard/src/api/client.ts`):

```typescript
const CONSOLE_API_URL = window.__CONFIG__?.CONSOLE_API_URL || '/api/admin';

function createClient(baseURL: string): AxiosInstance {
  const client = axios.create({
    baseURL,
    timeout: 30000,
    headers: { 'Content-Type': 'application/json' }
  });

  // 请求拦截: 自动注入 JWT Token
  client.interceptors.request.use((config) => {
    const token = useAuthStore.getState().accessToken;
    if (token) {
      config.headers.Authorization = `Bearer ${token}`;
    }
    return config;
  });

  // 响应拦截: 401 自动登出
  client.interceptors.response.use(
    (response) => response,
    async (error: AxiosError) => {
      if (error.response?.status === 401) {
        useAuthStore.getState().logout();
      }
      return Promise.reject(error);
    }
  );

  return client;
}

export const consoleApi = createClient(CONSOLE_API_URL);
```

**类型安全的 API 包装** (`apps/orthic-dashboard/src/api/console.ts`):

```typescript
import type { components } from './types/console';

export type ApiKey = components['schemas']['ApiKeyResponse'];
export type CreateApiKeyRequest = components['schemas']['CreateApiKeyRequest'];

export const apiKeysApi = {
  list: async (params?: PaginationParams) => {
    const response = await consoleApi.get<ApiKeyListResponse>('/keys', { params });
    return response.data;
  },
  create: async (data: CreateApiKeyRequest) => {
    const response = await consoleApi.post<CreateApiKeyResponse>('/keys', data);
    return response.data;
  },
  // ...
};
```

### 8.6 类型安全约束规则

1. **永远不要手写前端 TypeScript 类型**（对应后端 DTO 的部分）
2. 修改 `crates/orthic-console/src/dto/` 中的 DTO 后，必须运行 `generate-api`
3. CI 应验证合约: 后端 DTO 变更 → OpenAPI 变更 → TS 类型变更 → 编译检查

---

## 9. 错误处理

### 9.1 统一错误类型

```rust
// crates/orthic-common/src/orthic_error.rs

pub struct OrthicError {
    pub code: ErrorCode,           // (错误码, HTTP 状态码) 对
    pub message: String,
    source: Option<Box<dyn StdError + Send + Sync>>,
}

pub struct ErrorCode(pub i32, pub StatusCode);
```

### 9.2 错误码注册表 (7 位: MMM_EEEE)

| 范围 | 模块 | 示例 |
|------|------|------|
| **100_xxxx** | Gateway 通用 | 1000001 INVALID_PARAM, 1000002 NOT_FOUND |
| **101_xxxx** | Gateway 认证 | 1010001 UNAUTHORIZED, 1010003 KEY_EXPIRED |
| **102_xxxx** | Gateway 合规 | 1020001 CONTENT_BLOCKED |
| **103_xxxx** | Gateway 计费/配额 | 1030001 RATE_LIMITED, 1030002 QUOTA_EXCEEDED |
| **400_xxxx** | 用户管理 | |
| **401_xxxx** | 用户/组织 | 4010001 USER_NOT_FOUND, 4011001 ORG_NOT_FOUND |
| **402_xxxx** | 认证/会话 | 4020001 AUTH_INVALID_CREDENTIALS, 4020002 AUTH_TOKEN_EXPIRED |
| **403_xxxx** | RBAC | 4030001 RBAC_PERMISSION_DENIED |
| **500_xxxx** | Console API | 5000101 CONSOLE_TOKEN_MISSING |
| **501_xxxx** | Console API Key | |
| **502_xxxx** | Console Route | |
| **503_xxxx** | Console Provider | |
| **888_xxxx** | 基础设施 | 8880001 INTERNAL, 8880002 DATABASE, 8880003 CACHE |
| **900_xxxx** | 设置 | 9000001 SETTINGS_UNKNOWN_KEY |

### 9.3 错误自动映射 HTTP 状态码

每个 `ErrorCode` 在定义时绑定 HTTP 状态码：

```rust
pub const UNAUTHORIZED: ErrorCode = ErrorCode(1010001, StatusCode::UNAUTHORIZED);     // 401
pub const RATE_LIMITED: ErrorCode = ErrorCode(1030001, StatusCode::TOO_MANY_REQUESTS); // 429
pub const NOT_FOUND: ErrorCode = ErrorCode(1000002, StatusCode::NOT_FOUND);            // 404
pub const INTERNAL: ErrorCode = ErrorCode(8880001, StatusCode::INTERNAL_SERVER_ERROR);  // 500
```

### 9.4 JSON 错误响应格式

```json
{
  "error": {
    "code": 1010001,
    "message": "Unauthorized: invalid API key"
  }
}
```

Console API 可额外包含字段级验证错误：

```json
{
  "error": {
    "code": 1000001,
    "message": "Validation error",
    "details": [
      { "field": "name", "message": "name is required" }
    ]
  }
}
```

---

## 10. 可观测性

### 10.1 日志宏

```rust
// crates/orthic-telemetry/src/macros.rs

// 基础日志 (自动注入 where_ = "文件:行号")
info_!(user_id = 123, "processing request");
debug_!("route resolved: {:?}", route);
warn_!(error = %e, retry = 3, "connection failed");
error_!(code = "E001", "critical failure");

// 追踪 Span
let span = info_span_!("handle_request", logid = %logid);
async { /* ... */ }.instrument(span).await;
```

**`where_` 字段**: 编译时注入源文件路径和行号，例如 `where_ = "crates/orthic-gateway/src/handler.rs:42"`。

### 10.2 Prometheus 指标

**指标前缀**: `orthic_gateway_*`

**核心指标**:

| 指标名 | 类型 | 说明 |
|--------|------|------|
| `orthic_gateway_requests_total` | Counter | 请求总数 |
| `orthic_gateway_request_duration_seconds` | Histogram | 请求延迟 |
| `orthic_gateway_tokens_total` | Counter | Token 总量 (input/output) |
| `orthic_gateway_cost_micro_cents_total` | Counter | 成本 (微分) |
| `orthic_gateway_time_to_first_token_seconds` | Histogram | 首 Token 延迟 |

**标签维度**:

```rust
pub struct RequestLabels<'a> {
    pub org_id: &'a str,
    pub workspace_id: &'a str,
    pub route_id: &'a str,
    pub provider: &'a str,
    pub model: &'a str,
    pub status: &'a str,          // "success" | "error"
    pub error_type: &'a str,      // "rate_limit", "timeout", "provider_error"
    pub streaming: bool,
}
```

**配额指标**: RPM/TPM/TPD/RPD 剩余量和限制值

**护栏指标**: PII、注入、审核事件（阶段/动作/结果）

### 10.3 分布式追踪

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

### 10.4 审计日志

所有 LLM 请求记录到 `chat_logs` 表：

- 请求/响应内容（可配置采样率和脱敏）
- Token 使用量
- 成本
- Provider、Model、Route 信息
- 客户端 IP
- 延迟指标

---

## 11. 多租户体系

### 11.1 租户层级

```
Organization (组织)
  └── Workspace (工作空间)
       └── Project (项目)
```

### 11.2 数据隔离

- 所有核心表都包含 `workspace_id` 和 `organization_id` 字段
- 查询默认按 `workspace_id` 过滤
- Platform Provider 对所有工作空间可见（`source = 'platform'`）

### 11.3 加密隔离

当 `dek_strategy = "organization"` 时：
- 每个组织拥有独立的 DEK (Data Encryption Key)
- 组织 A 的加密密钥无法解密组织 B 的数据
- 支持 SaaS 多租户场景

### 11.4 部署模式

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
| `crates/orthic-gateway/src/forwarder.rs` | 请求转发 |
| `crates/orthic-gateway/src/core/proxy/mod.rs` | 代理核心 |
| `crates/orthic-gateway/src/hooks/mod.rs` | 生命周期钩子 |
| `crates/orthic-gateway/src/pipeline/pipeline_processor.rs` | DAG 管线 |
| `crates/orthic-gateway/src/pipeline/dag/context.rs` | 管线上下文 |
| `crates/orthic-gateway/src/pipeline/dag/framework/handler.rs` | Handler 特性 |
| `crates/orthic-gateway/src/pipeline/handlers/*.rs` | 所有 Handler |
| `crates/orthic-gateway/src/auth/apikey.rs` | API Key 认证 |
| `crates/orthic-gateway/src/routing/target.rs` | 路由策略 |
| `crates/orthic-console/src/init.rs` | Console 路由构建 |
| `crates/orthic-console/src/api/openapi.rs` | OpenAPI 规范定义 |
| `crates/orthic-console/src/dto/*.rs` | 所有 DTO |
| `crates/orthic-console/src/middleware/auth.rs` | JWT 认证 |
| `crates/orthic-console/src/middleware/workspace.rs` | Workspace 提取器 |
| `crates/orthic-console/src/state.rs` | AppState |
| `crates/orthic-storage/src/store.rs` | SQL 操作 |
| `crates/orthic-storage/src/cached.rs` | 两级缓存 |
| `crates/orthic-storage/src/encryption/service.rs` | 加密服务 |
| `crates/orthic-storage/src/models/gateway/*.rs` | 数据库模型 |
| `crates/orthic-common/src/orthic_error.rs` | 错误码 |
| `crates/orthic-common/src/logid.rs` | LogId 生成 |
| `crates/orthic-route-protocol/src/config.rs` | 路由配置类型 |
| `crates/orthic-telemetry/src/macros.rs` | 日志宏 |
| `crates/orthic-telemetry/src/metrics.rs` | Prometheus 指标 |
| `crates/orthic-user/src/auth/jwt.rs` | JWT 签发/验证 |
| `crates/orthic-providers/src/lib.rs` | Provider 注册 |
| `config/orthic.example.yaml` | 配置模板 |
| `apps/orthic-dashboard/package.json` | 前端脚本 |
| `apps/orthic-dashboard/src/api/client.ts` | Axios 客户端 |
| `apps/orthic-dashboard/src/api/console.ts` | API 包装函数 |
| `apps/orthic-dashboard/openapi-console.json` | 生成的 OpenAPI 规范 |
| `apps/orthic-dashboard/src/api/types/console.ts` | 生成的 TS 类型 |
