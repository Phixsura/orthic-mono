Orthic 当前的致命问题：Thinking Content 全部丢失
现状诊断
我刚查完 Orthic 全部源码，结论：Orthic 对 Thinking Content 的支持为零。

搜索 "thinking"           → 0 个代码匹配
搜索 "reasoning"           → 0 个代码匹配
搜索 "encrypted_content"   → 0 个代码匹配
搜索 "thoughtSignature"    → 0 个代码匹配
搜索 "includeThoughts"     → 0 个代码匹配

具体来看三家模型在 Orthic 里的遭遇：

Anthropic — 主动丢弃
// orthic-providers/src/native/anthropic.rs:116-128
fn convert_response(resp: AnthropicResponse) -> ChatResponse {
    let content = resp.content.into_iter()
        .filter_map(|c| {
            if c.content_type == "text" {   // ← 只保留 text
                Some(c.text)
            } else {
                None                         // ← thinking block 直接丢弃
            }
        })
        .join("");
}

Claude 返回 [ThinkingBlock, TextBlock]，经过 Orthic 网关后变成只有 TextBlock。thinking 和 signature 全丢。多轮对话时，模型拿不到之前的 thinking 上下文，被迫重新推理。

OpenAI — 根本不支持 Responses API
// orthic-providers/src/types.rs
pub struct Message {
    pub role: Role,
    pub content: String,     // ← 纯字符串，没有 content blocks
}

Orthic 只支持 Chat Completions API 格式。按文章所说，OpenAI 已经放弃 Chat Completions API，reasoning 模型的 encrypted_content 在 Chat Completions 格式里无法承载。也就是说，所有 o1/o3/GPT-5 的推理能力，经过 Orthic 都是残废的。

Gemini — 兼容层抹平一切
Orthic 用 OpenAI 兼容接口调 Gemini。文章明确说了：

套一层 OpenAI 兼容接口会丢失 thinking content，因为兼容层根本没有这个字段的映射

Gemini 的 thoughtSignature 挂在 tool call 的 parts 里面，结构非常特殊。OpenAI 兼容层不可能映射这个。

影响量化
文章给出的数据：

正确处理 Thinking Content → 多轮推理效果提升 10%+（绝对值）
不处理 Thinking Content → 模型被迫每轮重新推理，token 浪费巨大
换句话说，Orthic 的每一个客户，用任何 Thinking 模型，效果都比直连差 10%+，而且多交了大量无效 token 的钱。作为企业级 LLM 网关，这是一个产品级缺陷。

文章给 Orthic 的 5 个具体启发
启发 1：内部协议必须升级（P0 紧急）
文章说得很清楚：统一到 OpenAI Chat Completions 格式已经过时了。

Orthic 需要一个超集内部协议，能承载所有厂商的 thinking content：

// orthic-providers/src/types.rs — 需要的改动

/// 内容块：统一所有厂商的 thinking 表达
#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum ContentBlock {
    #[serde(rename = "text")]
    Text { text: String },

    #[serde(rename = "thinking")]
    Thinking {
        thinking: String,
        // Claude: signature 字段
        #[serde(skip_serializing_if = "Option::is_none")]
        signature: Option<String>,
        // Gemini: thoughtSignature 附着在 tool call 上
        #[serde(skip_serializing_if = "Option::is_none")]
        thought_signature: Option<String>,
    },

    #[serde(rename = "reasoning")]
    Reasoning {
        // OpenAI: 加密的推理内容，原样传回
        encrypted_content: String,
        // OpenAI: reasoning summary (可读)
        #[serde(skip_serializing_if = "Option::is_none")]
        summary: Option<String>,
    },

    #[serde(rename = "tool_use")]
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
        // Gemini: signature 挂在 tool call 上
        #[serde(skip_serializing_if = "Option::is_none")]
        thought_signature: Option<String>,
    },

    #[serde(rename = "tool_result")]
    ToolResult {
        tool_use_id: String,
        content: String,
    },
}

/// Message 从 String 升级为 ContentBlock 数组
pub struct Message {
    pub role: Role,
    pub content: Vec<ContentBlock>,  // ← 关键改动
}

启发 2：三家 Provider 需要各自的 Native 适配（P0）
文章的核心结论是：不能用兼容层，必须用 Native API。

厂商	Orthic 现状	应该做的
OpenAI	Chat Completions 兼容格式	切换到 Responses API，支持 encrypted_content
Gemini	OpenAI 兼容层代理	切换到 Native Gemini API (generateContent)
Claude	Native 但丢弃 thinking	保留 thinking + signature，加 interleaved thinking beta header
DeepSeek	OpenAI 兼容透传	透传 OK，但需要实现 thinking content 生命周期管理
这意味着 orthic-providers 需要从 2 个实现（Compatible + Anthropic Native）扩展到至少 4 个 Native 实现。

crates/orthic-providers/src/
├── native/
│   ├── anthropic.rs      # 已有，需要修复 thinking 处理
│   ├── openai.rs         # 新增：Responses API
│   └── gemini.rs         # 新增：Native Gemini API
├── compatible/
│   └── adapter.rs        # 保留：给 DeepSeek/Qwen 等用

启发 3：Thinking Content 生命周期管理（P0）
文章引用 DeepSeek V3.2 论文的结论：

Tool call 轮次：保留 thinking content
新 User message：清理历史 thinking content

这个逻辑应该在 Orthic 的 pipeline handler 中实现：

// 新增 handler: ThinkingContentHandler
// pipeline phase: pre_request（在 AuthHandler 之后、转发之前）

impl Handler<PipelineContext> for ThinkingContentHandler {
    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let messages = ctx.request_messages();

        // 检测最后一条消息类型
        let last_msg = messages.last();
        match last_msg.map(|m| &m.role) {
            Some(Role::User) => {
                // 新 user message → 清理历史 thinking blocks
                // 但保留 tool call 历史
                strip_thinking_from_history(messages);
            }
            Some(Role::Tool) => {
                // tool result → 保留所有 thinking blocks
                // 模型需要接着之前的推理继续
            }
            _ => {}
        }
        Ok(())
    }
}

但有一个关键问题：Orthic 是无状态网关，它不管理多轮对话状态。客户端自己拼 messages。那 Orthic 能做什么？

两个选择：

方案 A — 透明代理模式（最小改动）： Orthic 确保 thinking content 在输入/输出中完整透传，生命周期管理交给客户端。这需要：

输出不丢弃 thinking blocks（当前的 bug）
输入能接受 thinking blocks（当前的 Message 类型限制）
方案 B — 智能管理模式（增值功能）： Orthic 在 pipeline 中自动管理 thinking 生命周期。这是产品差异化的机会 — 客户端不需要理解每家厂商的 thinking 规则，Orthic 自动处理。

启发 4：Thinking Token 的计费独立追踪（P1）
文章没有明说，但隐含了一个重要细节：thinking tokens 的定价可能不同。

// orthic-gateway/src/core/server/stream.rs
// 当前只追踪 input_tokens + output_tokens

// 需要扩展：
pub struct UsageTracking {
    input_tokens: AtomicI32,
    output_tokens: AtomicI32,
    reasoning_tokens: AtomicI32,      // 新增：推理 token
    cached_tokens: AtomicI32,          // 新增：缓存命中 token
}

各家的 thinking token 计费字段：

OpenAI: output_tokens_details.reasoning_tokens
Gemini: usageMetadata.thoughtsTokenCount
Claude: thinking tokens 按 output token 计费
Orthic 的 BillingHandler 需要区分这些，否则账单不准确。

启发 5：Prompt Caching 与 Thinking 的交叉（P1）
文章预告了下一篇："基于多模型，如何做好 prompt caching？"

这跟 Orthic 的 CacheLookupHandler / CacheStoreHandler 直接相关。当前的缓存策略是基于完整请求 hash 的精确匹配。但在 thinking 模型下：

OpenAI: encrypted_content 是加密的，内容每次不同，不能用来做 cache key
Claude: 有专门的 prompt caching（cache_creation_input_tokens），Orthic 需要传递 cache control headers
Gemini: thoughtSignature 是签名，需要原样传回，不能缓存替换
Orthic 的缓存逻辑需要感知 thinking content，在计算 cache key 时排除不稳定字段。

优先级排序（结合文章 + Orthic 现状）
优先级	任务	原因	工作量
P0	修复 Anthropic 适配器：停止丢弃 thinking blocks	当前在线 bug，所有 Claude 用户受影响	小
P0	Message 类型从 String 升级到 Vec<ContentBlock>	所有后续改动的前置依赖	中
P0	新增 OpenAI Responses API 适配器	OpenAI 已放弃 Chat Completions，GPT-5 需要	大
P0	新增 Gemini Native API 适配器	兼容层无法传递 thoughtSignature	大
P1	Thinking token 独立计费	账单准确性	小
P1	Thinking 生命周期管理 handler	产品差异化，客户不需要自己管理	中
P2	Prompt caching 适配各家机制	成本优化	大
一句话总结
这篇文章揭示的不是"可以借鉴"的优化，而是 Orthic 正在犯的错误。 作为企业级 LLM 网关，Orthic 当前把所有模型的 thinking content 全部丢弃，等于让客户用了网关之后模型效果反而变差了 10%+。Message 类型从 String 升级为 Vec<ContentBlock> 是最紧急的改动——它是修复所有问题的前置条件，也是 Orthic 从"OpenAI 兼容网关"进化为"全模型企业网关"的架构拐点。
