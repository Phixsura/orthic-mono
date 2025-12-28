# 配额检查原子性设计

## 问题描述

多实例部署时，配额检查可能存在竞态条件：

```
实例 A: 检查配额 (999/1000) → 允许
实例 B: 检查配额 (999/1000) → 允许
结果: 两个请求都通过，实际超过限制
```

## 当前实现分析

当前使用 Lua 脚本实现原子 check-then-increment：

```lua
local current = tonumber(redis.call('GET', KEYS[1]) or '0')
local limit = tonumber(ARGV[1])

if current >= limit then
    return {current, 0}  -- 拒绝
end

local new_val = redis.call('INCRBY', KEYS[1], increment)
return {new_val, 1}  -- 允许
```

**结论：当前实现是正确的。**

Redis Lua 脚本在执行期间会阻塞其他命令，整个脚本是原子执行的。
不会出现"两个请求同时读到 999"的情况。

## 执行流程

```
┌─────────────────────────────────────────────────────────────────┐
│                     Redis 单线程执行                             │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  请求 A 的 Lua 脚本                                              │
│  ├─ GET quota:rpm:key:xxx → 999                                │
│  ├─ 检查: 999 < 1000 → 通过                                     │
│  ├─ INCRBY → 1000                                              │
│  └─ 返回 {1000, 1} (允许)                                       │
│                                                                 │
│  ────────────────── 脚本 A 完成后，脚本 B 才开始 ──────────────── │
│                                                                 │
│  请求 B 的 Lua 脚本                                              │
│  ├─ GET quota:rpm:key:xxx → 1000                               │
│  ├─ 检查: 1000 >= 1000 → 拒绝                                   │
│  └─ 返回 {1000, 0} (拒绝)                                       │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## 潜在优化方向

虽然当前实现正确，但可以考虑以下优化：

### 1. 滑动窗口限流（更平滑）

当前使用固定窗口（每分钟），可能出现边界突发：

```
窗口 1 结束前 1 秒: 1000 请求
窗口 2 开始后 1 秒: 1000 请求
→ 2 秒内 2000 请求（尖峰）
```

滑动窗口可以解决这个问题：

```lua
-- 滑动窗口限流
local key = KEYS[1]
local now = tonumber(ARGV[1])  -- 当前时间戳(ms)
local window = tonumber(ARGV[2])  -- 窗口大小(ms)
local limit = tonumber(ARGV[3])

-- 移除窗口外的请求
redis.call('ZREMRANGEBYSCORE', key, 0, now - window)

-- 获取当前窗口内的请求数
local count = redis.call('ZCARD', key)

if count >= limit then
    return {count, 0}
end

-- 添加当前请求
redis.call('ZADD', key, now, now .. ':' .. math.random())
redis.call('EXPIRE', key, math.ceil(window / 1000) + 1)

return {count + 1, 1}
```

### 2. 令牌桶算法（更灵活）

支持突发流量 + 稳定限流：

```lua
-- 令牌桶算法
local key = KEYS[1]
local now = tonumber(ARGV[1])  -- 当前时间戳(ms)
local rate = tonumber(ARGV[2])  -- 每秒生成的令牌数
local capacity = tonumber(ARGV[3])  -- 桶容量

local bucket = redis.call('HMGET', key, 'tokens', 'last_time')
local tokens = tonumber(bucket[1]) or capacity
local last_time = tonumber(bucket[2]) or now

-- 计算新增的令牌
local elapsed = now - last_time
local new_tokens = math.min(capacity, tokens + elapsed * rate / 1000)

if new_tokens < 1 then
    return {0, new_tokens}  -- 拒绝
end

-- 消费一个令牌
redis.call('HMSET', key, 'tokens', new_tokens - 1, 'last_time', now)
redis.call('EXPIRE', key, 3600)

return {1, new_tokens - 1}  -- 允许
```

### 3. 预扣配额（复杂场景）

对于流式请求，需要先预扣 token 配额，完成后再结算：

```lua
-- 预扣配额
local key = KEYS[1]
local reserve = tonumber(ARGV[1])  -- 预扣数量
local limit = tonumber(ARGV[2])

local current = tonumber(redis.call('GET', key) or '0')
if current + reserve > limit then
    return {current, 0}  -- 拒绝
end

local new_val = redis.call('INCRBY', key, reserve)
return {new_val, 1}  -- 允许，预扣成功

-- 完成后调用 settle 结算实际使用量
-- settle(预扣量, 实际使用量) → 退还多余的
```

## 推荐方案

| 场景 | 推荐方案 | 原因 |
|------|----------|------|
| 简单 RPM 限流 | 当前实现 | 已经是原子的，足够使用 |
| 需要更平滑限流 | 滑动窗口 | 避免边界突发 |
| 允许突发但限制均值 | 令牌桶 | 灵活度高 |
| 流式请求 Token 限流 | 预扣+结算 | 避免超卖 |

## 验证当前实现

运行以下测试确认原子性：

```bash
# 启动多个并发请求
for i in {1..100}; do
  curl -s -X POST http://localhost:8080/v1/chat/completions \
    -H "Authorization: Bearer sk-air-test" \
    -d '{"model":"ep_test","messages":[{"role":"user","content":"hi"}]}' &
done
wait

# 检查 Redis 计数器
redis-cli GET quota:rpm:key:xxx
# 应该等于成功请求数，不会超过 limit
```

## 结论

**当前实现是正确的**，不存在用户描述的竞态条件。

Redis Lua 脚本保证了原子性。如果需要更高级的限流策略（滑动窗口、令牌桶），
可以替换 Lua 脚本实现，无需引入分布式锁。
