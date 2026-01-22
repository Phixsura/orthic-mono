# Gateway API

## 概述

Orthic Gateway 提供 **OpenAI 兼容** 的 API。你可以使用现有的 OpenAI SDK，只需修改两处：

```python
# 原来调用 OpenAI
client = OpenAI(
    api_key="sk-xxx"
)
response = client.chat.completions.create(
    model="gpt-4o",  # 直接指定模型
    ...
)

# 改为调用 Orthic
client = OpenAI(
    base_url="http://gateway:8080/v1",  # ① 改 base_url
    api_key="sk-air-xxx"                # ② 改 api_key
)
response = client.chat.completions.create(
    model="my-route",  # ③ 使用 Route 名称，而非模型名
    ...
)
```

**关键区别**：`model` 参数必须是 Route 名称，不支持直接指定底层模型（如 `gpt-4o`）。

---

## 基础信息

| 属性 | 值 | 说明 |
|------|-----|------|
| Base URL | `http://gateway:8080/v1` | 生产环境请替换为实际地址 |
| 认证方式 | Bearer Token | `Authorization: Bearer sk-air-xxx` |
| 内容类型 | `application/json` | 请求和响应均为 JSON |
| 协议 | HTTP/1.1 或 HTTP/2 | 支持流式响应 (SSE) |

---

## 认证

### API Key 格式

```
sk-air-{workspace}_{key}

示例：sk-air-finance_a1b2c3d4e5f6
      │    │        │
      │    │        └── Key 标识
      │    └── Workspace 名称
      └── 固定前缀
```

### 请求头

```bash
Authorization: Bearer sk-air-finance_a1b2c3d4e5f6
```

### 常见认证错误

| 错误 | 原因 | 解决方案 |
|------|------|----------|
| `401 unauthorized` | Key 格式错误或不存在 | 检查 Key 前缀是否为 `sk-air-` |
| `401 key_expired` | Key 已过期 | 在 Console 中续期或创建新 Key |
| `403 forbidden` | Key 无权访问该 Route | 检查 Key 的 Route 权限配置 |

---

## 核心端点

### Chat Completions

创建聊天对话补全，这是最常用的端点。

```
POST /v1/chat/completions
```

#### 何时使用

| 场景 | 推荐配置 |
|------|----------|
| 对话机器人 | `stream: true` 获得更好的用户体验 |
| 批量处理 | `stream: false`，便于处理完整响应 |
| 长文本生成 | 设置较大的 `max_tokens` |
| 创意写作 | `temperature: 0.8-1.0` 增加多样性 |
| 精确回答 | `temperature: 0.1-0.3` 减少随机性 |

#### 请求参数

| 参数 | 类型 | 必需 | 默认值 | 描述 |
|------|------|------|--------|------|
| `model` | string | **是** | - | Route 名称，支持 `route` 或 `route:tag` 格式 |
| `messages` | array | **是** | - | 消息列表，见下方格式 |
| `stream` | boolean | 否 | `false` | 是否流式返回 |
| `temperature` | number | 否 | `1.0` | 采样温度 (0-2)，越高越随机 |
| `max_tokens` | integer | 否 | 模型默认 | 最大输出 Token 数 |
| `top_p` | number | 否 | `1.0` | 核采样参数 (0-1) |
| `frequency_penalty` | number | 否 | `0` | 频率惩罚 (-2.0 到 2.0) |
| `presence_penalty` | number | 否 | `0` | 存在惩罚 (-2.0 到 2.0) |
| `stop` | string/array | 否 | - | 停止生成的序列 |
| `user` | string | 否 | - | 用户标识，用于审计 |

#### 消息格式

```json
{
  "messages": [
    {
      "role": "system",
      "content": "You are a helpful assistant."
    },
    {
      "role": "user",
      "content": "What is the capital of France?"
    },
    {
      "role": "assistant",
      "content": "The capital of France is Paris."
    },
    {
      "role": "user",
      "content": "What about Germany?"
    }
  ]
}
```

**消息角色说明**：

| Role | 用途 | 最佳实践 |
|------|------|----------|
| `system` | 设定 AI 的行为和角色 | 放在消息列表开头，保持简洁明确 |
| `user` | 用户的输入 | 每轮对话的问题或指令 |
| `assistant` | AI 的历史回复 | 多轮对话时包含之前的回复 |

#### 请求示例

**场景 1：简单问答**

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-finance_xxx" \
  -d '{
    "model": "customer-service",
    "messages": [
      {"role": "user", "content": "What is your refund policy?"}
    ]
  }'
```

**场景 2：多轮对话**

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-finance_xxx" \
  -d '{
    "model": "customer-service",
    "messages": [
      {"role": "system", "content": "You are a helpful customer service agent."},
      {"role": "user", "content": "I want to return my order."},
      {"role": "assistant", "content": "I can help with that. What is your order number?"},
      {"role": "user", "content": "Order #12345"}
    ]
  }'
```

**场景 3：流式响应（聊天机器人 UI）**

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-finance_xxx" \
  -N \
  -d '{
    "model": "customer-service",
    "messages": [{"role": "user", "content": "Tell me a story."}],
    "stream": true
  }'
```

**场景 4：使用特定版本的 Route**

```bash
# 使用开发版本测试
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-finance_xxx" \
  -d '{
    "model": "customer-service:dev",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'

# 使用灰度版本验证
curl ... -d '{"model": "customer-service:canary", ...}'
```

#### 响应格式

**非流式响应**：

```json
{
  "id": "chatcmpl-abc123",
  "object": "chat.completion",
  "created": 1705312345,
  "model": "gpt-4o",
  "choices": [
    {
      "index": 0,
      "message": {
        "role": "assistant",
        "content": "The capital of Germany is Berlin."
      },
      "finish_reason": "stop"
    }
  ],
  "usage": {
    "prompt_tokens": 25,
    "completion_tokens": 8,
    "total_tokens": 33
  }
}
```

**流式响应** (SSE)：

```
data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{"content":"The"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{"content":" capital"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}

data: [DONE]
```

**finish_reason 说明**：

| 值 | 含义 | 处理建议 |
|-----|------|----------|
| `stop` | 正常结束 | 响应完整，可直接使用 |
| `length` | 达到 max_tokens | 考虑增大 max_tokens 或分段请求 |
| `content_filter` | 内容被过滤 | 检查请求是否触发安全策略 |

---

### Embeddings

创建文本嵌入向量，用于语义搜索、相似度计算等场景。

```
POST /v1/embeddings
```

#### 何时使用

| 场景 | 说明 |
|------|------|
| 语义搜索 | 将文档和查询转换为向量，计算相似度 |
| 文本分类 | 使用向量作为分类器的输入特征 |
| 聚类分析 | 对文本进行语义聚类 |
| 推荐系统 | 计算内容相似度进行推荐 |

#### 请求参数

| 参数 | 类型 | 必需 | 描述 |
|------|------|------|------|
| `model` | string | 是 | Route 名称（需配置为 Embedding 类型） |
| `input` | string/array | 是 | 输入文本，可以是单个字符串或字符串数组 |
| `encoding_format` | string | 否 | 返回格式：`float`（默认）或 `base64` |

#### 请求示例

**单个文本**：

```bash
curl -X POST http://gateway:8080/v1/embeddings \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-xxx" \
  -d '{
    "model": "embedding-route",
    "input": "What is machine learning?"
  }'
```

**批量文本**：

```bash
curl -X POST http://gateway:8080/v1/embeddings \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-xxx" \
  -d '{
    "model": "embedding-route",
    "input": [
      "What is machine learning?",
      "How does deep learning work?",
      "Explain neural networks."
    ]
  }'
```

#### 响应格式

```json
{
  "object": "list",
  "data": [
    {
      "object": "embedding",
      "index": 0,
      "embedding": [0.0023, -0.0134, 0.0256, ...]
    }
  ],
  "model": "text-embedding-3-small",
  "usage": {
    "prompt_tokens": 5,
    "total_tokens": 5
  }
}
```

---

### Models

列出当前 API Key 可访问的所有 Route。

```
GET /v1/models
```

#### 用途

- 验证 API Key 权限
- 获取可用 Route 列表
- 检查 Route 版本/标签

#### 响应格式

```json
{
  "object": "list",
  "data": [
    {
      "id": "customer-service",
      "object": "model",
      "created": 1705312345,
      "owned_by": "organization"
    },
    {
      "id": "customer-service:dev",
      "object": "model",
      "created": 1705312345,
      "owned_by": "organization"
    },
    {
      "id": "embedding-route",
      "object": "model",
      "created": 1705312345,
      "owned_by": "organization"
    }
  ]
}
```

> **注意**：返回的是 Route 列表，不是底层 LLM 模型。`id` 字段即为你在请求中应该使用的 `model` 值。

---

## 响应 Header

每个响应都包含有用的元数据 Header：

| Header | 描述 | 示例值 |
|--------|------|--------|
| `X-Request-Id` | 请求唯一 ID，用于问题排查 | `req_abc123xyz` |
| `X-Provider-Used` | 实际使用的 Provider | `openai`、`anthropic` |
| `X-Model-Used` | 实际使用的底层模型 | `gpt-4o`、`claude-3-5-sonnet` |
| `X-Cost-Cents` | 请求成本（美分） | `2.5` |
| `X-Rate-Limit-Remaining` | 当前周期剩余配额 | `95` (RPM) |
| `Retry-After` | 限流时的重试等待秒数 | `30` |

**使用场景**：

```python
response = client.chat.completions.create(...)

# 获取请求成本
cost = response.headers.get("X-Cost-Cents")
print(f"This request cost ${float(cost)/100:.4f}")

# 检查实际使用的 Provider（可能因降级而不同于配置）
provider = response.headers.get("X-Provider-Used")
if provider != "openai":
    print(f"Fallback to {provider}")
```

---

## 请求签名（可选）

对于高安全要求的场景，可启用请求签名验证。

### Header 格式

```
X-Signature: hmac-sha256={signature}
X-Timestamp: 1705312345
X-Nonce: abc123def456
```

### 签名算法

```python
import hmac
import hashlib
import time
import uuid

def sign_request(api_key: str, secret: str, method: str, path: str, body: str) -> dict:
    timestamp = str(int(time.time()))
    nonce = str(uuid.uuid4())

    # 构造签名字符串
    message = f"{method}\n{path}\n{timestamp}\n{nonce}\n{body}"

    # HMAC-SHA256 签名
    signature = hmac.new(
        secret.encode(),
        message.encode(),
        hashlib.sha256
    ).hexdigest()

    return {
        "X-Signature": f"hmac-sha256={signature}",
        "X-Timestamp": timestamp,
        "X-Nonce": nonce,
    }
```

### 防重放保护

- `X-Timestamp`：请求时间戳，与服务器时间相差不超过 60 秒
- `X-Nonce`：随机字符串，每个请求唯一，5 分钟内不可重复

---

## 错误处理

### 错误响应格式

```json
{
  "error": {
    "code": "rate_limited",
    "message": "Rate limit exceeded. Try again in 30 seconds.",
    "type": "rate_limit_error",
    "details": {
      "retry_after": 30,
      "limit": "rpm",
      "current": 100,
      "max": 100
    }
  }
}
```

### 错误码参考

| HTTP 状态码 | 错误码 | 含义 | 处理建议 |
|-------------|--------|------|----------|
| 400 | `invalid_request` | 请求格式错误 | 检查 JSON 格式和必填字段 |
| 401 | `unauthorized` | API Key 无效 | 检查 Key 格式和有效性 |
| 401 | `key_expired` | API Key 已过期 | 续期或创建新 Key |
| 402 | `insufficient_credit` | 信用额度不足 | 充值或联系管理员 |
| 403 | `forbidden` | 无权访问该 Route | 检查 Key 权限配置 |
| 404 | `route_not_found` | Route 不存在 | 确认 Route 名称正确（不是模型名） |
| 429 | `rate_limited` | 超出配额限制 | 等待 `Retry-After` 秒后重试 |
| 500 | `internal_error` | 服务器内部错误 | 使用 `X-Request-Id` 联系支持 |
| 502 | `provider_error` | Provider 返回错误 | 检查请求内容，可能触发 Provider 限制 |
| 503 | `service_unavailable` | 服务不可用 | 稍后重试 |

### 重试策略

```python
import time
from openai import OpenAI, RateLimitError, APIError

client = OpenAI(base_url="http://gateway:8080/v1", api_key="sk-air-xxx")

def chat_with_retry(messages, max_retries=3):
    for attempt in range(max_retries):
        try:
            return client.chat.completions.create(
                model="my-route",
                messages=messages
            )
        except RateLimitError as e:
            # 获取重试等待时间
            retry_after = int(e.response.headers.get("Retry-After", 30))
            print(f"Rate limited, waiting {retry_after}s...")
            time.sleep(retry_after)
        except APIError as e:
            if e.status_code >= 500:
                # 服务端错误，指数退避重试
                wait_time = 2 ** attempt
                print(f"Server error, waiting {wait_time}s...")
                time.sleep(wait_time)
            else:
                raise  # 客户端错误，直接抛出

    raise Exception("Max retries exceeded")
```

---

## SDK 最佳实践

### Python

```python
from openai import OpenAI, AsyncOpenAI
import asyncio

# 同步客户端
client = OpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-xxx",
    timeout=60.0,  # 设置合理的超时时间
    max_retries=2, # SDK 内置重试
)

# 同步调用
def sync_chat(message: str) -> str:
    response = client.chat.completions.create(
        model="my-route",  # Route 名称，不是模型名
        messages=[{"role": "user", "content": message}],
    )
    return response.choices[0].message.content

# 流式调用（适合 UI 场景）
def stream_chat(message: str):
    stream = client.chat.completions.create(
        model="my-route",
        messages=[{"role": "user", "content": message}],
        stream=True,
    )
    for chunk in stream:
        if content := chunk.choices[0].delta.content:
            yield content

# 异步客户端（高并发场景）
async_client = AsyncOpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-xxx",
)

async def async_chat(message: str) -> str:
    response = await async_client.chat.completions.create(
        model="my-route",
        messages=[{"role": "user", "content": message}],
    )
    return response.choices[0].message.content

# 批量并发请求
async def batch_chat(messages: list[str]) -> list[str]:
    tasks = [async_chat(msg) for msg in messages]
    return await asyncio.gather(*tasks)
```

### JavaScript/TypeScript

```typescript
import OpenAI from 'openai';

const client = new OpenAI({
  baseURL: 'http://gateway:8080/v1',
  apiKey: 'sk-air-xxx',
  timeout: 60000,  // 60 秒超时
  maxRetries: 2,
});

// 普通调用
async function chat(message: string): Promise<string> {
  const response = await client.chat.completions.create({
    model: 'my-route',  // Route 名称
    messages: [{ role: 'user', content: message }],
  });
  return response.choices[0].message.content ?? '';
}

// 流式调用
async function* streamChat(message: string): AsyncGenerator<string> {
  const stream = await client.chat.completions.create({
    model: 'my-route',
    messages: [{ role: 'user', content: message }],
    stream: true,
  });

  for await (const chunk of stream) {
    const content = chunk.choices[0]?.delta?.content;
    if (content) {
      yield content;
    }
  }
}

// 在 React 中使用流式响应
async function ChatComponent() {
  const [response, setResponse] = useState('');

  const handleSubmit = async (message: string) => {
    setResponse('');
    for await (const chunk of streamChat(message)) {
      setResponse(prev => prev + chunk);
    }
  };
}
```

### 常见错误与解决

| 错误 | 原因 | 解决方案 |
|------|------|----------|
| `404 route_not_found` | 使用了模型名而非 Route 名 | `model="gpt-4o"` → `model="my-route"` |
| `401 unauthorized` | Key 格式错误 | 确保使用 `sk-air-` 前缀的 Key |
| 流式响应中断 | 客户端超时 | 增加 `timeout` 配置 |
| 响应内容被截断 | 达到 max_tokens | 增大 `max_tokens` 或分段请求 |

---

## 健康检查端点

### 基础健康检查

```
GET /health
```

响应：
```json
{"status": "ok"}
```

用途：负载均衡器健康探测

### 就绪检查

```
GET /health/ready
```

响应：
```json
{
  "status": "ok",
  "checks": {
    "database": "ok",
    "redis": "ok"
  }
}
```

用途：Kubernetes readinessProbe，确保依赖服务就绪

### 存活检查

```
GET /health/live
```

响应：
```json
{"status": "ok"}
```

用途：Kubernetes livenessProbe，检测进程是否存活

---

## 下一步

- [Route 配置](../concepts/route-config.md) - 理解 Route 和 RouteConfig
- [配额限流](../features/billing/quota.md) - 配置限流策略

> **管理操作**：Route、API Key 等资源的创建和管理请通过 Web Console 进行。
