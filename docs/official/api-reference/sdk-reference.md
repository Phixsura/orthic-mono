# SDK 参考

Orthic Gateway 兼容 OpenAI API，因此可以直接使用各语言的 OpenAI SDK。本文档提供完整的 SDK 使用指南。

---

## 支持的 SDK

| 语言 | SDK | 版本要求 | 安装命令 |
|------|-----|----------|----------|
| Python | openai | ≥1.0.0 | `pip install openai` |
| JavaScript/TypeScript | openai | ≥4.0.0 | `npm install openai` |
| Go | go-openai | ≥1.17.0 | `go get github.com/sashabaranov/go-openai` |
| Rust | async-openai | ≥0.18.0 | `cargo add async-openai` |
| Java | openai-java | ≥0.12.0 | Maven/Gradle |
| .NET | OpenAI | ≥1.0.0 | `dotnet add package OpenAI` |

---

## Python

### 安装

```bash
pip install openai
```

### 基础配置

```python
from openai import OpenAI

client = OpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-your-api-key",
    timeout=60.0,      # 请求超时（秒）
    max_retries=2,     # 自动重试次数
)
```

### 同步调用

```python
response = client.chat.completions.create(
    model="my-route",  # Route 名称
    messages=[
        {"role": "system", "content": "You are a helpful assistant."},
        {"role": "user", "content": "Hello!"}
    ],
    max_tokens=100,
    temperature=0.7,
)

print(response.choices[0].message.content)
```

### 流式调用

```python
stream = client.chat.completions.create(
    model="my-route",
    messages=[{"role": "user", "content": "Tell me a story"}],
    stream=True,
)

for chunk in stream:
    content = chunk.choices[0].delta.content
    if content:
        print(content, end="", flush=True)
```

### 异步调用

```python
from openai import AsyncOpenAI
import asyncio

async_client = AsyncOpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-your-api-key",
)

async def chat(message: str) -> str:
    response = await async_client.chat.completions.create(
        model="my-route",
        messages=[{"role": "user", "content": message}],
    )
    return response.choices[0].message.content

# 批量并发请求
async def batch_chat(messages: list[str]) -> list[str]:
    tasks = [chat(msg) for msg in messages]
    return await asyncio.gather(*tasks)

# 运行
results = asyncio.run(batch_chat(["Hello", "Hi", "Hey"]))
```

### Embeddings

```python
response = client.embeddings.create(
    model="embedding-route",
    input=["What is machine learning?", "How does AI work?"],
)

for embedding in response.data:
    print(f"Index {embedding.index}: {len(embedding.embedding)} dimensions")
```

### 错误处理

```python
from openai import (
    OpenAI,
    APIError,
    RateLimitError,
    AuthenticationError,
    BadRequestError,
)
import time

def chat_with_retry(messages, max_retries=3):
    for attempt in range(max_retries):
        try:
            return client.chat.completions.create(
                model="my-route",
                messages=messages,
            )
        except AuthenticationError:
            # API Key 无效，不重试
            raise
        except BadRequestError as e:
            # 请求格式错误，不重试
            raise
        except RateLimitError as e:
            # 限流，等待后重试
            retry_after = int(e.response.headers.get("Retry-After", 30))
            if attempt < max_retries - 1:
                time.sleep(retry_after)
            else:
                raise
        except APIError as e:
            # 服务器错误，指数退避重试
            if e.status_code >= 500 and attempt < max_retries - 1:
                time.sleep(2 ** attempt)
            else:
                raise
```

### 获取响应元数据

```python
response = client.chat.completions.create(
    model="my-route",
    messages=[{"role": "user", "content": "Hello"}],
)

# 访问响应头
print(f"Request ID: {response._response.headers.get('X-Request-Id')}")
print(f"Cost: ${float(response._response.headers.get('X-Cost-Cents', 0))/100:.4f}")
print(f"Provider: {response._response.headers.get('X-Provider-Used')}")
```

---

## JavaScript / TypeScript

### 安装

```bash
npm install openai
# 或
yarn add openai
# 或
pnpm add openai
```

### 基础配置

```typescript
import OpenAI from 'openai';

const client = new OpenAI({
  baseURL: 'http://gateway:8080/v1',
  apiKey: 'sk-air-your-api-key',
  timeout: 60000,    // 毫秒
  maxRetries: 2,
});
```

### 同步调用

```typescript
const response = await client.chat.completions.create({
  model: 'my-route',
  messages: [
    { role: 'system', content: 'You are a helpful assistant.' },
    { role: 'user', content: 'Hello!' },
  ],
  max_tokens: 100,
  temperature: 0.7,
});

console.log(response.choices[0].message.content);
```

### 流式调用

```typescript
const stream = await client.chat.completions.create({
  model: 'my-route',
  messages: [{ role: 'user', content: 'Tell me a story' }],
  stream: true,
});

for await (const chunk of stream) {
  const content = chunk.choices[0]?.delta?.content;
  if (content) {
    process.stdout.write(content);
  }
}
```

### React 集成

```tsx
import { useState } from 'react';
import OpenAI from 'openai';

const client = new OpenAI({
  baseURL: 'http://gateway:8080/v1',
  apiKey: 'sk-air-your-api-key',
  dangerouslyAllowBrowser: true, // 仅开发环境
});

function ChatComponent() {
  const [response, setResponse] = useState('');
  const [loading, setLoading] = useState(false);

  const handleSubmit = async (message: string) => {
    setLoading(true);
    setResponse('');

    const stream = await client.chat.completions.create({
      model: 'my-route',
      messages: [{ role: 'user', content: message }],
      stream: true,
    });

    for await (const chunk of stream) {
      const content = chunk.choices[0]?.delta?.content;
      if (content) {
        setResponse(prev => prev + content);
      }
    }

    setLoading(false);
  };

  return (
    <div>
      <button onClick={() => handleSubmit('Hello!')}>
        {loading ? 'Loading...' : 'Send'}
      </button>
      <p>{response}</p>
    </div>
  );
}
```

### Next.js API Route

```typescript
// app/api/chat/route.ts
import OpenAI from 'openai';
import { NextRequest } from 'next/server';

const client = new OpenAI({
  baseURL: process.env.ORTHIC_BASE_URL,
  apiKey: process.env.ORTHIC_API_KEY,
});

export async function POST(request: NextRequest) {
  const { message } = await request.json();

  const response = await client.chat.completions.create({
    model: 'my-route',
    messages: [{ role: 'user', content: message }],
  });

  return Response.json({
    content: response.choices[0].message.content,
  });
}
```

### 错误处理

```typescript
import OpenAI, {
  APIError,
  RateLimitError,
  AuthenticationError,
  BadRequestError,
} from 'openai';

async function chatWithRetry(
  messages: OpenAI.ChatCompletionMessageParam[],
  maxRetries = 3
): Promise<OpenAI.ChatCompletion> {
  for (let attempt = 0; attempt < maxRetries; attempt++) {
    try {
      return await client.chat.completions.create({
        model: 'my-route',
        messages,
      });
    } catch (error) {
      if (error instanceof AuthenticationError) {
        throw error; // 不重试
      }
      if (error instanceof BadRequestError) {
        throw error; // 不重试
      }
      if (error instanceof RateLimitError) {
        const retryAfter = parseInt(
          error.headers?.get('Retry-After') ?? '30',
          10
        );
        if (attempt < maxRetries - 1) {
          await sleep(retryAfter * 1000);
          continue;
        }
      }
      if (error instanceof APIError && error.status >= 500) {
        if (attempt < maxRetries - 1) {
          await sleep(Math.pow(2, attempt) * 1000);
          continue;
        }
      }
      throw error;
    }
  }
  throw new Error('Max retries exceeded');
}

const sleep = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));
```

---

## Go

### 安装

```bash
go get github.com/sashabaranov/go-openai
```

### 基础配置

```go
package main

import (
    "context"
    openai "github.com/sashabaranov/go-openai"
)

func main() {
    config := openai.DefaultConfig("sk-air-your-api-key")
    config.BaseURL = "http://gateway:8080/v1"

    client := openai.NewClientWithConfig(config)
}
```

### 同步调用

```go
resp, err := client.CreateChatCompletion(
    context.Background(),
    openai.ChatCompletionRequest{
        Model: "my-route",
        Messages: []openai.ChatCompletionMessage{
            {Role: openai.ChatMessageRoleSystem, Content: "You are a helpful assistant."},
            {Role: openai.ChatMessageRoleUser, Content: "Hello!"},
        },
        MaxTokens:   100,
        Temperature: 0.7,
    },
)
if err != nil {
    log.Fatal(err)
}

fmt.Println(resp.Choices[0].Message.Content)
```

### 流式调用

```go
stream, err := client.CreateChatCompletionStream(
    context.Background(),
    openai.ChatCompletionRequest{
        Model: "my-route",
        Messages: []openai.ChatCompletionMessage{
            {Role: openai.ChatMessageRoleUser, Content: "Tell me a story"},
        },
        Stream: true,
    },
)
if err != nil {
    log.Fatal(err)
}
defer stream.Close()

for {
    response, err := stream.Recv()
    if errors.Is(err, io.EOF) {
        break
    }
    if err != nil {
        log.Fatal(err)
    }
    fmt.Print(response.Choices[0].Delta.Content)
}
```

### 带超时的请求

```go
ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
defer cancel()

resp, err := client.CreateChatCompletion(ctx, openai.ChatCompletionRequest{
    Model: "my-route",
    Messages: []openai.ChatCompletionMessage{
        {Role: openai.ChatMessageRoleUser, Content: "Hello!"},
    },
})
```

---

## Rust

### 安装

```toml
# Cargo.toml
[dependencies]
async-openai = "0.18"
tokio = { version = "1", features = ["full"] }
```

### 基础配置

```rust
use async_openai::{
    config::OpenAIConfig,
    Client,
};

#[tokio::main]
async fn main() {
    let config = OpenAIConfig::new()
        .with_api_base("http://gateway:8080/v1")
        .with_api_key("sk-air-your-api-key");

    let client = Client::with_config(config);
}
```

### 同步调用

```rust
use async_openai::types::{
    CreateChatCompletionRequestArgs,
    ChatCompletionRequestUserMessageArgs,
};

let request = CreateChatCompletionRequestArgs::default()
    .model("my-route")
    .messages([
        ChatCompletionRequestUserMessageArgs::default()
            .content("Hello!")
            .build()?
            .into(),
    ])
    .max_tokens(100u16)
    .build()?;

let response = client.chat().create(request).await?;
println!("{}", response.choices[0].message.content.as_ref().unwrap());
```

### 流式调用

```rust
use futures::StreamExt;

let request = CreateChatCompletionRequestArgs::default()
    .model("my-route")
    .messages([
        ChatCompletionRequestUserMessageArgs::default()
            .content("Tell me a story")
            .build()?
            .into(),
    ])
    .build()?;

let mut stream = client.chat().create_stream(request).await?;

while let Some(result) = stream.next().await {
    match result {
        Ok(response) => {
            for choice in response.choices {
                if let Some(content) = choice.delta.content {
                    print!("{}", content);
                }
            }
        }
        Err(e) => eprintln!("Error: {}", e),
    }
}
```

---

## Java

### 安装

**Maven**:
```xml
<dependency>
    <groupId>com.theokanning.openai-gpt3-java</groupId>
    <artifactId>service</artifactId>
    <version>0.18.2</version>
</dependency>
```

**Gradle**:
```groovy
implementation 'com.theokanning.openai-gpt3-java:service:0.18.2'
```

### 基础配置

```java
import com.theokanning.openai.service.OpenAiService;
import java.time.Duration;

OpenAiService service = new OpenAiService(
    "sk-air-your-api-key",
    Duration.ofSeconds(60)
);
```

### 调用示例

```java
import com.theokanning.openai.completion.chat.*;
import java.util.List;

ChatCompletionRequest request = ChatCompletionRequest.builder()
    .model("my-route")
    .messages(List.of(
        new ChatMessage(ChatMessageRole.SYSTEM.value(), "You are a helpful assistant."),
        new ChatMessage(ChatMessageRole.USER.value(), "Hello!")
    ))
    .maxTokens(100)
    .temperature(0.7)
    .build();

ChatCompletionResult result = service.createChatCompletion(request);
System.out.println(result.getChoices().get(0).getMessage().getContent());
```

---

## .NET / C#

### 安装

```bash
dotnet add package OpenAI
```

### 基础配置

```csharp
using OpenAI;
using OpenAI.Chat;

var client = new ChatClient(
    model: "my-route",
    apiKey: "sk-air-your-api-key",
    options: new OpenAIClientOptions
    {
        Endpoint = new Uri("http://gateway:8080/v1")
    }
);
```

### 调用示例

```csharp
var messages = new List<ChatMessage>
{
    new SystemChatMessage("You are a helpful assistant."),
    new UserChatMessage("Hello!")
};

ChatCompletion completion = await client.CompleteChatAsync(messages);
Console.WriteLine(completion.Content[0].Text);
```

---

## cURL

### 基础请求

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-your-api-key" \
  -d '{
    "model": "my-route",
    "messages": [
      {"role": "system", "content": "You are a helpful assistant."},
      {"role": "user", "content": "Hello!"}
    ],
    "max_tokens": 100
  }'
```

### 流式请求

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-your-api-key" \
  -N \
  -d '{
    "model": "my-route",
    "messages": [{"role": "user", "content": "Tell me a story"}],
    "stream": true
  }'
```

### Embeddings

```bash
curl -X POST http://gateway:8080/v1/embeddings \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-your-api-key" \
  -d '{
    "model": "embedding-route",
    "input": ["Hello world", "How are you?"]
  }'
```

---

## 环境变量配置

推荐使用环境变量管理敏感信息：

```bash
# .env
ORTHIC_BASE_URL=http://gateway:8080/v1
ORTHIC_API_KEY=sk-air-your-api-key
```

```python
# Python
import os
from openai import OpenAI

client = OpenAI(
    base_url=os.environ["ORTHIC_BASE_URL"],
    api_key=os.environ["ORTHIC_API_KEY"],
)
```

```typescript
// TypeScript
const client = new OpenAI({
  baseURL: process.env.ORTHIC_BASE_URL,
  apiKey: process.env.ORTHIC_API_KEY,
});
```

---

## 下一步

- [Gateway API](./gateway-api.md) - 完整 API 参考
- [错误码](./error-codes.md) - 错误处理
- [集成示例](../guides/integration-examples.md) - 框架集成
