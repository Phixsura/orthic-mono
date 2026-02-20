//! Region configuration for multi-region deployment.
//!
//! Orthic supports region-based deployment where each region has its own:
//! - Currency (CNY for China, USD for international)
//! - Timezone (Asia/Shanghai for China, UTC for international)
//! - Pricing data
//!
//! This eliminates the need for currency conversion and ensures accurate
//! billing in the local currency.

use serde::{Deserialize, Serialize};

/// Region configuration.
///
/// Defines the currency, timezone, and other region-specific settings
/// for a deployment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionConfig {
    /// Region code: cn, us, eu, ap
    pub code: String,

    /// Currency code: CNY, USD, EUR
    pub currency: String,

    /// Currency symbol: ¥, $, €
    pub currency_symbol: String,

    /// Minimum unit name for display: 分, microcents, cents
    pub currency_unit: String,

    /// Precision multiplier for internal storage.
    ///
    /// All regions use 1,000,000 precision for consistency:
    /// - 1 CNY = 1,000,000 微分
    /// - 1 USD = 1,000,000 microcents
    ///
    /// This ensures sub-分/sub-cent precision for LLM token pricing
    /// (e.g., ¥1/1M tokens = 1 微分/token).
    pub currency_precision: i64,

    /// Default timezone: Asia/Shanghai, UTC, Europe/Berlin
    pub timezone: String,

    /// Pricing data directory path (relative to config root)
    #[serde(default)]
    pub pricing_path: Option<String>,
}

impl RegionConfig {
    /// China mainland region configuration.
    ///
    /// - Currency: CNY (Chinese Yuan)
    /// - Unit: 微分 (1/1,000,000 of Yuan)
    /// - Timezone: Asia/Shanghai (UTC+8)
    ///
    /// Note: We use 1/1,000,000 precision (not 1/100 分) because LLM pricing
    /// is typically ¥X per million tokens, requiring sub-分 precision.
    /// For example: ¥1/1M tokens = 1 微分/token
    pub fn cn() -> Self {
        Self {
            code: "cn".into(),
            currency: "CNY".into(),
            currency_symbol: "¥".into(),
            currency_unit: "微分".into(),
            currency_precision: 1_000_000,
            timezone: "Asia/Shanghai".into(),
            pricing_path: Some("config/pricing/cn".into()),
        }
    }

    /// US/International region configuration.
    ///
    /// - Currency: USD (US Dollar)
    /// - Unit: microcents (1/1,000,000 of Dollar)
    /// - Timezone: UTC
    pub fn us() -> Self {
        Self {
            code: "us".into(),
            currency: "USD".into(),
            currency_symbol: "$".into(),
            currency_unit: "microcents".into(),
            currency_precision: 1_000_000,
            timezone: "UTC".into(),
            pricing_path: Some("config/pricing/us".into()),
        }
    }

    /// EU region configuration.
    ///
    /// - Currency: EUR (Euro)
    /// - Unit: microcents (1/1,000,000 of Euro)
    /// - Timezone: Europe/Berlin (CET/CEST)
    pub fn eu() -> Self {
        Self {
            code: "eu".into(),
            currency: "EUR".into(),
            currency_symbol: "€".into(),
            currency_unit: "microcents".into(),
            currency_precision: 1_000_000,
            timezone: "Europe/Berlin".into(),
            pricing_path: Some("config/pricing/eu".into()),
        }
    }

    /// Check if this is China region.
    pub fn is_cn(&self) -> bool {
        self.code == "cn"
    }

    /// Check if this is US/International region.
    pub fn is_us(&self) -> bool {
        self.code == "us"
    }

    /// Format amount for display.
    ///
    /// Converts internal unit (微分/microcents) to display format with symbol.
    ///
    /// # Example
    /// ```
    /// use orthic_common::RegionConfig;
    ///
    /// let cn = RegionConfig::cn();
    /// assert_eq!(cn.format_amount(1_500_000), "¥1.50");
    ///
    /// let us = RegionConfig::us();
    /// assert_eq!(us.format_amount(1_500_000), "$1.50");
    /// ```
    pub fn format_amount(&self, amount: i64) -> String {
        let value = amount as f64 / self.currency_precision as f64;
        format!("{}{:.2}", self.currency_symbol, value)
    }

    /// Convert amount from major unit (Yuan/Dollar) to internal unit (微分/microcents).
    ///
    /// # Example
    /// ```
    /// use orthic_common::RegionConfig;
    ///
    /// let cn = RegionConfig::cn();
    /// assert_eq!(cn.to_internal_unit(1.50), 1_500_000);
    ///
    /// let us = RegionConfig::us();
    /// assert_eq!(us.to_internal_unit(1.50), 1_500_000);
    /// ```
    pub fn to_internal_unit(&self, amount: f64) -> i64 {
        (amount * self.currency_precision as f64).round() as i64
    }

    /// Convert amount from internal unit (微分/microcents) to major unit (Yuan/Dollar).
    pub fn to_major_unit(&self, amount: i64) -> f64 {
        amount as f64 / self.currency_precision as f64
    }
}

impl Default for RegionConfig {
    /// Default to US/International region.
    fn default() -> Self {
        Self::us()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cn_region() {
        let cn = RegionConfig::cn();
        assert_eq!(cn.code, "cn");
        assert_eq!(cn.currency, "CNY");
        assert_eq!(cn.currency_precision, 1_000_000); // Same as USD
        assert_eq!(cn.timezone, "Asia/Shanghai");
    }

    #[test]
    fn test_us_region() {
        let us = RegionConfig::us();
        assert_eq!(us.code, "us");
        assert_eq!(us.currency, "USD");
        assert_eq!(us.currency_precision, 1_000_000);
        assert_eq!(us.timezone, "UTC");
    }

    #[test]
    fn test_format_amount_cn() {
        let cn = RegionConfig::cn();
        assert_eq!(cn.format_amount(1_500_000), "¥1.50");
        assert_eq!(cn.format_amount(10_000_000), "¥10.00");
        assert_eq!(cn.format_amount(1), "¥0.00"); // 1 微分 is very small
    }

    #[test]
    fn test_format_amount_us() {
        let us = RegionConfig::us();
        assert_eq!(us.format_amount(1_500_000), "$1.50");
        assert_eq!(us.format_amount(10_000_000), "$10.00");
        assert_eq!(us.format_amount(1), "$0.00"); // 1 microcent is very small
    }

    #[test]
    fn test_to_internal_unit() {
        // Both CN and US use same precision now
        let cn = RegionConfig::cn();
        assert_eq!(cn.to_internal_unit(1.50), 1_500_000);
        assert_eq!(cn.to_internal_unit(0.000001), 1);

        let us = RegionConfig::us();
        assert_eq!(us.to_internal_unit(1.50), 1_500_000);
        assert_eq!(us.to_internal_unit(0.000001), 1);
    }

    #[test]
    fn test_llm_pricing_precision() {
        // Verify we can represent ¥1/1M tokens = 1 微分/token
        let cn = RegionConfig::cn();

        // DeepSeek Chat: ¥1/1M tokens
        // Cost per token = ¥1 / 1,000,000 = ¥0.000001 = 1 微分
        let cost_per_token = cn.to_internal_unit(1.0) / 1_000_000;
        assert_eq!(cost_per_token, 1);

        // For 1000 tokens: cost = 1000 微分 = ¥0.001
        let cost_1k_tokens = 1000_i64;
        assert_eq!(cn.to_major_unit(cost_1k_tokens), 0.001);
    }

    #[test]
    fn test_default_is_us() {
        let default = RegionConfig::default();
        assert!(default.is_us());
        assert!(!default.is_cn());
    }
}
