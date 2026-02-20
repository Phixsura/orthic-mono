# Orthic Gateway API Key & Endpoint 管理设计方案

## 1. 概述

Orthic Gateway 提供统一的 LLM API 网关服务，支持：
- **SaaS 模式**：用户使用平台提供的模型配额，按量计费
- **BYOK 模式**：用户使用自己的 Provider API Key，平台收取服务费
- **私有化部署**：用户完全自主管理

核心概念：
```
Model Provider（模型提供商）
       ↓
   Endpoint（模型入口，带配额）
       ↓
   API Key（访问凭证，授权 Endpoint）
```

## 2. 核心概念

### 2.1 Model Provider（模型提供商）

代表一个 LLM 服务的接入点，包含：
- 连接信息（base_url、api_key）
- 来源（platform 平台提供 / byok 用户自带）
- 支持的模型列表

**示例**：
| Provider | 类型 | 来源 | 说明 |
|----------|------|------|------|
| platform-openai | openai | platform | 平台提供的 OpenAI 接入 |
| platform-anthropic | anthropic | platform | 平台提供的 Anthropic 接入 |
| user-123-openai | openai | byok | 用户自己的 OpenAI Key |

### 2.2 Endpoint（模型入口）

代表一个可调用的模型入口，包含：
- 绑定的 Provider
- 指定的模型（gpt-4、claude-3-opus 等）
- 配额限制（TPM、RPM、日/月限额）
- Fallback 配置

**示例**：
| Endpoint ID | 名称 | 模型 | Provider | 月配额 |
|-------------|------|------|----------|--------|
| ep_a1b2c3 | 算法团队-GPT4 | gpt-4 | platform-openai | 500万 token |
| ep_d4e5f6 | 客服-GPT35 | gpt-3.5-turbo | user-123-openai | 无限制 |

### 2.3 API Key（访问凭证）

代表访问 Orthic Gateway 的凭证，包含：
- 授权的 Endpoint 列表
- 可选的配额覆盖
- 所有者信息（用户/组织/服务）

**示例**：
| Key Prefix | 名称 | 授权 Endpoint | 所有者 |
|------------|------|---------------|--------|
| sk-air-xxxx | 后端服务 | ep_a1b2c3, ep_d4e5f6 | user-123 |
| sk-air-yyyy | 算法实验 | ep_a1b2c3 | team-algo |

## 3. 数据模型

### 3.1 数据库 Schema

```sql
-- ============================================================
-- Model Provider（模型提供商）
-- ============================================================
CREATE TABLE model_providers (
    id VARCHAR(32) PRIMARY KEY,              -- prov_xxx
    name VARCHAR(255) NOT NULL,
    provider_type VARCHAR(64) NOT NULL,      -- openai / anthropic / azure / bedrock / compatible
    mode VARCHAR(32) NOT NULL DEFAULT 'compatible',  -- compatible / native / proxy
    base_url TEXT NOT NULL,
    api_key_encrypted TEXT,                  -- AES-256-GCM 加密

    -- 来源
    source VARCHAR(32) NOT NULL,             -- 'platform' | 'byok'
    owner_id VARCHAR(64),                    -- byok 时的所有者

    -- 状态
    enabled BOOLEAN NOT NULL DEFAULT true,

    -- 元数据
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_providers_owner ON model_providers(owner_id) WHERE owner_id IS NOT NULL;
CREATE INDEX idx_providers_source ON model_providers(source);

-- ============================================================
-- Endpoint（模型入口）
-- ============================================================
CREATE TABLE endpoints (
    id VARCHAR(32) PRIMARY KEY,              -- ep_xxx
    name VARCHAR(255) NOT NULL,
    model VARCHAR(255) NOT NULL,             -- gpt-4, claude-3-opus, etc.
    provider_id VARCHAR(32) NOT NULL REFERENCES model_providers(id),
    owner_id VARCHAR(64) NOT NULL,

    -- 配额限制
    rpm_limit INT,                           -- Requests per minute
    tpm_limit INT,                           -- Tokens per minute
    rpd_limit INT,                           -- Requests per day
    tpd_limit BIGINT,                        -- Tokens per day
    rpm_limit_monthly INT,                   -- Requests per month (可选)
    tpm_limit_monthly BIGINT,                -- Tokens per month

    -- Fallback
    fallback_endpoint_id VARCHAR(32) REFERENCES endpoints(id),

    -- 状态
    enabled BOOLEAN NOT NULL DEFAULT true,

    -- 元数据
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(owner_id, name)
);

CREATE INDEX idx_endpoints_owner ON endpoints(owner_id);
CREATE INDEX idx_endpoints_provider ON endpoints(provider_id);
CREATE INDEX idx_endpoints_model ON endpoints(model);

-- ============================================================
-- API Key（访问凭证）
-- ============================================================
CREATE TABLE api_keys (
    id VARCHAR(32) PRIMARY KEY,              -- key_xxx
    key_hash VARCHAR(64) NOT NULL UNIQUE,    -- SHA256(full_key)
    key_prefix VARCHAR(16) NOT NULL,         -- sk-air-xxxx（显示用）
    name VARCHAR(255),

    -- 所有权
    owner_id VARCHAR(64) NOT NULL,
    owner_type VARCHAR(32) NOT NULL,         -- 'user' | 'org' | 'team' | 'service'

    -- 授权（NULL = 所有者的全部 Endpoint）
    allowed_endpoint_ids TEXT[],

    -- API Key 级别配额覆盖（可选，覆盖 Endpoint 默认配额）
    rpm_limit INT,
    tpm_limit INT,
    rpd_limit INT,
    tpd_limit BIGINT,

    -- 状态
    enabled BOOLEAN NOT NULL DEFAULT true,
    expires_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,

    -- 元数据
    metadata JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_api_keys_owner ON api_keys(owner_id);
CREATE INDEX idx_api_keys_hash ON api_keys(key_hash);

-- ============================================================
-- 用量记录
-- ============================================================
CREATE TABLE usage_records (
    id BIGSERIAL PRIMARY KEY,

    -- 关联
    api_key_id VARCHAR(32) NOT NULL,
    endpoint_id VARCHAR(32) NOT NULL,
    provider_id VARCHAR(32) NOT NULL,
    owner_id VARCHAR(64) NOT NULL,

    -- 请求信息
    model VARCHAR(255) NOT NULL,
    input_tokens INT NOT NULL DEFAULT 0,
    output_tokens INT NOT NULL DEFAULT 0,
    total_tokens INT NOT NULL DEFAULT 0,

    -- 计费（单位：美元）
    provider_cost DECIMAL(20, 10),           -- Provider 原始成本
    service_fee DECIMAL(20, 10),             -- 服务费（BYOK 5%）
    total_cost DECIMAL(20, 10),              -- 总成本

    -- 请求元数据
    latency_ms INT,
    status VARCHAR(32) NOT NULL,             -- 'success' | 'error' | 'rate_limited'
    error_code VARCHAR(64),

    -- 来源标记
    is_byok BOOLEAN NOT NULL DEFAULT false,

    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 分区表（按月）
CREATE INDEX idx_usage_created ON usage_records(created_at);
CREATE INDEX idx_usage_owner ON usage_records(owner_id, created_at);
CREATE INDEX idx_usage_endpoint ON usage_records(endpoint_id, created_at);
CREATE INDEX idx_usage_api_key ON usage_records(api_key_id, created_at);

-- ============================================================
-- Credits 账户（SaaS 模式）
-- ============================================================
CREATE TABLE credit_accounts (
    owner_id VARCHAR(64) PRIMARY KEY,
    balance DECIMAL(20, 10) NOT NULL DEFAULT 0,
    currency VARCHAR(8) NOT NULL DEFAULT 'USD',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ============================================================
-- 模型定价（用于计费）
-- ============================================================
CREATE TABLE model_pricing (
    id SERIAL PRIMARY KEY,
    provider_type VARCHAR(64) NOT NULL,
    model VARCHAR(255) NOT NULL,
    input_price_per_1m DECIMAL(20, 10) NOT NULL,  -- 每百万 input token 价格
    output_price_per_1m DECIMAL(20, 10) NOT NULL, -- 每百万 output token 价格
    effective_from TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE(provider_type, model, effective_from)
);

-- 预置定价数据
INSERT INTO model_pricing (provider_type, model, input_price_per_1m, output_price_per_1m) VALUES
('openai', 'gpt-4', 30.00, 60.00),
('openai', 'gpt-4-turbo', 10.00, 30.00),
('openai', 'gpt-4o', 2.50, 10.00),
('openai', 'gpt-4o-mini', 0.15, 0.60),
('openai', 'gpt-3.5-turbo', 0.50, 1.50),
('anthropic', 'claude-3-opus-20240229', 15.00, 75.00),
('anthropic', 'claude-3-sonnet-20240229', 3.00, 15.00),
('anthropic', 'claude-3-haiku-20240307', 0.25, 1.25),
('anthropic', 'claude-3-5-sonnet-20241022', 3.00, 15.00);

-- ============================================================
-- BYOK 月度免费额度追踪
-- ============================================================
CREATE TABLE byok_monthly_usage (
    owner_id VARCHAR(64) NOT NULL,
    month DATE NOT NULL,                     -- 月份（如 2024-01-01）
    request_count BIGINT NOT NULL DEFAULT 0,
    free_limit BIGINT NOT NULL DEFAULT 1000000,  -- 每月 100 万免费

    PRIMARY KEY (owner_id, month)
);
```

### 3.2 ID 生成规则

| 实体 | 前缀 | 示例 |
|------|------|------|
| Provider | prov_ | prov_a1b2c3d4 |
| Endpoint | ep_ | ep_x1y2z3w4 |
| API Key | key_ | key_m1n2o3p4 |
| API Key 完整值 | sk-air- | sk-air-xxxxxxxxxxxxxxxxxxxxxxxx |

ID 使用 nanoid 生成，8 字符，字母数字。

## 4. API 设计

### 4.1 Provider 管理

```
# 列出 Provider（包括平台提供的和自己的 BYOK）
GET /api/v1/providers
Response: {
  "providers": [
    {
      "id": "prov_platform_openai",
      "name": "OpenAI (Platform)",
      "provider_type": "openai",
      "source": "platform",
      "models": ["gpt-4", "gpt-4-turbo", "gpt-3.5-turbo"]
    },
    {
      "id": "prov_a1b2c3",
      "name": "My OpenAI",
      "provider_type": "openai",
      "source": "byok",
      "models": ["gpt-4", "gpt-4-turbo"]
    }
  ]
}

# 添加 BYOK Provider
POST /api/v1/providers
{
  "name": "My OpenAI",
  "provider_type": "openai",
  "base_url": "https://api.openai.com/v1",  // 可选，默认使用标准 URL
  "api_key": "sk-proj-xxx..."
}
Response: {
  "id": "prov_a1b2c3",
  "name": "My OpenAI",
  ...
}

# 删除 BYOK Provider
DELETE /api/v1/providers/{id}

# 更新 Provider（只能更新自己的 BYOK）
PUT /api/v1/providers/{id}
{
  "name": "My OpenAI - Production",
  "api_key": "sk-proj-new..."  // 可选，更新 Key
}
```

### 4.2 Endpoint 管理

```
# 列出 Endpoint
GET /api/v1/endpoints
Response: {
  "endpoints": [
    {
      "id": "ep_a1b2c3",
      "name": "算法团队-GPT4",
      "model": "gpt-4",
      "provider_id": "prov_platform_openai",
      "rpm_limit": 100,
      "tpm_limit_monthly": 5000000,
      "enabled": true
    }
  ]
}

# 创建 Endpoint
POST /api/v1/endpoints
{
  "name": "算法团队-GPT4",
  "model": "gpt-4",
  "provider_id": "prov_platform_openai",
  "rpm_limit": 100,
  "tpm_limit_monthly": 5000000,
  "fallback_endpoint_id": "ep_backup123"  // 可选
}
Response: {
  "id": "ep_a1b2c3",
  ...
}

# 更新 Endpoint
PUT /api/v1/endpoints/{id}
{
  "name": "算法团队-GPT4-v2",
  "rpm_limit": 200,
  "enabled": true
}

# 删除 Endpoint
DELETE /api/v1/endpoints/{id}
```

### 4.3 API Key 管理

```
# 列出 API Key
GET /api/v1/keys
Response: {
  "keys": [
    {
      "id": "key_m1n2o3",
      "prefix": "sk-air-xxxx",  // 只显示前缀
      "name": "后端服务",
      "allowed_endpoints": ["ep_a1b2c3", "ep_d4e5f6"],
      "last_used_at": "2024-01-15T10:30:00Z",
      "enabled": true
    }
  ]
}

# 创建 API Key（完整 Key 仅返回一次）
POST /api/v1/keys
{
  "name": "后端服务",
  "allowed_endpoint_ids": ["ep_a1b2c3"],  // 可选，NULL = 全部
  "expires_at": "2025-01-01T00:00:00Z",   // 可选
  "rpm_limit": 50  // 可选，覆盖 Endpoint 默认
}
Response: {
  "id": "key_m1n2o3",
  "key": "sk-air-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",  // 仅此一次！
  "prefix": "sk-air-xxxx",
  "name": "后端服务",
  ...
}

# 更新 API Key
PUT /api/v1/keys/{id}
{
  "name": "后端服务-v2",
  "allowed_endpoint_ids": ["ep_a1b2c3", "ep_new123"],
  "enabled": true
}

# 撤销 API Key
DELETE /api/v1/keys/{id}
```

### 4.4 LLM 代理接口

```
# Chat Completions
POST /v1/chat/completions
Headers:
  Authorization: Bearer sk-air-xxxxxxxx
Body:
{
  "model": "ep_a1b2c3",  // Endpoint ID
  "messages": [
    {"role": "user", "content": "Hello"}
  ],
  "stream": false
}

Response Headers:
  X-Endpoint-Id: ep_a1b2c3
  X-Provider-Id: prov_platform_openai
  X-Request-Id: req_xxx
  X-Tokens-Used: 150
  X-Rate-Limit-Remaining: 95

# Completions（Legacy）
POST /v1/completions

# Embeddings
POST /v1/embeddings
```

### 4.5 用量查询

```
# 查询用量统计
GET /api/v1/usage?start=2024-01-01&end=2024-01-31&group_by=endpoint
Response: {
  "usage": [
    {
      "endpoint_id": "ep_a1b2c3",
      "endpoint_name": "算法团队-GPT4",
      "total_requests": 10000,
      "total_tokens": 2500000,
      "total_cost": 125.50,
      "breakdown": {
        "input_tokens": 1000000,
        "output_tokens": 1500000
      }
    }
  ],
  "total": {
    "requests": 15000,
    "tokens": 4000000,
    "cost": 200.00
  }
}

# 查询 Credits 余额
GET /api/v1/credits
Response: {
  "balance": 500.00,
  "currency": "USD"
}
```

## 5. 请求处理流程

### 5.1 主流程

```
┌─────────────────────────────────────────────────────────────────────┐
│                         请求进入                                     │
│  POST /v1/chat/completions                                          │
│  Authorization: Bearer sk-air-xxx                                   │
│  Body: {"model": "ep_abc123", "messages": [...]}                    │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 1. 验证 API Key                                                      │
│    - 计算 SHA256(key) 查找 api_keys 表                               │
│    - 检查 enabled = true                                            │
│    - 检查 expires_at                                                │
│    - 获取 owner_id, allowed_endpoint_ids                            │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 2. 解析并验证 Endpoint                                               │
│    - 从 model 字段提取 ep_xxx                                        │
│    - 查找 endpoints 表                                              │
│    - 检查 API Key 是否有权限访问该 Endpoint                           │
│    - 检查 Endpoint enabled = true                                   │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 3. 配额检查                                                          │
│    - 优先使用 API Key 配额，否则使用 Endpoint 配额                     │
│    - 检查 RPM（Redis 计数器）                                        │
│    - 检查 TPM（Redis 计数器）                                        │
│    - 检查日/月限额（数据库聚合）                                       │
│    - 超限 → 尝试 Fallback Endpoint，或返回 429                       │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 4. Credits 检查（仅 platform 来源）                                   │
│    - 预估本次请求成本                                                │
│    - 检查 credit_accounts.balance >= 预估成本                        │
│    - 余额不足 → 返回 402 Payment Required                            │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 5. 获取 Provider 信息                                                │
│    - 通过 Endpoint.provider_id 获取 Provider                         │
│    - 解密 api_key_encrypted                                         │
│    - 构建上游请求                                                    │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 6. 转发请求                                                          │
│    - 替换 model 字段为实际模型名（gpt-4）                              │
│    - 添加 Provider 的 Authorization Header                          │
│    - 根据 mode 选择适配器（compatible/native/proxy）                  │
│    - 转发到 Provider                                                │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 7. 处理响应                                                          │
│    - 解析 token 用量（usage.prompt_tokens, completion_tokens）        │
│    - 计算成本                                                       │
│    - 返回响应给客户端                                                │
└─────────────────────────────────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 8. 异步记录（不阻塞响应）                                             │
│    - 写入 usage_records                                             │
│    - 更新配额计数器（Redis）                                         │
│    - 扣除 Credits（platform）或记录服务费（byok）                     │
│    - 更新 api_keys.last_used_at                                     │
└─────────────────────────────────────────────────────────────────────┘
```

### 5.2 Fallback 流程

```
Endpoint A (rpm_limit: 50) ──超限──▶ Endpoint B (fallback)
                                            │
                                            ▼
                                    检查 Endpoint B 配额
                                            │
                              ┌─────────────┴─────────────┐
                              │                           │
                           有配额                       无配额
                              │                           │
                              ▼                           ▼
                      使用 Endpoint B               返回 429 错误
                      响应带 Header:
                      X-Fallback-From: ep_a
                      X-Endpoint-Id: ep_b
```

## 6. 计费逻辑

### 6.1 成本计算

```rust
fn calculate_cost(
    provider_type: &str,
    model: &str,
    input_tokens: i32,
    output_tokens: i32,
) -> Decimal {
    let pricing = get_model_pricing(provider_type, model);

    let input_cost = Decimal::from(input_tokens) / 1_000_000 * pricing.input_price_per_1m;
    let output_cost = Decimal::from(output_tokens) / 1_000_000 * pricing.output_price_per_1m;

    input_cost + output_cost
}
```

### 6.2 Platform 模式计费

```
请求完成后：
1. 计算成本 = calculate_cost(...)
2. 扣除 Credits: UPDATE credit_accounts SET balance = balance - cost
3. 记录 usage_record (provider_cost = cost, service_fee = 0)
```

### 6.3 BYOK 模式计费

```
请求完成后：
1. 计算成本基数 = calculate_cost(...)  // 虽然用户付给 Provider，但我们需要知道
2. 检查本月 BYOK 请求数：
   - SELECT request_count FROM byok_monthly_usage WHERE owner_id = ? AND month = ?
3. 如果 request_count < 1,000,000：
   - 服务费 = 0（免费额度内）
   - 更新请求计数
4. 如果 request_count >= 1,000,000：
   - 服务费 = 成本基数 * 5%
   - 扣除 Credits
5. 记录 usage_record (provider_cost = 0, service_fee = ?, is_byok = true)
```

## 7. 配额管理

### 7.1 配额检查逻辑

配额检查是**叠加**的，不是覆盖。所有配额都要满足才能通过。

```
请求进入：API Key A → Endpoint X

检查顺序（全部都要通过）：

1. API Key 配额（Key 维度，隔离各 Key）
   - api_keys.rpm_limit：这个 Key 每分钟多少请求
   - api_keys.tpm_limit：这个 Key 每分钟多少 token
   - api_keys.rpd_limit：这个 Key 每天多少请求
   - api_keys.tpd_limit：这个 Key 每天多少 token

2. Endpoint 配额（Endpoint 维度，所有 Key 共享）
   - endpoints.rpm_limit：这个 Endpoint 总共每分钟多少请求
   - endpoints.tpm_limit：这个 Endpoint 总共每分钟多少 token
   - endpoints.tpm_limit_monthly：这个 Endpoint 每月总 token

3. Provider 级别限制（底层限制）
   - 由 Provider 返回 429 时触发

任一超限 → 返回 429
```

**示例场景**：
```
Endpoint X：rpm_limit = 100（总共 100 RPM）

API Key A：rpm_limit = 30（A 最多用 30）
API Key B：rpm_limit = 50（B 最多用 50）
API Key C：无限制

当前状态：
- A 用了 25 RPM ✓
- B 用了 45 RPM ✓
- C 用了 20 RPM ✓
- Endpoint X 总计：90 RPM ✓

下一个请求来自 A：
- A: 26 RPM ✓（< 30）
- Endpoint X: 91 RPM ✓（< 100）
→ 允许

再来 10 个请求（任意 Key）：
- Endpoint X: 101 RPM ✗（> 100）
→ 拒绝，返回 429（Endpoint 配额耗尽）
```

### 7.2 配额计数器（Redis）

两个维度的计数器，都需要检查：

```
# ==================== API Key 维度 ====================
# 用于隔离各 Key 的配额

# RPM（每分钟重置）
Key: quota:key:{api_key_id}:rpm:{minute}
TTL: 120 秒

# TPM（每分钟重置）
Key: quota:key:{api_key_id}:tpm:{minute}
TTL: 120 秒

# 日请求数
Key: quota:key:{api_key_id}:rpd:{date}
TTL: 48 小时

# 日 token 数
Key: quota:key:{api_key_id}:tpd:{date}
TTL: 48 小时

# ==================== Endpoint 维度 ====================
# 所有使用该 Endpoint 的 Key 共享

# RPM（每分钟重置）
Key: quota:ep:{endpoint_id}:rpm:{minute}
TTL: 120 秒

# TPM（每分钟重置）
Key: quota:ep:{endpoint_id}:tpm:{minute}
TTL: 120 秒

# 月 token 数（从数据库聚合，Redis 缓存）
Key: quota:ep:{endpoint_id}:tpm_monthly:{month}
TTL: 5 分钟（定期刷新）
```

**检查流程（Lua 脚本保证原子性）**：

```lua
-- 1. 检查并递增 API Key 维度
local key_rpm = redis.call('INCR', 'quota:key:' .. api_key_id .. ':rpm:' .. minute)
if key_rpm == 1 then redis.call('EXPIRE', key, 120) end
if key_limit > 0 and key_rpm > key_limit then
    redis.call('DECR', key)  -- 回滚
    return {err = 'api_key_rate_limit'}
end

-- 2. 检查并递增 Endpoint 维度
local ep_rpm = redis.call('INCR', 'quota:ep:' .. endpoint_id .. ':rpm:' .. minute)
if ep_rpm == 1 then redis.call('EXPIRE', key, 120) end
if ep_limit > 0 and ep_rpm > ep_limit then
    redis.call('DECR', 'quota:key:' .. api_key_id .. ':rpm:' .. minute)  -- 回滚 Key
    redis.call('DECR', key)  -- 回滚 Endpoint
    return {err = 'endpoint_rate_limit'}
end

return {ok = true, key_rpm = key_rpm, ep_rpm = ep_rpm}
```

## 8. 安全设计

### 8.1 API Key 安全

```
1. 生成：使用 CSPRNG 生成 32 字节随机数，Base62 编码
2. 存储：只存储 SHA256 哈希，不存储明文
3. 传输：只在创建时返回一次完整 Key
4. 显示：UI 只显示前缀 sk-air-xxxx

生成示例：
  random_bytes = crypto_random(32)
  full_key = "sk-air-" + base62_encode(random_bytes)
  key_hash = sha256(full_key)
  key_prefix = full_key[0:12] + "..."
```

### 8.2 Provider API Key 安全

```
1. 加密：使用 AES-256-GCM 加密存储
2. Master Key：从环境变量 ORTHIC_MASTER_KEY 获取
3. 解密：仅在请求转发时解密，不缓存明文
4. 审计：记录所有 Provider 访问日志
```

### 8.3 认证流程

```
管理 API (/api/v1/*):
  - 需要用户认证（JWT / Session）
  - 验证 owner_id 权限

LLM 代理 API (/v1/*):
  - 使用 API Key 认证
  - Authorization: Bearer sk-air-xxx
```

## 9. 部署模式

### 9.1 SaaS 模式

```yaml
环境变量：
  DATABASE_URL: postgres://...
  REDIS_URL: redis://...
  ORTHIC_MASTER_KEY: <base64-encoded-key>
  ORTHIC_MODE: saas

特点：
  - 平台预置 Provider（platform-openai, platform-anthropic）
  - 用户可添加 BYOK Provider
  - Credits 计费系统启用
  - BYOK 服务费启用
```

### 9.2 私有化部署

```yaml
环境变量：
  DATABASE_URL: postgres://...
  REDIS_URL: redis://...  # 可选
  ORTHIC_MASTER_KEY: <base64-encoded-key>
  ORTHIC_MODE: private

特点：
  - 无预置 Provider，用户自行添加
  - Credits 系统可禁用
  - 无 BYOK 服务费
  - 完全自主管理配额
```

## 10. 实现计划

### Phase 1：核心功能
- [ ] 新的数据库 Schema 和迁移
- [ ] Provider CRUD API
- [ ] Endpoint CRUD API
- [ ] API Key CRUD API
- [ ] 基于 Endpoint ID 的请求路由

### Phase 2：配额系统
- [ ] Redis 配额计数器
- [ ] 配额检查中间件
- [ ] Fallback 机制
- [ ] 用量记录

### Phase 3：计费系统
- [ ] Credits 账户管理
- [ ] Platform 模式计费
- [ ] BYOK 服务费计算
- [ ] 用量统计 API

### Phase 4：高级功能
- [ ] 多租户（组织/团队）
- [ ] 审计日志
- [ ] Webhook 通知
- [ ] 管理后台 UI

## 11. 附录

### A. 错误码

| HTTP | Code | 说明 |
|------|------|------|
| 401 | invalid_api_key | API Key 无效或已禁用 |
| 403 | endpoint_not_allowed | 无权访问该 Endpoint |
| 404 | endpoint_not_found | Endpoint 不存在 |
| 402 | insufficient_credits | Credits 余额不足 |
| 429 | rate_limit_exceeded | 超过配额限制 |
| 503 | provider_unavailable | Provider 不可用 |

### B. 响应 Headers

| Header | 说明 |
|--------|------|
| X-Trace-Id | 分布式追踪 ID（跨服务传递） |
| X-Log-Id | 本次请求日志 ID（用于排查） |
| X-Endpoint-Id | 实际使用的 Endpoint |
| X-Provider-Id | 实际使用的 Provider |
| X-Fallback-From | 如果发生 Fallback，原 Endpoint ID |
| X-Tokens-Used | 本次请求使用的 token 数 |
| X-Rate-Limit-Remaining | 剩余配额 |
| X-Credits-Remaining | 剩余 Credits（仅 platform） |
