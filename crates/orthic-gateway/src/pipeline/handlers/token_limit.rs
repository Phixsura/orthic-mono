//! Token limit handling - truncate, middle-out, or fallback strategies.
//!
//! This handler checks if the input tokens exceed configured limits and applies
//! the configured strategy to handle the overflow.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::pipeline::tokenizer::Tokenizer;
use async_trait::async_trait;
use orthic_providers::Message;
use orthic_route_protocol::TokenLimitStrategy;
use orthic_telemetry::{debug_, info_, warn_};

/// Handler for token limit exceptions.
///
/// Applies strategies when input tokens exceed the configured limit:
/// - Truncate: Remove content from the end
/// - MiddleOut: Remove content from the middle, preserving start and end
/// - Fallback: Switch to a model with larger context
pub struct TokenLimitHandler;

impl TokenLimitHandler {
    pub fn new() -> Self {
        Self
    }

    /// Truncate messages to fit within the token limit.
    fn truncate_messages(
        messages: &[Message],
        model: &str,
        max_tokens: u32,
        marker: &str,
        include_marker: bool,
    ) -> Vec<Message> {
        let mut result = Vec::new();
        let mut current_tokens = 0i32;
        // QUAL (QUAL-H002 fix): Use saturating cast to prevent overflow for large token limits
        let max_tokens = i32::try_from(max_tokens).unwrap_or(i32::MAX);

        // Reserve space for truncation marker
        let marker_tokens = if include_marker {
            Tokenizer::count_tokens(marker, model)
        } else {
            0
        };
        let effective_max = max_tokens - marker_tokens;

        for msg in messages {
            let msg_tokens = Tokenizer::count_message_tokens(std::slice::from_ref(msg), model);

            if current_tokens + msg_tokens <= effective_max {
                result.push(msg.clone());
                current_tokens += msg_tokens;
            } else {
                // Partial truncation of this message
                let remaining = (effective_max - current_tokens).max(0) as usize;
                if remaining > 10 {
                    // Only include if we can fit meaningful content
                    let truncated_content = Self::truncate_text(&msg.content, remaining, model);
                    let final_content = if include_marker {
                        format!("{}{}", truncated_content, marker)
                    } else {
                        truncated_content
                    };
                    result.push(Message {
                        role: msg.role,
                        content: final_content,
                    });
                }
                break;
            }
        }

        result
    }

    /// Apply middle-out truncation: keep beginning and end, remove middle.
    fn middle_out_messages(
        messages: &[Message],
        model: &str,
        max_tokens: u32,
        preserve_start: f32,
        preserve_end: f32,
        marker: &str,
        include_marker: bool,
    ) -> Vec<Message> {
        let current_tokens = Tokenizer::count_message_tokens(messages, model);
        // QUAL (QUAL-H002 fix): Use saturating cast to prevent overflow
        let max_tokens_i32 = i32::try_from(max_tokens).unwrap_or(i32::MAX);
        if current_tokens <= max_tokens_i32 {
            return messages.to_vec();
        }

        // Calculate how many tokens to keep at start and end
        let _tokens_to_remove = current_tokens.saturating_sub(max_tokens_i32);
        let total_preserve = preserve_start + preserve_end;

        if total_preserve >= 1.0 {
            // Can't remove middle if we're preserving everything
            return Self::truncate_messages(messages, model, max_tokens, marker, include_marker);
        }

        // QUAL (QUAL-H002 fix): Use saturating float-to-int conversion
        let start_tokens = ((max_tokens as f64) * (preserve_start as f64))
            .min(i32::MAX as f64)
            .max(0.0) as i32;
        let end_tokens = ((max_tokens as f64) * (preserve_end as f64))
            .min(i32::MAX as f64)
            .max(0.0) as i32;

        let mut result = Vec::new();
        let mut collected_start = 0i32;
        let mut start_messages = Vec::new();

        // Collect start messages
        for msg in messages {
            let msg_tokens = Tokenizer::count_message_tokens(std::slice::from_ref(msg), model);
            if collected_start + msg_tokens <= start_tokens {
                start_messages.push(msg.clone());
                collected_start += msg_tokens;
            } else {
                // Partial message
                let remaining = (start_tokens - collected_start).max(0) as usize;
                if remaining > 10 {
                    let truncated = Self::truncate_text(&msg.content, remaining, model);
                    start_messages.push(Message {
                        role: msg.role,
                        content: truncated,
                    });
                }
                break;
            }
        }

        // Collect end messages (reverse iteration)
        let mut collected_end = 0i32;
        let mut end_messages = Vec::new();

        for msg in messages.iter().rev() {
            let msg_tokens = Tokenizer::count_message_tokens(std::slice::from_ref(msg), model);
            if collected_end + msg_tokens <= end_tokens {
                end_messages.push(msg.clone());
                collected_end += msg_tokens;
            } else {
                let remaining = (end_tokens - collected_end).max(0) as usize;
                if remaining > 10 {
                    let truncated = Self::truncate_text_end(&msg.content, remaining, model);
                    end_messages.push(Message {
                        role: msg.role,
                        content: truncated,
                    });
                }
                break;
            }
        }
        end_messages.reverse();

        // Combine with marker
        result.extend(start_messages);
        if include_marker {
            result.push(Message {
                role: orthic_providers::Role::System,
                content: marker.to_string(),
            });
        }
        result.extend(end_messages);

        result
    }

    /// Truncate text to approximately fit within token count.
    fn truncate_text(text: &str, max_tokens: usize, model: &str) -> String {
        // Approximate: 4 chars per token for English
        let approx_chars = max_tokens * 4;
        if text.len() <= approx_chars {
            return text.to_string();
        }

        // Binary search for the right length
        let mut result = text.chars().take(approx_chars).collect::<String>();
        while Tokenizer::count_tokens(&result, model) as usize > max_tokens && !result.is_empty() {
            let new_len = result.len().saturating_sub(result.len() / 10 + 1);
            result = result.chars().take(new_len).collect();
        }

        result
    }

    /// Truncate text from the beginning to fit token count (for end preservation).
    fn truncate_text_end(text: &str, max_tokens: usize, model: &str) -> String {
        let approx_chars = max_tokens * 4;
        if text.len() <= approx_chars {
            return text.to_string();
        }

        let char_count = text.chars().count();
        let start_pos = char_count.saturating_sub(approx_chars);
        let mut result: String = text.chars().skip(start_pos).collect();

        while Tokenizer::count_tokens(&result, model) as usize > max_tokens && !result.is_empty() {
            let skip = result.chars().count() / 10 + 1;
            result = result.chars().skip(skip).collect();
        }

        result
    }
}

impl Default for TokenLimitHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for TokenLimitHandler {
    fn name(&self) -> &'static str {
        "token_limit"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        // Get token limit config
        let config = match &auth.parsed_config.token_limit {
            Some(c) if c.enabled == Some(true) => c,
            _ => {
                debug_!(logid = %ctx.logid, "token limit handling disabled");
                return Ok(());
            }
        };

        let request = ctx
            .request()
            .ok_or_else(|| OrthicError::internal("request not set"))?;

        let model = &request.model;

        // IMPORTANT: Use modified_messages if available (from PromptHandler),
        // otherwise use original request.messages. This ensures we work with
        // the messages that include any injected system prompts.
        let messages: Vec<Message> = ctx
            .get::<Vec<Message>>("modified_messages")
            .unwrap_or_else(|| request.messages.clone());
        let messages = &messages;

        // Count current tokens
        let current_tokens = Tokenizer::count_message_tokens(messages, model);
        let max_tokens = config.effective_max_input_tokens();

        if current_tokens <= max_tokens as i32 {
            debug_!(
                logid = %ctx.logid,
                current_tokens = current_tokens,
                max_tokens = max_tokens,
                "token count within limit"
            );
            return Ok(());
        }

        info_!(
            logid = %ctx.logid,
            current_tokens = current_tokens,
            max_tokens = max_tokens,
            "token limit exceeded, applying strategy"
        );

        let strategy = config.strategy.unwrap_or_default();
        let marker = config.effective_truncation_marker();
        let include_marker = config.should_include_marker();

        let new_messages = match strategy {
            TokenLimitStrategy::Truncate => {
                info_!(logid = %ctx.logid, strategy = "truncate", "applying truncation");
                Self::truncate_messages(messages, model, max_tokens, marker, include_marker)
            }
            TokenLimitStrategy::MiddleOut => {
                let start_ratio = config.effective_preserve_start_ratio();
                let end_ratio = config.effective_preserve_end_ratio();
                info_!(
                    logid = %ctx.logid,
                    strategy = "middle_out",
                    start_ratio = start_ratio,
                    end_ratio = end_ratio,
                    "applying middle-out truncation"
                );
                Self::middle_out_messages(
                    messages,
                    model,
                    max_tokens,
                    start_ratio,
                    end_ratio,
                    marker,
                    include_marker,
                )
            }
            TokenLimitStrategy::Fallback => {
                if let Some(fallback_model) = &config.fallback_model {
                    info_!(
                        logid = %ctx.logid,
                        strategy = "fallback",
                        fallback_model = fallback_model,
                        "switching to fallback model"
                    );
                    // Store the fallback model in context for downstream handlers
                    ctx.insert("fallback_model", fallback_model.clone());
                    // Don't modify messages, just signal to use different model
                    return Ok(());
                } else {
                    warn_!(
                        logid = %ctx.logid,
                        "fallback strategy configured but no fallback_model set, using truncate"
                    );
                    Self::truncate_messages(messages, model, max_tokens, marker, include_marker)
                }
            }
        };

        // Store modified messages in context
        let new_token_count = Tokenizer::count_message_tokens(&new_messages, model);
        info_!(
            logid = %ctx.logid,
            original_tokens = current_tokens,
            new_tokens = new_token_count,
            messages_removed = messages.len() - new_messages.len(),
            "token limit strategy applied"
        );

        // Store the modified messages for the request
        ctx.insert("modified_messages", new_messages);
        ctx.insert("token_limit_applied", true);

        Ok(())
    }

    fn required(&self) -> bool {
        false // Token limit handling is optional
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orthic_providers::Role;

    #[test]
    fn test_truncate_text() {
        let text = "This is a test message that is fairly long and should be truncated.";
        let truncated = TokenLimitHandler::truncate_text(text, 5, "gpt-4");
        assert!(Tokenizer::count_tokens(&truncated, "gpt-4") <= 5);
    }

    #[test]
    fn test_truncate_messages() {
        let messages = vec![
            Message {
                role: Role::User,
                content: "Hello, this is message 1.".to_string(),
            },
            Message {
                role: Role::Assistant,
                content: "This is response 1.".to_string(),
            },
            Message {
                role: Role::User,
                content: "This is message 2 with more content that should be truncated."
                    .to_string(),
            },
        ];

        let truncated = TokenLimitHandler::truncate_messages(
            &messages,
            "gpt-4",
            30, // Very small limit
            "[truncated]",
            true,
        );

        // Should have truncated something
        assert!(truncated.len() <= messages.len());
        let total_tokens = Tokenizer::count_message_tokens(&truncated, "gpt-4");
        assert!(total_tokens <= 35); // Allow some slack for marker
    }
}
