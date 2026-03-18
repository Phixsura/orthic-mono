# Orthic 演进全局规划：从 LLM 网关到 Agent 网关

> 创建日期：2026-02-26
> 状态：已批准，M1 待实施

---

## 一、问题与愿景

### 当前瓶颈

Orthic 内部协议是纯字符串 (`Message { content: String }`)，这造成三个层面的缺陷：

| 层面 | 现状 | 影响 |
|------|------|------|
| **协议** | 无法表达 thinking/tool_use/image/opaque 内容 | 丢失推理链，模型效果降低 10%+ |
| **适配器** | Anthropic 丢弃非 text block；无 Responses API/Gemini native | 不支持 reasoning 模型的完整能力 |
| **网关功能** | 无 tool 定义、无 agent 循环、无 session | 无法提供 agent 模式作为卖点 |

### 目标

将 Orthic 从「OpenAI-compatible 代理网关」演进为「全协议 LLM + Agent 网关」：
- **近期**：超集 ContentBlock 协议 + 多 provider native 支持 + thinking 生命周期
- **中期**：tool 执行网关 + agent 模式 + session 管理
- **远期**：A2A 互操作 + 企业 agent mesh

---

## 二、产品路线图

```
M1 超集协议          M2 多 Provider        M3 Thinking        M4 Tool 网关       M5 Agent 模式       M6 A2A
   基础                 Native 适配           智能管理             执行层              编排层             互操作
┌──────────┐       ┌──────────┐        ┌──────────┐       ┌──────────┐       ┌──────────┐       ┌──────────┐
│ContentBlock│  →   │Anthropic │   →    │Thinking  │  →    │Tool 定义 │  →    │Session   │  →    │A2A Proto │
│Message     │      │Responses │        │Lifecycle │       │MCP 接入  │       │多轮编排  │       │Agent Mesh│
│Role+Usage  │      │Gemini    │        │Opaque RT │       │Tool Loop │       │上下文压缩│       │Task Mgmt │
│Serde 兼容  │      │Dispatch  │        │Reason $  │       │权限控制  │       │Sub-Agent │       │Discovery │
└──────────┘       └──────────┘        └──────────┘       └──────────┘       └──────────┘       └──────────┘
  1-2 周               2-3 周              1-2 周             2-3 周             3-4 周             规划中
  ═══════════ 网关核心（必做）═══════════   ═══ 网关增强 ═══   ════════ Agent 卖点 ════════   ═ 远期 ═
```

### M1：超集协议基础（网关根基，一切前提）

**目标**：`Message.content` 从 `String` 升级为 `Vec<ContentBlock>`，向后兼容

- ContentBlock 枚举：Text / Thinking / ToolUse / ToolResult / Image / Opaque
- 自定义 serde：接收 `"hello"` 和 `[{"type":"text","text":"hello"}]`
- 便捷方法：`Message::text()`, `msg.text_content()`, `msg.blocks()`
- Role 扩展：+Tool；Usage 扩展：+reasoning_tokens
- **~25 处** gateway 代码的机械性 `msg.content` → `msg.text_content()` 替换
- 交付标准：`cargo test --workspace` + `cargo clippy --workspace` 全通过

### M2：多 Provider Native 适配

**目标**：每个主流 provider 走 native API，不再丢失任何内容

| Provider | API | 关键能力 |
|----------|-----|----------|
| Anthropic | `/v1/messages` | thinking block + signature 保留，interleaved-thinking header |
| OpenAI Responses | `/v1/responses` | encrypted_content 原样 round-trip，reasoning output → Thinking |
| Gemini | `generateContent` | thoughtSignature 通过 Opaque 保留，thinkingContent → Thinking |
| Compatible | `/chat/completions` | 现有适配器升级，tool_calls → ToolUse，reasoning_tokens 透传 |

- Forwarder 增加 `ProviderApiType` 分发（从 provider_type 字段推断或显式配置）
- Provider trait 不变（仍是 `chat` + `chat_stream`），conversion 在 adapter 内部完成
- 交付标准：Anthropic thinking round-trip 端到端测试通过

### M3：Thinking 智能管理

**目标**：thinking 内容自动化生命周期 + reasoning 计费

- **ThinkingLifecycleHandler**（新 pipeline handler）：
  - tool-call 轮次中保留 thinking + signature
  - 新 user message 到来时剥离 thinking block
  - Opaque 块永远原样传递（encrypted_content, thoughtSignature）
- **Reasoning 计费**：PipelineContext 增加 reasoning_tokens 原子计数器
- **StreamTracker**：从 SSE usage chunk 解析 reasoning_tokens
- **Pricing**：reasoning token 独立定价层级
- 交付标准：多轮 tool-call 场景下 thinking 正确保留/剥离

### M4：Tool 执行网关（Agent 前置）

**目标**：网关管理 tool 定义、路由 tool call、支持 MCP

- ChatRequest 增加 `tools: Vec<ToolDefinition>`
- Route config 增加 `ToolConfig`：声明可用 tools
- **Tool Loop**：网关检测 ToolUse response → 执行 tool → 拼装 ToolResult → 再次请求 LLM
- **MCP 接入**：借鉴 DyAgent SDK 的 `MCPRegistry` + `SdkMcpTool` 模式
  - `create_mcp_server()` 注册 tool handler
  - `call_local_tool()` 执行
- **权限控制**：tool 白名单/黑名单（参考 DyAgent 的 `allowed_tools` / `disallowed_tools`）
- 交付标准：配置 tool → LLM 返回 tool_call → 网关执行 → 返回最终结果

### M5：Agent 模式（核心卖点）

**目标**：Route 可选 agent 模式，网关提供完整的 agent 编排

- **Session 管理**：借鉴 DyAgent 的 `SessionManager`
  - create_session → query → close 生命周期
  - Session 状态：Redis 存储（复用现有 cache 层）
- **多轮编排**：agent loop = while (not done) { LLM → [tool_calls → execute → LLM]* → response }
  - `max_turns` 限制
  - 超时控制
- **上下文压缩**：借鉴 DyAgent 的 `CompactorType`
  - trim_oldest / summarize 策略
  - token 预算管理
- **Sub-Agent**：借鉴 DyAgent 的 `SubAgentRunner`
  - 父 Agent 通过 Task tool 调度子 Agent
  - 子 Agent 独立 session，事件流带 source 标记
- Route config 增加 `AgentConfig { enabled, max_turns, tools, mcp_servers, thinking }`
- 交付标准：通过 API 创建 agent session → 多轮对话含 tool call → 正确返回

### M6：A2A 互操作（远期规划）

**目标**：企业 agent 网状互连

- 借鉴 DyAgent 的 A2A 协议（Task / StatusUpdate / ArtifactUpdate / Message）
- Agent 发现 + 能力声明
- 跨 Orthic 实例的 agent 通信
- 暂不实施，仅预留类型定义

---

## 三、架构全景图

### 当前架构

```
                        Request (OpenAI-compatible JSON)
                                    │
                                    ▼
                          ┌──────────────────┐
                          │   orthic-gateway  │
                          │                  │
                          │  ┌────────────┐  │
                          │  │  Pipeline   │  │
                          │  │  Handlers   │  │      types.rs
                          │  │ (auth,quota │  │    ┌───────────┐
                          │  │  billing,   │  │    │ Message { │
                          │  │  guardrails)│  │    │   content: │
                          │  └─────┬──────┘  │    │   String   │ ← 瓶颈
                          │        │          │    │ }          │
                          │  ┌─────▼──────┐  │    └───────────┘
                          │  │ Forwarder   │  │
                          │  │ (hardcode   │  │
                          │  │  /chat/     │  │
                          │  │  completions│  │
                          │  └─────┬──────┘  │
                          └────────┼─────────┘
                                   │
                     ┌─────────────┼─────────────┐
                     ▼             ▼              ▼
              ┌───────────┐ ┌───────────┐  ┌───────────┐
              │ Compatible│ │ Anthropic │  │   Mock    │
              │ (DeepSeek │ │ (native,  │  │           │
              │  Qwen...) │ │  drops    │  │           │
              │           │ │  thinking)│  │           │
              └───────────┘ └───────────┘  └───────────┘
```

### 目标架构（M1-M5 完成后）

```
          Request (OpenAI-compatible / Native / Agent)
                                │
                                ▼
                      ┌──────────────────────┐
                      │    orthic-gateway     │
                      │                      │
                      │  ┌────────────────┐  │       types.rs
                      │  │   Pipeline      │  │     ┌──────────────────┐
                      │  │   Handlers      │  │     │ Message {        │
                      │  │ + Thinking ←M3  │  │     │   content:       │
                      │  │ + ToolExec ←M4  │  │     │   Vec<ContentBlock>│
                      │  └───────┬────────┘  │     │ }                │
                      │          │            │     │                  │
                      │  ┌───────▼────────┐  │     │ ContentBlock:    │
                      │  │  Forwarder     │  │     │  Text / Thinking │
                      │  │  + ApiType     │  │     │  ToolUse / Result│
                      │  │    Dispatch ←M2│  │     │  Image / Opaque  │
                      │  └───────┬────────┘  │     └──────────────────┘
                      │          │            │
                      │  ┌───────▼────────┐  │
                      │  │ Agent          │  │     route-protocol
                      │  │ Orchestrator   │  │    ┌──────────────────┐
                      │  │ (session,loop, │  │    │ ParsedRouteConfig│
                      │  │  sub-agent) ←M5│  │    │ + AgentConfig    │
                      │  └───────┬────────┘  │    │ + ToolConfig     │
                      └──────────┼───────────┘    │ + ThinkingConfig │
                                 │                 └──────────────────┘
              ┌──────────┬───────┼───────┬──────────┐
              ▼          ▼       ▼       ▼          ▼
        ┌──────────┐┌──────────┐┌──────────┐┌──────────┐┌──────────┐
        │Compatible││Anthropic ││ OpenAI   ││ Gemini   ││  Mock    │
        │(升级     ││(thinking ││Responses ││(native   ││          │
        │ tool_calls││ +sig    ││encrypted ││ thought  ││          │
        │ reason_t)││ +tools) ││ +reason) ││ Sig)     ││          │
        └──────────┘└──────────┘└──────────┘└──────────┘└──────────┘
              M2          M2         M2          M2
```

### 模块依赖关系（改造顺序）

```
orthic-providers/src/types.rs  ← M1: 一切起点
        │
        ├──→ orthic-providers/src/traits.rs (Provider trait 不变)
        │
        ├──→ orthic-providers/src/native/anthropic.rs  ← M2
        ├──→ orthic-providers/src/native/openai_responses.rs  ← M2 NEW
        ├──→ orthic-providers/src/native/gemini.rs  ← M2 NEW
        ├──→ orthic-providers/src/compatible/adapter.rs  ← M2
        │
        ├──→ orthic-gateway/src/forwarder.rs  ← M1(兼容) + M2(dispatch)
        │         │
        │         └──→ orthic-route-protocol/src/target.rs  ← M2(ProviderApiType)
        │
        ├──→ orthic-gateway/src/pipeline/handlers/*.rs  ← M1(text_content 替换)
        │         │
        │         ├──→ thinking.rs  ← M3 NEW
        │         ├──→ prompt.rs  ← M1
        │         ├──→ token_limit.rs  ← M1
        │         ├──→ guardrails/input.rs  ← M1
        │         ├──→ injection.rs  ← M1
        │         ├──→ cache/handlers.rs  ← M1
        │         └──→ billing.rs  ← M3
        │
        ├──→ orthic-gateway/src/pipeline/tokenizer.rs  ← M1
        ├──→ orthic-gateway/src/pipeline/dag/context.rs  ← M3(reasoning_tokens)
        ├──→ orthic-gateway/src/core/server/stream.rs  ← M3(SSE parsing)
        │
        └──→ orthic-storage/  ← M2(api_type) + M3(reasoning_tokens)
```

---

## 四、M1 详细实施方案（立即执行）

### 4.1 ContentBlock 枚举

```rust
// crates/orthic-providers/src/types.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        text: String,
    },
    Thinking {
        thinking: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
    },
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },
    ToolResult {
        tool_use_id: String,
        content: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        is_error: Option<bool>,
    },
    Image {
        #[serde(skip_serializing_if = "Option::is_none")]
        media_type: Option<String>,
        source: ImageSource,
    },
    /// 不透明的 provider 特有内容，原样 round-trip
    Opaque {
        provider: String,
        data: serde_json::Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ImageSource {
    Base64 { data: String },
    Url { url: String },
}
```

### 4.2 Message 改造（向后兼容 serde）

```rust
#[derive(Debug, Clone)]
pub struct Message {
    pub role: Role,
    pub content: Vec<ContentBlock>,
}

// 自定义 serde：
// Deserialize: "hello" → vec![Text("hello")]
//              [{"type":"text","text":"hello"}] → vec![Text("hello")]
// Serialize:   vec![Text("hello")] → "hello"  (单 text block 压缩为字符串)
//              vec![Text("hi"), Thinking{..}] → [...]  (多 block 保持数组)

impl Message {
    /// 构造纯文本 Message（替代现有 Message { role, content: s })
    pub fn text(role: Role, s: impl Into<String>) -> Self {
        Self { role, content: vec![ContentBlock::Text { text: s.into() }] }
    }

    /// 从多个 block 构造
    pub fn with_blocks(role: Role, blocks: Vec<ContentBlock>) -> Self {
        Self { role, content: blocks }
    }

    /// 提取拼接后的纯文本（供 tokenizer, guardrails, injection 等使用）
    pub fn text_content(&self) -> String {
        self.content.iter().filter_map(|b| match b {
            ContentBlock::Text { text } => Some(text.as_str()),
            _ => None,
        }).collect::<Vec<_>>().join("")
    }

    /// 访问原始 block 列表
    pub fn blocks(&self) -> &[ContentBlock] {
        &self.content
    }
}
```

### 4.3 Role 与 Usage 扩展

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,          // NEW: 用于 ToolResult 消息
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    #[serde(default)]
    pub cached_input_tokens: Option<u32>,
    #[serde(default)]
    pub cache_creation_input_tokens: Option<u32>,
    #[serde(default)]
    pub reasoning_tokens: Option<u32>,   // NEW
}
```

### 4.4 Gateway 迁移清单（机械替换）

所有文件均在 `crates/orthic-gateway/src/` 下：

| # | 文件 | 改动 | 方式 |
|---|------|------|------|
| 1 | `forwarder.rs:305` | `Message { role, content }` | → `Message::text(role, s)` |
| 2 | `forwarder.rs:334` | `m.content.len()` | → `m.text_content().len()` |
| 3 | `pipeline/tokenizer.rs:86` | `encode_ordinary(&msg.content)` | → `encode_ordinary(&msg.text_content())` |
| 4 | `pipeline/handlers/prompt.rs:75,114,140` | `Message { role, content }` | → `Message::text(role, s)` |
| 5 | `pipeline/handlers/prompt.rs:122` | `m.content.is_empty()` | → `m.text_content().is_empty()` |
| 6 | `pipeline/handlers/prompt.rs:279-280` | `Message { role, content }` | → `Message::text(role, s)` |
| 7 | `pipeline/handlers/token_limit.rs:58,64` | content access | → `text_content()` |
| 8 | `pipeline/handlers/token_limit.rs:124-125,146-147,160` | Message 构造 | → `Message::text()` |
| 9 | `pipeline/handlers/guardrails/input.rs:99` | `m.content.as_str()` | → `&m.text_content()` |
| 10 | `pipeline/handlers/injection.rs:48` | `m.content.as_str()` | → `&m.text_content()` |
| 11 | `pipeline/handlers/cache/handlers.rs:106,112` | `msg.content` hash | → hash `text_content()` |
| 12 | `core/server/stream.rs` | usage 解析 | 增加 `reasoning_tokens` 字段 |
| 13 | `pipeline/dag/context.rs` | 原子计数器 | 增加 `reasoning_tokens: AtomicI32` |

### 4.5 M1 验证

1. `cargo check --workspace` 编译通过
2. `cargo clippy --workspace` 无 warning
3. `cargo test --workspace` 全部通过
4. 单元测试：ContentBlock 各 variant 的 serde round-trip
5. 单元测试：Message 向后兼容（String ↔ Vec<ContentBlock>）
6. 单元测试：`text_content()` 正确拼接多 block

---

## 五、M2 详细实施方案

### 5.1 Provider API Type

```rust
// crates/orthic-route-protocol/src/target.rs

/// Provider 的 API 协议类型
/// 从 provider.provider_type 推断，或在 provider 记录中显式指定
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderApiType {
    #[default]
    ChatCompletions,         // /v1/chat/completions
    AnthropicMessages,       // /v1/messages
    OpenaiResponses,         // /v1/responses
    GeminiGenerateContent,   // /v1/models/{model}:generateContent
}

impl ProviderApiType {
    /// 从 provider_type 字符串推断
    pub fn infer(provider_type: &str) -> Self {
        match provider_type {
            "anthropic" => Self::AnthropicMessages,
            "openai_responses" => Self::OpenaiResponses,
            "gemini" => Self::GeminiGenerateContent,
            _ => Self::ChatCompletions,
        }
    }
}
```

### 5.2 Forwarder Dispatch 改造

```rust
// crates/orthic-gateway/src/forwarder.rs
// 当前：format!("{}/chat/completions", base_url)
// 改为：

let endpoint = match api_type {
    ProviderApiType::ChatCompletions => format!("{}/chat/completions", base_url),
    ProviderApiType::AnthropicMessages => format!("{}/v1/messages", base_url),
    ProviderApiType::OpenaiResponses => format!("{}/v1/responses", base_url),
    ProviderApiType::GeminiGenerateContent => {
        format!("{}/v1/models/{}:generateContent", base_url, model)
    }
};
```

### 5.3 Anthropic 适配器重写要点

**convert_request 改造**：
- `msg.blocks()` → Anthropic content array（不再是 `msg.content` 字符串）
- Text → `{"type":"text","text":"..."}`
- Thinking → `{"type":"thinking","thinking":"...","signature":"..."}`
- ToolUse → `{"type":"tool_use","id":"...","name":"...","input":{...}}`
- 检测 thinking blocks → 添加 `anthropic-beta: interleaved-thinking-2025-05-14` header

**convert_response 改造**：
- 不再 filter_map 只取 text
- 所有 block 类型都映射到 ContentBlock

**streaming 改造**：
- `content_block_start` → 识别 block type（text/thinking/tool_use）
- `content_block_delta` → 按 block type 分发 delta
- 保留完整的 block 索引和类型信息

### 5.4 新增文件

| 文件 | 说明 |
|------|------|
| `crates/orthic-providers/src/native/openai_responses.rs` | OpenAI Responses API 适配器 |
| `crates/orthic-providers/src/native/gemini.rs` | Gemini native API 适配器 |

### 5.5 DB Migration

```sql
ALTER TABLE providers ADD COLUMN api_type VARCHAR(50) DEFAULT 'chat_completions';
```

---

## 六、M3-M5 设计要点（不展开代码）

### M3：Thinking 生命周期

- 新建 `pipeline/handlers/thinking.rs` — ThinkingLifecycleHandler
- 规则：tool-call 轮保留 thinking+signature；新 user message 剥离 thinking
- Opaque 块永远 round-trip（encrypted_content, thoughtSignature）
- PipelineContext 加 `reasoning_tokens: AtomicI32`
- pricing.rs 加 reasoning token 定价

### M4：Tool 执行网关

- ChatRequest 加 `tools: Option<Vec<ToolDefinition>>`
- route-protocol 加 `ToolConfig { tools, mcp_servers, permission }`
- 借鉴 DyAgent SDK：
  - `MCPRegistry` 模式 → Rust 版 MCP tool 注册表
  - `SdkMcpTool` 模式 → tool handler 定义
  - `allowed_tools` / `disallowed_tools` → 权限控制
- 网关 tool loop：检测 ToolUse → 执行 → ToolResult → 再请求

### M5：Agent 模式

- 借鉴 DyAgent SDK：
  - `SessionManager` → Rust 版 session 生命周期管理
  - `SubAgentRunner` → 子 Agent 调度
  - `CompactorType` → 上下文压缩策略
  - `control_request/control_response` → 控制协议
- route-protocol 加 `AgentConfig { enabled, max_turns, thinking, ... }`
- Redis 存储 session 状态（复用现有 cache 层）
- SSE 事件流：tool_call_start / tool_result / thinking_delta / text_delta

---

## 七、从 DyAgent 借鉴清单

| DyAgent 模块 | Orthic 落地 | 里程碑 |
|-------------|------------|--------|
| `_generated_types.py` ContentBlock 定义 | `types.rs` ContentBlock 枚举 | M1 |
| `types.py` ModelType 枚举 | `ProviderApiType` 枚举 | M2 |
| `sdk_mcp.py` MCPRegistry + SdkMcpTool | Rust MCP tool 注册表 | M4 |
| `session_manager.py` session 生命周期 | Rust SessionManager | M5 |
| `session.py` agent loop + control protocol | Agent Orchestrator | M5 |
| `subagent_runner.py` 子 Agent 并行调度 | Sub-Agent Runner | M5 |
| `types.py` CompactorType | 上下文压缩策略 | M5 |
| `proxy_client.py` stdio JSON-RPC | Tool 执行通道 | M4 |
| agent_in_sandbox A2A 协议 | A2A 类型定义 | M6 |

---

## 八、实施顺序与依赖

```
M1: types.rs 改造
    ├──→ gateway 全量 text_content() 替换
    └──→ 编译通过 ✓

M2: 适配器升级（依赖 M1）
    ├──→ Anthropic native 重写
    ├──→ OpenAI Responses 新建
    ├──→ Gemini native 新建
    ├──→ Compatible 升级
    └──→ Forwarder dispatch + DB migration

M3: Thinking 管理（依赖 M1+M2）
    ├──→ ThinkingLifecycleHandler
    ├──→ Reasoning token 计费
    └──→ StreamTracker 升级

M4: Tool 网关（依赖 M1）
    ├──→ ChatRequest 扩展
    ├──→ MCP Registry (Rust)
    └──→ Tool loop in gateway

M5: Agent 模式（依赖 M4+M3）
    ├──→ SessionManager
    ├──→ Agent Orchestrator
    ├──→ Context Compressor
    └──→ Sub-Agent Runner
```

注意 M3 和 M4 可以并行开发（M3 偏 pipeline handler，M4 偏 request/execution）。

---

## 九、验证计划

| 里程碑 | 验证方式 |
|--------|----------|
| M1 | `cargo test/clippy --workspace` 通过；ContentBlock serde round-trip 测试 |
| M2 | Anthropic thinking 端到端 round-trip；Responses API encrypted_content 保留 |
| M3 | 多轮 tool-call 场景下 thinking 正确保留/剥离；reasoning_tokens 计费正确 |
| M4 | 配置 tool → LLM 返回 tool_call → 网关执行 → 返回最终结果 |
| M5 | Agent session 创建 → 多轮对话含 tool call → streaming 事件正确 |

---

## 十、风险与缓解

| 风险 | 缓解 |
|------|------|
| M1 Message 改造影响面大（~25 处） | 全部是机械替换 `text_content()`，风险低；先 check 后 test |
| 向后兼容：现有 API 消费者只发 string | 自定义 serde 双向兼容；单 text block 序列化回 string |
| OpenAI Responses API 需要 sticky session | M2 阶段先支持无状态（inline input array），M5 再加 session |
| Provider trait 是否需要改？ | 不改。chat/chat_stream 签名不变，conversion 在 adapter 内部 |
| Gemini API 变化快 | Opaque block 兜底：未知字段全部保存，不丢失 |
