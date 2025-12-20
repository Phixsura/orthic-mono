# 缓存架构与 Redis Key 设计

## 概述

本文档描述 Orthic 平台的缓存架构设计，包括：
1. **配置热更新** - 基于 moka + Redis Pub/Sub 的本地缓存，支持配置变更即时生效
2. **Redis Key 规范** - 统一的 Redis key 前缀和构建规则
3. **流式响应计费** - 基于空闲超时的流式 token 统计机制

---

## 1. 配置热更新架构

### 1.1 问题背景

之前每个请求都需要查询数据库获取配置：

```
请求 → ApiKeyAuth.authenticate()
       ├─ SELECT api_key WHERE hash = ?      (PostgreSQL)
       ├─ SELECT endpoint WHERE id = ?       (PostgreSQL)
       └─ SELECT provider WHERE id = ?       (PostgreSQL)
```

**问题**：
- 高并发时数据库压力大
- 配置变更需要重启服务才能生效

### 1.2 解决方案

采用 **moka 本地缓存 + Redis Pub/Sub 即时失效** 架构：

```
┌────────────────────────────────────────────────────────────────┐
│  Gateway 实例 A                    Gateway 实例 B              │
│  ┌─────────────┐                   ┌─────────────┐             │
│  │ CachedStore │                   │ CachedStore │             │
│  │ ┌─────────┐ │                   │ ┌─────────┐ │             │
│  │ │  moka   │ │                   │ │  moka   │ │             │
│  │ │ (本地)  │ │                   │ │ (本地)  │ │             │
│  │ └────┬────┘ │                   │ └────┬────┘ │             │
│  └──────┼──────┘                   └──────┼──────┘             │
│         │ subscribe                       │ subscribe          │
└─────────┼─────────────────────────────────┼────────────────────┘
          ▼                                 ▼
    ┌─────────────────────────────────────────────────┐
    │     Redis Pub/Sub: orthic:cache:invalidate      │
    └─────────────────────────────────────────────────┘
                          ▲
                          │ publish (失效消息)
    ┌─────────────────────────────────────────────────┐
    │    数据库写入 (Provider/Endpoint/ApiKey)         │
    └─────────────────────────────────────────────────┘
                          │
                          ▼
    ┌─────────────────────────────────────────────────┐
    │                  PostgreSQL                      │
    └─────────────────────────────────────────────────┘
```

### 1.3 核心组件

#### CachedStore (`orthic-storage/src/cached.rs`)

```rust
pub struct CachedStore {
    store: Store,                           // 底层数据库存储
    redis: ConnectionManager,               // Redis 连接（用于发布失效消息）

    // moka 本地缓存
    providers: Cache<String, Provider>,     // Provider 缓存
    endpoints: Cache<String, Endpoint>,     // Endpoint 缓存
    api_keys: Cache<String, ApiKey>,        // API Key 缓存

    // 缓存统计
    hits: AtomicU64,
    misses: AtomicU64,

    // 关闭信号
    shutdown_tx: broadcast::Sender<()>,
}
```

#### 缓存配置

| 参数 | 默认值 | 说明 |
|------|--------|------|
| TTL | 5 分钟 | 缓存条目过期时间（兜底机制） |
| 最大容量 | 10,000 | 每种缓存的最大条目数 |

### 1.4 失效消息格式

```rust
pub enum InvalidationMessage {
    Provider(String),   // 失效指定 Provider
    Endpoint(String),   // 失效指定 Endpoint
    ApiKey(String),     // 失效指定 API Key（按 hash）
    All,                // 失效所有缓存
}

// 序列化格式
// "provider:prov_xxx"
// "endpoint:ep_xxx"
// "api_key:hash_xxx"
// "all"
```

### 1.5 工作流程

#### 读取配置（缓存命中）
```
1. 请求到达 → CachedStore.get_provider("prov_xxx")
2. 检查 moka 缓存 → 命中 → 直接返回（微秒级）
```

#### 读取配置（缓存未命中）
```
1. 请求到达 → CachedStore.get_provider("prov_xxx")
2. 检查 moka 缓存 → 未命中
3. 查询 PostgreSQL → 获取 Provider
4. 存入 moka 缓存
5. 返回结果
```

#### 配置更新（即时失效）
```
1. 管理员更新 Provider 配置
2. 写入 PostgreSQL
3. 发布失效消息到 Redis: "provider:prov_xxx"
4. 所有 Gateway 实例收到消息
5. 各实例从 moka 缓存中删除对应条目
6. 下次请求将从数据库重新加载
```

### 1.6 关键代码

```rust
// 初始化（main.rs）
let cached_store = Arc::new(CachedStore::new(store, &redis_url).await?);
cached_store.start_invalidation_subscriber(&redis_url);

// 读取配置（自动缓存）
let provider = cached_store.get_provider("prov_xxx").await?;
let endpoint = cached_store.get_endpoint("ep_xxx").await?;
let api_key = cached_store.get_api_key_by_hash("hash_xxx").await?;

// 更新配置（自动失效）
let updated = cached_store.update_provider("prov_xxx", updates).await?;
// 自动发布失效消息到 Redis
```

---

## 2. Redis Key 规范

### 2.1 设计原则

1. **统一前缀** - 所有 key 以 `orthic:` 开头，便于在共享 Redis 中区分
2. **层级结构** - 使用 `:` 分隔层级，如 `orthic:quota:rpm`
3. **类型安全** - 通过函数构建 key，避免拼写错误
4. **集中管理** - 所有 key 定义在 `orthic_common::redis_keys` 模块

### 2.2 Key 结构

#### 缓存相关

| Key | 类型 | 说明 |
|-----|------|------|
| `orthic:cache:invalidate` | Pub/Sub Channel | 缓存失效广播通道 |

#### 配额相关

| Key 模式 | 类型 | TTL | 说明 |
|----------|------|-----|------|
| `orthic:quota:rpm:{entity}:{id}:{minute}` | String | 2 min | 每分钟请求数 |
| `orthic:quota:tpm:{entity}:{id}:{minute}` | String | 2 min | 每分钟 Token 数 |
| `orthic:quota:rpd:{entity}:{id}:{day}` | String | 25 h | 每天请求数 |
| `orthic:quota:tpd:{entity}:{id}:{day}` | String | 25 h | 每天 Token 数 |
| `orthic:quota:tpm_monthly:{entity}:{id}:{month}` | String | 35 d | 每月 Token 数 |

**参数说明**：
- `entity`: 实体类型，`key`（API Key）或 `ep`（Endpoint）
- `id`: 实体 ID
- `minute`: 分钟时间戳，格式 `YYYYMMDDHHmm`
- `day`: 日期时间戳，格式 `YYYYMMDD`
- `month`: 月份时间戳，格式 `YYYYMM`

#### 限流相关

| Key 模式 | 类型 | 说明 |
|----------|------|------|
| `orthic:ratelimit:sw:{key}:{window}` | String | 滑动窗口限流 |

### 2.3 代码使用

```rust
use orthic_common::redis_keys;

// 缓存失效通道
let channel = redis_keys::cache::INVALIDATION_CHANNEL;
// "orthic:cache:invalidate"

// 构建配额 key
let rpm_key = redis_keys::quota::rpm("key", "abc123", "202401011200");
// "orthic:quota:rpm:key:abc123:202401011200"

let tpm_key = redis_keys::quota::tpm("ep", "ep_xxx", "202401011200");
// "orthic:quota:tpm:ep:ep_xxx:202401011200"

let rpd_key = redis_keys::quota::rpd("key", "abc123", "20240101");
// "orthic:quota:rpd:key:abc123:20240101"

let monthly_key = redis_keys::quota::tpm_monthly("key", "abc123", "202401");
// "orthic:quota:tpm_monthly:key:abc123:202401"

// 限流 key
let sw_key = redis_keys::ratelimit::sliding_window("user:123", 1000);
// "orthic:ratelimit:sw:user:123:1000"
```

### 2.4 模块结构

```
orthic_common::redis_keys
├── PREFIX                          // "orthic"
├── cache::
│   └── INVALIDATION_CHANNEL        // "orthic:cache:invalidate"
├── quota::
│   ├── PREFIX                      // "orthic:quota"
│   ├── RPM                         // "orthic:quota:rpm"
│   ├── TPM                         // "orthic:quota:tpm"
│   ├── RPD                         // "orthic:quota:rpd"
│   ├── TPD                         // "orthic:quota:tpd"
│   ├── TPM_MONTHLY                 // "orthic:quota:tpm_monthly"
│   ├── rpm(entity, id, bucket)     // 构建 RPM key
│   ├── tpm(entity, id, bucket)     // 构建 TPM key
│   ├── rpd(entity, id, bucket)     // 构建 RPD key
│   ├── tpd(entity, id, bucket)     // 构建 TPD key
│   └── tpm_monthly(entity, id, bucket)
└── ratelimit::
    ├── PREFIX                      // "orthic:ratelimit"
    ├── SLIDING_WINDOW              // "orthic:ratelimit:sw"
    └── sliding_window(key, window) // 构建滑动窗口 key
```

---

## 3. 文件变更清单

| 文件 | 变更类型 | 说明 |
|------|----------|------|
| `orthic-common/src/redis_keys.rs` | 新增 | Redis key 常量和构建函数 |
| `orthic-common/src/lib.rs` | 修改 | 导出 redis_keys 模块 |
| `orthic-storage/src/cached.rs` | 新增 | CachedStore 实现 |
| `orthic-storage/src/error.rs` | 修改 | 添加 Redis 错误类型 |
| `orthic-storage/src/lib.rs` | 修改 | 导出 CachedStore |
| `orthic-storage/Cargo.toml` | 修改 | 添加 moka, redis 依赖 |
| `airlock-gateway/src/auth/apikey.rs` | 修改 | 使用 CachedStore |
| `airlock-gateway/src/pipeline/pipeline_processor.rs` | 修改 | 使用 CachedStore |
| `airlock-gateway/src/hooks.rs` | 修改 | 使用 CachedStore |
| `airlock-gateway/src/gateway.rs` | 修改 | 使用 CachedStore |
| `airlock-gateway/src/main.rs` | 修改 | 初始化 CachedStore |
| `airlock-gateway/src/quota/counter.rs` | 修改 | 使用 redis_keys 常量 |

---

## 4. 依赖

```toml
# orthic-storage/Cargo.toml
[dependencies]
moka = { version = "0.12", features = ["future"] }  # 高性能异步缓存
redis = { version = "0.27", features = ["tokio-comp", "connection-manager"] }
futures.workspace = true
```

---

## 5. 监控指标

CachedStore 提供以下监控指标：

```rust
pub struct CacheMetrics {
    pub hits: u64,      // 缓存命中次数
    pub misses: u64,    // 缓存未命中次数
    pub hit_rate: f64,  // 命中率
}

// 获取指标
let metrics = cached_store.metrics();
println!("Cache hit rate: {:.2}%", metrics.hit_rate * 100.0);
```

---

## 6. 注意事项

1. **Redis 可用性** - Redis 不可用时，CachedStore 会降级为直接查询数据库
2. **TTL 兜底** - 即使失效消息丢失，缓存也会在 5 分钟后自动过期刷新
3. **内存限制** - moka 缓存默认最大 10,000 条目，超出后使用 LRU 淘汰
4. **Key 迁移** - Redis key 从 `quota:*` 改为 `orthic:quota:*`，需要注意旧数据兼容

---

## 7. 流式响应计费

### 7.1 问题背景

流式响应（SSE）的 token 使用量在最后一个 chunk 中返回：

```
data: {"choices":[{"delta":{"content":"1"}}]}
data: {"choices":[{"delta":{"content":"2"}}]}
...
data: {"choices":[...],"usage":{"prompt_tokens":10,"completion_tokens":28}}  ← usage 在这里
data: [DONE]
```

**原始实现问题**：

```rust
// ❌ 错误实现：固定等待 100ms
tokio::spawn(async move {
    tokio::time::sleep(Duration::from_millis(100)).await;
    let usage = tracker.get_usage();  // 可能还是 (0, 0)
    hooks.after_response(&mut ctx, &usage).await;
});
```

问题：
- 100ms 后流可能还在传输，usage 尚未到达
- 长响应（如 Claude Deep Research）可能持续数分钟

### 7.2 解决方案：空闲超时机制

采用 **空闲超时** 而非 **固定超时**：只要有 chunk 持续到达，就继续等待。

```
┌─────────────────────────────────────────────────────────────────────┐
│                       空闲超时 vs 固定超时                            │
├─────────────────────────────────────────────────────────────────────┤
│                                                                     │
│  固定超时 (❌):                                                      │
│  0s ─────── 30s ─────── 60s ─────── 90s                            │
│  │           │                      │                               │
│  │  chunk    │ timeout!             │ [DONE] ← 丢失                 │
│  │  chunk    │ usage=(0,0)          │                               │
│                                                                     │
│  空闲超时 (✓):                                                       │
│  0s ─────── 30s ─────── 60s ─────── 90s                            │
│  │           │           │           │                              │
│  │  chunk ───┼─ reset ───┼─ reset    │                              │
│  │  chunk    │  chunk ───┼─ reset    │ [DONE]                       │
│  │           │           │           │ usage=(10,28) ✓              │
│                                                                     │
└─────────────────────────────────────────────────────────────────────┘
```

### 7.3 核心组件

#### StreamTracker (`airlock-core/src/server/stream.rs`)

```rust
pub struct StreamTracker {
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    completed: AtomicBool,
    last_chunk_time: AtomicU64,  // 最后 chunk 时间戳
    notify: Notify,              // 完成通知
}

impl StreamTracker {
    /// 处理 chunk，更新活动时间
    pub fn process_chunk(&self, data: &[u8]) {
        self.touch();  // 刷新活动时间

        if let Some((input, output)) = parse_sse_usage(data) {
            self.set_usage(input, output);
        }
        if is_stream_done(data) {
            self.mark_completed();  // 触发 notify
        }
    }

    /// 等待流完成（空闲超时）
    pub async fn wait_for_completion(&self, idle_timeout: Duration) -> bool {
        let idle_timeout_ms = idle_timeout.as_millis() as u64;
        let check_interval = Duration::from_millis(500);

        loop {
            if self.is_completed() {
                return true;
            }
            if self.idle_millis() > idle_timeout_ms {
                return false;  // 空闲超时
            }
            let _ = tokio::time::timeout(check_interval, self.notify.notified()).await;
        }
    }
}
```

### 7.4 工作流程

```
1. 请求到达 → chat_stream() 创建 StreamTracker
2. 返回 Response（流开始）
3. spawn 后台任务：
   ├─ wait_for_completion(30s)  ← 空闲超时
   │   ├─ 每个 chunk 调用 touch() 刷新时间
   │   ├─ 检测 [DONE] 时 notify()
   │   └─ 只有连续 30s 无 chunk 才超时
   └─ 流完成后获取 usage 并调用 after_response()

4. 客户端持续接收 chunks
5. 最后一个 chunk 包含 usage
6. [DONE] 触发 notify
7. 后台任务获取正确的 usage → Redis 记录
```

### 7.5 超时配置

| 场景 | 空闲超时 | 说明 |
|------|----------|------|
| 普通对话 | 30s | 足够等待最后 chunk |
| 长响应 (Deep Research) | 30s | 只要有输出就不会超时 |
| 网络中断 | 30s | 30s 无 chunk 后超时 |

### 7.6 业界方案对比

| 方案 | 优点 | 缺点 | 适用场景 |
|------|------|------|----------|
| **Provider Usage (本方案)** | 准确、简单 | 依赖 provider 返回 | OpenAI/DeepSeek 等 |
| Tiktoken 计数 | 不依赖 provider | 需要知道 tokenizer | 自定义模型 |
| 字符估算 | 简单 | 不准确 | 兜底方案 |

大多数 OpenAI 兼容 API 都在最后 chunk 返回 usage，本方案为推荐做法。

### 7.7 文件变更

| 文件 | 变更 |
|------|------|
| `airlock-core/src/server/stream.rs` | 添加 `last_chunk_time`、`Notify`、`wait_for_completion()` |
| `airlock-core/src/server/service.rs` | 用 `wait_for_completion(30s)` 替换 `sleep(100ms)` |

### 7.8 测试验证

```bash
# 发送流式请求
curl -X POST http://localhost:8080/v1/chat/completions \
  -H "Authorization: Bearer $API_KEY" \
  -d '{"model":"ep_xxx","messages":[...],"stream":true}'

# 检查日志
# enterprise after_response: completed input_tokens=10 output_tokens=28

# 验证 Redis
redis-cli get "orthic:quota:tpm:ep:ep_xxx:202412201335"
# 38  (10 + 28)
