# 错误码参考

本文档提供 Orthic Gateway 完整的错误码列表，便于快速定位和解决问题。

---

## 错误响应格式

所有错误响应遵循统一格式：

```json
{
  "error": {
    "code": "rate_limited",
    "message": "Rate limit exceeded. Try again in 30 seconds.",
    "type": "rate_limit_error",
    "error_id": 1030001,
    "request_id": "req_abc123xyz",
    "details": {
      "retry_after": 30,
      "limit_type": "rpm",
      "current": 100,
      "max": 100
    }
  }
}
```

| 字段 | 描述 |
|------|------|
| `code` | 错误码标识符（字符串） |
| `message` | 人类可读的错误描述 |
| `type` | 错误类型分类 |
| `error_id` | 7 位数字错误码，用于精确定位 |
| `request_id` | 请求唯一标识，用于问题排查 |
| `details` | 额外上下文信息（可选） |

---

## 错误码体系

错误码采用 7 位数字格式：`MMM_EEEE`

```
1 03 0001
│ │  │
│ │  └── 具体错误序号 (0001-9999)
│ └── 模块编号 (00-99)
└── 服务编号 (1-9)
```

| 服务编号 | 服务 |
|----------|------|
| 1xx | Orthic Gateway |
| 4xx | User Service |
| 8xx | 基础设施 |
| 9xx | 配置服务 |

---

## 认证错误 (101_xxxx)

HTTP 状态码：`401 Unauthorized` 或 `403 Forbidden`

| 错误码 | Code | 描述 | 解决方案 |
|--------|------|------|----------|
| 1010001 | `unauthorized` | 未提供认证信息 | 添加 `Authorization: Bearer sk-air-xxx` 请求头 |
| 1010002 | `invalid_api_key` | API Key 无效或不存在 | 检查 Key 是否正确，确保使用 `sk-air-` 前缀 |
| 1010003 | `api_key_expired` | API Key 已过期 | 在 Console 中续期或创建新 Key |
| 1010004 | `signature_invalid` | 请求签名验证失败 | 检查签名算法、密钥、时间戳是否正确 |
| 1010005 | `signature_expired` | 签名时间戳过期 | 确保 X-Timestamp 与服务器时间相差不超过 60 秒 |
| 1010006 | `nonce_reused` | Nonce 重复使用 | 每个请求使用唯一的 X-Nonce |
| 1010007 | `route_not_found` | Route 不存在 | 确认 model 字段使用正确的 Route 名称 |
| 1010008 | `route_disabled` | Route 已禁用 | 在 Console 中启用该 Route |
| 1010009 | `access_denied` | 无权访问该 Route | 检查 API Key 的 Route 权限配置 |
| 1010010 | `ip_not_allowed` | IP 不在白名单中 | 将客户端 IP 添加到白名单 |

### 示例：API Key 无效

```bash
# 请求
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-invalid-key" \
  -H "Content-Type: application/json" \
  -d '{"model": "my-route", "messages": [...]}'

# 响应 (401)
{
  "error": {
    "code": "invalid_api_key",
    "message": "The API key provided is invalid or does not exist.",
    "type": "authentication_error",
    "error_id": 1010002
  }
}
```

---

## 内容安全错误 (102_xxxx)

HTTP 状态码：`400 Bad Request` 或 `403 Forbidden`

| 错误码 | Code | 描述 | 解决方案 |
|--------|------|------|----------|
| 1020001 | `content_blocked` | 内容被安全策略拦截 | 检查请求内容是否触发敏感词过滤 |
| 1020002 | `pii_detected` | 检测到个人敏感信息 | 移除或脱敏 PII 数据，或调整 Guardrails 策略 |
| 1020003 | `injection_detected` | 检测到提示注入攻击 | 检查输入是否包含注入模式 |
| 1020004 | `moderation_failed` | 内容审核未通过 | 修改请求内容以符合使用政策 |
| 1020005 | `output_blocked` | 输出内容被拦截 | 调整输出 Guardrails 配置或修改 prompt |

### 示例：PII 检测触发

```json
{
  "error": {
    "code": "pii_detected",
    "message": "Personal identifiable information detected in request.",
    "type": "content_policy_error",
    "error_id": 1020002,
    "details": {
      "action": "block",
      "detected_types": ["phone", "email"],
      "locations": ["messages[0].content"]
    }
  }
}
```

---

## 配额与计费错误 (103_xxxx)

HTTP 状态码：`429 Too Many Requests` 或 `402 Payment Required`

| 错误码 | Code | 描述 | 解决方案 |
|--------|------|------|----------|
| 1030001 | `rate_limited` | 请求频率超限 (RPM) | 降低请求频率，或等待 Retry-After 秒后重试 |
| 1030002 | `tokens_exceeded` | Token 用量超限 (TPM/TPD) | 减少单次请求 Token 或提升配额 |
| 1030003 | `insufficient_credit` | 信用余额不足 | 充值或联系管理员 |
| 1030004 | `max_tokens_exceeded` | 请求 max_tokens 超过限制 | 减少 max_tokens 参数值 |
| 1030005 | `context_length_exceeded` | 上下文长度超过模型限制 | 减少 messages 内容长度 |
| 1030006 | `daily_limit_reached` | 日限额已用尽 | 等待次日重置或提升限额 |
| 1030007 | `concurrent_limit` | 并发请求数超限 | 减少并发请求，实现队列机制 |

### 示例：速率限制

```json
{
  "error": {
    "code": "rate_limited",
    "message": "Rate limit exceeded. Try again in 30 seconds.",
    "type": "rate_limit_error",
    "error_id": 1030001,
    "details": {
      "limit_type": "rpm",
      "limit": 100,
      "current": 100,
      "reset_at": "2024-01-15T10:31:00Z",
      "retry_after": 30
    }
  }
}
```

**响应头**：
```
Retry-After: 30
X-RateLimit-Limit: 100
X-RateLimit-Remaining: 0
X-RateLimit-Reset: 1705312260
```

### 重试策略

```python
import time
from openai import RateLimitError

def call_with_retry(func, max_retries=3):
    for attempt in range(max_retries):
        try:
            return func()
        except RateLimitError as e:
            retry_after = int(e.response.headers.get("Retry-After", 30))
            if attempt < max_retries - 1:
                time.sleep(retry_after)
            else:
                raise
```

---

## 请求错误 (100_xxxx)

HTTP 状态码：`400 Bad Request`

| 错误码 | Code | 描述 | 解决方案 |
|--------|------|------|----------|
| 1000001 | `invalid_request` | 请求格式无效 | 检查 JSON 语法和结构 |
| 1000002 | `missing_parameter` | 缺少必需参数 | 添加必需的参数（如 model、messages） |
| 1000003 | `invalid_parameter` | 参数值无效 | 检查参数类型和取值范围 |
| 1000004 | `unsupported_model` | 不支持的模型/Route | 使用有效的 Route 名称 |
| 1000005 | `invalid_message_format` | 消息格式错误 | 检查 messages 数组格式 |
| 1000006 | `empty_messages` | 消息列表为空 | 提供至少一条消息 |
| 1000007 | `invalid_role` | 无效的消息角色 | 使用 system/user/assistant |
| 1000008 | `request_too_large` | 请求体过大 | 减少请求内容大小 |

### 示例：缺少必需参数

```json
{
  "error": {
    "code": "missing_parameter",
    "message": "Required parameter 'messages' is missing.",
    "type": "invalid_request_error",
    "error_id": 1000002,
    "details": {
      "parameter": "messages",
      "location": "body"
    }
  }
}
```

---

## Provider 错误 (104_xxxx)

HTTP 状态码：`502 Bad Gateway` 或 `503 Service Unavailable`

| 错误码 | Code | 描述 | 解决方案 |
|--------|------|------|----------|
| 1040001 | `provider_error` | Provider 返回错误 | 检查请求内容，可能触发 Provider 限制 |
| 1040002 | `provider_timeout` | Provider 请求超时 | 重试或检查 Provider 状态 |
| 1040003 | `provider_unavailable` | Provider 服务不可用 | 等待 Provider 恢复或使用 Fallback |
| 1040004 | `provider_rate_limited` | Provider 限流 | 等待后重试，或增加 Provider Key |
| 1040005 | `provider_auth_failed` | Provider 认证失败 | 检查 Provider Key 是否有效 |
| 1040006 | `provider_content_filter` | Provider 内容过滤 | 修改请求内容 |
| 1040007 | `all_providers_failed` | 所有 Provider 都失败 | 检查 Provider 配置和状态 |
| 1040008 | `model_not_available` | 模型暂时不可用 | 使用其他模型或等待恢复 |

### 示例：Provider 超时

```json
{
  "error": {
    "code": "provider_timeout",
    "message": "The upstream provider did not respond in time.",
    "type": "provider_error",
    "error_id": 1040002,
    "details": {
      "provider": "openai",
      "timeout_ms": 30000,
      "fallback_attempted": true,
      "fallback_result": "also_failed"
    }
  }
}
```

---

## 系统错误 (888_xxxx)

HTTP 状态码：`500 Internal Server Error` 或 `503 Service Unavailable`

| 错误码 | Code | 描述 | 解决方案 |
|--------|------|------|----------|
| 8880001 | `internal_error` | 内部服务器错误 | 使用 request_id 联系支持 |
| 8880002 | `database_error` | 数据库错误 | 检查数据库连接状态 |
| 8880003 | `cache_error` | 缓存服务错误 | 检查 Redis 连接状态 |
| 8880004 | `encryption_error` | 加密/解密错误 | 检查主密钥配置 |
| 8880005 | `configuration_error` | 配置错误 | 检查配置文件格式 |
| 8880006 | `sidecar_error` | Sidecar 通信错误 | 检查 Sidecar 服务状态 |

### 示例：内部错误

```json
{
  "error": {
    "code": "internal_error",
    "message": "An internal error occurred. Please try again.",
    "type": "server_error",
    "error_id": 8880001,
    "request_id": "req_abc123xyz"
  }
}
```

**排查步骤**：
1. 记录 `request_id`
2. 检查 Gateway 日志中对应的详细错误
3. 如无法解决，联系支持并提供 request_id

---

## 用户服务错误 (4xx_xxxx)

HTTP 状态码：根据具体错误

| 错误码 | Code | 描述 |
|--------|------|------|
| 4010001 | `user_not_found` | 用户不存在 |
| 4010002 | `user_disabled` | 用户已禁用 |
| 4020001 | `invalid_credentials` | 凭证无效 |
| 4020002 | `session_expired` | 会话已过期 |
| 4030001 | `organization_not_found` | 组织不存在 |
| 4030002 | `workspace_not_found` | 工作区不存在 |

---

## 配置错误 (900_xxxx)

HTTP 状态码：`400 Bad Request` 或 `500 Internal Server Error`

| 错误码 | Code | 描述 |
|--------|------|------|
| 9000001 | `unknown_setting` | 未知配置项 |
| 9000002 | `invalid_setting_value` | 配置值无效 |
| 9000003 | `setting_readonly` | 配置项只读 |

---

## HTTP 状态码速查

| 状态码 | 含义 | 常见错误类型 |
|--------|------|--------------|
| 400 | Bad Request | 请求格式错误、参数无效 |
| 401 | Unauthorized | API Key 无效、认证失败 |
| 402 | Payment Required | 余额不足 |
| 403 | Forbidden | 无权访问、内容被拦截 |
| 404 | Not Found | Route 不存在 |
| 429 | Too Many Requests | 配额超限 |
| 500 | Internal Server Error | 服务器内部错误 |
| 502 | Bad Gateway | Provider 错误 |
| 503 | Service Unavailable | 服务暂时不可用 |
| 504 | Gateway Timeout | Provider 超时 |

---

## 错误处理最佳实践

### 1. 分类处理

```python
from openai import OpenAI, APIError, RateLimitError, AuthenticationError

try:
    response = client.chat.completions.create(...)
except AuthenticationError:
    # 认证错误：检查 API Key
    log.error("Invalid API key")
    raise
except RateLimitError as e:
    # 限流错误：等待重试
    retry_after = e.response.headers.get("Retry-After", 60)
    time.sleep(int(retry_after))
    # 重试...
except APIError as e:
    if e.status_code >= 500:
        # 服务端错误：重试
        time.sleep(1)
        # 重试...
    else:
        # 客户端错误：记录并上报
        log.error(f"API error: {e.code} - {e.message}")
        raise
```

### 2. 记录关键信息

```python
except APIError as e:
    log.error(
        "API request failed",
        extra={
            "request_id": e.response.headers.get("X-Request-Id"),
            "error_code": e.code,
            "error_id": e.body.get("error", {}).get("error_id"),
            "status_code": e.status_code,
        }
    )
```

### 3. 用户友好提示

```python
ERROR_MESSAGES = {
    "rate_limited": "请求过于频繁，请稍后再试",
    "insufficient_credit": "账户余额不足，请充值后继续使用",
    "content_blocked": "您的请求包含敏感内容，请修改后重试",
    "provider_unavailable": "服务暂时不可用，请稍后再试",
}

def get_user_message(error_code: str) -> str:
    return ERROR_MESSAGES.get(error_code, "发生错误，请稍后重试")
```

---

## 下一步

- [Gateway API](./gateway-api.md) - API 使用指南
- [故障排查](../guides/troubleshooting.md) - 问题诊断
- [FAQ](../faq.md) - 常见问题
