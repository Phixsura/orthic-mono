# 令牌桶 + 预扣结算设计

## 场景

流式请求（Streaming）的 TPM 限流：
1. 请求开始时不知道会消耗多少 token
2. 需要先预扣配额，防止超卖
3. 完成后结算实际使用量

## 设计

```
┌─────────────────────────────────────────────────────────────────┐
│                     令牌桶 + 预扣结算                            │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  请求开始                                                        │
│  ├─ 1. 估算 token 数量（基于 input tokens + 预估 output）        │
│  ├─ 2. reserve(estimated_tokens)                                │
│  │      └─ 从令牌桶预扣 estimated_tokens                         │
│  │      └─ 失败则拒绝请求                                        │
│  └─ 3. 开始流式处理                                              │
│                                                                 │
│  流式进行中                                                      │
│  ├─ 每个 chunk 累计实际 token                                    │
│  └─ 可选：超过预扣量时追加预扣                                    │
│                                                                 │
│  请求完成                                                        │
│  ├─ 4. settle(reserved, actual)                                 │
│  │      └─ 如果 actual < reserved → 返还 (reserved - actual)    │
│  │      └─ 如果 actual > reserved → 补扣 (actual - reserved)    │
│  └─ 5. 更新令牌桶状态                                            │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## Lua 脚本实现

### 1. 令牌桶状态结构

```
HASH quota:bucket:{entity_type}:{entity_id}
  - tokens: 当前可用令牌数
  - last_time: 上次更新时间戳(ms)
  - reserved: 当前预扣总量
```

### 2. reserve - 预扣令牌

```lua
-- KEYS[1]: bucket key
-- ARGV[1]: now (ms)
-- ARGV[2]: rate (tokens per second)
-- ARGV[3]: capacity (bucket size)
-- ARGV[4]: reserve_amount (预扣数量)
-- ARGV[5]: request_id (请求标识，用于追踪)
-- Returns: {success (0/1), available_tokens, reserved_total}

local key = KEYS[1]
local now = tonumber(ARGV[1])
local rate = tonumber(ARGV[2])
local capacity = tonumber(ARGV[3])
local reserve_amount = tonumber(ARGV[4])
local request_id = ARGV[5]

-- 获取当前桶状态
local bucket = redis.call('HMGET', key, 'tokens', 'last_time', 'reserved')
local tokens = tonumber(bucket[1]) or capacity
local last_time = tonumber(bucket[2]) or now
local reserved = tonumber(bucket[3]) or 0

-- 计算新增的令牌（基于时间流逝）
local elapsed = now - last_time
local refilled = elapsed * rate / 1000
local new_tokens = math.min(capacity, tokens + refilled)

-- 可用令牌 = 当前令牌 - 已预扣
local available = new_tokens - reserved

if available < reserve_amount then
    -- 令牌不足，拒绝
    return {0, available, reserved}
end

-- 预扣成功
local new_reserved = reserved + reserve_amount
redis.call('HMSET', key,
    'tokens', new_tokens,
    'last_time', now,
    'reserved', new_reserved
)
redis.call('EXPIRE', key, 3600)

-- 记录预扣详情（可选，用于调试）
redis.call('HSET', key .. ':reservations', request_id, reserve_amount)
redis.call('EXPIRE', key .. ':reservations', 3600)

return {1, available - reserve_amount, new_reserved}
```

### 3. settle - 结算实际使用

```lua
-- KEYS[1]: bucket key
-- ARGV[1]: request_id
-- ARGV[2]: actual_used (实际使用量)
-- Returns: {success (0/1), adjustment, new_reserved}

local key = KEYS[1]
local request_id = ARGV[1]
local actual_used = tonumber(ARGV[2])

-- 获取预扣量
local reserved_amount = tonumber(redis.call('HGET', key .. ':reservations', request_id)) or 0
if reserved_amount == 0 then
    -- 没有预扣记录，可能已结算或请求 ID 错误
    return {0, 0, 0}
end

-- 获取当前桶状态
local bucket = redis.call('HMGET', key, 'tokens', 'reserved')
local tokens = tonumber(bucket[1]) or 0
local total_reserved = tonumber(bucket[2]) or 0

-- 计算调整量
local adjustment = reserved_amount - actual_used

-- 更新桶状态
-- 1. 从总预扣中减去本次预扣量
-- 2. 从令牌中扣除实际使用量（预扣的会返还多余部分）
local new_reserved = math.max(0, total_reserved - reserved_amount)
local new_tokens = tokens + adjustment  -- 正数=返还，负数=补扣

redis.call('HMSET', key,
    'tokens', new_tokens,
    'reserved', new_reserved
)

-- 删除预扣记录
redis.call('HDEL', key .. ':reservations', request_id)

return {1, adjustment, new_reserved}
```

### 4. extend_reserve - 追加预扣（可选）

```lua
-- 用于流式过程中发现预扣不足时追加
-- KEYS[1]: bucket key
-- ARGV[1]: now (ms)
-- ARGV[2]: rate
-- ARGV[3]: capacity
-- ARGV[4]: request_id
-- ARGV[5]: additional_amount
-- Returns: {success (0/1), new_reserved_for_request}

local key = KEYS[1]
local now = tonumber(ARGV[1])
local rate = tonumber(ARGV[2])
local capacity = tonumber(ARGV[3])
local request_id = ARGV[4]
local additional = tonumber(ARGV[5])

-- 获取当前预扣
local current_reservation = tonumber(redis.call('HGET', key .. ':reservations', request_id)) or 0
if current_reservation == 0 then
    return {0, 0}
end

-- 获取桶状态
local bucket = redis.call('HMGET', key, 'tokens', 'last_time', 'reserved')
local tokens = tonumber(bucket[1]) or capacity
local last_time = tonumber(bucket[2]) or now
local reserved = tonumber(bucket[3]) or 0

-- 计算可用令牌
local elapsed = now - last_time
local refilled = elapsed * rate / 1000
local new_tokens = math.min(capacity, tokens + refilled)
local available = new_tokens - reserved

if available < additional then
    return {0, current_reservation}
end

-- 追加预扣
local new_reservation = current_reservation + additional
redis.call('HSET', key .. ':reservations', request_id, new_reservation)
redis.call('HMSET', key,
    'tokens', new_tokens,
    'last_time', now,
    'reserved', reserved + additional
)

return {1, new_reservation}
```

## Rust 接口设计

```rust
/// 令牌桶配置
pub struct TokenBucketConfig {
    /// 每秒生成的令牌数
    pub rate: f64,
    /// 桶容量（最大突发）
    pub capacity: i64,
    /// 默认预扣量（用于估算）
    pub default_reserve: i64,
}

impl TokenBucketConfig {
    /// TPM 限流配置
    pub fn from_tpm(tpm_limit: i64) -> Self {
        Self {
            rate: tpm_limit as f64 / 60.0,  // 转换为每秒
            capacity: tpm_limit / 10,        // 允许 6 秒突发
            default_reserve: 1000,           // 默认预扣 1000 token
        }
    }
}

/// 令牌桶限流器
pub struct TokenBucket {
    redis: ConnectionManager,
    config: TokenBucketConfig,
}

impl TokenBucket {
    /// 预扣令牌
    pub async fn reserve(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        request_id: &str,
        amount: i64,
    ) -> Result<ReserveResult, OrthicError>;

    /// 结算实际使用
    pub async fn settle(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        request_id: &str,
        actual_used: i64,
    ) -> Result<SettleResult, OrthicError>;

    /// 追加预扣（流式过程中）
    pub async fn extend_reserve(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        request_id: &str,
        additional: i64,
    ) -> Result<ExtendResult, OrthicError>;
}

pub struct ReserveResult {
    pub success: bool,
    pub available: i64,
    pub total_reserved: i64,
}

pub struct SettleResult {
    pub success: bool,
    pub adjustment: i64,  // 正=返还, 负=补扣
}
```

## 使用流程

```rust
impl EnterpriseHooks {
    async fn forward_chat_stream(&self, ctx: &HookContext, req: &ChatRequest) {
        let request_id = &ctx.request_id;
        let auth = self.get_auth(request_id)?;

        // 1. 估算并预扣
        let estimated = estimate_tokens(req);
        let reserve_result = self.token_bucket
            .reserve(EntityType::ApiKey, &auth.api_key.id, request_id, estimated)
            .await?;

        if !reserve_result.success {
            return Err(OrthicError::rate_limited("TPM limit exceeded"));
        }

        // 2. 开始流式处理
        let mut total_tokens = 0;
        let stream = self.forwarder.chat_stream(provider, req).await?;

        while let Some(chunk) = stream.next().await {
            total_tokens += count_tokens(&chunk);

            // 可选：如果接近预扣量，追加预扣
            if total_tokens > estimated * 80 / 100 {
                let _ = self.token_bucket
                    .extend_reserve(..., estimated / 2)
                    .await;
            }
        }

        // 3. 结算
        self.token_bucket
            .settle(EntityType::ApiKey, &auth.api_key.id, request_id, total_tokens)
            .await?;
    }
}
```

## 优势

| 特性 | 说明 |
|------|------|
| 平滑限流 | 令牌桶提供稳定的速率控制 |
| 防止超卖 | 预扣机制确保不会超过限制 |
| 精确计费 | 结算机制使用实际 token 数 |
| 支持突发 | 桶容量允许合理的突发流量 |
| 可追踪 | 每个请求有独立的预扣记录 |

## 与现有系统集成

```
现有: check_request() → forward → record_tokens()

新增: reserve() → forward_stream → settle()
      ↑                              ↑
      预扣                           结算
```

两种模式可以共存：
- 非流式请求：使用现有的 check_request + record_tokens
- 流式请求：使用 reserve + settle
