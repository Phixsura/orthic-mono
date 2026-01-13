# Gateway 集成架构

## 概述

本文档描述 RouteConfig 如何完整作用于 Gateway 的请求处理流程。

## 配置解析架构

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        RouteConfig (数据库)                                  │
│  config_yaml: String  ─────────────────────────────────────────────────────►│
└─────────────────────────────────────────────────────────────────────────────┘
                                      │
                                      ▼ 预解析 + 缓存
┌─────────────────────────────────────────────────────────────────────────────┐
│                      ParsedRouteConfig (强类型)                              │
├─────────────────────────────────────────────────────────────────────────────┤
│  routing: RoutingConfig      ──► targets, strategy, retry, timeout          │
│  quota: QuotaConfig          ──► rpm, tpm, rpd, tpd, budget                 │
│  guardrails: GuardrailsConfig                                               │
│    ├─ input: InputGuardrails ──► pii, injection, sensitive, moderation     │
│    └─ output: OutputGuardrails ──► pii, content_filter                      │
│  prompt: PromptConfig        ──► system_prompt, variables                   │
│  transform: TransformConfig  ──► request, response                          │
│  cache: CacheConfig          ──► exact, semantic                            │
│  logging: LoggingConfig      ──► level, record, redact, sampling            │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 完整处理流程

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                    POST /v1/chat/completions                                 │
│                    model: "finance-bot:dev"                                  │
│                    Authorization: Bearer sk-air-xxx                          │
└────────────────────────────────┬────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Phase 1: PRE_REQUEST (身份验证 + 输入处理)                                   │
│  ┌─────────┐   ┌─────────────┐   ┌─────────────┐   ┌─────────────┐          │
│  │  Auth   │──►│ Input Guard │──►│  Transform  │──►│   Prompt    │          │
│  │ Handler │   │   rails     │   │  (request)  │   │  Handler    │          │
│  └────┬────┘   └──────┬──────┘   └──────┬──────┘   └──────┬──────┘          │
│       │               │                 │                 │                  │
│       ▼               ▼                 ▼                 ▼                  │
│  routing:        guardrails.input: transform.request: prompt:               │
│  - targets       - pii              - params_override  - system_prompt      │
│  - strategy      - injection        - message_limit    - variables          │
│  - retry         - sensitive_words                                          │
│                  - moderation                                                │
│                  - webhook                                                   │
└────────────────────────────────┬────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Phase 2: PRE_FORWARD (资源检查)                                             │
│  ┌─────────────┐   ┌─────────────┐   ┌─────────────┐   ┌─────────────┐      │
│  │   Cache     │──►│  Tokenizer  │──►│   Quota     │──►│   Credit    │      │
│  │   Check     │   │   Handler   │   │   Check     │   │   Check     │      │
│  └──────┬──────┘   └─────────────┘   └──────┬──────┘   └─────────────┘      │
│         │                                   │                                │
│         ▼                                   ▼                                │
│    cache:                              Route 级别限流:                        │
│    - exact                             - rpm_limit                           │
│    - semantic                          - tpm_limit                           │
│                                        - rpd_limit                           │
│    cache hit? ──► 跳过转发              - tpd_limit                           │
└────────────────────────────────┬────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  FORWARD: 转发到 Provider                                                    │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  routing.strategy:                                                   │    │
│  │  ├─ single ──► 使用第一个 target                                     │    │
│  │  ├─ fallback ──► 主模型失败时按优先级切换                             │    │
│  │  ├─ weighted ──► 按权重随机选择                                       │    │
│  │  ├─ round_robin ──► 轮询负载均衡                                      │    │
│  │  ├─ semantic ──► 根据请求意图选择模型                                 │    │
│  │  └─ smart ──► 基于成本/延迟/质量自动选择                              │    │
│  │                                                                      │    │
│  │  routing.retry:                                                      │    │
│  │  - max_attempts: 3                                                   │    │
│  │  - retry_on: [429, 500, 502, 503, 504]                              │    │
│  │  - backoff: exponential                                              │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
└────────────────────────────────┬────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  Phase 3: POST_RESPONSE (输出处理 + 计费)                                    │
│  ┌─────────────┐   ┌─────────────┐   ┌─────────────┐   ┌─────────────┐      │
│  │Output Guard │──►│  Transform  │──►│   Billing   │──►│   Logging   │      │
│  │   rails     │   │ (response)  │   │  + Usage    │   │  + Audit    │      │
│  └──────┬──────┘   └──────┬──────┘   └─────────────┘   └──────┬──────┘      │
│         │                 │                                   │              │
│         ▼                 ▼                                   ▼              │
│  guardrails.output: transform.response:                 logging:            │
│  - pii             - normalize                          - level             │
│  - content_filter  - strip_fields                       - record            │
│  - webhook                                              - redact            │
│                                                         - sampling          │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 配置 → Handler 映射

| 配置节 | Pipeline Phase | Handler | 说明 |
|--------|---------------|---------|------|
| `routing.targets` | PRE_REQUEST | AuthHandler | Target 选择 |
| `routing.strategy` | PRE_REQUEST | AuthHandler | 路由策略 |
| `routing.retry` | FORWARD | ForwardHandler | 重试逻辑 |
| `routing.timeout_secs` | FORWARD | ForwardHandler | 超时控制 |
| `guardrails.input` | PRE_REQUEST | InputGuardrailHandler | 输入安全检查 |
| `guardrails.output` | POST_RESPONSE | OutputGuardrailHandler | 输出安全检查 |
| `prompt.system_prompt` | PRE_REQUEST | PromptHandler | System Prompt 注入 |
| `prompt.variables` | PRE_REQUEST | PromptHandler | 变量替换 |
| `transform.request` | PRE_REQUEST | TransformHandler | 请求转换 |
| `transform.response` | POST_RESPONSE | TransformHandler | 响应转换 |
| `cache.exact` | PRE_FORWARD | CacheHandler | 精确缓存 |
| `cache.semantic` | PRE_FORWARD | CacheHandler | 语义缓存 |
| `logging.level` | POST_RESPONSE | AuditHandler | 日志级别 |
| `logging.redact` | POST_RESPONSE | AuditHandler | 敏感信息脱敏 |
| `logging.sampling` | POST_RESPONSE | AuditHandler | 采样率 |

## 缓存架构

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                     Request: model="finance-bot:dev"                         │
└─────────────────────────────┬───────────────────────────────────────────────┘
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                         RouteResolver                                        │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  L1 Cache (Moka)                                                     │    │
│  │  Key: "ws_xxx:finance-bot:dev"                                       │    │
│  │  Value: (Route, RouteConfig, ParsedRouteConfig)                      │    │
│  │  TTL: 300s | Max: 10,000 entries                                    │    │
│  └────────────────────────┬────────────────────────────────────────────┘    │
│                           │ Miss                                             │
│                           ▼                                                  │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  PostgreSQL (Store.resolve_route)                                    │    │
│  │  + YAML 预解析 → ParsedRouteConfig                                   │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                     Redis Pub/Sub (Hot Reload)                               │
│  Channel: cache:invalidation                                                 │
│  Message: route:ws_xxx:finance-bot                                           │
│                                                                              │
│  Gateway A ◄──────────────────────────────────────────► Gateway B            │
│  (invalidate)                                            (invalidate)        │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 动态 Pipeline 构建

基于 RouteConfig，动态构建 Pipeline：

```rust
impl PipelineProcessor {
    /// 根据 RouteConfig 动态构建 Pipeline
    fn build_pipeline(&self, parsed_config: &ParsedRouteConfig) -> Pipeline<PipelineContext> {
        let mut pre_request = Phase::sequential("pre_request");

        // 1. Auth (必须)
        pre_request = pre_request.with_step(
            Step::new("auth").with_handler(Box::new(AuthHandler::new(self.resolver.clone())))
        );

        // 2. Input Guardrails (根据配置)
        if parsed_config.guardrails.input.has_checks() {
            pre_request = pre_request.with_step(
                Step::new("input_guardrails")
                    .with_handler(Box::new(InputGuardrailHandler::new(
                        parsed_config.guardrails.input.clone()
                    )))
            );
        }

        // 3. Transform Request (根据配置)
        if let Some(ref transform) = parsed_config.transform.request {
            pre_request = pre_request.with_step(
                Step::new("transform_request")
                    .with_handler(Box::new(TransformHandler::for_request(transform.clone())))
            );
        }

        // 4. Prompt Injection (根据配置)
        if let Some(ref prompt) = parsed_config.prompt.system_prompt {
            pre_request = pre_request.with_step(
                Step::new("prompt")
                    .with_handler(Box::new(PromptHandler::new(prompt.clone())))
            );
        }

        // ... 继续构建其他阶段

        Pipeline::builder()
            .pre_request(pre_request)
            .pre_forward(self.build_pre_forward_phase(parsed_config))
            .post_response(self.build_post_response_phase(parsed_config))
            .build()
    }
}
```

## 性能优化

### 1. 预解析缓存

```rust
/// 缓存中存储预解析的配置
struct CachedRouteData {
    route: Route,
    route_config: RouteConfig,
    parsed: ParsedRouteConfig,  // 预解析结果
}
```

### 2. Handler 复用

```rust
/// Handler 池，避免每次请求创建新实例
struct HandlerPool {
    input_guardrail: Arc<InputGuardrailHandler>,
    output_guardrail: Arc<OutputGuardrailHandler>,
    // ...
}
```

### 3. 并行执行

```rust
// 对于无依赖的 Guardrail 检查，并行执行
let (pii_result, injection_result) = tokio::join!(
    pii_handler.check(&content),
    injection_handler.check(&content)
);
```

## Rust 类型定义

### ParsedRouteConfig

```rust
/// 完整的路由配置 (预解析)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedRouteConfig {
    pub routing: RoutingConfig,
    #[serde(default)]
    pub guardrails: GuardrailsConfig,
    #[serde(default)]
    pub prompt: PromptConfig,
    #[serde(default)]
    pub transform: TransformConfig,
    #[serde(default)]
    pub cache: RouteCache Config,
    #[serde(default)]
    pub logging: LoggingConfig,
}

impl ParsedRouteConfig {
    /// 从 YAML 字符串解析
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        serde_yaml::from_str(yaml)
    }
}
```

### GuardrailsConfig

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GuardrailsConfig {
    #[serde(default)]
    pub input: InputGuardrails,
    #[serde(default)]
    pub output: OutputGuardrails,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InputGuardrails {
    pub pii: Option<PiiConfig>,
    pub injection: Option<InjectionConfig>,
    pub sensitive_words: Option<SensitiveWordsConfig>,
    pub webhook: Option<WebhookConfig>,
    pub moderation: Option<ModerationConfig>,
}

impl InputGuardrails {
    /// 是否有任何检查启用
    pub fn has_checks(&self) -> bool {
        self.pii.as_ref().map_or(false, |c| c.enabled)
            || self.injection.as_ref().map_or(false, |c| c.enabled)
            || self.sensitive_words.as_ref().map_or(false, |c| c.enabled)
            || self.webhook.as_ref().map_or(false, |c| c.enabled)
            || self.moderation.as_ref().map_or(false, |c| c.enabled)
    }
}
```

### 其他配置类型

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptConfig {
    pub system_prompt: Option<SystemPromptConfig>,
    pub variables: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformConfig {
    pub request: Option<RequestTransform>,
    pub response: Option<ResponseTransform>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteCacheConfig {
    pub exact: Option<ExactCacheConfig>,
    pub semantic: Option<SemanticCacheConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub enabled: bool,
    pub level: LogLevel,
    pub record: Option<RecordConfig>,
    pub redact: Option<RedactConfig>,
    pub sampling: Option<SamplingConfig>,
}
```
