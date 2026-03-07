//! Token limit configuration for handling requests that exceed context limits.
//!
//! Provides strategies for handling requests where input tokens exceed model limits:
//! - Truncate: Cut off excess content
//! - MiddleOut: Keep beginning and end, remove middle
//! - Fallback: Switch to a model with larger context

use serde::{Deserialize, Serialize};

/// Token limit handling configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenLimitConfig {
    /// Whether token limit handling is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Strategy for handling token limit exceptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<TokenLimitStrategy>,

    /// Maximum input tokens allowed (before strategy kicks in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_input_tokens: Option<u32>,

    /// Maximum output tokens to request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,

    /// Fallback model to use when strategy is Fallback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_model: Option<String>,

    /// For MiddleOut strategy: ratio of tokens to preserve at start (0.0-1.0).
    /// Default: 0.3 (30% at start, 30% at end, 40% removed from middle)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserve_start_ratio: Option<f32>,

    /// For MiddleOut strategy: ratio of tokens to preserve at end (0.0-1.0).
    /// If not set, uses same value as preserve_start_ratio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preserve_end_ratio: Option<f32>,

    /// Whether to include a marker when content is truncated.
    /// Default: true
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_truncation_marker: Option<bool>,

    /// Custom truncation marker text.
    /// Default: "[...content truncated...]"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncation_marker: Option<String>,
}

/// Token limit handling strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TokenLimitStrategy {
    /// Truncate content from the end to fit within limits.
    #[default]
    Truncate,

    /// Remove content from the middle, preserving start and end.
    /// Good for conversations where recent and initial context matter most.
    MiddleOut,

    /// Switch to a fallback model with larger context window.
    /// Requires fallback_model to be configured.
    Fallback,
}

impl TokenLimitConfig {
    /// Get the effective max input tokens (default: 128k).
    pub fn effective_max_input_tokens(&self) -> u32 {
        self.max_input_tokens.unwrap_or(128_000)
    }

    /// Get the effective preserve start ratio (default: 0.3, clamped to 0.0-1.0).
    pub fn effective_preserve_start_ratio(&self) -> f32 {
        let r = self.preserve_start_ratio.unwrap_or(0.3);
        if r.is_finite() {
            r.clamp(0.0, 1.0)
        } else {
            0.3
        }
    }

    /// Get the effective preserve end ratio (default: same as start, clamped to 0.0-1.0).
    pub fn effective_preserve_end_ratio(&self) -> f32 {
        let r = self
            .preserve_end_ratio
            .unwrap_or_else(|| self.effective_preserve_start_ratio());
        if r.is_finite() {
            r.clamp(0.0, 1.0)
        } else {
            0.3
        }
    }

    /// Get the effective truncation marker.
    pub fn effective_truncation_marker(&self) -> &str {
        self.truncation_marker
            .as_deref()
            .unwrap_or("[...content truncated...]")
    }

    /// Whether to include truncation marker (default: true).
    pub fn should_include_marker(&self) -> bool {
        self.include_truncation_marker.unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_limit_config_parse() {
        let yaml = r#"
enabled: true
strategy: middle_out
max_input_tokens: 100000
max_output_tokens: 4096
preserve_start_ratio: 0.4
preserve_end_ratio: 0.3
"#;
        let config: TokenLimitConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.enabled, Some(true));
        assert_eq!(config.strategy, Some(TokenLimitStrategy::MiddleOut));
        assert_eq!(config.max_input_tokens, Some(100000));
        assert_eq!(config.effective_preserve_start_ratio(), 0.4);
        assert_eq!(config.effective_preserve_end_ratio(), 0.3);
    }

    #[test]
    fn test_fallback_strategy() {
        let yaml = r#"
enabled: true
strategy: fallback
fallback_model: "gpt-4-turbo-128k"
"#;
        let config: TokenLimitConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.strategy, Some(TokenLimitStrategy::Fallback));
        assert_eq!(config.fallback_model, Some("gpt-4-turbo-128k".to_string()));
    }

    #[test]
    fn test_defaults() {
        let config = TokenLimitConfig {
            enabled: Some(true),
            strategy: None,
            max_input_tokens: None,
            max_output_tokens: None,
            fallback_model: None,
            preserve_start_ratio: None,
            preserve_end_ratio: None,
            include_truncation_marker: None,
            truncation_marker: None,
        };

        assert_eq!(config.effective_max_input_tokens(), 128_000);
        assert_eq!(config.effective_preserve_start_ratio(), 0.3);
        assert_eq!(config.effective_preserve_end_ratio(), 0.3);
        assert!(config.should_include_marker());
        assert_eq!(
            config.effective_truncation_marker(),
            "[...content truncated...]"
        );
    }
}
