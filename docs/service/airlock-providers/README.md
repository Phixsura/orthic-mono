# airlock-providers

LLM Provider Abstraction Layer - LLM 提供商抽象层

## 简介

airlock-providers 为多种 LLM 提供商提供统一的接口抽象。支持三种运行模式：OpenAI 兼容模式、原生协议模式和代理模式，能够适配主流的 LLM 服务。

## 支持的提供商

### OpenAI 兼容提供商

这些提供商使用与 OpenAI 兼容的 API 格式：

| 提供商 | 说明 | 适配器 |
|--------|------|--------|
| OpenAI | GPT 系列模型 | `CompatibleAdapter` |
| DeepSeek | DeepSeek-V2/V3 | `DeepSeek` |
| Zhipu (智谱) | GLM 系列 | `Zhipu` |
| Moonshot (月之暗面) | Kimi | `Moonshot` |
| Qwen (通义千问) | Qwen 系列 | `Qwen` |
| Ollama | 本地模型 | `Ollama` |
| TGI | HuggingFace TGI | `Tgi` |
| vLLM | 高性能推理 | `Vllm` |

### 原生协议提供商

使用提供商特定的 API 格式：

| 提供商 | 说明 | 适配器 |
|--------|------|--------|
| Anthropic | Claude 系列 | `Anthropic` |

### 代理模式

| 模式 | 说明 | 适配器 |
|------|------|--------|
| Passthrough | 直接转发，不修改 | `Passthrough` |
| Transform | 转发并转换格式 | `Transform` |

## 架构

```
┌─────────────────────────────────────────────────────────────┐
│                     Provider Trait                           │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  async fn chat(&self, req: ChatRequest) -> ChatStream  │ │
│  └────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
┌───────────────┐     ┌───────────────┐     ┌───────────────┐
│  Compatible   │     │    Native     │     │    Proxy      │
│   Adapters    │     │   Adapters    │     │   Adapters    │
│               │     │               │     │               │
│ - DeepSeek    │     │ - Anthropic   │     │ - Passthrough │
│ - Zhipu       │     │               │     │ - Transform   │
│ - Moonshot    │     │               │     │               │
│ - Qwen        │     │               │     │               │
│ - Ollama      │     │               │     │               │
│ - TGI/vLLM    │     │               │     │               │
└───────────────┘     └───────────────┘     └───────────────┘
```

## 使用示例

### 创建提供商

```rust
use airlock_providers::{
    CompatibleAdapter, DeepSeek, Anthropic, Passthrough,
    ProviderConfig, ChatRequest, Message, Role,
};

// OpenAI 兼容提供商
let config = ProviderConfig {
    base_url: "https://api.deepseek.com".into(),
    api_key: "sk-xxx".into(),
    timeout_secs: 60,
    ..Default::default()
};
let deepseek = DeepSeek::new(config);

// 原生 Anthropic
let anthropic = Anthropic::new(ProviderConfig {
    base_url: "https://api.anthropic.com".into(),
    api_key: "sk-ant-xxx".into(),
    ..Default::default()
});

// 直接转发
let passthrough = Passthrough::new("https://my-llm.example.com");
```

### 发送请求

```rust
use airlock_providers::{ChatRequest, Message, Role, Provider};

let request = ChatRequest {
    model: "deepseek-chat".into(),
    messages: vec![
        Message {
            role: Role::User,
            content: "Hello!".into(),
        }
    ],
    stream: Some(true),
    max_tokens: Some(1000),
    ..Default::default()
};

// 获取流式响应
let mut stream = deepseek.chat(request).await?;

while let Some(item) = stream.next().await {
    match item? {
        StreamItem::Delta(delta) => {
            print!("{}", delta.content);
        }
        StreamItem::Done(usage) => {
            println!("\nTokens: {:?}", usage);
        }
    }
}
```

### 使用 Registry

```rust
use airlock_providers::{ProviderRegistry, ProviderConfig};

let mut registry = ProviderRegistry::new();

// 注册多个提供商
registry.register("deepseek", DeepSeek::new(config1));
registry.register("anthropic", Anthropic::new(config2));

// 通过名称获取
let provider = registry.get("deepseek")?;
let stream = provider.chat(request).await?;
```

## 核心类型

### ChatRequest

```rust
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub max_tokens: Option<u32>,
    pub stream: Option<bool>,
    pub stop: Option<Vec<String>>,
    pub presence_penalty: Option<f32>,
    pub frequency_penalty: Option<f32>,
    pub user: Option<String>,
    pub tools: Option<Vec<Tool>>,
    pub tool_choice: Option<ToolChoice>,
}
```

### Message

```rust
pub struct Message {
    pub role: Role,
    pub content: String,
    pub name: Option<String>,
    pub tool_calls: Option<Vec<ToolCall>>,
    pub tool_call_id: Option<String>,
}

pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}
```

### ChatResponse

```rust
pub struct ChatResponse {
    pub id: String,
    pub model: String,
    pub choices: Vec<Choice>,
    pub usage: Option<Usage>,
    pub created: i64,
}

pub struct Choice {
    pub index: i32,
    pub message: Option<Message>,
    pub delta: Option<Delta>,
    pub finish_reason: Option<String>,
}

pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}
```

### Provider Trait

```rust
#[async_trait]
pub trait Provider: Send + Sync {
    /// 提供商名称
    fn name(&self) -> &str;

    /// 发送 chat 请求，返回流
    async fn chat(&self, request: ChatRequest) -> Result<ChatStream, ProviderError>;

    /// 支持的模型列表
    fn models(&self) -> Vec<String>;

    /// 是否支持流式响应
    fn supports_streaming(&self) -> bool { true }

    /// 是否支持 function calling
    fn supports_tools(&self) -> bool { false }
}
```

## 模块结构

```
airlock-providers/
├── src/
│   ├── lib.rs              # 库入口
│   ├── traits.rs           # Provider trait
│   ├── types.rs            # 请求/响应类型
│   ├── error.rs            # 错误类型
│   ├── registry.rs         # 提供商注册表
│   │
│   ├── compatible/         # OpenAI 兼容适配器
│   │   ├── mod.rs
│   │   ├── adapter.rs      # 通用适配器
│   │   ├── deepseek.rs
│   │   ├── zhipu.rs
│   │   ├── moonshot.rs
│   │   ├── qwen.rs
│   │   ├── ollama.rs
│   │   ├── tgi.rs
│   │   └── vllm.rs
│   │
│   ├── native/             # 原生协议适配器
│   │   ├── mod.rs
│   │   └── anthropic.rs
│   │
│   └── proxy/              # 代理模式
│       ├── mod.rs
│       ├── passthrough.rs
│       └── transform.rs
│
└── Cargo.toml
```

## 公开 API

```rust
// 错误类型
pub use error::ProviderError;

// 注册表
pub use registry::ProviderRegistry;

// Trait
pub use traits::{ChatStream, Provider, ProviderConfig, StreamItem};

// 类型
pub use types::{ChatRequest, ChatResponse, Choice, Message, Role, Usage};

// 适配器
pub use compatible::{CompatibleAdapter, DeepSeek, Moonshot, Ollama, Qwen, Tgi, Vllm, Zhipu};
pub use native::Anthropic;
pub use proxy::{Passthrough, Transform};
```

## 添加新提供商

### 1. OpenAI 兼容

如果提供商 API 与 OpenAI 兼容，直接使用 `CompatibleAdapter`：

```rust
pub struct MyProvider {
    adapter: CompatibleAdapter,
}

impl MyProvider {
    pub fn new(config: ProviderConfig) -> Self {
        Self {
            adapter: CompatibleAdapter::new("my-provider", config),
        }
    }
}

#[async_trait]
impl Provider for MyProvider {
    fn name(&self) -> &str { "my-provider" }

    async fn chat(&self, request: ChatRequest) -> Result<ChatStream, ProviderError> {
        self.adapter.chat(request).await
    }

    fn models(&self) -> Vec<String> {
        vec!["model-a".into(), "model-b".into()]
    }
}
```

### 2. 自定义协议

如果提供商使用非标准 API，需要实现请求/响应转换：

```rust
impl Provider for CustomProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatStream, ProviderError> {
        // 转换请求格式
        let custom_request = self.convert_request(request)?;

        // 发送请求
        let response = self.client.post(&self.url)
            .json(&custom_request)
            .send()
            .await?;

        // 转换响应流
        let stream = self.convert_stream(response)?;

        Ok(stream)
    }
}
```

## 依赖关系

```
airlock-providers
├── orthic-common       # 公共类型
└── orthic-telemetry    # 可观测性
```

## 相关服务

| Crate | 说明 |
|-------|------|
| airlock-core | 使用 providers 的代理核心 |
| airlock-gateway | 企业级网关 |
