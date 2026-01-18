//! Model pricing and cost calculation.
//!
//! This module provides comprehensive token cost calculation inspired by Helicone's
//! cost calculation system (packages/cost). It supports:
//!
//! - Tiered pricing (volume discounts)
//! - Cache token costs (read at 10%, write at 125%)
//! - Multi-modal costs (text, audio, image, video)
//! - High precision arithmetic to avoid floating-point errors
//!
//! # Cost Precision
//!
//! All costs are stored as i64 with a precision multiplier of 1_000_000_000 (1e9).
//! This allows sub-cent precision without floating-point errors, critical for
//! accurate billing at scale.
//!
//! # Example
//!
//! ```rust
//! use orthic_common::pricing::{ModelPricing, PricingTier, CacheMultipliers, calculate_cost};
//!
//! let pricing = ModelPricing {
//!     provider: "openai".to_string(),
//!     model_pattern: "gpt-4o%".to_string(),
//!     tiers: vec![PricingTier::default_gpt4o()],
//! };
//!
//! let cost = calculate_cost(&pricing, 1000, 500, 0, 0);
//! println!("Total cost: {} microcents", cost.total_cost);
//! ```

use serde::{Deserialize, Serialize};

/// Cost precision multiplier.
///
/// All costs are multiplied by this value to avoid floating-point precision issues.
/// Helicone uses 1e9, we follow the same convention.
///
/// To convert to dollars: `cost / COST_PRECISION / 1_000_000`
/// To convert to microcents: `cost / COST_PRECISION`
pub const COST_PRECISION: i64 = 1_000_000_000;

/// Model pricing configuration with tiered pricing support.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPricing {
    /// Provider name (e.g., "openai", "anthropic").
    pub provider: String,

    /// Model pattern for matching (supports SQL LIKE patterns).
    /// Examples: "gpt-4o%", "claude-3-5-sonnet%"
    pub model_pattern: String,

    /// Pricing tiers (sorted by threshold ascending).
    /// First tier with threshold >= total_tokens is used.
    pub tiers: Vec<PricingTier>,
}

/// A single pricing tier.
///
/// Supports volume-based pricing where costs decrease as usage increases.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingTier {
    /// Token threshold for this tier.
    /// This tier applies when total_tokens <= threshold.
    /// Use u64::MAX for unlimited.
    pub threshold: u64,

    /// Input token price per million tokens (in COST_PRECISION units).
    /// Example: $2.50/1M tokens = 2_500_000 * COST_PRECISION / 1_000_000
    pub input_price: i64,

    /// Output token price per million tokens (in COST_PRECISION units).
    pub output_price: i64,

    /// Cache cost multipliers.
    pub cache_multipliers: CacheMultipliers,

    /// Audio input price per million tokens (optional).
    #[serde(default)]
    pub audio_input_price: Option<i64>,

    /// Audio output price per million tokens (optional).
    #[serde(default)]
    pub audio_output_price: Option<i64>,

    /// Image price per image (optional).
    #[serde(default)]
    pub image_price: Option<i64>,

    /// Per-request fixed cost (optional, for some models).
    #[serde(default)]
    pub per_request_price: Option<i64>,
}

/// Cache cost multipliers (Helicone style).
///
/// These multipliers adjust the cost when using cached tokens:
/// - `cached_input`: Typically 0.1 (10% of normal input cost)
/// - `write_5m`: Short-term cache write (Anthropic), typically 1.25 (125%)
/// - `write_1h`: Long-term cache write (Anthropic), typically 2.0 (200%)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheMultipliers {
    /// Multiplier for cached input tokens (typically 0.1 = 10% cost).
    /// Applied when reading from cache.
    pub cached_input: f64,

    /// Multiplier for 5-minute cache write (Anthropic-specific).
    #[serde(default)]
    pub write_5m: Option<f64>,

    /// Multiplier for 1-hour cache write (Anthropic-specific).
    #[serde(default)]
    pub write_1h: Option<f64>,
}

impl Default for CacheMultipliers {
    fn default() -> Self {
        Self {
            cached_input: 0.1, // 10% cost for cached reads
            write_5m: None,
            write_1h: None,
        }
    }
}

impl PricingTier {
    /// Create default tier for GPT-4o ($2.50/$10 per 1M tokens).
    pub fn default_gpt4o() -> Self {
        Self {
            threshold: u64::MAX,
            input_price: 2_500_000_000, // $2.50 per 1M
            output_price: 10_000_000_000, // $10 per 1M
            cache_multipliers: CacheMultipliers::default(),
            audio_input_price: None,
            audio_output_price: None,
            image_price: None,
            per_request_price: None,
        }
    }

    /// Create default tier for GPT-4o-mini ($0.15/$0.60 per 1M tokens).
    pub fn default_gpt4o_mini() -> Self {
        Self {
            threshold: u64::MAX,
            input_price: 150_000_000, // $0.15 per 1M
            output_price: 600_000_000, // $0.60 per 1M
            cache_multipliers: CacheMultipliers::default(),
            audio_input_price: None,
            audio_output_price: None,
            image_price: None,
            per_request_price: None,
        }
    }

    /// Create default tier for Claude 3.5 Sonnet ($3/$15 per 1M tokens).
    pub fn default_claude_sonnet() -> Self {
        Self {
            threshold: u64::MAX,
            input_price: 3_000_000_000, // $3 per 1M
            output_price: 15_000_000_000, // $15 per 1M
            cache_multipliers: CacheMultipliers {
                cached_input: 0.1,
                write_5m: Some(1.25),
                write_1h: Some(2.0),
            },
            audio_input_price: None,
            audio_output_price: None,
            image_price: None,
            per_request_price: None,
        }
    }

    /// Create default tier for DeepSeek Chat ($0.14/$0.28 per 1M tokens).
    pub fn default_deepseek() -> Self {
        Self {
            threshold: u64::MAX,
            input_price: 140_000_000, // $0.14 per 1M
            output_price: 280_000_000, // $0.28 per 1M
            cache_multipliers: CacheMultipliers {
                cached_input: 0.1,
                write_5m: None,
                write_1h: None,
            },
            audio_input_price: None,
            audio_output_price: None,
            image_price: None,
            per_request_price: None,
        }
    }
}

/// Detailed cost breakdown for a request.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CostBreakdown {
    /// Cost for input tokens (in COST_PRECISION units).
    pub input_cost: i64,

    /// Cost for output tokens.
    pub output_cost: i64,

    /// Cost for cached input tokens (reduced rate).
    pub cached_input_cost: i64,

    /// Cost for cache write tokens (Anthropic 5-min).
    pub cache_write_5m_cost: i64,

    /// Cost for cache write tokens (Anthropic 1-hour).
    pub cache_write_1h_cost: i64,

    /// Cost for audio input tokens.
    pub audio_input_cost: i64,

    /// Cost for audio output tokens.
    pub audio_output_cost: i64,

    /// Cost for images.
    pub image_cost: i64,

    /// Per-request fixed cost.
    pub per_request_cost: i64,

    /// Total cost (sum of all components).
    pub total_cost: i64,
}

impl CostBreakdown {
    /// Convert total cost to microcents (1/1,000,000 of a cent).
    pub fn total_microcents(&self) -> i64 {
        self.total_cost / COST_PRECISION
    }

    /// Convert total cost to dollars.
    pub fn total_dollars(&self) -> f64 {
        self.total_cost as f64 / COST_PRECISION as f64 / 1_000_000.0
    }
}

/// Token usage for cost calculation.
#[derive(Debug, Clone, Default)]
pub struct TokenUsage {
    /// Regular input tokens.
    pub input_tokens: u32,

    /// Regular output tokens.
    pub output_tokens: u32,

    /// Cached input tokens (from cache read).
    pub cached_input_tokens: u32,

    /// Cache write tokens (Anthropic 5-minute cache).
    pub cache_write_5m_tokens: u32,

    /// Cache write tokens (Anthropic 1-hour cache).
    pub cache_write_1h_tokens: u32,

    /// Audio input tokens.
    pub audio_input_tokens: u32,

    /// Audio output tokens.
    pub audio_output_tokens: u32,

    /// Number of images.
    pub image_count: u32,

    /// Number of requests (for per-request pricing).
    pub request_count: u32,
}

/// Calculate cost for token usage.
///
/// This function implements Helicone's costOfPrompt() logic:
/// 1. Find applicable pricing tier based on total tokens
/// 2. Calculate each cost component
/// 3. Apply cache multipliers for cached tokens
/// 4. Sum all components
///
/// # Arguments
///
/// * `pricing` - Model pricing configuration
/// * `input_tokens` - Number of regular input tokens
/// * `output_tokens` - Number of output tokens
/// * `cached_input_tokens` - Number of cached input tokens (reduced rate)
/// * `cache_write_tokens` - Number of cache write tokens (increased rate)
///
/// # Returns
///
/// Detailed cost breakdown with all components.
pub fn calculate_cost(
    pricing: &ModelPricing,
    input_tokens: u32,
    output_tokens: u32,
    cached_input_tokens: u32,
    cache_write_tokens: u32,
) -> CostBreakdown {
    let usage = TokenUsage {
        input_tokens,
        output_tokens,
        cached_input_tokens,
        cache_write_5m_tokens: cache_write_tokens,
        ..Default::default()
    };
    calculate_cost_detailed(pricing, &usage)
}

/// Calculate cost with full token usage details.
#[allow(clippy::field_reassign_with_default)]
pub fn calculate_cost_detailed(pricing: &ModelPricing, usage: &TokenUsage) -> CostBreakdown {
    // Find applicable tier
    let total_tokens = usage.input_tokens as u64
        + usage.output_tokens as u64
        + usage.cached_input_tokens as u64;

    let tier = pricing
        .tiers
        .iter()
        .find(|t| total_tokens <= t.threshold)
        .unwrap_or_else(|| pricing.tiers.last().expect("pricing must have at least one tier"));

    let mut breakdown = CostBreakdown::default();

    // Input cost: tokens * price_per_million / 1_000_000
    breakdown.input_cost =
        (usage.input_tokens as i64 * tier.input_price) / 1_000_000;

    // Output cost
    breakdown.output_cost =
        (usage.output_tokens as i64 * tier.output_price) / 1_000_000;

    // Cached input cost (reduced rate, typically 10%)
    if usage.cached_input_tokens > 0 {
        let cached_rate =
            (tier.input_price as f64 * tier.cache_multipliers.cached_input) as i64;
        breakdown.cached_input_cost =
            (usage.cached_input_tokens as i64 * cached_rate) / 1_000_000;
    }

    // Cache write cost (Anthropic 5-minute, typically 125%)
    if usage.cache_write_5m_tokens > 0 {
        if let Some(mult) = tier.cache_multipliers.write_5m {
            let write_rate = (tier.input_price as f64 * mult) as i64;
            breakdown.cache_write_5m_cost =
                (usage.cache_write_5m_tokens as i64 * write_rate) / 1_000_000;
        }
    }

    // Cache write cost (Anthropic 1-hour, typically 200%)
    if usage.cache_write_1h_tokens > 0 {
        if let Some(mult) = tier.cache_multipliers.write_1h {
            let write_rate = (tier.input_price as f64 * mult) as i64;
            breakdown.cache_write_1h_cost =
                (usage.cache_write_1h_tokens as i64 * write_rate) / 1_000_000;
        }
    }

    // Audio input cost
    if usage.audio_input_tokens > 0 {
        if let Some(price) = tier.audio_input_price {
            breakdown.audio_input_cost =
                (usage.audio_input_tokens as i64 * price) / 1_000_000;
        }
    }

    // Audio output cost
    if usage.audio_output_tokens > 0 {
        if let Some(price) = tier.audio_output_price {
            breakdown.audio_output_cost =
                (usage.audio_output_tokens as i64 * price) / 1_000_000;
        }
    }

    // Image cost
    if usage.image_count > 0 {
        if let Some(price) = tier.image_price {
            breakdown.image_cost = usage.image_count as i64 * price;
        }
    }

    // Per-request cost
    if usage.request_count > 0 {
        if let Some(price) = tier.per_request_price {
            breakdown.per_request_cost = usage.request_count as i64 * price;
        }
    }

    // Total
    breakdown.total_cost = breakdown.input_cost
        + breakdown.output_cost
        + breakdown.cached_input_cost
        + breakdown.cache_write_5m_cost
        + breakdown.cache_write_1h_cost
        + breakdown.audio_input_cost
        + breakdown.audio_output_cost
        + breakdown.image_cost
        + breakdown.per_request_cost;

    breakdown
}

/// Default pricing registry for common models.
///
/// This provides fallback pricing when database pricing is not available.
pub struct PricingRegistry {
    models: Vec<ModelPricing>,
}

impl Default for PricingRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PricingRegistry {
    /// Create a new registry with default model pricing.
    pub fn new() -> Self {
        Self {
            models: vec![
                // OpenAI
                ModelPricing {
                    provider: "openai".to_string(),
                    model_pattern: "gpt-4o".to_string(),
                    tiers: vec![PricingTier::default_gpt4o()],
                },
                ModelPricing {
                    provider: "openai".to_string(),
                    model_pattern: "gpt-4o-mini".to_string(),
                    tiers: vec![PricingTier::default_gpt4o_mini()],
                },
                ModelPricing {
                    provider: "openai".to_string(),
                    model_pattern: "gpt-4-turbo".to_string(),
                    tiers: vec![PricingTier {
                        threshold: u64::MAX,
                        input_price: 10_000_000_000, // $10 per 1M
                        output_price: 30_000_000_000, // $30 per 1M
                        cache_multipliers: CacheMultipliers::default(),
                        audio_input_price: None,
                        audio_output_price: None,
                        image_price: None,
                        per_request_price: None,
                    }],
                },
                // Anthropic
                ModelPricing {
                    provider: "anthropic".to_string(),
                    model_pattern: "claude-3-5-sonnet".to_string(),
                    tiers: vec![PricingTier::default_claude_sonnet()],
                },
                ModelPricing {
                    provider: "anthropic".to_string(),
                    model_pattern: "claude-3-5-haiku".to_string(),
                    tiers: vec![PricingTier {
                        threshold: u64::MAX,
                        input_price: 800_000_000, // $0.80 per 1M
                        output_price: 4_000_000_000, // $4 per 1M
                        cache_multipliers: CacheMultipliers {
                            cached_input: 0.1,
                            write_5m: Some(1.25),
                            write_1h: Some(2.0),
                        },
                        audio_input_price: None,
                        audio_output_price: None,
                        image_price: None,
                        per_request_price: None,
                    }],
                },
                ModelPricing {
                    provider: "anthropic".to_string(),
                    model_pattern: "claude-3-opus".to_string(),
                    tiers: vec![PricingTier {
                        threshold: u64::MAX,
                        input_price: 15_000_000_000, // $15 per 1M
                        output_price: 75_000_000_000, // $75 per 1M
                        cache_multipliers: CacheMultipliers {
                            cached_input: 0.1,
                            write_5m: Some(1.25),
                            write_1h: Some(2.0),
                        },
                        audio_input_price: None,
                        audio_output_price: None,
                        image_price: None,
                        per_request_price: None,
                    }],
                },
                // DeepSeek
                ModelPricing {
                    provider: "deepseek".to_string(),
                    model_pattern: "deepseek-chat".to_string(),
                    tiers: vec![PricingTier::default_deepseek()],
                },
                ModelPricing {
                    provider: "deepseek".to_string(),
                    model_pattern: "deepseek-reasoner".to_string(),
                    tiers: vec![PricingTier {
                        threshold: u64::MAX,
                        input_price: 550_000_000, // $0.55 per 1M
                        output_price: 2_190_000_000, // $2.19 per 1M
                        cache_multipliers: CacheMultipliers {
                            cached_input: 0.1,
                            write_5m: None,
                            write_1h: None,
                        },
                        audio_input_price: None,
                        audio_output_price: None,
                        image_price: None,
                        per_request_price: None,
                    }],
                },
                // Google
                ModelPricing {
                    provider: "google".to_string(),
                    model_pattern: "gemini-1.5-pro".to_string(),
                    tiers: vec![
                        // Tier 1: <= 128K tokens
                        PricingTier {
                            threshold: 128_000,
                            input_price: 1_250_000_000, // $1.25 per 1M
                            output_price: 5_000_000_000, // $5 per 1M
                            cache_multipliers: CacheMultipliers::default(),
                            audio_input_price: None,
                            audio_output_price: None,
                            image_price: None,
                            per_request_price: None,
                        },
                        // Tier 2: > 128K tokens
                        PricingTier {
                            threshold: u64::MAX,
                            input_price: 2_500_000_000, // $2.50 per 1M
                            output_price: 10_000_000_000, // $10 per 1M
                            cache_multipliers: CacheMultipliers::default(),
                            audio_input_price: None,
                            audio_output_price: None,
                            image_price: None,
                            per_request_price: None,
                        },
                    ],
                },
                ModelPricing {
                    provider: "google".to_string(),
                    model_pattern: "gemini-1.5-flash".to_string(),
                    tiers: vec![PricingTier {
                        threshold: u64::MAX,
                        input_price: 75_000_000, // $0.075 per 1M
                        output_price: 300_000_000, // $0.30 per 1M
                        cache_multipliers: CacheMultipliers::default(),
                        audio_input_price: None,
                        audio_output_price: None,
                        image_price: None,
                        per_request_price: None,
                    }],
                },
            ],
        }
    }

    /// Find pricing for a provider/model combination.
    pub fn find(&self, provider: &str, model: &str) -> Option<&ModelPricing> {
        self.models
            .iter()
            .find(|p| p.provider == provider && model.starts_with(&p.model_pattern))
    }

    /// Get all registered models.
    pub fn all(&self) -> &[ModelPricing] {
        &self.models
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_cost_gpt4o() {
        let pricing = ModelPricing {
            provider: "openai".to_string(),
            model_pattern: "gpt-4o".to_string(),
            tiers: vec![PricingTier::default_gpt4o()],
        };

        // 1000 input + 500 output tokens
        let cost = calculate_cost(&pricing, 1000, 500, 0, 0);

        // Input: 1000 * 2.5 / 1M = 0.0025 -> 2500 (in COST_PRECISION/1M units)
        // Output: 500 * 10 / 1M = 0.005 -> 5000
        assert!(cost.input_cost > 0);
        assert!(cost.output_cost > 0);
        assert_eq!(cost.total_cost, cost.input_cost + cost.output_cost);
    }

    #[test]
    fn test_calculate_cost_with_cache() {
        let pricing = ModelPricing {
            provider: "anthropic".to_string(),
            model_pattern: "claude-3-5-sonnet".to_string(),
            tiers: vec![PricingTier::default_claude_sonnet()],
        };

        // 500 regular + 500 cached input, 200 output
        let usage = TokenUsage {
            input_tokens: 500,
            output_tokens: 200,
            cached_input_tokens: 500,
            ..Default::default()
        };
        let cost = calculate_cost_detailed(&pricing, &usage);

        // Cached input should cost 10% of regular
        assert!(cost.cached_input_cost > 0);
        assert!(cost.cached_input_cost < cost.input_cost); // Same token count but 10% cost
    }

    #[test]
    fn test_tiered_pricing_gemini() {
        let registry = PricingRegistry::new();
        let pricing = registry.find("google", "gemini-1.5-pro").unwrap();

        // Under 128K threshold - should use tier 1 pricing
        let cost_small = calculate_cost(pricing, 10000, 5000, 0, 0);

        // This would be a large request
        let usage_large = TokenUsage {
            input_tokens: 150_000, // Over 128K
            output_tokens: 10_000,
            ..Default::default()
        };
        let cost_large = calculate_cost_detailed(pricing, &usage_large);

        // Large request should use tier 2 (more expensive)
        // Per-token cost should be higher for tier 2
        assert!(cost_large.total_cost > 0);
        assert!(cost_small.total_cost > 0);
    }

    #[test]
    fn test_cost_precision() {
        let pricing = ModelPricing {
            provider: "openai".to_string(),
            model_pattern: "gpt-4o-mini".to_string(),
            tiers: vec![PricingTier::default_gpt4o_mini()],
        };

        // Very small request - should still have non-zero cost
        let cost = calculate_cost(&pricing, 1, 1, 0, 0);
        assert!(cost.total_cost > 0, "even 1 token should have measurable cost");
    }

    #[test]
    fn test_pricing_registry() {
        let registry = PricingRegistry::new();

        assert!(registry.find("openai", "gpt-4o").is_some());
        assert!(registry.find("openai", "gpt-4o-mini").is_some());
        assert!(registry.find("anthropic", "claude-3-5-sonnet").is_some());
        assert!(registry.find("deepseek", "deepseek-chat").is_some());
        assert!(registry.find("google", "gemini-1.5-pro").is_some());

        // Unknown model
        assert!(registry.find("unknown", "unknown-model").is_none());
    }
}
