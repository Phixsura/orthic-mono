//! Tokenizer handler for counting tokens.

use crate::pipeline::dag::{Handler, OrthicError, PipelineContext};
use crate::pipeline::Tokenizer;
use async_trait::async_trait;
use orthic_telemetry::debug_;

/// Default max tokens if not specified in request.
const DEFAULT_MAX_TOKENS: i32 = 1024;

/// Handler for counting input tokens and estimating output tokens.
pub struct TokenizerHandler;

impl TokenizerHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TokenizerHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Handler<PipelineContext> for TokenizerHandler {
    fn name(&self) -> &'static str {
        "tokenizer"
    }

    async fn handle(&self, ctx: &PipelineContext) -> Result<(), OrthicError> {
        debug_!(logid = %ctx.logid, "tokenizer handler started");

        let request = ctx
            .request()
            .ok_or_else(|| OrthicError::internal("request not set"))?;

        let auth = ctx
            .auth()
            .ok_or_else(|| OrthicError::internal("auth context not set"))?;

        let model = &auth.target.model;

        // Count input tokens
        let input_tokens = Tokenizer::count_message_tokens(&request.messages, model);

        // Estimate output tokens from max_tokens
        let output_tokens = request
            .max_tokens
            .map(|t| t as i32)
            .unwrap_or(DEFAULT_MAX_TOKENS);

        ctx.set_estimated_tokens(input_tokens, output_tokens);

        debug_!(
            logid = %ctx.logid,
            input_tokens = input_tokens,
            estimated_output_tokens = output_tokens,
            "token count completed"
        );

        Ok(())
    }

    fn required(&self) -> bool {
        // Token counting failure shouldn't block the request
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handler_name() {
        let handler = TokenizerHandler::default();
        assert_eq!(handler.name(), "tokenizer");
    }

    #[test]
    fn test_handler_not_required() {
        let handler = TokenizerHandler::default();
        assert!(
            !handler.required(),
            "TokenizerHandler should be non-required"
        );
    }

    #[test]
    fn test_default_max_tokens() {
        assert_eq!(DEFAULT_MAX_TOKENS, 1024);
    }
}
