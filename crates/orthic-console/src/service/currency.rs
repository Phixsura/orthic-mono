//! Currency exchange rate service.
//!
//! Provides real-time currency conversion using ECB (European Central Bank) data.
//! The ECB provides free, daily-updated exchange rates for 30+ currencies.

use crate::error::{ConsoleError, ConsoleResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Exchange rate data from ECB
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeRates {
    /// Base currency (always EUR for ECB)
    pub base: String,
    /// Date of the rates
    pub date: String,
    /// Currency rates relative to base
    pub rates: HashMap<String, f64>,
    /// When this data was fetched
    pub fetched_at: DateTime<Utc>,
}

/// Currency conversion result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConversionResult {
    /// Source amount
    pub from_amount: f64,
    /// Source currency code (e.g., "USD")
    pub from_currency: String,
    /// Converted amount
    pub to_amount: f64,
    /// Target currency code (e.g., "CNY")
    pub to_currency: String,
    /// Exchange rate used
    pub rate: f64,
    /// Date of the rate
    pub rate_date: String,
}

/// Supported currency info
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CurrencyInfo {
    /// Currency code (e.g., "USD")
    pub code: String,
    /// Currency name (e.g., "US Dollar")
    pub name: String,
    /// Symbol (e.g., "$")
    pub symbol: String,
}

/// Currency service with caching
pub struct CurrencyService {
    client: reqwest::Client,
    cache: Arc<RwLock<Option<ExchangeRates>>>,
    /// Cache TTL in seconds (default: 1 hour)
    cache_ttl_secs: i64,
}

impl CurrencyService {
    /// Create a new currency service
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            cache: Arc::new(RwLock::new(None)),
            cache_ttl_secs: 3600, // 1 hour
        }
    }

    /// Create with custom cache TTL
    pub fn with_cache_ttl(mut self, ttl_secs: i64) -> Self {
        self.cache_ttl_secs = ttl_secs;
        self
    }

    /// Get current exchange rates (with caching)
    pub async fn get_rates(&self) -> ConsoleResult<ExchangeRates> {
        // Check cache first
        {
            let cache = self.cache.read().await;
            if let Some(rates) = cache.as_ref() {
                let age = Utc::now()
                    .signed_duration_since(rates.fetched_at)
                    .num_seconds();
                if age < self.cache_ttl_secs {
                    return Ok(rates.clone());
                }
            }
        }

        // Fetch fresh rates
        let rates = self.fetch_rates_from_ecb().await?;

        // Update cache
        {
            let mut cache = self.cache.write().await;
            *cache = Some(rates.clone());
        }

        Ok(rates)
    }

    /// Fetch rates from ECB API
    async fn fetch_rates_from_ecb(&self) -> ConsoleResult<ExchangeRates> {
        // ECB provides free daily exchange rates in JSON format
        // Alternative endpoints:
        // - https://api.frankfurter.app/latest (Frankfurter API, based on ECB)
        // - https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml (XML format)
        let url = "https://api.frankfurter.app/latest";

        let response = self
            .client
            .get(url)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| {
                ConsoleError::internal(format!("Failed to fetch exchange rates: {}", e))
            })?;

        if !response.status().is_success() {
            return Err(ConsoleError::internal(format!(
                "ECB API returned status: {}",
                response.status()
            )));
        }

        #[derive(Deserialize)]
        struct EcbResponse {
            base: String,
            date: String,
            rates: HashMap<String, f64>,
        }

        let ecb_data: EcbResponse = response.json().await.map_err(|e| {
            ConsoleError::internal(format!("Failed to parse exchange rates: {}", e))
        })?;

        // Add EUR to rates (it's the base, so rate is 1.0)
        let mut rates = ecb_data.rates;
        rates.insert("EUR".to_string(), 1.0);

        Ok(ExchangeRates {
            base: ecb_data.base,
            date: ecb_data.date,
            rates,
            fetched_at: Utc::now(),
        })
    }

    /// Convert amount from one currency to another
    pub async fn convert(
        &self,
        amount: f64,
        from: &str,
        to: &str,
    ) -> ConsoleResult<ConversionResult> {
        let rates = self.get_rates().await?;
        let from = from.to_uppercase();
        let to = to.to_uppercase();

        let from_rate = rates.rates.get(&from).ok_or_else(|| {
            ConsoleError::validation(format!("Unsupported currency: {}", from), vec![])
        })?;

        let to_rate = rates.rates.get(&to).ok_or_else(|| {
            ConsoleError::validation(format!("Unsupported currency: {}", to), vec![])
        })?;

        // Convert: from -> EUR -> to
        let rate = to_rate / from_rate;
        let to_amount = amount * rate;

        Ok(ConversionResult {
            from_amount: amount,
            from_currency: from,
            to_amount,
            to_currency: to,
            rate,
            rate_date: rates.date,
        })
    }

    /// Convert microcents (1/1,000,000 of a cent) from one currency to another
    /// Returns the result in microcents of the target currency
    pub async fn convert_microcents(
        &self,
        microcents: i64,
        from: &str,
        to: &str,
    ) -> ConsoleResult<i64> {
        // Convert microcents to dollars: 1 microcent = 1/100,000,000 dollar
        let amount = microcents as f64 / 100_000_000.0;
        let result = self.convert(amount, from, to).await?;
        // Convert back to microcents
        Ok((result.to_amount * 100_000_000.0).round() as i64)
    }

    /// Get list of supported currencies
    pub async fn list_currencies(&self) -> ConsoleResult<Vec<CurrencyInfo>> {
        let rates = self.get_rates().await?;

        let mut currencies: Vec<CurrencyInfo> = rates
            .rates
            .keys()
            .map(|code| CurrencyInfo {
                code: code.clone(),
                name: currency_name(code),
                symbol: currency_symbol(code),
            })
            .collect();

        currencies.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(currencies)
    }

    /// Get exchange rate between two currencies
    pub async fn get_rate(&self, from: &str, to: &str) -> ConsoleResult<f64> {
        let result = self.convert(1.0, from, to).await?;
        Ok(result.rate)
    }
}

impl Default for CurrencyService {
    fn default() -> Self {
        Self::new()
    }
}

/// Get human-readable currency name
fn currency_name(code: &str) -> String {
    match code {
        "USD" => "US Dollar",
        "EUR" => "Euro",
        "GBP" => "British Pound",
        "JPY" => "Japanese Yen",
        "CNY" => "Chinese Yuan",
        "AUD" => "Australian Dollar",
        "CAD" => "Canadian Dollar",
        "CHF" => "Swiss Franc",
        "HKD" => "Hong Kong Dollar",
        "SGD" => "Singapore Dollar",
        "SEK" => "Swedish Krona",
        "KRW" => "South Korean Won",
        "NOK" => "Norwegian Krone",
        "NZD" => "New Zealand Dollar",
        "INR" => "Indian Rupee",
        "MXN" => "Mexican Peso",
        "TWD" => "Taiwan Dollar",
        "ZAR" => "South African Rand",
        "BRL" => "Brazilian Real",
        "DKK" => "Danish Krone",
        "PLN" => "Polish Zloty",
        "THB" => "Thai Baht",
        "ILS" => "Israeli Shekel",
        "IDR" => "Indonesian Rupiah",
        "CZK" => "Czech Koruna",
        "AED" => "UAE Dirham",
        "TRY" => "Turkish Lira",
        "HUF" => "Hungarian Forint",
        "CLP" => "Chilean Peso",
        "SAR" => "Saudi Riyal",
        "PHP" => "Philippine Peso",
        "MYR" => "Malaysian Ringgit",
        "COP" => "Colombian Peso",
        "RUB" => "Russian Ruble",
        "RON" => "Romanian Leu",
        "PEN" => "Peruvian Sol",
        "BGN" => "Bulgarian Lev",
        "ISK" => "Icelandic Krona",
        _ => code,
    }
    .to_string()
}

/// Get currency symbol
fn currency_symbol(code: &str) -> String {
    match code {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        "JPY" => "¥",
        "CNY" => "¥",
        "AUD" => "A$",
        "CAD" => "C$",
        "CHF" => "Fr",
        "HKD" => "HK$",
        "SGD" => "S$",
        "SEK" => "kr",
        "KRW" => "₩",
        "NOK" => "kr",
        "NZD" => "NZ$",
        "INR" => "₹",
        "MXN" => "MX$",
        "TWD" => "NT$",
        "ZAR" => "R",
        "BRL" => "R$",
        "DKK" => "kr",
        "PLN" => "zł",
        "THB" => "฿",
        "ILS" => "₪",
        "IDR" => "Rp",
        "CZK" => "Kč",
        "AED" => "د.إ",
        "TRY" => "₺",
        "HUF" => "Ft",
        "CLP" => "CLP$",
        "SAR" => "﷼",
        "PHP" => "₱",
        "MYR" => "RM",
        "COP" => "COP$",
        "RUB" => "₽",
        "RON" => "lei",
        "PEN" => "S/",
        "BGN" => "лв",
        "ISK" => "kr",
        _ => code,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_currency_name() {
        assert_eq!(currency_name("USD"), "US Dollar");
        assert_eq!(currency_name("EUR"), "Euro");
        assert_eq!(currency_name("CNY"), "Chinese Yuan");
        assert_eq!(currency_name("XXX"), "XXX"); // Unknown returns code
    }

    #[test]
    fn test_currency_symbol() {
        assert_eq!(currency_symbol("USD"), "$");
        assert_eq!(currency_symbol("EUR"), "€");
        assert_eq!(currency_symbol("CNY"), "¥");
        assert_eq!(currency_symbol("GBP"), "£");
    }

    #[test]
    fn test_currency_info_serialization() {
        let info = CurrencyInfo {
            code: "USD".to_string(),
            name: "US Dollar".to_string(),
            symbol: "$".to_string(),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"code\":\"USD\""));
        assert!(json.contains("\"name\":\"US Dollar\""));
        assert!(json.contains("\"symbol\":\"$\""));
    }

    #[test]
    fn test_conversion_result_serialization() {
        let result = ConversionResult {
            from_amount: 100.0,
            from_currency: "USD".to_string(),
            to_amount: 730.5,
            to_currency: "CNY".to_string(),
            rate: 7.305,
            rate_date: "2024-01-15".to_string(),
        };
        let json = serde_json::to_string(&result).unwrap();
        // Check snake_case serialization
        assert!(json.contains("\"from_amount\":100"));
        assert!(json.contains("\"from_currency\":\"USD\""));
        assert!(json.contains("\"to_amount\":730.5"));
        assert!(json.contains("\"to_currency\":\"CNY\""));
        assert!(json.contains("\"rate_date\":\"2024-01-15\""));
    }

    #[test]
    fn test_exchange_rates_struct() {
        let mut rates = HashMap::new();
        rates.insert("USD".to_string(), 1.1);
        rates.insert("CNY".to_string(), 7.8);

        let exchange = ExchangeRates {
            base: "EUR".to_string(),
            date: "2024-01-15".to_string(),
            rates,
            fetched_at: Utc::now(),
        };

        assert_eq!(exchange.base, "EUR");
        assert_eq!(exchange.rates.get("USD"), Some(&1.1));
        assert_eq!(exchange.rates.get("CNY"), Some(&7.8));
    }

    #[test]
    fn test_currency_service_default() {
        let service = CurrencyService::default();
        assert_eq!(service.cache_ttl_secs, 3600);
    }

    #[test]
    fn test_currency_service_with_cache_ttl() {
        let service = CurrencyService::new().with_cache_ttl(7200);
        assert_eq!(service.cache_ttl_secs, 7200);
    }

    #[tokio::test]
    async fn test_get_rates_integration() {
        // This is an integration test that requires network
        // Skip in CI by checking for env var
        if std::env::var("CI").is_ok() {
            return;
        }

        let service = CurrencyService::new();
        let rates = service.get_rates().await;

        // May fail without network, so we don't assert success
        if let Ok(rates) = rates {
            assert_eq!(rates.base, "EUR");
            assert!(rates.rates.contains_key("USD"));
            assert!(rates.rates.contains_key("CNY"));
        }
    }

    #[tokio::test]
    async fn test_convert_integration() {
        if std::env::var("CI").is_ok() {
            return;
        }

        let service = CurrencyService::new();
        let result = service.convert(100.0, "USD", "CNY").await;

        if let Ok(result) = result {
            assert_eq!(result.from_amount, 100.0);
            assert_eq!(result.from_currency, "USD");
            assert_eq!(result.to_currency, "CNY");
            assert!(result.rate > 0.0);
            assert!(result.to_amount > 0.0);
        }
    }

    #[test]
    fn test_microcents_conversion_math() {
        // Test the math without network
        // 100 USD = 10,000,000,000 microcents
        let microcents: i64 = 10_000_000_000;
        let dollars = microcents as f64 / 100_000_000.0;
        assert_eq!(dollars, 100.0);

        // If rate is 7.3, then 100 USD = 730 CNY
        let rate = 7.3;
        let converted = dollars * rate;
        assert_eq!(converted, 730.0);

        // Back to microcents: 730 CNY = 73,000,000,000 microcents
        let result_microcents = (converted * 100_000_000.0).round() as i64;
        assert_eq!(result_microcents, 73_000_000_000);
    }
}
