# 集成示例

本指南提供各种语言和框架与 Orthic Gateway 集成的完整示例。

---

## 快速开始

所有示例都使用 OpenAI 兼容 API，只需修改 `base_url` 和 `api_key`。

| 配置项 | 值 |
|--------|-----|
| Base URL | `http://your-gateway:8080/v1` |
| API Key | `sk-air-your-api-key` |
| Model | Route 名称（如 `my-chat-bot`） |

---

## Python

### OpenAI SDK

```python
from openai import OpenAI

client = OpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-your-api-key"
)

# 标准请求
response = client.chat.completions.create(
    model="my-chat-bot",  # Route 名称
    messages=[
        {"role": "system", "content": "You are a helpful assistant."},
        {"role": "user", "content": "Hello!"}
    ],
    max_tokens=100
)

print(response.choices[0].message.content)
```

### 流式响应

```python
stream = client.chat.completions.create(
    model="my-chat-bot",
    messages=[{"role": "user", "content": "Tell me a story"}],
    stream=True
)

for chunk in stream:
    if chunk.choices[0].delta.content:
        print(chunk.choices[0].delta.content, end="", flush=True)
```

### 异步调用

```python
import asyncio
from openai import AsyncOpenAI

async def main():
    client = AsyncOpenAI(
        base_url="http://gateway:8080/v1",
        api_key="sk-air-your-api-key"
    )

    response = await client.chat.completions.create(
        model="my-chat-bot",
        messages=[{"role": "user", "content": "Hello!"}]
    )
    print(response.choices[0].message.content)

asyncio.run(main())
```

### 带重试的请求

```python
import time
from openai import OpenAI, RateLimitError, APIError

def chat_with_retry(client, messages, max_retries=3):
    for attempt in range(max_retries):
        try:
            return client.chat.completions.create(
                model="my-chat-bot",
                messages=messages
            )
        except RateLimitError:
            wait_time = 2 ** attempt
            print(f"Rate limited, waiting {wait_time}s...")
            time.sleep(wait_time)
        except APIError as e:
            if attempt == max_retries - 1:
                raise
            print(f"API error: {e}, retrying...")

    raise Exception("Max retries exceeded")
```

### LangChain 集成

```python
from langchain_openai import ChatOpenAI
from langchain.schema import HumanMessage

llm = ChatOpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-your-api-key",
    model="my-chat-bot"
)

response = llm.invoke([HumanMessage(content="Hello!")])
print(response.content)
```

### LlamaIndex 集成

```python
from llama_index.llms.openai import OpenAI

llm = OpenAI(
    api_base="http://gateway:8080/v1",
    api_key="sk-air-your-api-key",
    model="my-chat-bot"
)

response = llm.complete("Hello!")
print(response.text)
```

---

## JavaScript/TypeScript

### Node.js (OpenAI SDK)

```typescript
import OpenAI from 'openai';

const client = new OpenAI({
  baseURL: 'http://gateway:8080/v1',
  apiKey: 'sk-air-your-api-key',
});

async function main() {
  const response = await client.chat.completions.create({
    model: 'my-chat-bot',
    messages: [{ role: 'user', content: 'Hello!' }],
  });

  console.log(response.choices[0].message.content);
}

main();
```

### 流式响应

```typescript
const stream = await client.chat.completions.create({
  model: 'my-chat-bot',
  messages: [{ role: 'user', content: 'Tell me a story' }],
  stream: true,
});

for await (const chunk of stream) {
  process.stdout.write(chunk.choices[0]?.delta?.content || '');
}
```

### 浏览器端 (Fetch API)

```typescript
async function chat(message: string): Promise<string> {
  const response = await fetch('http://gateway:8080/v1/chat/completions', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'Authorization': 'Bearer sk-air-your-api-key',
    },
    body: JSON.stringify({
      model: 'my-chat-bot',
      messages: [{ role: 'user', content: message }],
    }),
  });

  const data = await response.json();
  return data.choices[0].message.content;
}
```

### Vercel AI SDK

```typescript
import { createOpenAI } from '@ai-sdk/openai';
import { generateText, streamText } from 'ai';

const openai = createOpenAI({
  baseURL: 'http://gateway:8080/v1',
  apiKey: 'sk-air-your-api-key',
});

// 标准请求
const { text } = await generateText({
  model: openai('my-chat-bot'),
  prompt: 'Hello!',
});

// 流式请求
const result = await streamText({
  model: openai('my-chat-bot'),
  prompt: 'Tell me a story',
});

for await (const chunk of result.textStream) {
  console.log(chunk);
}
```

---

## Go

### 使用 go-openai

```go
package main

import (
    "context"
    "fmt"
    openai "github.com/sashabaranov/go-openai"
)

func main() {
    config := openai.DefaultConfig("sk-air-your-api-key")
    config.BaseURL = "http://gateway:8080/v1"

    client := openai.NewClientWithConfig(config)

    resp, err := client.CreateChatCompletion(
        context.Background(),
        openai.ChatCompletionRequest{
            Model: "my-chat-bot",
            Messages: []openai.ChatCompletionMessage{
                {Role: "user", Content: "Hello!"},
            },
        },
    )
    if err != nil {
        panic(err)
    }

    fmt.Println(resp.Choices[0].Message.Content)
}
```

### 流式响应

```go
stream, err := client.CreateChatCompletionStream(
    context.Background(),
    openai.ChatCompletionRequest{
        Model: "my-chat-bot",
        Messages: []openai.ChatCompletionMessage{
            {Role: "user", Content: "Tell me a story"},
        },
        Stream: true,
    },
)
if err != nil {
    panic(err)
}
defer stream.Close()

for {
    response, err := stream.Recv()
    if err == io.EOF {
        break
    }
    if err != nil {
        panic(err)
    }
    fmt.Print(response.Choices[0].Delta.Content)
}
```

---

## Rust

### 使用 async-openai

```rust
use async_openai::{
    config::OpenAIConfig,
    types::{CreateChatCompletionRequestArgs, ChatCompletionRequestUserMessageArgs},
    Client,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = OpenAIConfig::new()
        .with_api_base("http://gateway:8080/v1")
        .with_api_key("sk-air-your-api-key");

    let client = Client::with_config(config);

    let request = CreateChatCompletionRequestArgs::default()
        .model("my-chat-bot")
        .messages([
            ChatCompletionRequestUserMessageArgs::default()
                .content("Hello!")
                .build()?
                .into(),
        ])
        .build()?;

    let response = client.chat().create(request).await?;
    println!("{}", response.choices[0].message.content.as_ref().unwrap());

    Ok(())
}
```

---

## Java

### 使用 openai-java

```java
import com.theokanning.openai.OpenAiApi;
import com.theokanning.openai.completion.chat.*;
import com.theokanning.openai.service.OpenAiService;
import okhttp3.OkHttpClient;
import retrofit2.Retrofit;

import java.time.Duration;
import java.util.List;

public class Main {
    public static void main(String[] args) {
        OkHttpClient client = new OkHttpClient.Builder()
            .connectTimeout(Duration.ofSeconds(60))
            .build();

        Retrofit retrofit = new Retrofit.Builder()
            .baseUrl("http://gateway:8080/v1/")
            .client(client)
            .build();

        OpenAiApi api = retrofit.create(OpenAiApi.class);
        OpenAiService service = new OpenAiService(api, "sk-air-your-api-key");

        ChatCompletionRequest request = ChatCompletionRequest.builder()
            .model("my-chat-bot")
            .messages(List.of(
                new ChatMessage(ChatMessageRole.USER.value(), "Hello!")
            ))
            .build();

        ChatCompletionResult result = service.createChatCompletion(request);
        System.out.println(result.getChoices().get(0).getMessage().getContent());
    }
}
```

---

## cURL

### 基础请求

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-your-api-key" \
  -d '{
    "model": "my-chat-bot",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

### 流式请求

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-your-api-key" \
  -N \
  -d '{
    "model": "my-chat-bot",
    "messages": [{"role": "user", "content": "Tell me a story"}],
    "stream": true
  }'
```

### 带签名的请求

```bash
#!/bin/bash

API_KEY="sk-air-your-api-key"
SECRET="your-signature-secret"
TIMESTAMP=$(date +%s)
BODY='{"model":"my-chat-bot","messages":[{"role":"user","content":"Hello!"}]}'

# 计算签名
SIGNATURE=$(echo -n "${TIMESTAMP}.${BODY}" | openssl dgst -sha256 -hmac "${SECRET}" | cut -d' ' -f2)

curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer ${API_KEY}" \
  -H "X-Timestamp: ${TIMESTAMP}" \
  -H "X-Signature: ${SIGNATURE}" \
  -d "${BODY}"
```

---

## 框架集成

### FastAPI

```python
from fastapi import FastAPI, HTTPException
from pydantic import BaseModel
from openai import OpenAI

app = FastAPI()
client = OpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-your-api-key"
)

class ChatRequest(BaseModel):
    message: str

class ChatResponse(BaseModel):
    reply: str

@app.post("/chat", response_model=ChatResponse)
async def chat(request: ChatRequest):
    try:
        response = client.chat.completions.create(
            model="my-chat-bot",
            messages=[{"role": "user", "content": request.message}]
        )
        return ChatResponse(reply=response.choices[0].message.content)
    except Exception as e:
        raise HTTPException(status_code=500, detail=str(e))
```

### Express.js

```typescript
import express from 'express';
import OpenAI from 'openai';

const app = express();
app.use(express.json());

const client = new OpenAI({
  baseURL: 'http://gateway:8080/v1',
  apiKey: 'sk-air-your-api-key',
});

app.post('/chat', async (req, res) => {
  try {
    const response = await client.chat.completions.create({
      model: 'my-chat-bot',
      messages: [{ role: 'user', content: req.body.message }],
    });
    res.json({ reply: response.choices[0].message.content });
  } catch (error) {
    res.status(500).json({ error: error.message });
  }
});

app.listen(3000);
```

### Spring Boot

```java
@RestController
public class ChatController {

    private final OpenAiService openAiService;

    public ChatController() {
        // 配置连接到 Orthic Gateway
        this.openAiService = new OpenAiService("sk-air-your-api-key",
            "http://gateway:8080/v1");
    }

    @PostMapping("/chat")
    public ResponseEntity<Map<String, String>> chat(@RequestBody Map<String, String> request) {
        ChatCompletionRequest chatRequest = ChatCompletionRequest.builder()
            .model("my-chat-bot")
            .messages(List.of(
                new ChatMessage(ChatMessageRole.USER.value(), request.get("message"))
            ))
            .build();

        ChatCompletionResult result = openAiService.createChatCompletion(chatRequest);
        String reply = result.getChoices().get(0).getMessage().getContent();

        return ResponseEntity.ok(Map.of("reply", reply));
    }
}
```

---

## 错误处理

### Python 错误处理

```python
from openai import OpenAI, APIError, RateLimitError, AuthenticationError

client = OpenAI(
    base_url="http://gateway:8080/v1",
    api_key="sk-air-your-api-key"
)

try:
    response = client.chat.completions.create(
        model="my-chat-bot",
        messages=[{"role": "user", "content": "Hello!"}]
    )
except AuthenticationError:
    print("API Key 无效或已过期")
except RateLimitError as e:
    print(f"请求频率超限: {e}")
    # 可从 header 获取重试时间
except APIError as e:
    print(f"API 错误: {e.code} - {e.message}")
    # 错误码参考故障排查指南
```

### TypeScript 错误处理

```typescript
import OpenAI, { APIError, RateLimitError, AuthenticationError } from 'openai';

try {
  const response = await client.chat.completions.create({
    model: 'my-chat-bot',
    messages: [{ role: 'user', content: 'Hello!' }],
  });
} catch (error) {
  if (error instanceof AuthenticationError) {
    console.error('API Key 无效');
  } else if (error instanceof RateLimitError) {
    console.error('请求频率超限');
  } else if (error instanceof APIError) {
    console.error(`API 错误: ${error.code} - ${error.message}`);
  }
}
```

---

## 下一步

- [API 参考](../api-reference/gateway-api.md) - 完整 API 文档
- [配额管理](../features/billing/quota.md) - 配额配置
- [故障排查](./troubleshooting.md) - 问题诊断
