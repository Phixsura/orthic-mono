# 完整请求链路 (含 Sidecar)

```
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                    完整请求链路 (含 Sidecar)                                          │
│           API Key → Route → Provider → ProviderKey → Sidecar → Forward              │
└─────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 客户端请求

```
POST /v1/chat/completions HTTP/1.1
Host: gateway.example.com
Authorization: Bearer ak_ws123_xxxxxxxxxxxx
Content-Type: application/json

{
  "model": "gpt-4o",
  "messages": [
    {"role": "user", "content": "Hello"}
  ],
  "stream": false
}
```

---

================================================================================
 STEP 1: TCP 连接接受
 [crates/airlock-gateway/src/gateway.rs:482-486]
================================================================================

操作: TcpListener 接受新连接
输入: 客户端 TCP 连接请求
输出: TcpStream

```
TcpListener::bind("0.0.0.0:8080")
    ↓
listener.accept().await
    ↓
(TcpStream, SocketAddr)
```

---

================================================================================
 STEP 2: 更新连接计数
 [crates/airlock-gateway/src/gateway.rs:492-493]
================================================================================

操作: 递增活跃连接数
输入: AtomicI64 计数器
输出: Prometheus 指标更新

```
active_connections.fetch_add(1, Ordering::Relaxed)
    ↓
metrics::set_active_connections("gateway", count)
```

---

================================================================================
 STEP 3: 启动异步任务处理连接
 [crates/airlock-gateway/src/gateway.rs:495]
================================================================================

操作: 为每个连接创建独立 Task
输入: TcpStream
输出: tokio::spawn Task

```
tokio::spawn(async move {
    // 处理此连接的所有请求
})
```

---

================================================================================
 STEP 4: HTTP/1.1 协议解析
 [crates/airlock-gateway/src/gateway.rs:501]
================================================================================

操作: Hyper 解析 HTTP 请求
输入: TcpStream (原始字节流)
输出: Request<hyper::body::Incoming>

```
http1::Builder::new()
    .serve_connection(io, service)
    .await
```

---

================================================================================
 STEP 5: 生成请求唯一标识 (LogId)
 [crates/airlock-gateway/src/gateway.rs:154]
================================================================================

操作: 生成 UUID 格式的请求追踪 ID
输入: 无
输出: LogId (如 "req_a1b2c3d4-e5f6-7890-abcd-ef1234567890")

```
let logid = LogId::new();
// logid = "req_a1b2c3d4..."
```

---

================================================================================
 STEP 6: 创建追踪 Span
 [crates/airlock-gateway/src/gateway.rs:155]
================================================================================

操作: 创建 OpenTelemetry Span
输入: LogId
输出: tracing::Span

```
let span = info_span_!("request", logid = %logid);
// Span 关联到分布式追踪系统
```

---

================================================================================
 STEP 7: 提取请求元数据
 [crates/airlock-gateway/src/gateway.rs:158-173]
================================================================================

操作: 从 HTTP 请求中提取元信息
输入: Request
输出: path, method, client_ip, user_agent, content_length

```
path        = "/v1/chat/completions"
method      = "POST"
client_ip   = "192.168.1.100" (from X-Forwarded-For)
user_agent  = "curl/7.68.0"
content_len = 156
```

---

================================================================================
 STEP 8: 记录请求开始日志
 [crates/airlock-gateway/src/gateway.rs:185-193]
================================================================================

操作: 记录 INFO 级别日志
输入: 元数据
输出: 日志输出

```
INFO logid=req_xxx method=POST path=/v1/chat/completions
     client_ip=192.168.1.100 content_length=156 "request started"
```

---

================================================================================
 STEP 9: 路由分发判断
 [crates/airlock-gateway/src/gateway.rs:196-215]
================================================================================

操作: 根据 path 判断路由
输入: path
输出: 路由分支

```
path == "/v1/chat/completions"  →  handle_proxy_request()  ✓ 主路径
path == "/v1/models"            →  handle_list_models()
path == "/v1/feedback"          →  feedback_handler.handle()
path == "/health"               →  200 OK
```

---

================================================================================
 STEP 10: 提取 API Key
 [crates/airlock-gateway/src/gateway.rs:313-318]
================================================================================

操作: 从 Authorization 头提取 Bearer Token
输入: Request.headers["Authorization"]
输出: API Key 字符串

```
"Authorization: Bearer ak_ws123_xxxx"
    ↓
strip_prefix("Bearer ")
    ↓
api_key = "ak_ws123_xxxx"
```

---

================================================================================
 STEP 11: 注入 ApiKeyExtension
 [crates/airlock-gateway/src/gateway.rs:321-323]
================================================================================

操作: 将 API Key 存入请求扩展
输入: api_key
输出: Request.extensions 包含 ApiKeyExtension

```
req.extensions_mut().insert(ApiKeyExtension(api_key));
// 供后续 Handler 访问
```

---

================================================================================
 STEP 12: 委托给 ProxyService
 [crates/airlock-gateway/src/gateway.rs:326]
================================================================================

操作: 调用 ProxyService 处理请求
输入: Request (含 ApiKeyExtension)
输出: 进入 ProxyService.handle()

```
self.proxy.handle(req).await
    ↓
ProxyService<EnterpriseHooks>::handle()
```

---

================================================================================
 STEP 13: 调用 pre_request 钩子
 [crates/airlock-core/src/proxy.rs:~80]
================================================================================

操作: 进入认证阶段
输入: Request
输出: Result<RouteAuthContext, OrthicError>

```
self.hooks.pre_request(&req).await
    ↓
EnterpriseHooks::pre_request()
```

---

================================================================================
 STEP 14: 获取 ApiKeyExtension
 [crates/airlock-gateway/src/hooks.rs:~160]
================================================================================

操作: 从请求扩展中获取 API Key
输入: Request.extensions
输出: api_key 字符串

```
let api_key = req.extensions()
    .get::<ApiKeyExtension>()
    .map(|ext| ext.0.clone())
    .ok_or(OrthicError::unauthorized("Missing API key"))?;

// api_key = "ak_ws123_xxxx"
```

---

================================================================================
 STEP 15: 计算 API Key 哈希
 [crates/airlock-gateway/src/hooks.rs:~165]
================================================================================

操作: SHA-256 哈希
输入: "ak_ws123_xxxx"
输出: "a1b2c3d4e5f6..." (64 字符十六进制)

```
let key_hash = hash_key(&api_key);
// SHA-256("ak_ws123_xxxx") = "a1b2c3d4e5f6..."
```

---

================================================================================
 STEP 16: 查询 Redis 缓存 (API Key)
 [crates/orthic-storage/src/gateway_cache.rs]
================================================================================

操作: 尝试从 Redis 获取 API Key 记录
输入: key_hash
输出: Option<ApiKeyRecord>

```
Redis Key: "api_key:a1b2c3d4e5f6..."
    ↓
GET "api_key:a1b2c3d4e5f6..."
    ↓
缓存命中 → 返回 ApiKeyRecord (跳过 DB)
缓存未命中 → 继续查询 DB
```

---

================================================================================
 STEP 17: 查询 PostgreSQL (API Key)
 [crates/orthic-storage/src/store.rs]
================================================================================

操作: 从数据库查询 API Key
输入: key_hash
输出: ApiKeyRecord

```sql
SELECT id, workspace_id, key_hash, name, enabled,
       expires_at, allowed_route_ids, created_at
FROM api_keys
WHERE key_hash = 'a1b2c3d4e5f6...'
```

结果:
```
ApiKeyRecord {
    id: "ak_123",
    workspace_id: "ws_456",
    key_hash: "a1b2c3d4e5f6...",
    name: "Production Key",
    enabled: true,
    expires_at: None,
    allowed_route_ids: Some(["route_789", "route_abc"]),
}
```

---

================================================================================
 STEP 18: 写入 Redis 缓存
 [crates/orthic-storage/src/gateway_cache.rs]
================================================================================

操作: 缓存 API Key 记录
输入: ApiKeyRecord
输出: 缓存写入成功

```
SETEX "api_key:a1b2c3d4e5f6..." 300 "{...json...}"
// TTL = 300 秒 (5分钟)
```

---

================================================================================
 STEP 19: 验证 API Key 状态
 [crates/airlock-gateway/src/hooks.rs:~175-185]
================================================================================

操作: 检查 enabled 和 expires_at
输入: ApiKeyRecord
输出: Pass 或 Error

```
if !api_key_record.enabled:
    return Err(OrthicError::unauthorized("API key is disabled"))

if api_key_record.expires_at < now:
    return Err(OrthicError::unauthorized("API key has expired"))

// ✓ 验证通过
```

---

================================================================================
 STEP 20: 读取请求体
 [crates/airlock-gateway/src/hooks.rs:~190]
================================================================================

操作: 异步读取完整请求体
输入: Request.body
输出: bytes

```
let body = hyper::body::to_bytes(req.body()).await?;
// body = b'{"model":"gpt-4o","messages":[...]}'
```

---

================================================================================
 STEP 21: 解析 JSON 请求
 [crates/airlock-gateway/src/hooks.rs:~192]
================================================================================

操作: 反序列化为 ChatRequest
输入: bytes
输出: ChatRequest

```
let request: ChatRequest = serde_json::from_slice(&body)?;

ChatRequest {
    model: "gpt-4o",
    messages: [...],
    stream: false,
    ...
}
```

---

================================================================================
 STEP 22: 提取 model 名称
 [crates/airlock-gateway/src/hooks.rs:~195]
================================================================================

操作: 获取模型名称用于路由查找
输入: ChatRequest
输出: model_name

```
let model_name = &request.model;
// model_name = "gpt-4o"
```

---

================================================================================
 STEP 23: 查询 Redis 缓存 (Route)
 [crates/orthic-storage/src/gateway_cache.rs]
================================================================================

操作: 尝试从 Redis 获取 Route
输入: workspace_id + model_name
输出: Option<RouteRecord>

```
Redis Key: "route:ws_456:gpt-4o"
    ↓
GET "route:ws_456:gpt-4o"
    ↓
缓存命中 → 返回 RouteRecord
缓存未命中 → 继续查询 DB
```

---

================================================================================
 STEP 24: 查询 PostgreSQL (Route)
 [crates/orthic-storage/src/store.rs]
================================================================================

操作: 从数据库查询 Route
输入: workspace_id, model_name
输出: RouteRecord

```sql
SELECT id, workspace_id, name, provider_id,
       config, enabled, created_at
FROM routes
WHERE workspace_id = 'ws_456' AND name = 'gpt-4o'
```

结果:
```
RouteRecord {
    id: "route_789",
    workspace_id: "ws_456",
    name: "gpt-4o",
    provider_id: "provider_openai",
    config: { ... YAML config as JSON ... },
    enabled: true,
}
```

---

================================================================================
 STEP 25: 验证 Route 权限
 [crates/airlock-gateway/src/hooks.rs:~200-210]
================================================================================

操作: 检查 API Key 是否可访问此 Route
输入: api_key_record.allowed_route_ids, route.id
输出: Pass 或 Error

```
allowed_route_ids = ["route_789", "route_abc"]
route.id = "route_789"

if !allowed_route_ids.contains(&route.id):
    return Err(OrthicError::forbidden("No access to this model"))

// ✓ "route_789" in ["route_789", "route_abc"] → 通过
```

---

================================================================================
 STEP 26: 验证 Route 状态
 [crates/airlock-gateway/src/hooks.rs:~215]
================================================================================

操作: 检查 Route 是否启用
输入: RouteRecord
输出: Pass 或 Error

```
if !route.enabled:
    return Err(OrthicError::not_found("Model is disabled"))

// ✓ route.enabled = true → 通过
```

---

================================================================================
 STEP 27: 解析 Route 配置
 [crates/airlock-gateway/src/hooks.rs:~220]
================================================================================

操作: 将 JSON 配置解析为 RouteConfig 结构体
输入: route.config (JSON)
输出: RouteConfig

```
let parsed_config: RouteConfig = serde_json::from_value(route.config)?;

RouteConfig {
    target: TargetConfig {
        provider: "openai",
        model: "gpt-4o",
        base_url: None,
    },
    cache: CacheConfig { enabled: true, ttl: 3600, ... },
    quota: QuotaConfig { rpm: 1000, tpm: 100000, ... },
    guardrails: GuardrailsConfig { ... },
}
```

---

================================================================================
 STEP 28: 进入 pre_forward 阶段
 [crates/airlock-gateway/src/hooks.rs:~230]
================================================================================

操作: 切换到转发准备阶段
输入: ApiKeyRecord + RouteRecord + RouteConfig
输出: 进入 pre_forward

```
// PRE_REQUEST 阶段完成
// 进入 PRE_FORWARD 阶段
```

---

================================================================================
 STEP 29: 查询 Redis 缓存 (Provider)
 [crates/orthic-storage/src/gateway_cache.rs]
================================================================================

操作: 尝试从 Redis 获取 Provider
输入: route.provider_id
输出: Option<ProviderRecord>

```
Redis Key: "provider:provider_openai"
    ↓
GET "provider:provider_openai"
```

---

================================================================================
 STEP 30: 查询 PostgreSQL (Provider)
 [crates/orthic-storage/src/store.rs]
================================================================================

操作: 从数据库查询 Provider
输入: provider_id
输出: ProviderRecord

```sql
SELECT id, workspace_id, name, provider_type,
       base_url, enabled, config, created_at
FROM providers
WHERE id = 'provider_openai'
```

结果:
```
ProviderRecord {
    id: "provider_openai",
    workspace_id: "ws_456",
    name: "OpenAI Production",
    provider_type: "openai",
    base_url: "https://api.openai.com",
    enabled: true,
}
```

---

================================================================================
 STEP 31: 验证 Provider 状态
 [crates/airlock-gateway/src/hooks.rs:~240]
================================================================================

操作: 检查 Provider 是否启用
输入: ProviderRecord
输出: Pass 或 Error

```
if !provider.enabled:
    return Err(OrthicError::service_unavailable("Provider disabled"))

// ✓ provider.enabled = true → 通过
```

---

================================================================================
 STEP 32: 查询所有 ProviderKey
 [crates/airlock-gateway/src/provider_key/handler.rs:~30]
================================================================================

操作: 获取 Provider 的所有 Key
输入: provider_id
输出: Vec<ProviderKey>

```sql
SELECT id, provider_id, name, encrypted_key, key_hash,
       weight, priority, cost_per_1k_tokens, health_status,
       enabled, quota_limits, last_used_at, last_error
FROM provider_keys
WHERE provider_id = 'provider_openai'
```

结果:
```
[
    ProviderKey {
        id: "pk_key1",
        name: "Key 1 (High Priority)",
        encrypted_key: [0x1a, 0x2b, ...],  // AES-256-GCM 加密
        weight: 100,
        priority: 1,
        cost_per_1k_tokens: 0.03,
        health_status: Healthy,
        enabled: true,
    },
    ProviderKey {
        id: "pk_key2",
        name: "Key 2 (Backup)",
        encrypted_key: [0x3c, 0x4d, ...],
        weight: 50,
        priority: 2,
        cost_per_1k_tokens: 0.03,
        health_status: Healthy,
        enabled: true,
    },
]
```

---

================================================================================
 STEP 33: 过滤 enabled 的 Key
 [crates/airlock-gateway/src/provider_key/handler.rs:~40]
================================================================================

操作: 移除禁用的 Key
输入: Vec<ProviderKey>
输出: Vec<ProviderKey> (仅 enabled=true)

```
keys.filter(|k| k.enabled)
    ↓
[pk_key1, pk_key2]  // 两个都 enabled
```

---

================================================================================
 STEP 34: 过滤 Healthy 的 Key
 [crates/airlock-gateway/src/provider_key/handler.rs:~45]
================================================================================

操作: 仅保留健康状态的 Key
输入: Vec<ProviderKey>
输出: Vec<ProviderKey> (仅 Healthy)

```
keys.filter(|k| k.health_status == Healthy)
    ↓
[pk_key1, pk_key2]  // 两个都 Healthy
```

---

================================================================================
 STEP 35: 获取选择策略
 [crates/airlock-gateway/src/provider_key/selector.rs:~50]
================================================================================

操作: 从 Route 配置获取 Key 选择策略
输入: RouteConfig
输出: KeySelectionMode

```
selection_mode = parsed_config.provider_key.selection_mode
               = KeySelectionMode::Weighted  // 默认加权随机
```

---

================================================================================
 STEP 36: 执行策略选择
 [crates/airlock-gateway/src/provider_key/selector.rs:~60-150]
================================================================================

操作: 根据策略选择一个 Key
输入: Vec<ProviderKey>, KeySelectionMode::Weighted
输出: ProviderKey

```
策略: Weighted (加权随机)

pk_key1.weight = 100
pk_key2.weight = 50
total_weight = 150

random(0..150) = 73
    ↓
73 < 100 → 选中 pk_key1

选中: pk_key1
```

---

================================================================================
 STEP 37: 存储选中的 ProviderKey
 [crates/airlock-gateway/src/hooks.rs:~260]
================================================================================

操作: 将选中的 Key 存入上下文
输入: ProviderKey
输出: RouteAuthContext.provider_key

```
ctx.provider_key = pk_key1;
```

---

================================================================================
 STEP 38: 构建 ResolvedTarget
 [crates/airlock-gateway/src/hooks.rs:~265]
================================================================================

操作: 确定最终转发目标
输入: Provider + RouteConfig
输出: ResolvedTarget

```
ResolvedTarget {
    provider_type: "openai",
    model: "gpt-4o",
    base_url: "https://api.openai.com",
}
```

---

================================================================================
 STEP 39: 计算配额时间窗口
 [crates/airlock-gateway/src/quota/checker.rs:~100]
================================================================================

操作: 计算当前分钟级时间窗口
输入: 当前时间
输出: 窗口标识

```
now = 1705520000  // Unix timestamp
window = now / 60 = 28425333
```

---

================================================================================
 STEP 40: 构建 RPM Redis Key
 [crates/airlock-gateway/src/quota/checker.rs:~105]
================================================================================

操作: 生成配额计数 Key
输入: entity_type, entity_id, window
输出: Redis Key

```
rpm_key = "quota:api_key:ak_123:rpm:28425333"
```

---

================================================================================
 STEP 41: 查询当前 RPM 计数
 [crates/airlock-gateway/src/quota/checker.rs:~110]
================================================================================

操作: 从 Redis 获取当前请求数
输入: rpm_key
输出: 当前计数

```
GET "quota:api_key:ak_123:rpm:28425333"
    ↓
current_rpm = 42
```

---

================================================================================
 STEP 42: 检查 RPM 限制
 [crates/airlock-gateway/src/quota/checker.rs:~115]
================================================================================

操作: 比较当前计数与限制
输入: current_rpm=42, limit=1000
输出: Pass 或 429

```
if current_rpm >= limit:
    return Err(OrthicError::rate_limited("RPM exceeded"))

42 < 1000 → ✓ 通过
```

---

================================================================================
 STEP 43: 构建 TPM Redis Key
 [crates/airlock-gateway/src/quota/checker.rs:~120]
================================================================================

操作: 生成 Token 计数 Key
输入: entity_type, entity_id, window
输出: Redis Key

```
tpm_key = "quota:api_key:ak_123:tpm:28425333"
```

---

================================================================================
 STEP 44: 查询当前 TPM 计数
 [crates/airlock-gateway/src/quota/checker.rs:~125]
================================================================================

操作: 从 Redis 获取当前 Token 数
输入: tpm_key
输出: 当前计数

```
GET "quota:api_key:ak_123:tpm:28425333"
    ↓
current_tpm = 15000
```

---

================================================================================
 STEP 45: 检查 TPM 限制
 [crates/airlock-gateway/src/quota/checker.rs:~130]
================================================================================

操作: 比较当前 Token 与限制
输入: current_tpm=15000, limit=100000
输出: Pass 或 429

```
if current_tpm >= limit:
    return Err(OrthicError::rate_limited("TPM exceeded"))

15000 < 100000 → ✓ 通过
```

---

================================================================================
 STEP 46: 预增 RPM 计数
 [crates/airlock-gateway/src/quota/checker.rs:~135]
================================================================================

操作: 递增请求计数
输入: rpm_key
输出: 新计数

```
INCR "quota:api_key:ak_123:rpm:28425333"
    ↓
new_rpm = 43

EXPIRE "quota:api_key:ak_123:rpm:28425333" 60
// 60秒后自动过期
```

---

================================================================================
 STEP 47: 检查缓存配置
 [crates/airlock-gateway/src/pipeline/handlers/cache.rs:~50]
================================================================================

操作: 判断是否启用缓存
输入: RouteConfig.cache
输出: 是否查找缓存

```
if parsed_config.cache.enabled && !request.stream:
    // 进行缓存查找
else:
    // 跳过缓存

cache.enabled = true, stream = false → 进行缓存查找
```

---

================================================================================
 STEP 48: 生成缓存 Key
 [crates/airlock-gateway/src/pipeline/handlers/cache.rs:~60]
================================================================================

操作: 对请求体哈希生成缓存 Key
输入: ChatRequest, ignore_keys
输出: cache_key

```
// 移除 ignore_keys 后的请求体
normalized_request = remove_keys(request, ["request_id", "timestamp"])
    ↓
SHA-256(normalized_request)
    ↓
cache_key = "cache:route_789:f1e2d3c4b5a6..."
```

---

================================================================================
 STEP 49: 查询响应缓存
 [crates/airlock-gateway/src/pipeline/handlers/cache.rs:~70]
================================================================================

操作: 尝试从 Redis 获取缓存响应
输入: cache_key
输出: Option<CachedResponse>

```
GET "cache:route_789:f1e2d3c4b5a6..."
    ↓
缓存未命中 (nil) → 继续转发
缓存命中 → 直接返回 (跳过后续步骤)
```

---

================================================================================
 STEP 50: 构建 RouteAuthContext
 [crates/airlock-gateway/src/hooks.rs:~280]
================================================================================

操作: 聚合所有认证信息
输入: 所有前序结果
输出: RouteAuthContext

```
RouteAuthContext {
    api_key: ApiKeyRecord { id: "ak_123", ... },
    route: RouteRecord { id: "route_789", ... },
    parsed_config: RouteConfig { ... },
    provider: ProviderRecord { id: "provider_openai", ... },
    provider_key: ProviderKey { id: "pk_key1", encrypted_key: [...], ... },
    resolved_target: ResolvedTarget {
        provider_type: "openai",
        model: "gpt-4o",
        base_url: "https://api.openai.com",
    },
}
```

---

================================================================================
 STEP 51: 进入 FORWARD 阶段
 [crates/airlock-gateway/src/hooks/forward.rs:~100]
================================================================================

操作: 开始转发处理
输入: RouteAuthContext + ChatRequest
输出: 进入 forward_chat

```
// PRE_FORWARD 阶段完成
// 进入 FORWARD 阶段
ForwardService::forward_chat(ctx, request).await
```

---

================================================================================
 STEP 52: 检查 Sidecar 可用性
 [crates/airlock-gateway/src/hooks/forward.rs:~110]
================================================================================

操作: 判断 Sidecar 是否可用
输入: OptionalSidecar
输出: bool

```
if self.sidecar.is_available():
    // 使用 Sidecar 代理模式 (安全)
else:
    // 降级到 Legacy 模式

sidecar.is_available() = true → 使用 Sidecar
```

---

================================================================================
 STEP 53: 构建目标 URL
 [crates/airlock-gateway/src/hooks/forward.rs:~280]
================================================================================

操作: 拼接完整 Provider URL
输入: provider.base_url, path
输出: 完整 URL

```
url = provider.base_url.trim_end_matches('/') + "/v1/chat/completions"
    = "https://api.openai.com" + "/v1/chat/completions"
    = "https://api.openai.com/v1/chat/completions"
```

---

================================================================================
 STEP 54: 序列化请求体
 [crates/airlock-gateway/src/hooks/forward.rs:~285]
================================================================================

操作: 将 ChatRequest 转为 JSON 字节
输入: ChatRequest
输出: Vec<u8>

```
let body = serde_json::to_vec(&request)?;
// body = b'{"model":"gpt-4o","messages":[{"role":"user","content":"Hello"}]}'
```

---

================================================================================
 STEP 55: 构建请求头
 [crates/airlock-gateway/src/hooks/forward.rs:~290]
================================================================================

操作: 准备转发请求头
输入: 无
输出: HashMap<String, String>

```
headers = {
    "Content-Type": "application/json",
    "Accept": "application/json",
    "User-Agent": "Airlock-Gateway/3.0",
}
```

---

================================================================================
 STEP 56: 添加 Provider 特定头
 [crates/airlock-gateway/src/hooks/forward.rs:~300]
================================================================================

操作: 根据 provider_type 添加额外头
输入: provider_type
输出: 更新后的 headers

```
if provider_type == "anthropic":
    headers["anthropic-version"] = "2023-06-01"
    headers["x-api-key"] = "<key>"  // Anthropic 特殊格式

// OpenAI 使用标准 Authorization header
// 无需额外头
```

---

================================================================================
 STEP 57: 构建 gRPC 请求
 [crates/airlock-gateway/src/sidecar/client.rs:~350]
================================================================================

操作: 构建 Sidecar ForwardRequest
输入: encrypted_key, url, method, headers, body
输出: ForwardRequestInput

```
ForwardRequestInput {
    encrypted_api_key: [0x1a, 0x2b, ...],  // pk_key1.encrypted_key
    url: "https://api.openai.com/v1/chat/completions",
    method: "POST",
    headers: { "Content-Type": "application/json", ... },
    body: b'{"model":"gpt-4o",...}',
}
```

---

================================================================================
 STEP 58: 发送 gRPC 调用
 [crates/airlock-gateway/src/sidecar/client.rs:~360]
================================================================================

操作: 通过 Unix Socket 调用 Sidecar
输入: ForwardRequestInput
输出: gRPC 响应 Future

```
Unix Socket: /var/run/airlock/sidecar.sock
    ↓
client.forward_request(request).await
    ↓
等待 Sidecar 响应...
```

---

================================================================================
 STEP 59: [SIDECAR] 接收 gRPC 请求
 [crates/decryption-sidecar/src/service.rs:341]
================================================================================

操作: Sidecar 接收请求
输入: gRPC ForwardRequestInput
输出: 开始处理

```
// --- 进入 Sidecar 进程 ---

async fn forward_request(
    &self,
    request: Request<ForwardRequestInput>,
) -> Result<Response<ForwardRequestOutput>, Status>
```

---

================================================================================
 STEP 60: [SIDECAR] 提取加密 Key
 [crates/decryption-sidecar/src/service.rs:~350]
================================================================================

操作: 从请求中获取加密的 API Key
输入: ForwardRequestInput
输出: encrypted_api_key bytes

```
let encrypted_key = &input.encrypted_api_key;
// encrypted_key = [0x1a, 0x2b, 0x3c, ...] (79 bytes)
```

---

================================================================================
 STEP 61: [SIDECAR] 分离 Nonce
 [crates/decryption-sidecar/src/service.rs:~160]
================================================================================

操作: 提取 AES-GCM Nonce
输入: encrypted_key
输出: nonce (12 bytes)

```
加密格式: [nonce (12 bytes)][ciphertext][tag (16 bytes)]
    ↓
nonce = encrypted_key[0..12]
// nonce = [0x1a, 0x2b, 0x3c, 0x4d, 0x5e, 0x6f, 0x7a, 0x8b, 0x9c, 0xad, 0xbe, 0xcf]
```

---

================================================================================
 STEP 62: [SIDECAR] 分离密文
 [crates/decryption-sidecar/src/service.rs:~165]
================================================================================

操作: 提取密文和认证标签
输入: encrypted_key
输出: ciphertext (含 tag)

```
ciphertext = encrypted_key[12..]
// 包含加密数据 + 16 bytes 认证标签
```

---

================================================================================
 STEP 63: [SIDECAR] AES-256-GCM 解密
 [crates/decryption-sidecar/src/service.rs:~170]
================================================================================

操作: 使用 Master Key 解密
输入: master_key, nonce, ciphertext
输出: plaintext API Key

```
cipher = Aes256Gcm::new(&self.master_key)
    ↓
plaintext = cipher.decrypt(nonce, ciphertext)?
    ↓
api_key = String::from_utf8(plaintext)?

// 🔒 plaintext_key = "sk-proj-xxxxxxxxxxxxxxxxxxxx"
// ⚠️ 明文 Key 仅在 Sidecar 内存中存在!
```

---

================================================================================
 STEP 64: [SIDECAR] 构建 HTTP 请求
 [crates/decryption-sidecar/src/service.rs:~380]
================================================================================

操作: 使用 reqwest 构建请求
输入: url, method
输出: RequestBuilder

```
let req = self.http_client
    .request(reqwest::Method::POST, &input.url);

// url = "https://api.openai.com/v1/chat/completions"
```

---

================================================================================
 STEP 65: [SIDECAR] 添加原始请求头
 [crates/decryption-sidecar/src/service.rs:~390]
================================================================================

操作: 复制 Gateway 传来的请求头
输入: input.headers
输出: RequestBuilder (含头)

```
for (key, value) in &input.headers:
    req = req.header(key, value)

添加:
  Content-Type: application/json
  Accept: application/json
  User-Agent: Airlock-Gateway/3.0
```

---

================================================================================
 STEP 66: [SIDECAR] 添加 Authorization 头
 [crates/decryption-sidecar/src/service.rs:~400]
================================================================================

操作: 使用明文 Key 设置认证头
输入: plaintext_key
输出: RequestBuilder (含 Auth)

```
req = req.header("Authorization", format!("Bearer {}", plaintext_key))

// ⚠️ 关键步骤: 明文 API Key 仅在此处使用!
// Header: Authorization: Bearer sk-proj-xxxxxxxxxxxxxxxxxxxx
```

---

================================================================================
 STEP 67: [SIDECAR] 添加请求体
 [crates/decryption-sidecar/src/service.rs:~410]
================================================================================

操作: 设置 HTTP 请求体
输入: input.body
输出: RequestBuilder (完整)

```
req = req.body(input.body)
// body = b'{"model":"gpt-4o","messages":[...]}'
```

---

================================================================================
 STEP 68: [SIDECAR] 发送 HTTPS 请求
 [crates/decryption-sidecar/src/service.rs:~420]
================================================================================

操作: 发送请求到 Provider
输入: RequestBuilder
输出: HTTP Response

```
let response = req.send().await?;

// 发送到: https://api.openai.com/v1/chat/completions
// 使用 TLS 1.3 加密传输
```

---

================================================================================
 STEP 69: [SIDECAR] 等待 Provider 响应
 [crates/decryption-sidecar/src/service.rs:~425]
================================================================================

操作: 等待 OpenAI 返回
输入: 请求 Future
输出: HTTP Response

```
// 等待 OpenAI 处理...
// 平均延迟: 500ms - 5000ms
```

---

================================================================================
 STEP 70: [SIDECAR] 读取响应状态码
 [crates/decryption-sidecar/src/service.rs:~430]
================================================================================

操作: 获取 HTTP 状态
输入: Response
输出: status_code

```
let status_code = response.status().as_u16();
// status_code = 200
```

---

================================================================================
 STEP 71: [SIDECAR] 读取响应头
 [crates/decryption-sidecar/src/service.rs:~435]
================================================================================

操作: 提取响应头
输入: Response
输出: HashMap<String, String>

```
let headers: HashMap<String, String> = response.headers()
    .iter()
    .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.to_string(), v.to_string())))
    .collect();

headers = {
    "content-type": "application/json",
    "x-request-id": "req_abc123",
    ...
}
```

---

================================================================================
 STEP 72: [SIDECAR] 读取响应体
 [crates/decryption-sidecar/src/service.rs:~440]
================================================================================

操作: 读取完整响应体
输入: Response
输出: body bytes

```
let body = response.bytes().await?.to_vec();

// body = b'{"id":"chatcmpl-xxx","object":"chat.completion",
//          "choices":[{"message":{"role":"assistant","content":"Hello!"}}],
//          "usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}'
```

---

================================================================================
 STEP 73: [SIDECAR] 构建 gRPC 响应
 [crates/decryption-sidecar/src/service.rs:~450]
================================================================================

操作: 封装为 Protobuf 消息
输入: status_code, headers, body
输出: ForwardRequestOutput

```
ForwardRequestOutput {
    status_code: 200,
    headers: { "content-type": "application/json", ... },
    body: b'{"id":"chatcmpl-xxx",...}',
}
```

---

================================================================================
 STEP 74: [SIDECAR] 返回 gRPC 响应
 [crates/decryption-sidecar/src/service.rs:~455]
================================================================================

操作: 发送响应给 Gateway
输入: ForwardRequestOutput
输出: gRPC Response

```
Ok(Response::new(output))

// 🔒 此时明文 Key 变量离开作用域, 被销毁
// 明文 Key 从未离开 Sidecar 进程
```

---

================================================================================
 STEP 75: 接收 Sidecar 响应
 [crates/airlock-gateway/src/sidecar/client.rs:~380]
================================================================================

操作: Gateway 接收 gRPC 响应
输入: gRPC Response
输出: ForwardResponse

```
// --- 返回 Gateway 进程 ---

let response = response.into_inner();

ForwardResponse {
    status: 200,
    headers: { ... },
    body: b'{"id":"chatcmpl-xxx",...}',
}
```

---

================================================================================
 STEP 76: 检查响应状态码
 [crates/airlock-gateway/src/hooks/forward.rs:~320]
================================================================================

操作: 验证请求是否成功
输入: status
输出: Pass 或 Error

```
if response.status != 200:
    return Err(parse_provider_error(status, body))

status = 200 → ✓ 成功
```

---

================================================================================
 STEP 77: 解析响应体
 [crates/airlock-gateway/src/hooks/forward.rs:~330]
================================================================================

操作: 反序列化为 ChatResponse
输入: body bytes
输出: ChatResponse

```
let chat_response: ChatResponse = serde_json::from_slice(&response.body)?;

ChatResponse {
    id: "chatcmpl-xxx",
    object: "chat.completion",
    created: 1705520100,
    model: "gpt-4o-2024-01-01",
    choices: [
        Choice {
            index: 0,
            message: Message {
                role: "assistant",
                content: "Hello! How can I help you today?",
            },
            finish_reason: "stop",
        }
    ],
    usage: Usage {
        prompt_tokens: 10,
        completion_tokens: 8,
        total_tokens: 18,
    },
}
```

---

================================================================================
 STEP 78: 进入 POST_RESPONSE 阶段
 [crates/airlock-gateway/src/hooks.rs:~400]
================================================================================

操作: 开始响应后处理
输入: RouteAuthContext + ChatResponse
输出: 进入 post_response

```
// FORWARD 阶段完成
// 进入 POST_RESPONSE 阶段
EnterpriseHooks::post_response(ctx, response).await
```

---

================================================================================
 STEP 79: 提取 Usage 信息
 [crates/airlock-gateway/src/hooks.rs:~410]
================================================================================

操作: 获取 Token 使用量
输入: ChatResponse.usage
输出: token 计数

```
let usage = response.usage.as_ref();
prompt_tokens = 10
completion_tokens = 8
total_tokens = 18
```

---

================================================================================
 STEP 80: 更新 TPM 配额
 [crates/airlock-gateway/src/quota/checker.rs:~150]
================================================================================

操作: 递增 Token 计数
输入: tpm_key, total_tokens
输出: 新计数

```
INCRBY "quota:api_key:ak_123:tpm:28425333" 18
    ↓
new_tpm = 15018

EXPIRE "quota:api_key:ak_123:tpm:28425333" 60
```

---

================================================================================
 STEP 81: 获取模型定价
 [crates/airlock-gateway/src/hooks.rs:~430]
================================================================================

操作: 查找 Token 单价
输入: provider_type, model
输出: 价格 (USD per 1K tokens)

```
定价表:
  openai/gpt-4o: prompt=$0.0025, completion=$0.01

prompt_price = 0.0025
completion_price = 0.01
```

---

================================================================================
 STEP 82: 计算请求费用
 [crates/airlock-gateway/src/hooks.rs:~435]
================================================================================

操作: 计算总费用
输入: tokens, prices
输出: cost (USD)

```
prompt_cost = (10 / 1000) * 0.0025 = $0.000025
completion_cost = (8 / 1000) * 0.01 = $0.00008
total_cost = $0.000105
```

---

================================================================================
 STEP 83: 记录计费数据
 [crates/orthic-storage/src/billing.rs]
================================================================================

操作: 写入计费记录
输入: BillingRecord
输出: 数据库写入

```sql
INSERT INTO billing_records (
    id, workspace_id, api_key_id, route_id, provider_id,
    provider_key_id, model, prompt_tokens, completion_tokens,
    total_tokens, cost, created_at
) VALUES (
    'bill_xxx', 'ws_456', 'ak_123', 'route_789', 'provider_openai',
    'pk_key1', 'gpt-4o', 10, 8, 18, 0.000105, NOW()
)
```

---

================================================================================
 STEP 84: 更新 Prometheus 指标
 [crates/orthic-telemetry/src/metrics.rs]
================================================================================

操作: 递增监控指标
输入: 标签 + 值
输出: 指标更新

```
airlock_requests_total{workspace="ws_456", route="gpt-4o",
                       provider="openai", model="gpt-4o", status="200"}.inc()

airlock_tokens_total{workspace="ws_456", route="gpt-4o",
                     provider="openai", model="gpt-4o", type="prompt"}.inc_by(10)

airlock_tokens_total{..., type="completion"}.inc_by(8)

airlock_cost_usd_total{workspace="ws_456", ...}.inc_by(0.000105)

airlock_request_duration_seconds{...}.observe(1.234)
```

---

================================================================================
 STEP 85: 存储 Chat Log (可选)
 [crates/orthic-storage/src/chat_log.rs]
================================================================================

操作: 保存完整对话记录
输入: ChatLog
输出: 数据库写入

```
if parsed_config.logging.enabled:
    INSERT INTO chat_logs (
        id, workspace_id, api_key_id, route_id,
        request, response, created_at
    ) VALUES (
        'log_xxx', 'ws_456', 'ak_123', 'route_789',
        '{"model":"gpt-4o","messages":[...]}',
        '{"id":"chatcmpl-xxx","choices":[...]}',
        NOW()
    )
```

---

================================================================================
 STEP 86: 存储响应缓存 (可选)
 [crates/airlock-gateway/src/pipeline/handlers/cache.rs:~100]
================================================================================

操作: 缓存响应供后续使用
输入: cache_key, response
输出: Redis 写入

```
if cache.enabled && status == 200:
    SETEX "cache:route_789:f1e2d3c4b5a6..." 3600 '{"id":"chatcmpl-xxx",...}'
    // TTL = 3600 秒 (1小时)
```

---

================================================================================
 STEP 87: 添加响应头 X-Log-Id
 [crates/airlock-gateway/src/gateway.rs:276-278]
================================================================================

操作: 添加请求追踪头
输入: logid
输出: Response Headers

```
response.headers_mut().insert("X-Log-Id", logid.as_str());
// X-Log-Id: req_a1b2c3d4...
```

---

================================================================================
 STEP 88: 添加响应头 X-Provider
 [crates/airlock-gateway/src/hooks/forward.rs:~340]
================================================================================

操作: 添加 Provider 信息头
输入: provider_type
输出: Response Headers

```
response.headers_mut().insert("X-Provider", "openai");
response.headers_mut().insert("X-Model", "gpt-4o");
```

---

================================================================================
 STEP 89: 添加 CORS 头
 [crates/airlock-gateway/src/gateway.rs:281-287]
================================================================================

操作: 添加跨域支持头
输入: 无
输出: Response Headers

```
response.headers_mut().insert("Access-Control-Allow-Origin", "*");
response.headers_mut().insert("Access-Control-Expose-Headers", "X-Log-Id");
```

---

================================================================================
 STEP 90: 记录请求完成日志
 [crates/airlock-gateway/src/gateway.rs:262-272]
================================================================================

操作: 记录 INFO 日志
输入: 所有元数据
输出: 日志输出

```
INFO logid=req_xxx method=POST path=/v1/chat/completions status=200
     duration_ms=1234 client_ip=192.168.1.100 provider=openai
     model=gpt-4o "request completed"
```

---

================================================================================
 STEP 91: 递减连接计数
 [crates/airlock-gateway/src/gateway.rs:506-507]
================================================================================

操作: 更新活跃连接数
输入: AtomicI64 计数器
输出: Prometheus 指标更新

```
active_connections.fetch_sub(1, Ordering::Relaxed)
    ↓
metrics::set_active_connections("gateway", count - 1)
```

---

================================================================================
 STEP 92: 返回 HTTP 响应
 [crates/airlock-gateway/src/gateway.rs:289]
================================================================================

操作: 发送响应给客户端
输入: Response<BoxBody>
输出: HTTP 响应

```
Ok(response)

// ✅ 链路完成!
```

---

## 客户端收到响应

```
HTTP/1.1 200 OK
Content-Type: application/json
X-Log-Id: req_a1b2c3d4-e5f6-7890-abcd-ef1234567890
X-Provider: openai
X-Model: gpt-4o
Access-Control-Allow-Origin: *
Access-Control-Expose-Headers: X-Log-Id

{
  "id": "chatcmpl-xxx",
  "object": "chat.completion",
  "created": 1705520100,
  "model": "gpt-4o-2024-01-01",
  "choices": [
    {
      "index": 0,
      "message": {
        "role": "assistant",
        "content": "Hello! How can I help you today?"
      },
      "finish_reason": "stop"
    }
  ],
  "usage": {
    "prompt_tokens": 10,
    "completion_tokens": 8,
    "total_tokens": 18
  }
}
```

---

```
┌─────────────────────────────────────────────────────────────────────────────────────┐
│                              ✅ 链路完成                                             │
│                                                                                     │
│  总步骤: 92                                                                         │
│  涉及进程: Gateway + Sidecar                                                        │
│  涉及存储: PostgreSQL + Redis                                                       │
│  涉及外部: OpenAI API                                                               │
│                                                                                     │
│  关键安全点:                                                                         │
│  • 明文 API Key 仅在 Sidecar 进程中存在 (STEP 63-74)                                 │
│  • Gateway 进程从未接触明文 Key                                                      │
│  • 所有传输使用 AES-256-GCM 加密                                                    │
│                                                                                     │
└─────────────────────────────────────────────────────────────────────────────────────┘
```
