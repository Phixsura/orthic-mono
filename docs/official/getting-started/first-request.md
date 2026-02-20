# 第一个请求

本指南详细介绍如何通过 Orthic Gateway 发送你的第一个 LLM 请求。

## API 兼容性

Orthic Gateway 完全兼容 OpenAI API 格式，你可以使用：
- 直接 HTTP 请求
- OpenAI 官方 SDK
- 任何 OpenAI 兼容的客户端库

## 理解 Route

在 Orthic 中，**必须通过 Route 访问 LLM**，不支持直接指定底层模型。`model` 参数填写的是 Route 名称：

```python
# ✅ 正确：使用 Route 名称
response = client.chat.completions.create(
    model="finance-bot",  # Route 名称
    messages=[{"role": "user", "content": "..."}]
)

# ❌ 错误：直接使用模型名（不支持）
response = client.chat.completions.create(
    model="gpt-4o",  # 会返回 404 route_not_found
    messages=[{"role": "user", "content": "..."}]
)
```

Route 是一个配置容器，包含：
- 目标 Provider 和模型（在 Console 中配置）
- 配额限制
- 安全策略
- 日志设置

这种设计确保所有请求都经过统一的策略管控。

## 使用 curl

### Chat Completions

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-air-xxx" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "my-route",
    "messages": [
      {"role": "system", "content": "You are a helpful assistant."},
      {"role": "user", "content": "What is the capital of France?"}
    ],
    "temperature": 0.7,
    "max_tokens": 100
  }'
```

### 流式响应

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-air-xxx" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "my-route",
    "messages": [{"role": "user", "content": "Write a haiku about coding."}],
    "stream": true
  }'
```

## 使用 Python

### OpenAI SDK

```python
from openai import OpenAI

client = OpenAI(
    api_key="sk-air-xxx",
    base_url="http://localhost:8080/v1"
)

# 非流式
response = client.chat.completions.create(
    model="my-route",  # Route 名称
    messages=[
        {"role": "system", "content": "You are a helpful assistant."},
        {"role": "user", "content": "Hello!"}
    ]
)
print(response.choices[0].message.content)

# 流式
stream = client.chat.completions.create(
    model="my-route",  # Route 名称
    messages=[{"role": "user", "content": "Count to 10."}],
    stream=True
)
for chunk in stream:
    if chunk.choices[0].delta.content:
        print(chunk.choices[0].delta.content, end="")
```

### 异步调用

```python
import asyncio
from openai import AsyncOpenAI

async def main():
    client = AsyncOpenAI(
        api_key="sk-air-xxx",
        base_url="http://localhost:8080/v1"
    )

    response = await client.chat.completions.create(
        model="my-route",  # Route 名称
        messages=[{"role": "user", "content": "Hello!"}]
    )
    print(response.choices[0].message.content)

asyncio.run(main())
```

## 使用 JavaScript/TypeScript

```typescript
import OpenAI from 'openai';

const client = new OpenAI({
  apiKey: 'sk-air-xxx',
  baseURL: 'http://localhost:8080/v1',
});

async function main() {
  // 非流式
  const response = await client.chat.completions.create({
    model: 'my-route',  // Route 名称
    messages: [{ role: 'user', content: 'Hello!' }],
  });
  console.log(response.choices[0].message.content);

  // 流式
  const stream = await client.chat.completions.create({
    model: 'my-route',  // Route 名称
    messages: [{ role: 'user', content: 'Count to 10.' }],
    stream: true,
  });
  for await (const chunk of stream) {
    process.stdout.write(chunk.choices[0]?.delta?.content || '');
  }
}

main();
```

## 使用指定 Route 版本

Route 支持版本标签，通过 `model` 字段指定 Route 名称和版本：

```bash
# 使用默认版本（latest）
curl ... -d '{"model": "my-route", ...}'

# 使用指定版本
curl ... -d '{"model": "my-route:dev", ...}'
curl ... -d '{"model": "my-route:canary", ...}'
```

## 响应格式

成功响应：

```json
{
  "id": "chatcmpl-xxx",
  "object": "chat.completion",
  "created": 1234567890,
  "model": "gpt-4o",
  "choices": [
    {
      "index": 0,
      "message": {
        "role": "assistant",
        "content": "Paris is the capital of France."
      },
      "finish_reason": "stop"
    }
  ],
  "usage": {
    "prompt_tokens": 20,
    "completion_tokens": 10,
    "total_tokens": 30
  }
}
```

错误响应：

```json
{
  "error": {
    "code": 1010001,
    "message": "Unauthorized: Invalid API key",
    "type": "authentication_error"
  }
}
```

## 常见问题

### 401 Unauthorized

检查 API Key 是否正确：
- 格式应为 `sk-air-xxx`
- 确保 Key 未过期
- 确保 Key 已启用

### 404 Route Not Found

检查 Route 配置：
- `model` 字段是否填写了正确的 Route 名称（不是底层模型名如 gpt-4o）
- Route 是否已启用
- API Key 是否有权访问该 Route

### 429 Rate Limited

请求超出配额限制：
- 检查 RPM/TPM 配置
- 等待限制窗口重置
- 考虑升级配额

## 下一步

- [路由配置](../features/gateway/routing.md) - 配置多 Provider 路由
- [API 参考](../api-reference/gateway-api.md) - 完整 API 文档
- [配额限流](../features/billing/quota.md) - 配置限流策略
