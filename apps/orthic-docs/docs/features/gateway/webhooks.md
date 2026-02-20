# Webhooks

Orthic Gateway 支持 Webhook 通知，让你的系统能够实时响应各类事件。

---

## 概述

Webhook 是一种"推送"机制：当特定事件发生时，Orthic 会向你配置的 URL 发送 HTTP POST 请求。

```
┌─────────────┐     事件发生      ┌─────────────┐     HTTP POST     ┌─────────────┐
│   Orthic    │ ───────────────▶ │   Webhook   │ ────────────────▶ │  你的服务   │
│   Gateway   │                  │   Service   │                   │             │
└─────────────┘                  └─────────────┘                   └─────────────┘
```

**典型用例**：
- 配额即将耗尽时发送告警
- 请求失败时触发告警
- 用量达到阈值时通知
- 安全事件（PII 检测、注入攻击）实时告警

---

## 配置 Webhook

### 通过 Console 配置

1. 进入 **Settings > Webhooks**
2. 点击 **Add Webhook**
3. 填写配置：
   - **URL**：接收通知的 HTTPS 端点
   - **Secret**：用于验证签名的密钥
   - **Events**：订阅的事件类型

### 通过配置文件

```yaml
webhooks:
  endpoints:
    - url: https://your-service.com/webhooks/orthic
      secret: whsec_your_secret_key
      events:
        - quota.threshold
        - request.failed
        - security.alert
      retry:
        max_attempts: 3
        initial_delay_ms: 1000
```

---

## 事件类型

### 配额事件

| 事件 | 描述 | 触发条件 |
|------|------|----------|
| `quota.threshold` | 配额达到阈值 | 使用量达到 80%、90%、100% |
| `quota.exceeded` | 配额超限 | 请求因配额被拒绝 |
| `quota.reset` | 配额重置 | 每日/每月配额重置 |

**Payload 示例**：

```json
{
  "id": "evt_abc123",
  "type": "quota.threshold",
  "created_at": "2024-01-15T10:30:00Z",
  "data": {
    "route_id": "rt_xxx",
    "route_name": "my-chat-bot",
    "quota_type": "rpm",
    "threshold": 90,
    "current_usage": 90,
    "limit": 100,
    "reset_at": "2024-01-15T10:31:00Z"
  }
}
```

### 请求事件

| 事件 | 描述 | 触发条件 |
|------|------|----------|
| `request.completed` | 请求完成 | 每个请求成功完成（可选，高流量慎用） |
| `request.failed` | 请求失败 | 请求处理失败 |
| `request.slow` | 慢请求 | 请求延迟超过阈值 |

**Payload 示例**：

```json
{
  "id": "evt_def456",
  "type": "request.failed",
  "created_at": "2024-01-15T10:30:00Z",
  "data": {
    "request_id": "req_xxx",
    "route_id": "rt_xxx",
    "api_key_id": "key_xxx",
    "error_code": "provider_timeout",
    "error_message": "Provider did not respond in time",
    "latency_ms": 30000,
    "provider": "openai"
  }
}
```

### 安全事件

| 事件 | 描述 | 触发条件 |
|------|------|----------|
| `security.pii_detected` | 检测到 PII | 请求中检测到敏感信息 |
| `security.injection_detected` | 检测到注入 | 检测到提示注入攻击 |
| `security.content_blocked` | 内容被拦截 | 请求/响应被安全策略拦截 |
| `security.auth_failed` | 认证失败 | 连续多次认证失败 |

**Payload 示例**：

```json
{
  "id": "evt_ghi789",
  "type": "security.pii_detected",
  "created_at": "2024-01-15T10:30:00Z",
  "data": {
    "request_id": "req_xxx",
    "route_id": "rt_xxx",
    "api_key_id": "key_xxx",
    "pii_types": ["phone", "email"],
    "action_taken": "redact",
    "client_ip": "192.168.1.100"
  }
}
```

### 计费事件

| 事件 | 描述 | 触发条件 |
|------|------|----------|
| `billing.credit_low` | 余额不足 | 余额低于阈值 |
| `billing.credit_depleted` | 余额耗尽 | 余额为 0 |
| `billing.spend_threshold` | 消费达到阈值 | 日/周/月消费达到阈值 |

**Payload 示例**：

```json
{
  "id": "evt_jkl012",
  "type": "billing.credit_low",
  "created_at": "2024-01-15T10:30:00Z",
  "data": {
    "workspace_id": "ws_xxx",
    "current_balance": 50.00,
    "threshold": 100.00,
    "currency": "USD"
  }
}
```

### Provider 事件

| 事件 | 描述 | 触发条件 |
|------|------|----------|
| `provider.unhealthy` | Provider 不健康 | 健康检查失败 |
| `provider.recovered` | Provider 恢复 | 从不健康状态恢复 |
| `provider.fallback` | 触发 Fallback | 主 Provider 失败，切换到备用 |

**Payload 示例**：

```json
{
  "id": "evt_mno345",
  "type": "provider.fallback",
  "created_at": "2024-01-15T10:30:00Z",
  "data": {
    "route_id": "rt_xxx",
    "primary_provider": "openai",
    "fallback_provider": "anthropic",
    "reason": "provider_timeout",
    "affected_requests": 15
  }
}
```

---

## 签名验证

所有 Webhook 请求都包含签名，用于验证请求来源。

### 签名 Header

```
X-Orthic-Signature: t=1705312345,v1=5257a869e7ecebeda32affa62cdca3fa51cad7e77a0e56ff536d0ce8e108d8bd
```

格式：`t={timestamp},v1={signature}`

### 验证算法

```python
import hmac
import hashlib

def verify_webhook(payload: bytes, signature_header: str, secret: str) -> bool:
    # 解析签名 header
    parts = dict(item.split("=") for item in signature_header.split(","))
    timestamp = parts["t"]
    expected_signature = parts["v1"]

    # 构造签名消息
    message = f"{timestamp}.{payload.decode()}"

    # 计算签名
    computed_signature = hmac.new(
        secret.encode(),
        message.encode(),
        hashlib.sha256
    ).hexdigest()

    # 比较签名
    return hmac.compare_digest(computed_signature, expected_signature)


# 使用示例
@app.post("/webhooks/orthic")
def handle_webhook(request):
    payload = request.body
    signature = request.headers["X-Orthic-Signature"]
    secret = "whsec_your_secret_key"

    if not verify_webhook(payload, signature, secret):
        return Response(status=401)

    event = json.loads(payload)
    # 处理事件...
```

### Node.js 验证

```typescript
import crypto from 'crypto';

function verifyWebhook(
  payload: string,
  signatureHeader: string,
  secret: string
): boolean {
  const parts = Object.fromEntries(
    signatureHeader.split(',').map(item => item.split('='))
  );
  const timestamp = parts['t'];
  const expectedSignature = parts['v1'];

  const message = `${timestamp}.${payload}`;
  const computedSignature = crypto
    .createHmac('sha256', secret)
    .update(message)
    .digest('hex');

  return crypto.timingSafeEqual(
    Buffer.from(computedSignature),
    Buffer.from(expectedSignature)
  );
}
```

### 防重放攻击

验证时间戳，拒绝过老的请求：

```python
import time

def verify_webhook_with_timestamp(payload, signature_header, secret, tolerance=300):
    parts = dict(item.split("=") for item in signature_header.split(","))
    timestamp = int(parts["t"])

    # 检查时间戳
    current_time = int(time.time())
    if abs(current_time - timestamp) > tolerance:
        return False  # 请求过期

    # 继续验证签名...
```

---

## 处理 Webhook

### 最佳实践

1. **快速响应**：在 5 秒内返回 2xx 状态码

```python
@app.post("/webhooks/orthic")
async def handle_webhook(request):
    # 验证签名
    if not verify_webhook(...):
        return Response(status=401)

    # 异步处理，快速返回
    event = json.loads(request.body)
    background_tasks.add_task(process_event, event)

    return Response(status=200)

async def process_event(event):
    # 实际处理逻辑
    if event["type"] == "quota.threshold":
        await send_slack_alert(event)
```

2. **幂等处理**：使用 event ID 去重

```python
processed_events = set()  # 使用 Redis 存储更可靠

async def process_event(event):
    event_id = event["id"]

    if event_id in processed_events:
        return  # 已处理，跳过

    processed_events.add(event_id)
    # 处理逻辑...
```

3. **处理重试**：Orthic 会重试失败的 Webhook

```
首次发送 → 失败 → 1秒后重试 → 失败 → 2秒后重试 → 失败 → 4秒后重试 → 放弃
```

### 响应要求

| 响应码 | Orthic 行为 |
|--------|-------------|
| 2xx | 成功，不再重试 |
| 3xx | 视为失败，重试 |
| 4xx | 视为失败，重试 |
| 5xx | 视为失败，重试 |
| 超时 | 视为失败，重试 |

---

## 测试 Webhook

### 使用 Console 测试

1. 进入 **Settings > Webhooks**
2. 选择要测试的 Webhook
3. 点击 **Send Test Event**
4. 选择事件类型
5. 查看发送结果

### 本地开发测试

使用 ngrok 或类似工具暴露本地端口：

```bash
# 启动 ngrok
ngrok http 3000

# 获得公网 URL，如 https://abc123.ngrok.io
# 将此 URL 配置为 Webhook 端点
```

### CLI 测试

```bash
# 发送测试事件
orthic webhook test \
  --endpoint https://your-service.com/webhooks/orthic \
  --event quota.threshold
```

---

## 事件日志

查看 Webhook 发送历史：

1. 进入 **Settings > Webhooks**
2. 选择 Webhook 端点
3. 查看 **Event Log**

日志包含：
- 发送时间
- 事件类型
- 响应状态码
- 重试次数
- 响应时间

---

## 下一步

- [运维监控](../../guides/operations.md) - 配置告警
- [安全最佳实践](../../guides/security-best-practices.md) - Webhook 安全
- [错误码参考](../../api-reference/error-codes.md) - 错误处理
