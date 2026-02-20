# API Playground

在此页面直接测试 Orthic Gateway API。

---

## 在线测试

<div class="api-playground-container">

### 配置

在开始测试前，请配置您的 Gateway 地址和 API Key：

```
Gateway URL:  [                                    ]
API Key:      [                                    ]
Route:        [                                    ]
```

> **安全提示**：API Key 仅在浏览器本地使用，不会发送到除您的 Gateway 之外的任何服务器。

</div>

---

## 快速测试

### 使用 cURL

最简单的测试方式是使用 cURL：

```bash
# 替换为您的实际配置
export ORTHIC_URL="http://your-gateway:8080/v1"
export ORTHIC_KEY="sk-air-your-api-key"
export ROUTE="your-route-name"

# 发送测试请求
curl -X POST "${ORTHIC_URL}/chat/completions" \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ${ORTHIC_KEY}" \
  -d '{
    "model": "'"${ROUTE}"'",
    "messages": [{"role": "user", "content": "Hello!"}],
    "max_tokens": 50
  }'
```

### 使用 HTTPie

```bash
http POST "${ORTHIC_URL}/chat/completions" \
  Authorization:"Bearer ${ORTHIC_KEY}" \
  model="${ROUTE}" \
  messages:='[{"role": "user", "content": "Hello!"}]' \
  max_tokens:=50
```

---

## 交互式示例

### Chat Completions

<details>
<summary>点击展开请求示例</summary>

**请求**：

```json
{
  "model": "my-route",
  "messages": [
    {
      "role": "system",
      "content": "You are a helpful assistant."
    },
    {
      "role": "user",
      "content": "What is the capital of France?"
    }
  ],
  "max_tokens": 100,
  "temperature": 0.7
}
```

**响应**：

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
        "content": "The capital of France is Paris."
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

</details>

### 流式响应

<details>
<summary>点击展开流式请求示例</summary>

**请求**：

```json
{
  "model": "my-route",
  "messages": [
    {
      "role": "user",
      "content": "Tell me a short joke."
    }
  ],
  "stream": true
}
```

**响应** (SSE)：

```
data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{"content":"Why"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{"content":" don't"},"finish_reason":null}]}

...

data: {"id":"chatcmpl-abc123","object":"chat.completion.chunk","created":1705312345,"model":"gpt-4o","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}

data: [DONE]
```

</details>

### Embeddings

<details>
<summary>点击展开 Embeddings 示例</summary>

**请求**：

```json
{
  "model": "embedding-route",
  "input": [
    "What is machine learning?",
    "How does AI work?"
  ]
}
```

**响应**：

```json
{
  "object": "list",
  "data": [
    {
      "object": "embedding",
      "index": 0,
      "embedding": [0.0023, -0.0134, 0.0256, ...]
    },
    {
      "object": "embedding",
      "index": 1,
      "embedding": [0.0015, -0.0089, 0.0178, ...]
    }
  ],
  "model": "text-embedding-3-small",
  "usage": {
    "prompt_tokens": 12,
    "total_tokens": 12
  }
}
```

</details>

---

## Postman 集合

导入 Postman 集合快速开始测试：

[![Run in Postman](https://run.pstmn.io/button.svg)](https://app.getpostman.com/run-collection/your-collection-id)

### 手动导入

1. 下载 [Orthic API Collection](./postman/orthic-api.postman_collection.json)
2. 在 Postman 中点击 **Import**
3. 选择下载的文件
4. 配置环境变量：
   - `baseUrl`: `http://your-gateway:8080/v1`
   - `apiKey`: `sk-air-your-key`

---

## OpenAPI 规范

完整的 OpenAPI 3.0 规范文件：

- [openapi.yaml](https://github.com/your-org/orthic/blob/main/openapi/gateway.yaml)
- [openapi.json](https://github.com/your-org/orthic/blob/main/openapi/gateway.json)

可用于：
- 生成客户端 SDK
- 导入 API 测试工具
- 生成文档

---

## 本地 Playground 工具

### 使用 Bruno

[Bruno](https://www.usebruno.com/) 是一个开源的 API 客户端：

1. 安装 Bruno
2. 导入 OpenAPI 规范
3. 开始测试

### 使用 Insomnia

1. 下载 [Insomnia](https://insomnia.rest/)
2. 创建新请求
3. 配置：
   - Method: POST
   - URL: `http://gateway:8080/v1/chat/completions`
   - Headers: `Authorization: Bearer sk-air-xxx`
   - Body: JSON 请求体

### 使用 VS Code REST Client

安装 [REST Client](https://marketplace.visualstudio.com/items?itemName=humao.rest-client) 扩展：

创建 `test.http` 文件：

```http
### Chat Completion
POST http://gateway:8080/v1/chat/completions
Content-Type: application/json
Authorization: Bearer sk-air-your-key

{
  "model": "my-route",
  "messages": [
    {"role": "user", "content": "Hello!"}
  ]
}

### List Models
GET http://gateway:8080/v1/models
Authorization: Bearer sk-air-your-key

### Embeddings
POST http://gateway:8080/v1/embeddings
Content-Type: application/json
Authorization: Bearer sk-air-your-key

{
  "model": "embedding-route",
  "input": "Hello world"
}
```

点击 "Send Request" 执行。

---

## 常见测试场景

### 测试认证

```bash
# 测试有效 Key
curl -I http://gateway:8080/v1/models \
  -H "Authorization: Bearer sk-air-valid-key"
# 期望: 200 OK

# 测试无效 Key
curl -I http://gateway:8080/v1/models \
  -H "Authorization: Bearer invalid-key"
# 期望: 401 Unauthorized
```

### 测试限流

```bash
# 快速发送多个请求触发限流
for i in {1..100}; do
  curl -s -o /dev/null -w "%{http_code}\n" \
    -X POST http://gateway:8080/v1/chat/completions \
    -H "Content-Type: application/json" \
    -H "Authorization: Bearer sk-air-xxx" \
    -d '{"model":"my-route","messages":[{"role":"user","content":"test"}]}'
done
# 期望: 前面 200，后面 429
```

### 测试流式响应

```bash
curl -N -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-xxx" \
  -d '{
    "model": "my-route",
    "messages": [{"role": "user", "content": "Count from 1 to 5"}],
    "stream": true
  }'
# 期望: 逐行输出 SSE 事件
```

---

## 响应检查

### 验证响应格式

```python
import json

response = {...}  # API 响应

# 检查必需字段
assert "id" in response
assert "choices" in response
assert len(response["choices"]) > 0
assert "message" in response["choices"][0]
assert "content" in response["choices"][0]["message"]

# 检查 usage
assert "usage" in response
assert "prompt_tokens" in response["usage"]
assert "completion_tokens" in response["usage"]
```

### 检查响应头

```bash
curl -i -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-xxx" \
  -d '{...}'

# 关注这些 Header:
# X-Request-Id: 请求唯一标识
# X-Provider-Used: 实际使用的 Provider
# X-Model-Used: 实际使用的模型
# X-Cost-Cents: 请求成本
# X-RateLimit-Remaining: 剩余配额
```

---

## 下一步

- [Gateway API](./gateway-api.md) - 完整 API 参考
- [SDK 参考](./sdk-reference.md) - 各语言 SDK 使用
- [错误码](./error-codes.md) - 错误处理
