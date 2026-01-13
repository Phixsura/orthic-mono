# Gateway 集成进度

## 概述

本文档记录 RouteConfig 完整协议作用于 Gateway 的实现进度。

## 实现阶段

### Phase 1: 扩展 ParsedRouteConfig ✅ 已完成

**目标**: 定义完整的配置类型，支持 YAML 预解析

| 任务 | 状态 | 说明 |
|------|------|------|
| 设计 ParsedRouteConfig 结构 | ✅ 完成 | 见 gateway-integration.md |
| 设计 GuardrailsConfig 结构 | ✅ 完成 | 见 guardrails.md |
| 设计 PromptConfig 结构 | ✅ 完成 | 见 protocol.md |
| 设计 TransformConfig 结构 | ✅ 完成 | 见 protocol.md |
| 设计 CacheConfig 结构 | ✅ 完成 | 见 protocol.md |
| 设计 LoggingConfig 结构 | ✅ 完成 | 见 protocol.md |
| 代码实现 config.rs | ✅ 完成 | 800+ 行完整类型定义 |
| 修改 RouteResolver | ✅ 完成 | 支持预解析到 RouteAuthContext |

**已实现文件**:
- [x] `crates/airlock-gateway/src/routing/config.rs` - 完整配置类型定义
- [x] `crates/airlock-gateway/src/routing/resolver.rs` - 预解析集成
- [x] `crates/airlock-gateway/src/routing/mod.rs` - 导出新类型

---

### Phase 2: 实现 Guardrails Handlers ✅ 已完成

**目标**: 实现输入/输出 Guardrails 处理

| 任务 | 状态 | 说明 |
|------|------|------|
| InputGuardrailHandler | ✅ 完成 | PRE_REQUEST 阶段 |
| OutputGuardrailHandler | ✅ 完成 | POST_RESPONSE 阶段 |
| PII 检测集成 | ✅ 完成 | 使用现有 PiiDetection trait |
| 注入检测集成 | ✅ 完成 | 使用现有 InjectionDetector |
| 敏感词检测集成 | ✅ 完成 | 使用现有 SensitiveWordFilter |
| Webhook 集成 | ✅ 完成 | HTTP 调用 (WebhookClient) |
| OpenAI Moderation 集成 | ✅ 完成 | OpenAIModerator 客户端 + guardrails 集成 |

**已实现文件**:
- [x] `crates/airlock-gateway/src/pipeline/handlers/guardrails.rs` - 统一的 Guardrails Handler
- [x] `crates/airlock-gateway/src/pipeline/handlers/mod.rs` - 导出 Handler

**Handler 功能**:
- `InputGuardrailHandler`: 注入检测、PII 检测、敏感词检测
- `OutputGuardrailHandler`: PII 检测、内容过滤
- `GuardrailCheckResult`: 检查结果封装
- `GuardrailFinding`: 发现详情记录

---

### Phase 3: 实现其他 Handlers ✅ 主体完成

**目标**: 实现 Prompt、Transform、Cache 等 Handler

| 任务 | 状态 | 说明 |
|------|------|------|
| PromptHandler | ✅ 完成 | System Prompt 注入 |
| RequestTransformHandler | ✅ 完成 | 请求参数转换 |
| ResponseTransformHandler | ✅ 完成 | 响应格式转换 |
| CacheLookupHandler | ✅ 完成 | PRE_FORWARD 阶段缓存查找 |
| CacheStoreHandler | ✅ 完成 | POST_RESPONSE 阶段缓存存储 |
| Redis 后端 | ✅ 完成 | RedisCache 实现 CacheBackend trait |
| 语义缓存 | ⏳ 待实现 | 需要向量库集成 |

**已实现文件**:
- [x] `crates/airlock-gateway/src/pipeline/handlers/prompt.rs` - 8 个单元测试
- [x] `crates/airlock-gateway/src/pipeline/handlers/transform.rs` - 5 个单元测试
- [x] `crates/airlock-gateway/src/pipeline/handlers/cache.rs` - 4 个单元测试

**Handler 功能**:
- `PromptHandler`: Prepend/Append/Replace 系统提示，支持 {{变量}} 模板
- `RequestTransformHandler`: 参数覆盖、消息限制、字段剥离
- `ResponseTransformHandler`: 格式归一化、字段剥离、元数据注入
- `CacheLookupHandler`: 基于 SHA256 哈希的精确缓存查找
- `CacheStoreHandler`: 响应缓存存储，支持 TTL 配置
- `CacheBackend` trait: 可插拔缓存后端抽象
- `RedisCache`: Redis 缓存后端实现，支持 TTL 和自动连接管理
- `create_redis_cache()`: 工厂函数从 URL 创建 Redis 缓存
- 提供 `apply_stored_*_transforms` 工具函数供 forwarder 使用

---

### Phase 4: 集成到 Pipeline ✅ 已完成

**目标**: 修改 PipelineProcessor 支持 RouteConfig Handlers

| 任务 | 状态 | 说明 |
|------|------|------|
| 集成 RouteConfig Handlers | ✅ 完成 | 所有 handlers 已集成到 pipeline |
| Handler 池化 | ✅ 完成 | Handlers 在 PipelineProcessor 中复用 |
| Fallback 逻辑 | ✅ 完成 | 配额超限时自动切换备用端点 |
| Stream chunk hook | ✅ 完成 | 流式响应逐块 PII 检测和内容累积 |
| Post-response 错误处理 | ✅ 完成 | 完整错误分类、指标记录、RouteConfig 日志 |
| 并行执行优化 | ⏳ TODO | 无依赖检查并行 (未来优化) |

**已修改文件**:
- [x] `crates/airlock-gateway/src/pipeline/pipeline_processor.rs` - 集成所有 handlers
- [x] `crates/airlock-gateway/src/pipeline/handlers/guardrails.rs` - 添加 with_optional_pii_detector

**Pipeline 流程**:
```
pre_request phase:
  auth → input_guardrails → filter → ratelimit

pre_forward phase:
  cache_lookup → prompt → request_transform → tokenizer → quota → credit → audit_request

post_response phase:
  output_guardrails → response_transform → cache_store → billing → usage → audit_response
```

---

## 当前优先级

```
1. [HIGH] Phase 1 代码实现 - ParsedRouteConfig 类型定义
   ├─ config.rs 配置类型
   └─ RouteResolver 预解析

2. [HIGH] Phase 2 代码实现 - Guardrails Handlers
   ├─ InputGuardrailHandler (PRE_REQUEST)
   └─ OutputGuardrailHandler (POST_RESPONSE)

3. [MEDIUM] Phase 3 代码实现 - 其他 Handlers
   ├─ PromptHandler
   ├─ TransformHandler
   └─ CacheHandler

4. [MEDIUM] Phase 4 代码实现 - Pipeline 集成
   └─ 动态构建 + 优化
```

---

## 接口变更

### RouteAuthContext 扩展

```rust
// Before
pub struct RouteAuthContext {
    pub api_key: ApiKey,
    pub route: Route,
    pub route_config: RouteConfig,
    pub provider: Provider,
    pub target: ResolvedTarget,
}

// After
pub struct RouteAuthContext {
    pub api_key: ApiKey,
    pub route: Route,
    pub route_config: RouteConfig,
    pub parsed_config: ParsedRouteConfig,  // 新增: 预解析配置
    pub provider: Provider,
    pub target: ResolvedTarget,
}
```

### CachedStore 扩展

```rust
// 缓存预解析配置
impl CachedStore {
    pub async fn resolve_route_with_config(
        &self,
        workspace_id: &str,
        name: &str,
        tag: Option<&str>,
    ) -> Result<(Route, RouteConfig, ParsedRouteConfig), StorageError>;
}
```

---

## 测试计划

### 单元测试

| 模块 | 测试文件 | 状态 |
|------|----------|------|
| ParsedRouteConfig 解析 | `config_test.rs` | ⏳ |
| PII 检测 | `pii_test.rs` | ⏳ |
| 注入检测 | `injection_test.rs` | ⏳ |
| InputGuardrailHandler | `input_guardrail_test.rs` | ⏳ |
| OutputGuardrailHandler | `output_guardrail_test.rs` | ⏳ |

### 集成测试

| 场景 | 测试文件 | 状态 |
|------|----------|------|
| 完整 Pipeline 流程 | `pipeline_integration_test.rs` | ⏳ |
| Guardrails 端到端 | `guardrails_e2e_test.rs` | ⏳ |

---

## 文档更新日志

| 日期 | 更新内容 |
|------|----------|
| 2024-12-31 | 创建进度文档 |
| 2024-12-31 | 添加 guardrails.md |
| 2024-12-31 | 添加 gateway-integration.md |
| 2024-12-31 | Phase 1 完成: ParsedRouteConfig 类型定义 (~800 行) |
| 2024-12-31 | Phase 1 完成: RouteResolver 预解析集成 |
| 2024-12-31 | Phase 2 完成: InputGuardrailHandler 实现 |
| 2024-12-31 | Phase 2 完成: OutputGuardrailHandler 实现 |
| 2024-12-31 | Phase 3 完成: PromptHandler 实现 (8 tests) |
| 2024-12-31 | Phase 3 完成: Request/ResponseTransformHandler (5 tests) |
| 2024-12-31 | Phase 4 完成: Pipeline 集成所有 RouteConfig Handlers |
| 2024-12-31 | Phase 3 完成: CacheHandler 实现 (CacheLookupHandler + CacheStoreHandler) |
| 2024-12-31 | Phase 4 更新: Pipeline 集成 cache_lookup 和 cache_store 步骤 |
| 2024-12-31 | Phase 3 完成: Redis 缓存后端 (RedisCache 实现 CacheBackend trait) |
| 2024-12-31 | Phase 2 更新: Webhook 集成完成 (WebhookClient + HTTP 调用) |
| 2025-12-31 | Phase 2 更新: SimplePiiDetector 无数据库 PII 检测 (9 tests) |
