# Orthic 超集协议设计 v2：五大协议族统一方案

> 创建日期：2026-02-26
> 状态：已确认，作为后续实施的核心参照

---

## 零、现状与动机

### 现状：LLM 世界正在分裂成四大协议族

| 协议族 | 特征 | 定位 |
|-------|------|------|
| OpenAI Chat Completions | 无状态，message 级别 | 当前事实标准，中国市场 90%+ 采用 |
| OpenAI Responses API | 有状态，Item 级别，内置工具 | OpenAI 的未来，新功能只在这里迭代 |
| Anthropic Messages API | 无状态，ContentBlock 数组 | 表达力最强，thinking/tool_use 建模最优雅 |
| Google Gemini API | 无状态，Parts 模型 | 多模态原生支持最强 |

### 问题：统一到一个协议意味着其他所有 Provider 都在被降级使用

Orthic Gateway 目前统一到 Chat Completions。这在简单场景下没问题，但本质上是在强迫 Anthropic 和 Gemini 用 OpenAI 的方式说话。代价是真实的：

- **Anthropic 的 cache_control 标记**在 Chat Completions 格式里没有对应字段——转换时直接丢失，客户享受不到 prompt caching 带来的 90% 成本降低
- **Anthropic 的 thinking block 有签名机制**，多轮回传可以保持推理连贯性——格式转换后签名丢了，模型的推理质量下降
- **OpenAI Responses API 的 previous_response_id** 实现了服务端 prefix caching，比客户端手动管理上下文成本低 40%-80%——但这个语义在 Chat Completions 里根本不存在
- **Gemini 的 thought 标记、multimodal function response** 在转换中被打平，模型厂商针对自己协议做的训练优化全部失效

**每个模型厂商的训练策略都是围绕自己的协议优化的。** 当你用错误的格式调用模型，你不只是丢了几个字段——你是在用一个模型没有被训练过的方式跟它交互。效果变差，成本变高。

### 方案：Orthic Universal Protocol — 原生支持所有协议族的超集

不是把所有 Provider 压扁成一个格式，而是设计一个超集，无损保留每个 Provider 的原生语义。从超集到任何协议是明确的有损降级，从任何协议到超集是无损还原。

对外暴露为 `POST /v1/universal`。

**为什么必须做：**

**① 原生协议 = 原生性能。** 每个模型厂商的 prefix caching、extended thinking、tool use 训练策略都围绕自己的协议设计。Orthic Universal 完整保留这些语义，转发给下游 Provider 时还原为原生格式——客户在用 Anthropic 时享受 Anthropic 的 cache_control，用 OpenAI 时享受 Responses API 的 stateful caching，不丢任何优化能力。 体验更好，成本更低。

**② 超集本身就是最好的产品。** 用 Orthic Universal 的客户不需要在 OpenAI 和 Anthropic 格式之间选择——一个端点、一种格式，thinking block 不丢，tool_use 语义不丢，cache 标记不丢，session 状态不丢。

**③ 切换 Provider 零成本，离开 Orthic 最大成本。** 接入 Orthic Universal 的客户，后端从 GPT-5 切到 Claude，从 Claude 切到 DeepSeek，一行代码不改。Orthic 处理所有协议转换，并且保证每个 Provider 都以原生最优方式被调用。

**④ Agent 场景的统一基座。** Session 管理、工具调用循环、上下文压缩——这些语义在 Chat Completions 里表达不了，在 Responses API 里只支持 OpenAI 自己的模型。Orthic Universal 让任何模型都能做 Agent 编排。

---

## 一、五大协议族全景

### 1.1 协议族定义

未来 LLM API 市场将形成 **五大协议族**：

```
┌─────────────────────────────────────────────────────────────────┐
│                         五大协议族                               │
├──────────────┬──────────────┬──────────────┬──────────────┬─────┤
│  ① OpenAI    │ ② OpenAI     │ ③ Anthropic  │ ④ Google     │ ⑤   │
│  Chat        │ Responses    │ Messages     │ Gemini       │Orthic│
│  Completions │ API          │ API          │ API          │Native│
├──────────────┼──────────────┼──────────────┼──────────────┼─────┤
│ /v1/chat/    │ /v1/responses│ /v1/messages │ /v1beta/     │/v1/ │
│ completions  │              │              │ :generate    │uni- │
│              │              │              │ Content      │ver- │
│              │              │              │              │sal  │
├──────────────┼──────────────┼──────────────┼──────────────┼─────┤
│ 无状态       │ 有状态       │ 无状态       │ 无状态       │有状态│
│ messages[]   │ input Items  │ messages[]   │ contents[]   │统一  │
│ choices[]    │ output Items │ content[]    │ candidates[] │超集  │
├──────────────┼──────────────┼──────────────┼──────────────┼─────┤
│ OpenAI       │ OpenAI       │ Anthropic    │ Google       │Orthic│
│ DeepSeek     │ (新项目推荐) │ Claude       │ Gemini       │     │
│ 豆包/Ark     │ Codex(已迁移)│              │              │     │
│ 智谱 GLM     │ OpenAI Agent │              │              │     │
│ Kimi/Moonshot│ SDK          │              │              │     │
│ Qwen/通义    │              │              │              │     │
│ Grok         │              │              │              │     │
│ LLaMA/vLLM   │              │              │              │     │
│ OpenRouter   │              │              │              │     │
│ (90%+ 市场)  │ (OpenAI 未来)│ (Claude生态) │ (Google生态) │(我们)│
└──────────────┴──────────────┴──────────────┴──────────────┴─────┘
```

### 1.2 为什么是五个而不是三个

① **Chat Completions** — 当前事实标准，无状态，中国市场 90%+ 采用。

② **Responses API** — OpenAI 2025.3 推出的新一代协议，这不是简单的升级，而是**范式转换**：
- **有状态**：`previous_response_id` 实现服务端 session 管理，不需要每次发送完整历史
- **Item 而非 Message**：输出是 typed Items（message, function_call, function_call_output, reasoning, web_search_call, file_search_call, computer_call 等），不再是 choices[].message
- **内置工具原语**：web_search_preview, file_search, code_interpreter, computer_use, mcp 是一等公民
- **Agent-first**：OpenAI Codex 已经废弃 Chat Completions 支持，全面迁移到 Responses
- **这是 OpenAI 的未来**：所有新功能只在 Responses API 上提供

③ **Anthropic Messages** — 表达力最强的协议，ContentBlock 数组设计。

④ **Gemini API** — Google 自己的 Parts 模型，多模态原生支持最强。

⑤ **Orthic Native** — 我们自己的协议。这是关键——Orthic 不应该只是被动适配别人的协议，应该定义自己的标准。

### 1.3 Orthic Native 协议的战略意义

**为什么要做自己的协议族？**

1. **技术领先性的体现**：只有能定义标准的公司才是真正的基础设施提供商。Nginx 有自己的配置协议，Kubernetes 有自己的 API，Orthic 也应该有。

2. **超集的自然对外暴露**：内部超集本身就是最好的对外协议——它无损表达所有 Provider 的能力。让高级用户直接使用超集，不需要在 OpenAI/Anthropic 格式之间选择。

3. **Agent 场景的统一接口**：当 Orthic 有了 Agent Service 层，客户端与 Orthic 之间的通信需要一个专门的协议来表达 session 管理、工具调用循环、上下文压缩等语义。这就是 Orthic Native。

4. **锁定效应**：用了 Orthic Native 的客户，可以透明切换后端 Provider 而不改一行代码。这是最强的商业护城河。

---

## 二、各协议族核心差异详解

### 2.1 OpenAI Chat Completions vs Responses API

```
Chat Completions:                    Responses API:
─────────────────                    ─────────────
POST /v1/chat/completions            POST /v1/responses

请求:                                请求:
{                                    {
  model: "gpt-5",                      model: "gpt-5",
  messages: [                          input: "query" | [Items],
    {role, content}                    instructions: "system prompt",
  ],                                   tools: [{type: "web_search_preview"},
  tools: [{type: "function",...}],              {type: "function",...},
  tool_choice: "auto"                           {type: "mcp", server_url:...},
}                                               {type: "file_search",...},
                                                {type: "code_interpreter"},
                                                {type: "computer_use",...}],
                                       previous_response_id: "resp_xxx",
                                       store: true
                                    }

响应:                                响应:
{                                    {
  choices: [{                          id: "resp_xxx",
    message: {                         output: [
      role: "assistant",                 {type: "reasoning", ...},
      content: "text",                   {type: "web_search_call", ...},
      tool_calls: [...]                  {type: "message", content: [
    },                                     {type: "output_text", text: "..."}
    finish_reason: "stop"                ]},
  }]                                     {type: "function_call",
}                                          name: "...", arguments: "...",
                                           call_id: "..."},
                                       ],
                                       status: "completed"
                                    }
```

**关键差异**：
- Chat Completions 的 `tool_calls` 在 message 级别；Responses 的 `function_call` 是独立的 output Item
- Chat Completions 没有内置工具；Responses 有 web_search, file_search, code_interpreter, MCP
- Chat Completions 无状态；Responses 通过 `previous_response_id` + `store: true` 实现有状态
- Responses 的 `reasoning` Item 对应 o-series 的推理过程
- Responses 的 output Items 是 **扁平列表**，每个 Item 有明确的 type，比 Chat Completions 的 nested choices.message 更结构化

### 2.2 五大协议族对比矩阵

| 维度 | Chat Completions | Responses API | Anthropic Messages | Gemini API | Orthic Native |
|------|-----------------|---------------|-------------------|------------|---------------|
| 状态管理 | 无状态 | previous_response_id | 无状态 | 无状态 | session_id + 服务端状态 |
| 输入格式 | messages[] | input (string/Items) | messages[] | contents[].parts[] | messages[] (ContentBlock) |
| 输出格式 | choices[].message | output[] (typed Items) | content[] (ContentBlock) | candidates[].content.parts[] | content[] (ContentBlock) + metadata |
| System | {role: "system"} in messages | instructions 字段 | system 顶层字段 | systemInstruction | system 顶层字段 |
| Tool Call | message.tool_calls[] | {type: "function_call"} Item | ToolUseBlock in content | Part.functionCall | ContentBlock::ToolUse in content |
| Tool Result | {role: "tool"} message | {type: "function_call_output"} Item | ToolResultBlock in user msg | Part.functionResponse | ContentBlock::ToolResult in user msg |
| Thinking | 不支持（o-series 计费但不返回） | {type: "reasoning"} Item | ThinkingBlock in content | Part{thought: true} | ContentBlock::Thinking in content |
| 内置工具 | 无 | web_search, file_search, code_interpreter, MCP, computer_use | 无（server-side） | google_search, url_context, code_execution | 可配置（通过 Agent Service） |
| 多模态 | content array | input Items | ContentBlock | Parts | ContentBlock |
| Streaming | SSE chunks | SSE events (response.created, .output_item.added, .output_text.delta, ...) | SSE events (message_start, content_block_delta, ...) | SSE chunks / WebSocket (Live API) | SSE events (Anthropic-style) |
| MCP 原生 | 不支持 | {type: "mcp", server_url: "..."} | 不支持（SDK 层） | 不支持 | 计划支持 |

---

## 三、超集协议设计 v2

### 3.1 设计原则更新

在五大协议族的格局下，超集的设计原则需要调整：

1. **无损映射**：五个协议族的语义都能完整映射进超集
2. **Orthic Native = 超集的对外投影**：超集不只是内部格式，它本身就是 Orthic Native 协议的基础
3. **状态感知**：超集需要能表达有状态场景（session, previous_response），为 Responses API 和未来的 Agent Service 做准备
4. **内置工具建模**：Responses API 的内置工具（web_search, file_search, MCP）需要在超集中有一等公民的表达
5. **渐进式暴露**：对外 Orthic Native 先暴露核心能力，随着产品成熟逐步扩展

### 3.2 ContentBlock 定义 (v2)

```rust
// orthic-common/src/protocol/content.rs

/// Orthic 超集 ContentBlock — 五大协议族的严格超集
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    // ━━━ 基础内容 ━━━

    /// 文本内容 — 所有协议族都支持
    Text {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        cache_control: Option<CacheControl>,
        /// 注解（Responses API: output_text.annotations, Anthropic: citations）
        #[serde(skip_serializing_if = "Option::is_none")]
        annotations: Option<Vec<Annotation>>,
    },

    /// 思考/推理过程
    /// 来源：Anthropic ThinkingBlock, Gemini thought Part,
    ///       DeepSeek/Kimi/Qwen reasoning_content,
    ///       Responses API reasoning Item
    Thinking {
        thinking: String,
        /// Anthropic 签名（多轮回传用）
        #[serde(skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
        /// Responses API: reasoning summary
        #[serde(skip_serializing_if = "Option::is_none")]
        summary: Option<String>,
        /// 推理 token 是否加密/不可见（OpenAI o-series）
        #[serde(default)]
        redacted: bool,
    },

    // ━━━ 工具调用 ━━━

    /// 工具调用请求（模型 → 客户端）
    /// 统一：OpenAI tool_calls, Responses function_call Item,
    ///       Anthropic ToolUseBlock, Gemini FunctionCall Part
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },

    /// 工具执行结果（客户端 → 模型）
    /// 统一：OpenAI {role:"tool"}, Responses function_call_output Item,
    ///       Anthropic ToolResultBlock, Gemini FunctionResponse Part
    ToolResult {
        tool_use_id: String,
        content: Vec<ToolResultContent>,
        #[serde(skip_serializing_if = "Option::is_none")]
        is_error: Option<bool>,
    },

    // ━━━ 内置工具结果（Responses API 引入的新概念）━━━

    /// 网页搜索调用及结果
    /// 来源：Responses API web_search_call Item
    WebSearchCall {
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        query: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        results: Option<Vec<WebSearchResult>>,
        status: BuiltinToolStatus,
    },

    /// 文件搜索调用及结果
    /// 来源：Responses API file_search_call Item
    FileSearchCall {
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        queries: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        results: Option<Vec<FileSearchResult>>,
        status: BuiltinToolStatus,
    },

    /// 代码执行调用及结果
    /// 来源：Responses API code_interpreter Item, Gemini code_execution Part
    CodeExecution {
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        status: BuiltinToolStatus,
    },

    /// MCP 工具调用
    /// 来源：Responses API mcp Item
    McpCall {
        id: String,
        server_label: String,
        tool_name: String,
        arguments: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<Value>,
        status: BuiltinToolStatus,
    },

    // ━━━ 多模态 ━━━

    Image {
        source: ImageSource,
    },

    Document {
        source: DocumentSource,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        media_type: Option<String>,
    },

    Audio {
        source: AudioSource,
        #[serde(skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },

    // ━━━ 兜底 ━━━

    /// Provider 特有内容
    Raw {
        provider: String,
        raw_type: String,
        data: Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinToolStatus {
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    pub title: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSearchResult {
    pub file_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// 注解（URL 引用、文件引用等）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Annotation {
    UrlCitation {
        url: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        start_index: usize,
        end_index: usize,
    },
    FileCitation {
        file_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        filename: Option<String>,
    },
}
```

### 3.3 UniversalMessage (v2)

```rust
/// 角色 — 三种，不保留 Tool role
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// Orthic 统一消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalMessage {
    pub role: Role,
    pub content: Vec<ContentBlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<MessageMetadata>,
}
```

### 3.4 UniversalRequest (v2) — 增加状态管理

```rust
/// 统一请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalRequest {
    pub model: String,

    /// 输入内容 — 支持多种形式
    /// 简单文本、消息列表、或引用上一个响应
    pub messages: Vec<UniversalMessage>,

    /// System instruction（顶层，对应 Anthropic system, Responses instructions,
    /// Gemini systemInstruction）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<Vec<ContentBlock>>,

    // ━━━ 状态管理（Responses API + Orthic Agent Service）━━━

    /// 引用上一个响应 ID（实现有状态对话）
    /// Responses API: previous_response_id
    /// Orthic Agent: session 中的上一个 response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,

    /// Session ID（Orthic Agent Service 用）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,

    /// 是否存储此次交互
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,

    // ━━━ 工具 ━━━

    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolDefinition>>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,

    // ━━━ 生成参数 ━━━

    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,

    // ━━━ Thinking 控制 ━━━

    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingConfig>,

    // ━━━ Provider 透传 ━━━

    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_params: Option<Value>,
}

/// 工具定义 — 扩展支持内置工具和 MCP
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolDefinition {
    /// 自定义函数
    Function {
        name: String,
        description: String,
        parameters: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        strict: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        cache_control: Option<CacheControl>,
    },
    /// 内置 Web 搜索
    WebSearch {
        #[serde(skip_serializing_if = "Option::is_none")]
        search_context_size: Option<String>,  // "low" | "medium" | "high"
    },
    /// 内置文件搜索
    FileSearch {
        vector_store_ids: Vec<String>,
    },
    /// 代码解释器
    CodeInterpreter {},
    /// MCP 服务器
    Mcp {
        server_label: String,
        server_url: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        require_approval: Option<String>,
    },
    /// Computer Use
    ComputerUse {
        environment: String,  // "browser" | "desktop"
    },
}
```

### 3.5 UniversalResponse (v2)

```rust
/// 统一响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalResponse {
    pub id: String,
    pub model: String,

    /// 输出内容 — ContentBlock 数组
    pub content: Vec<ContentBlock>,

    /// 停止原因
    pub stop_reason: Option<StopReason>,

    /// Token 用量
    pub usage: Usage,

    /// 状态（Responses API 引入）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<ResponseStatus>,

    /// Provider 元数据
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_metadata: Option<ProviderMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseStatus {
    Completed,
    Failed,
    InProgress,
    Incomplete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Stop,
    MaxTokens,
    ToolUse,
    ContentFilter,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_creation_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_read_tokens: Option<u32>,
    /// Responses API: 搜索工具调用次数（影响计费）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_queries: Option<u32>,
}
```

---

## 四、五大 Adapter 转换架构

```
                         ┌──────────────────────┐
                         │   Orthic 超集协议      │
                         │  (内部 + Orthic Native)│
                         └───────────┬──────────┘
                                     │
        ┌────────────┬───────────────┼───────────────┬────────────┐
        │            │               │               │            │
   ┌────▼────┐ ┌─────▼─────┐ ┌──────▼──────┐ ┌─────▼─────┐ ┌───▼───┐
   │ ① Chat  │ │② Responses│ │③ Anthropic  │ │④ Gemini   │ │⑤Orthic│
   │Compltns │ │   API     │ │  Messages   │ │   API     │ │Native │
   │ Adapter │ │  Adapter  │ │  Adapter    │ │  Adapter  │ │(直接) │
   ├─────────┤ ├───────────┤ ├─────────────┤ ├───────────┤ ├───────┤
   │OpenAI   │ │OpenAI     │ │Claude       │ │Gemini Pro │ │对外   │
   │DeepSeek │ │GPT-5      │ │             │ │Gemini     │ │API    │
   │豆包/Ark │ │Codex      │ │             │ │Flash      │ │       │
   │智谱 GLM │ │Agent SDK  │ │             │ │           │ │       │
   │Kimi     │ │           │ │             │ │           │ │       │
   │Qwen     │ │           │ │             │ │           │ │       │
   │Grok     │ │           │ │             │ │           │ │       │
   │LLaMA    │ │           │ │             │ │           │ │       │
   │OpenRouter│ │           │ │             │ │           │ │       │
   └─────────┘ └───────────┘ └─────────────┘ └───────────┘ └───────┘
```

### 4.1 Responses API Adapter 转换要点

这是新增的、最复杂的 adapter：

```
入站 (Responses API → Superset):
├── {type: "message"} Item        → UniversalMessage{role: Assistant, content: [Text]}
├── {type: "reasoning"} Item      → ContentBlock::Thinking
├── {type: "function_call"} Item  → ContentBlock::ToolUse
├── {type: "function_call_output"}→ ContentBlock::ToolResult
├── {type: "web_search_call"}     → ContentBlock::WebSearchCall
├── {type: "file_search_call"}    → ContentBlock::FileSearchCall
├── {type: "mcp_call"}            → ContentBlock::McpCall
├── previous_response_id          → UniversalRequest.previous_response_id
├── instructions                  → UniversalRequest.system
├── input (string)                → 单条 User message
├── input (Items array)           → messages 列表
└── status: "completed"           → ResponseStatus::Completed

出站 (Superset → Responses API):
├── ContentBlock::Text            → {type: "message"} Item with output_text
├── ContentBlock::Thinking        → {type: "reasoning"} Item
├── ContentBlock::ToolUse         → {type: "function_call"} Item
├── ContentBlock::ToolResult      → {type: "function_call_output"} Item
├── ContentBlock::WebSearchCall   → {type: "web_search_call"} Item
├── session_id                    → store: true + previous_response_id
└── system                        → instructions
```

**关键挑战**：Responses API 的 output 是扁平 Item 列表，而超集的 content 也是扁平 ContentBlock 列表——结构上天然兼容。主要区别在于命名和嵌套方式。

### 4.2 Orthic Native Adapter（直通）

Orthic Native 协议就是超集协议的对外版本，几乎不需要转换：

```
入站 (Orthic Native → Superset): 直接反序列化，零转换
出站 (Superset → Orthic Native): 直接序列化，零转换

唯一的处理：
├── 鉴权 / 版本协商
├── 字段校验
└── 可选：过滤 provider_metadata 中的敏感信息
```

这就是 Orthic Native 的核心优势：**零转换损耗**。用 Orthic Native 的客户享受到的是最完整、最丰富的语义表达。

---

## 五、Orthic Native 协议对外 API 设计

### 5.1 端点设计

```
# 核心端点
POST /v1/universal           ← Orthic Universal API（超集端点，无状态 + 有状态）
POST /v1/universal/stream    ← 流式

# Session 管理（Agent 场景）
POST   /v1/sessions                    ← 创建 session
GET    /v1/sessions/{session_id}       ← 获取 session 状态
DELETE /v1/sessions/{session_id}       ← 销毁 session

# 兼容端点（为迁移用户提供）
POST /v1/chat/completions   ← OpenAI Chat Completions 兼容
POST /v1/responses          ← OpenAI Responses API 兼容
POST /v1/messages           ← Anthropic Messages API 兼容
```

### 5.2 请求示例

```jsonc
// Orthic Native — 简单查询
POST /v1/universal
{
  "model": "claude-sonnet-4",
  "system": [{"type": "text", "text": "You are a helpful assistant."}],
  "messages": [
    {"role": "user", "content": [{"type": "text", "text": "Hello"}]}
  ],
  "max_tokens": 1024
}

// Orthic Native — 带工具调用
POST /v1/universal
{
  "model": "gpt-5",
  "messages": [...],
  "tools": [
    {"type": "function", "name": "get_weather", ...},
    {"type": "web_search", "search_context_size": "medium"},
    {"type": "mcp", "server_label": "github", "server_url": "https://..."}
  ],
  "thinking": {"enabled": true, "budget_tokens": 8000}
}

// Orthic Native — 有状态 Agent 模式
POST /v1/universal
{
  "model": "claude-sonnet-4",
  "session_id": "sess_abc123",
  "messages": [
    {"role": "user", "content": [{"type": "text", "text": "Continue the analysis"}]}
  ],
  "store": true
}
```

### 5.3 响应示例

```jsonc
// Orthic Native 响应 — 包含 thinking + tool_use + text
{
  "id": "orthic_resp_xxx",
  "model": "claude-sonnet-4",
  "content": [
    {"type": "thinking", "thinking": "Let me analyze this step by step..."},
    {"type": "tool_use", "id": "tu_1", "name": "get_weather", "input": {"city": "Beijing"}},
  ],
  "stop_reason": "tool_use",
  "status": "completed",
  "usage": {
    "input_tokens": 150,
    "output_tokens": 80,
    "thinking_tokens": 200
  }
}
```

---

## 六、格式协商机制

客户端通过 Accept header 或 X-Orthic-Format 选择接收格式：

```
Accept: application/json                      → OpenAI Chat Completions 格式（默认）
Accept: application/vnd.openai.responses+json → OpenAI Responses API 格式
Accept: application/vnd.anthropic+json        → Anthropic Messages 格式
Accept: application/vnd.orthic+json           → Orthic Native 格式（推荐）
```

同样，请求格式通过 Content-Type 或端点路径自动识别：

```
POST /v1/chat/completions  → 自动识别为 Chat Completions 格式入站
POST /v1/responses         → 自动识别为 Responses API 格式入站
POST /v1/messages          → 自动识别为 Anthropic Messages 格式入站
POST /v1/universal             → Orthic Native 格式入站
```

这意味着 Orthic 是一个**全协议族网关**：任何格式进，任何格式出。客户可以用 Chat Completions 格式发请求，但要求以 Orthic Native 格式接收响应（获得更丰富的信息），反之亦然。

---

## 七、实现优先级 (v2)

| 优先级 | 内容 | 周期 | 理由 |
|-------|------|------|------|
| P0 | 超集 ContentBlock + Adapter: ① Chat Completions | 2周 | 覆盖 90% 国内 Provider，解决当前 thinking 丢失问题 |
| P0 | Adapter: ③ Anthropic Messages | 1周 | Claude 是核心 Provider，且与超集最接近 |
| P1 | Adapter: ② Responses API | 2周 | OpenAI 未来方向，Codex 已迁移，越来越多客户会用 |
| P1 | Orthic Native 对外 API (/v1/universal) | 1周 | 超集直接暴露，实现成本最低 |
| P1 | 格式协商 (Accept header) | 1周 | 让客户自由选择出入格式 |
| P2 | Adapter: ④ Gemini | 2周 | Google 生态独立协议 |
| P2 | Session 管理 + 有状态支持 | 2-3周 | Agent 场景基础，依赖 P0/P1 |
| P3 | 内置工具建模 (WebSearch/FileSearch/MCP) | 持续 | 随 Agent Service 逐步实现 |

---

## 八、一句话总结

**Orthic 不是被动地在别人的协议之间做翻译，而是定义了第五个协议族——一个比任何单一 Provider 都更完整的超集协议。** 用 Chat Completions 进、Orthic Native 出；用 Anthropic 进、Responses API 出——任意组合，零损耗。这才是真正的「协议层基础设施」。
