//! Token counting using tiktoken BPE tokenizer.
//!
//! Provides accurate token counting for billing pre-authorization.
//! Uses the same tokenizers as OpenAI models.

use once_cell::sync::Lazy;
use orthic_providers::{ContentBlock, ToolResultContent, UniversalMessage};
use std::collections::HashMap;
use tiktoken_rs::{cl100k_base, o200k_base, CoreBPE};

/// Fixed token estimate per image. Rough median for typical images
/// across providers (OpenAI uses 85-1105 depending on resolution).
const TOKENS_PER_IMAGE: i32 = 765;

/// Model to encoding mapping.
/// - cl100k_base: GPT-4, GPT-3.5-turbo, text-embedding-ada-002
/// - o200k_base: GPT-4o, GPT-4o-mini
static MODEL_ENCODINGS: Lazy<HashMap<&'static str, EncodingType>> = Lazy::new(|| {
    let mut m = HashMap::new();
    // GPT-4o family
    m.insert("gpt-4o", EncodingType::O200k);
    m.insert("gpt-4o-mini", EncodingType::O200k);
    m.insert("gpt-4o-2024-05-13", EncodingType::O200k);
    m.insert("gpt-4o-2024-08-06", EncodingType::O200k);
    m.insert("gpt-4o-2024-11-20", EncodingType::O200k);
    m.insert("gpt-4o-mini-2024-07-18", EncodingType::O200k);
    // GPT-4 family
    m.insert("gpt-4", EncodingType::Cl100k);
    m.insert("gpt-4-turbo", EncodingType::Cl100k);
    m.insert("gpt-4-turbo-preview", EncodingType::Cl100k);
    m.insert("gpt-4-0125-preview", EncodingType::Cl100k);
    m.insert("gpt-4-1106-preview", EncodingType::Cl100k);
    m.insert("gpt-4-vision-preview", EncodingType::Cl100k);
    m.insert("gpt-4-32k", EncodingType::Cl100k);
    // GPT-3.5 family
    m.insert("gpt-3.5-turbo", EncodingType::Cl100k);
    m.insert("gpt-3.5-turbo-16k", EncodingType::Cl100k);
    m.insert("gpt-3.5-turbo-0125", EncodingType::Cl100k);
    m.insert("gpt-3.5-turbo-1106", EncodingType::Cl100k);
    // o1 family (uses o200k_base)
    m.insert("o1", EncodingType::O200k);
    m.insert("o1-preview", EncodingType::O200k);
    m.insert("o1-mini", EncodingType::O200k);
    // o3 family (uses o200k_base)
    m.insert("o3", EncodingType::O200k);
    m.insert("o3-mini", EncodingType::O200k);
    // GPT-4.1 / GPT-4.5 (uses o200k_base per OpenAI)
    m.insert("gpt-4.1", EncodingType::O200k);
    m.insert("gpt-4.1-mini", EncodingType::O200k);
    m.insert("gpt-4.1-nano", EncodingType::O200k);
    m.insert("gpt-4.5", EncodingType::O200k);
    m.insert("gpt-4.5-preview", EncodingType::O200k);
    // DeepSeek models (uses cl100k compatible)
    m.insert("deepseek-chat", EncodingType::Cl100k);
    m.insert("deepseek-coder", EncodingType::Cl100k);
    // Claude models (approximate with cl100k — Claude uses its own tokenizer)
    m.insert("claude-3-opus", EncodingType::Cl100k);
    m.insert("claude-3-sonnet", EncodingType::Cl100k);
    m.insert("claude-3-haiku", EncodingType::Cl100k);
    m.insert("claude-3.5-sonnet", EncodingType::Cl100k);
    // Gemini models use SentencePiece; cl100k is an approximation
    m.insert("gemini-1.5-pro", EncodingType::Cl100k);
    m.insert("gemini-1.5-flash", EncodingType::Cl100k);
    m.insert("gemini-2.0-flash", EncodingType::Cl100k);
    m.insert("gemini-2.5-pro", EncodingType::Cl100k);
    m.insert("gemini-2.5-flash", EncodingType::Cl100k);
    m
});

/// Cached tokenizers for reuse.
static CL100K_BPE: Lazy<CoreBPE> = Lazy::new(|| cl100k_base().expect("failed to load cl100k_base"));
static O200K_BPE: Lazy<CoreBPE> = Lazy::new(|| o200k_base().expect("failed to load o200k_base"));

#[derive(Clone, Copy)]
enum EncodingType {
    Cl100k,
    O200k,
}

/// Token counter using tiktoken.
pub struct Tokenizer;

impl Tokenizer {
    /// Count tokens for a list of messages.
    ///
    /// Uses the appropriate tokenizer based on model name.
    /// Falls back to cl100k_base for unknown models.
    pub fn count_message_tokens(messages: &[UniversalMessage], model: &str) -> i32 {
        let bpe = Self::get_bpe(model);

        // Token overhead per message (role, content separators)
        // OpenAI uses ~4 tokens per message for formatting
        const TOKENS_PER_MESSAGE: i32 = 4;
        // Additional tokens for the overall prompt format
        const TOKENS_OVERHEAD: i32 = 3;

        let mut total = TOKENS_OVERHEAD;

        for msg in messages {
            total += TOKENS_PER_MESSAGE;
            // Count role tokens (role is short, typically 1 token)
            let role_str = match msg.role {
                orthic_providers::Role::System => "system",
                orthic_providers::Role::User | orthic_providers::Role::Tool => "user",
                orthic_providers::Role::Assistant => "assistant",
            };
            total += bpe.encode_ordinary(role_str).len() as i32;

            // Count tokens from all content blocks
            for block in &msg.content {
                match block {
                    ContentBlock::Text { text, .. } => {
                        total += bpe.encode_ordinary(text).len() as i32;
                    }
                    ContentBlock::Thinking { thinking, .. } => {
                        total += bpe.encode_ordinary(thinking).len() as i32;
                    }
                    ContentBlock::ToolUse { name, input, .. } => {
                        total += bpe.encode_ordinary(name).len() as i32;
                        let args = input.to_string();
                        total += bpe.encode_ordinary(&args).len() as i32;
                    }
                    ContentBlock::ToolResult { content, .. } => {
                        for c in content {
                            match c {
                                ToolResultContent::Text { text } => {
                                    total += bpe.encode_ordinary(text).len() as i32;
                                }
                                ToolResultContent::Image { .. } => {
                                    total += TOKENS_PER_IMAGE;
                                }
                            }
                        }
                    }
                    ContentBlock::Image { .. } => {
                        total += TOKENS_PER_IMAGE;
                    }
                    _ => {}
                }
            }
        }

        total
    }

    /// Count tokens for a single string.
    pub fn count_tokens(text: &str, model: &str) -> i32 {
        let bpe = Self::get_bpe(model);
        bpe.encode_ordinary(text).len() as i32
    }

    /// Get the appropriate BPE tokenizer for a model.
    fn get_bpe(model: &str) -> &'static CoreBPE {
        // Try exact match first
        if let Some(encoding) = MODEL_ENCODINGS.get(model) {
            return match encoding {
                EncodingType::Cl100k => &CL100K_BPE,
                EncodingType::O200k => &O200K_BPE,
            };
        }

        // Try prefix match for versioned models
        let model_lower = model.to_lowercase();
        if model_lower.starts_with("gpt-4o")
            || model_lower.starts_with("gpt-4.1")
            || model_lower.starts_with("gpt-4.5")
            || model_lower.starts_with("o1")
            || model_lower.starts_with("o3")
        {
            return &O200K_BPE;
        }
        if model_lower.starts_with("gpt-4") || model_lower.starts_with("gpt-3.5") {
            return &CL100K_BPE;
        }

        // Default to cl100k_base (most compatible).
        // Gemini models use SentencePiece and cl100k is an approximation.
        &CL100K_BPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orthic_providers::Role;

    #[test]
    fn test_count_tokens_simple() {
        let tokens = Tokenizer::count_tokens("Hello, world!", "gpt-4");
        assert!(tokens > 0);
        assert!(tokens < 10); // Should be around 4 tokens
    }

    #[test]
    fn test_count_message_tokens() {
        let messages = vec![
            UniversalMessage::text(Role::User, "Hello!"),
            UniversalMessage::text(Role::Assistant, "Hi there! How can I help you today?"),
        ];

        let tokens = Tokenizer::count_message_tokens(&messages, "gpt-4");
        assert!(tokens > 10);
        assert!(tokens < 50);
    }

    #[test]
    fn test_different_models() {
        let text = "Hello, this is a test message.";
        let gpt4_tokens = Tokenizer::count_tokens(text, "gpt-4");
        let gpt4o_tokens = Tokenizer::count_tokens(text, "gpt-4o");

        // Both should count tokens, may differ slightly due to different encodings
        assert!(gpt4_tokens > 0);
        assert!(gpt4o_tokens > 0);
    }

    #[test]
    fn test_unknown_model_fallback() {
        let tokens = Tokenizer::count_tokens("Test", "unknown-model");
        assert!(tokens > 0);
    }
}
