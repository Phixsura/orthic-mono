# orthic-console API 文档

## 概述

orthic-console 提供 RESTful API 用于管理 API Key、Endpoint、Provider、用量统计和计费。

**Base URL**: `http://localhost:3002`

---

## 通用规范

### 请求 Headers

| Header | 必须 | 说明 |
|--------|------|------|
| `Authorization` | 是 | JWT Token: `Bearer <token>` |
| `Content-Type` | 是 | 请求体格式: `application/json` |
| `Accept` | 否 | 响应格式: `application/json` |
| `X-Request-Id` | 否 | 请求追踪 ID，不提供时服务端自动生成 |
| `X-Org-Id` | 否 | 组织 ID (多租户场景) |

### 响应 Headers

| Header | 说明 |
|--------|------|
| `X-Request-Id` | 请求追踪 ID |
| `X-RateLimit-Limit` | 速率限制上限 |
| `X-RateLimit-Remaining` | 剩余请求次数 |
| `X-RateLimit-Reset` | 限制重置时间 (Unix 时间戳) |

### 认证

所有 API 需要 JWT Token，从 orthic-user 登录接口获取：

```bash
curl -X GET http://localhost:3002/api/keys \
  -H "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9..." \
  -H "Content-Type: application/json"
```

---

## OrthicError 错误规范

所有错误响应遵循统一的 OrthicError 格式：

```json
{
  "error": {
    "code": 5010001,
    "message": "API Key not found"
  }
}
```

### Console 模块错误码 (500_xxxx)

错误码格式: `MMM_EEEE` (7位数字)
- MMM: 模块标识 (500-599 为 Console 模块)
- EEEE: 模块内错误码

#### 501_xxxx: API Key 管理错误

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 5010001 | 404 | API Key 不存在 |
| 5010002 | 409 | API Key 名称已存在 |
| 5010003 | 400 | API Key 已过期 |
| 5010004 | 400 | API Key 已撤销 |
| 5010005 | 400 | API Key 端点无效 |
| 5010006 | 400 | API Key 配额参数无效 |

#### 502_xxxx: Endpoint 管理错误

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 5020001 | 404 | Endpoint 不存在 |
| 5020002 | 409 | Endpoint 名称已存在 |
| 5020003 | 400 | Provider 不存在或已禁用 |
| 5020004 | 400 | 模型配置无效 |
| 5020005 | 409 | Endpoint 正在被 API Key 使用 |

#### 503_xxxx: Provider 管理错误

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 5030001 | 404 | Provider 不存在 |
| 5030002 | 409 | Provider 名称已存在 |
| 5030003 | 400 | Provider 类型无效 |
| 5030004 | 400 | API Key 格式无效 |
| 5030005 | 409 | Provider 有关联的 Endpoint |
| 5030006 | 403 | 不能修改平台 Provider |

#### 504_xxxx: 用量统计错误

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 5040001 | 400 | 日期范围无效 |
| 5040002 | 400 | 查询参数无效 |
| 5040003 | 400 | 超出最大查询范围 (90天) |

#### 505_xxxx: 计费管理错误

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 5050001 | 404 | 账单不存在 |
| 5050002 | 400 | 充值金额无效 |
| 5050003 | 402 | 支付失败 |
| 5050004 | 402 | 余额不足 |
| 5050005 | 400 | 账单已支付 |

#### 506_xxxx: Webhook 管理错误

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 5060001 | 404 | Webhook 不存在 |
| 5060002 | 400 | Webhook URL 无效 |
| 5060003 | 400 | 事件类型无效 |
| 5060004 | 400 | Webhook 测试失败 |

### 共享错误码

Console 也使用 Orthic Gateway 和系统级错误码：

| 错误码 | HTTP 状态 | 说明 |
|--------|-----------|------|
| 1000001 | 400 | 参数验证失败 |
| 1000003 | 400 | 请求格式无效 |
| 1010001 | 401 | 未认证 |
| 1010002 | 403 | 无权限 |
| 1030001 | 429 | 请求频率超限 |
| 8880001 | 500 | 内部错误 |
| 8880002 | 500 | 数据库错误 |

---

## API Key 管理

### 列出 API Keys

```
GET /api/keys
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**查询参数**:

| 参数 | 类型 | 必须 | 说明 |
|------|------|------|------|
| page | int | 否 | 页码，默认 1 |
| page_size | int | 否 | 每页数量，默认 20，最大 100 |
| status | string | 否 | 筛选状态: active, revoked, expired |
| search | string | 否 | 搜索名称 |

**成功响应** (200 OK):

```json
{
  "keys": [
    {
      "id": "ak_xxxxx",
      "name": "Production API Key",
      "key_prefix": "sk-air-xxxx...xxxx",
      "allowed_endpoints": ["ep_xxx", "ep_yyy"],
      "rpm_limit": 60,
      "tpm_limit": 100000,
      "status": "active",
      "last_used_at": "2024-12-27T10:30:00Z",
      "expires_at": null,
      "created_at": "2024-12-01T00:00:00Z"
    }
  ],
  "total": 5,
  "page": 1,
  "page_size": 20
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 1010001 | 未认证 |
| 1000001 | 查询参数无效 |

### 创建 API Key

```
POST /api/keys
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |
| Content-Type | 是 | `application/json` |

**请求体**:

```json
{
  "name": "Production API Key",
  "allowed_endpoint_ids": ["ep_xxx", "ep_yyy"],
  "rpm_limit": 60,
  "tpm_limit": 100000,
  "expires_at": "2025-12-31T23:59:59Z"
}
```

| 字段 | 类型 | 必须 | 说明 |
|------|------|------|------|
| name | string | 是 | API Key 名称 |
| allowed_endpoint_ids | string[] | 否 | 允许的端点 ID，空则允许全部 |
| rpm_limit | int | 否 | 每分钟请求限制 |
| tpm_limit | int | 否 | 每分钟 Token 限制 |
| expires_at | datetime | 否 | 过期时间 |

**成功响应** (201 Created):

```json
{
  "id": "ak_xxxxx",
  "name": "Production API Key",
  "key": "sk-air-2gW_fg8xloGeQA_DqsGfkBjFXTRk-4Sl",
  "key_prefix": "sk-air-2gW_...4Sl",
  "allowed_endpoints": ["ep_xxx", "ep_yyy"],
  "rpm_limit": 60,
  "tpm_limit": 100000,
  "status": "active",
  "expires_at": "2025-12-31T23:59:59Z",
  "created_at": "2024-12-27T10:30:00Z"
}
```

> **重要**: `key` 字段只在创建时返回一次，请妥善保存。

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 1010001 | 未认证 |
| 1000001 | 参数验证失败 |
| 5010002 | API Key 名称已存在 |
| 5010005 | 端点 ID 无效 |
| 5010006 | 配额参数无效 |

### 获取 API Key 详情

```
GET /api/keys/:id
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**路径参数**:

| 参数 | 说明 |
|------|------|
| id | API Key ID (如 `ak_xxxxx`) |

**成功响应** (200 OK):

```json
{
  "id": "ak_xxxxx",
  "name": "Production API Key",
  "key_prefix": "sk-air-2gW_...4Sl",
  "allowed_endpoints": ["ep_xxx", "ep_yyy"],
  "rpm_limit": 60,
  "tpm_limit": 100000,
  "status": "active",
  "usage_today": {
    "requests": 1250,
    "input_tokens": 125000,
    "output_tokens": 45000
  },
  "last_used_at": "2024-12-27T10:30:00Z",
  "expires_at": null,
  "created_at": "2024-12-01T00:00:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 1010001 | 未认证 |
| 5010001 | API Key 不存在 |

### 更新 API Key

```
PATCH /api/keys/:id
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |
| Content-Type | 是 | `application/json` |

**请求体**:

```json
{
  "name": "Updated Name",
  "allowed_endpoint_ids": ["ep_xxx"],
  "rpm_limit": 120,
  "tpm_limit": 200000,
  "expires_at": "2025-06-30T23:59:59Z"
}
```

**成功响应** (200 OK):

```json
{
  "id": "ak_xxxxx",
  "name": "Updated Name",
  "key_prefix": "sk-air-2gW_...4Sl",
  "allowed_endpoints": ["ep_xxx"],
  "rpm_limit": 120,
  "tpm_limit": 200000,
  "status": "active",
  "expires_at": "2025-06-30T23:59:59Z",
  "updated_at": "2024-12-27T11:00:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5010001 | API Key 不存在 |
| 5010004 | API Key 已撤销 |

### 撤销 API Key

```
DELETE /api/keys/:id
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**成功响应** (204 No Content)

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5010001 | API Key 不存在 |

### 轮换 API Key

```
POST /api/keys/:id/rotate
```

生成新密钥，旧密钥立即失效。

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**成功响应** (200 OK):

```json
{
  "id": "ak_xxxxx",
  "key": "sk-air-newKey12345678901234567890abcd",
  "key_prefix": "sk-air-new...bcd",
  "rotated_at": "2024-12-27T11:00:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5010001 | API Key 不存在 |
| 5010004 | API Key 已撤销 |

---

## Endpoint 管理

### 列出 Endpoints

```
GET /api/endpoints
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**查询参数**:

| 参数 | 类型 | 必须 | 说明 |
|------|------|------|------|
| page | int | 否 | 页码 |
| page_size | int | 否 | 每页数量 |
| provider_id | string | 否 | 按 Provider 筛选 |
| enabled | bool | 否 | 按启用状态筛选 |

**成功响应** (200 OK):

```json
{
  "endpoints": [
    {
      "id": "ep_xxxxx",
      "name": "GPT-4o",
      "model": "gpt-4o-2024-08-06",
      "provider_id": "pv_xxxxx",
      "provider_name": "OpenAI",
      "rpm_limit": 60,
      "tpm_limit": 100000,
      "rpd_limit": 1000,
      "tpd_limit": 1000000,
      "input_price": 2.50,
      "output_price": 10.00,
      "enabled": true,
      "created_at": "2024-12-01T00:00:00Z"
    }
  ],
  "total": 10,
  "page": 1,
  "page_size": 20
}
```

### 创建 Endpoint

```
POST /api/endpoints
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |
| Content-Type | 是 | `application/json` |

**请求体**:

```json
{
  "name": "GPT-4o",
  "model": "gpt-4o-2024-08-06",
  "provider_id": "pv_xxxxx",
  "rpm_limit": 60,
  "tpm_limit": 100000,
  "rpd_limit": 1000,
  "tpd_limit": 1000000,
  "input_price": 2.50,
  "output_price": 10.00,
  "enabled": true
}
```

**成功响应** (201 Created):

```json
{
  "id": "ep_xxxxx",
  "name": "GPT-4o",
  "model": "gpt-4o-2024-08-06",
  "provider_id": "pv_xxxxx",
  "enabled": true,
  "created_at": "2024-12-27T10:30:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5020002 | Endpoint 名称已存在 |
| 5020003 | Provider 不存在或已禁用 |
| 5020004 | 模型配置无效 |

### 获取 Endpoint 详情

```
GET /api/endpoints/:id
```

### 更新 Endpoint

```
PATCH /api/endpoints/:id
```

### 删除 Endpoint

```
DELETE /api/endpoints/:id
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5020001 | Endpoint 不存在 |
| 5020005 | Endpoint 正在被 API Key 使用 |

---

## Provider 管理

### 列出 Providers

```
GET /api/providers
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**查询参数**:

| 参数 | 类型 | 必须 | 说明 |
|------|------|------|------|
| source | string | 否 | platform (平台提供) 或 byok (自带密钥) |
| type | string | 否 | openai, anthropic, deepseek, custom |

**成功响应** (200 OK):

```json
{
  "providers": [
    {
      "id": "pv_xxxxx",
      "name": "OpenAI",
      "type": "openai",
      "base_url": "https://api.openai.com/v1",
      "source": "platform",
      "enabled": true,
      "endpoint_count": 5,
      "created_at": "2024-12-01T00:00:00Z"
    }
  ],
  "total": 2
}
```

### 创建 Provider (BYOK)

```
POST /api/providers
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |
| Content-Type | 是 | `application/json` |

**请求体**:

```json
{
  "name": "My DeepSeek",
  "type": "deepseek",
  "base_url": "https://api.deepseek.com",
  "api_key": "sk-xxxxxxxxxxxxxxxx",
  "source": "byok"
}
```

> **注意**: `api_key` 会加密存储，不会在响应中返回。

**成功响应** (201 Created):

```json
{
  "id": "pv_xxxxx",
  "name": "My DeepSeek",
  "type": "deepseek",
  "base_url": "https://api.deepseek.com",
  "source": "byok",
  "enabled": true,
  "created_at": "2024-12-27T10:30:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5030002 | Provider 名称已存在 |
| 5030003 | Provider 类型无效 |
| 5030004 | API Key 格式无效 |

### 更新 Provider

```
PATCH /api/providers/:id
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5030001 | Provider 不存在 |
| 5030006 | 不能修改平台 Provider |

### 删除 Provider

```
DELETE /api/providers/:id
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5030001 | Provider 不存在 |
| 5030005 | Provider 有关联的 Endpoint |
| 5030006 | 不能删除平台 Provider |

---

## 用量统计

### 用量概览

```
GET /api/usage
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**查询参数**:

| 参数 | 类型 | 必须 | 说明 |
|------|------|------|------|
| start_date | date | 否 | 开始日期 (YYYY-MM-DD) |
| end_date | date | 否 | 结束日期 |
| api_key_id | string | 否 | 按 API Key 筛选 |
| endpoint_id | string | 否 | 按 Endpoint 筛选 |

**成功响应** (200 OK):

```json
{
  "period": {
    "start": "2024-12-01",
    "end": "2024-12-27"
  },
  "summary": {
    "total_requests": 125000,
    "total_input_tokens": 12500000,
    "total_output_tokens": 4500000,
    "total_cost": 156.25,
    "avg_latency_ms": 1250
  },
  "by_day": [
    {
      "date": "2024-12-27",
      "requests": 5000,
      "input_tokens": 500000,
      "output_tokens": 180000,
      "cost": 6.25
    }
  ]
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5040001 | 日期范围无效 |
| 5040003 | 超出最大查询范围 (90天) |

### 按 Endpoint 统计

```
GET /api/usage/by-endpoint
```

### 按 API Key 统计

```
GET /api/usage/by-key
```

### 实时用量

```
GET /api/usage/realtime
```

**成功响应** (200 OK):

```json
{
  "current_rpm": 45,
  "current_tpm": 12500,
  "last_hour": [
    {
      "minute": "2024-12-27T10:30:00Z",
      "requests": 42,
      "tokens": 11800
    }
  ]
}
```

---

## 计费管理

### 获取额度信息

```
GET /api/credits
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**成功响应** (200 OK):

```json
{
  "balance": 500.00,
  "currency": "USD",
  "billing_mode": "credit",
  "credit_limit": null,
  "usage_this_month": 156.25,
  "last_recharge_at": "2024-12-01T00:00:00Z"
}
```

### 充值额度

```
POST /api/credits/recharge
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |
| Content-Type | 是 | `application/json` |

**请求体**:

```json
{
  "amount": 100.00,
  "payment_method": "stripe",
  "payment_token": "tok_xxxxx"
}
```

**成功响应** (200 OK):

```json
{
  "transaction_id": "txn_xxxxx",
  "amount": 100.00,
  "new_balance": 600.00,
  "created_at": "2024-12-27T10:30:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5050002 | 充值金额无效 |
| 5050003 | 支付失败 |

### 获取账单列表

```
GET /api/billing/invoices
```

**请求 Headers**:

| Header | 必须 | 说明 |
|--------|------|------|
| Authorization | 是 | `Bearer <token>` |

**查询参数**:

| 参数 | 类型 | 必须 | 说明 |
|------|------|------|------|
| year | int | 否 | 年份 |
| month | int | 否 | 月份 |

**成功响应** (200 OK):

```json
{
  "invoices": [
    {
      "id": "inv_xxxxx",
      "period": "2024-12",
      "amount": 156.25,
      "status": "paid",
      "due_date": "2025-01-15",
      "paid_at": "2025-01-10T10:00:00Z",
      "pdf_url": "/api/billing/invoices/inv_xxxxx/pdf"
    }
  ]
}
```

### 获取账单详情

```
GET /api/billing/invoices/:id
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5050001 | 账单不存在 |

### 下载账单 PDF

```
GET /api/billing/invoices/:id/pdf
```

**响应 Headers**:

| Header | 值 |
|--------|------|
| Content-Type | `application/pdf` |
| Content-Disposition | `attachment; filename="invoice_xxx.pdf"` |

---

## Webhook 管理

### 列出 Webhooks

```
GET /api/webhooks
```

### 创建 Webhook

```
POST /api/webhooks
```

**请求体**:

```json
{
  "url": "https://example.com/webhook",
  "events": ["api_key.created", "api_key.revoked", "quota.exceeded", "credit.low"],
  "secret": "your-webhook-secret"
}
```

**支持的事件类型**:

| 事件 | 说明 |
|------|------|
| api_key.created | API Key 创建 |
| api_key.revoked | API Key 撤销 |
| api_key.rotated | API Key 轮换 |
| quota.exceeded | 配额超限 |
| credit.low | 余额不足 (低于阈值) |
| credit.depleted | 余额耗尽 |
| usage.threshold | 用量达到阈值 |

**成功响应** (201 Created):

```json
{
  "id": "wh_xxxxx",
  "url": "https://example.com/webhook",
  "events": ["api_key.created", "api_key.revoked"],
  "enabled": true,
  "created_at": "2024-12-27T10:30:00Z"
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5060002 | Webhook URL 无效 |
| 5060003 | 事件类型无效 |

### 测试 Webhook

```
POST /api/webhooks/:id/test
```

**成功响应** (200 OK):

```json
{
  "success": true,
  "response_status": 200,
  "response_time_ms": 150
}
```

**错误响应**:

| 错误码 | 说明 |
|--------|------|
| 5060001 | Webhook 不存在 |
| 5060004 | Webhook 测试失败 |

---

## Webhook 事件格式

所有 Webhook 事件使用以下格式：

```json
{
  "id": "evt_xxxxx",
  "type": "api_key.created",
  "created_at": "2024-12-27T10:30:00Z",
  "data": {
    "api_key_id": "ak_xxxxx",
    "name": "Production API Key"
  }
}
```

**Webhook 请求 Headers**:

| Header | 说明 |
|--------|------|
| Content-Type | `application/json` |
| X-Webhook-Signature | HMAC-SHA256 签名 |
| X-Webhook-Event | 事件类型 |
| X-Webhook-Id | 事件 ID |
| X-Webhook-Timestamp | 事件时间戳 |

**签名验证**:

```
X-Webhook-Signature: sha256=<HMAC-SHA256(secret, body)>
```

---

## 分页

列表 API 使用统一的分页格式：

**请求参数**:
- `page`: 页码，从 1 开始
- `page_size`: 每页数量，默认 20，最大 100

**响应格式**:

```json
{
  "items": [...],
  "total": 100,
  "page": 1,
  "page_size": 20
}
```

---

## 速率限制

API 请求有速率限制：

- 普通 API: 100 次/分钟
- 创建/更新操作: 30 次/分钟

**响应 Headers**:

```
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 45
X-RateLimit-Reset: 1703673600
```

超出限制时返回 429 状态码和错误码 `1030001`:

```json
{
  "error": {
    "code": 1030001,
    "message": "Rate limit exceeded. Try again in 30 seconds."
  }
}
```
