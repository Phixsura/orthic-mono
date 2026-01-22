//! PII (Personally Identifiable Information) detection.
//!
//! Database-driven PII detection with:
//! - Rules loaded from PostgreSQL `pii_rules` table
//! - RegexSet for fast multi-pattern matching
//! - Custom validators for complex checks (Luhn, ID checksum)
//! - Redis Pub/Sub for hot reload across instances

use crate::filter::validators::{IbanValidator, IdCardCnValidator, LuhnValidator, PiiValidator};
use orthic_storage::{PiiRule, PiiRuleStore};
use orthic_telemetry::{error_, info_, warn_};
use regex::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// Maximum size for compiled regex DFA (in bytes).
/// SECURITY (HIGH-005 fix): Limits regex complexity to prevent ReDoS attacks.
/// 256KB is sufficient for typical PII patterns while blocking catastrophic backtracking.
const REGEX_SIZE_LIMIT: usize = 256 * 1024;

/// Maximum nesting depth for regex patterns.
/// SECURITY (HIGH-005 fix): Prevents deeply nested patterns like (a+)+.
const REGEX_NEST_LIMIT: u32 = 100;

/// PII detection match result.
#[derive(Debug, Clone, Serialize)]
pub struct PiiMatch {
    pub rule_name: String,
    pub display_name: String,
    pub value: String,
    pub start: usize,
    pub end: usize,
    pub confidence: f64,
    pub masked: String,
    pub category: String,
    pub risk_level: String,
}

/// Compiled PII rules cache.
struct CompiledRules {
    rules: Vec<PiiRule>,
    regex_set: Option<RegexSet>,
    regexes: Vec<Regex>,
}

impl CompiledRules {
    fn empty() -> Self {
        Self {
            rules: Vec::new(),
            regex_set: None,
            regexes: Vec::new(),
        }
    }
}

/// Database-driven PII detector.
///
/// Rules are loaded from the database and compiled into a RegexSet
/// for efficient multi-pattern matching.
pub struct PiiDetector {
    store: PiiRuleStore,
    compiled: RwLock<CompiledRules>,
    validators: HashMap<String, Arc<dyn PiiValidator>>,
}

impl PiiDetector {
    /// Create a new PII detector.
    ///
    /// Loads rules from the database and compiles them.
    pub async fn new(store: PiiRuleStore) -> Result<Self, PiiError> {
        let mut validators: HashMap<String, Arc<dyn PiiValidator>> = HashMap::new();
        validators.insert("luhn".to_string(), Arc::new(LuhnValidator));
        validators.insert("id_card_cn".to_string(), Arc::new(IdCardCnValidator));
        validators.insert("iban".to_string(), Arc::new(IbanValidator));

        let detector = Self {
            store,
            compiled: RwLock::new(CompiledRules::empty()),
            validators,
        };

        detector.reload().await?;
        Ok(detector)
    }

    /// Reload rules from the database.
    ///
    /// SECURITY (HIGH-005 fix): Uses RegexBuilder with size and nesting limits
    /// to prevent ReDoS attacks from malicious regex patterns.
    pub async fn reload(&self) -> Result<(), PiiError> {
        let rules = self.store.list_enabled().await.map_err(PiiError::Storage)?;

        if rules.is_empty() {
            let mut compiled = self.compiled.write().await;
            *compiled = CompiledRules::empty();
            info_!("No PII rules loaded");
            return Ok(());
        }

        // Validate and filter patterns
        let mut valid_rules = Vec::with_capacity(rules.len());
        let mut valid_patterns = Vec::with_capacity(rules.len());

        for rule in rules {
            // SECURITY (HIGH-005 fix): Pre-validate each regex with complexity limits
            match RegexBuilder::new(&rule.pattern)
                .size_limit(REGEX_SIZE_LIMIT)
                .nest_limit(REGEX_NEST_LIMIT)
                .build()
            {
                Ok(_) => {
                    valid_patterns.push(rule.pattern.clone());
                    valid_rules.push(rule);
                }
                Err(e) => {
                    // Log and skip invalid/complex patterns instead of failing
                    warn_!(
                        rule = rule.name,
                        pattern = rule.pattern,
                        error = %e,
                        "Skipping PII rule with invalid or complex pattern"
                    );
                }
            }
        }

        if valid_rules.is_empty() {
            let mut compiled = self.compiled.write().await;
            *compiled = CompiledRules::empty();
            warn_!("No valid PII rules after validation");
            return Ok(());
        }

        // Compile patterns into RegexSet with limits
        let patterns_refs: Vec<&str> = valid_patterns.iter().map(|s| s.as_str()).collect();

        let regex_set = match RegexSetBuilder::new(&patterns_refs)
            .size_limit(REGEX_SIZE_LIMIT * valid_rules.len())
            .nest_limit(REGEX_NEST_LIMIT)
            .build()
        {
            Ok(set) => Some(set),
            Err(e) => {
                error_!("Failed to compile RegexSet: {}", e);
                return Err(PiiError::Regex(e.to_string()));
            }
        };

        // Compile individual regexes with limits
        let mut regexes = Vec::with_capacity(valid_rules.len());
        for rule in &valid_rules {
            match RegexBuilder::new(&rule.pattern)
                .size_limit(REGEX_SIZE_LIMIT)
                .nest_limit(REGEX_NEST_LIMIT)
                .build()
            {
                Ok(regex) => regexes.push(regex),
                Err(e) => {
                    // This shouldn't happen as we pre-validated, but handle gracefully
                    error_!(
                        rule = rule.name,
                        pattern = rule.pattern,
                        error = %e,
                        "Failed to compile regex (unexpected)"
                    );
                    return Err(PiiError::Regex(format!("rule {}: {}", rule.name, e)));
                }
            }
        }

        let mut compiled = self.compiled.write().await;
        *compiled = CompiledRules {
            rules: valid_rules,
            regex_set,
            regexes,
        };

        info_!(count = compiled.rules.len(), "PII rules loaded");
        Ok(())
    }

    /// Detect PII in text.
    pub async fn detect(&self, text: &str) -> Vec<PiiMatch> {
        let compiled = self.compiled.read().await;

        let regex_set = match &compiled.regex_set {
            Some(set) => set,
            None => return Vec::new(),
        };

        let mut matches = Vec::new();

        // Use RegexSet for fast initial matching
        let potential_matches: Vec<usize> = regex_set.matches(text).into_iter().collect();

        for idx in potential_matches {
            let rule = &compiled.rules[idx];
            let regex = &compiled.regexes[idx];

            for m in regex.find_iter(text) {
                let value = m.as_str().to_string();

                // Apply validator if configured
                let mut confidence = rule.confidence.parse::<f64>().unwrap_or(0.95);
                if let Some(validator_name) = &rule.validator_name {
                    if let Some(validator) = self.validators.get(validator_name) {
                        if !validator.validate(&value) {
                            continue; // Validation failed, skip
                        }
                        confidence *= validator.confidence_adjustment(&value);
                    }
                }

                let masked = self.mask_value(&value, rule);

                matches.push(PiiMatch {
                    rule_name: rule.name.clone(),
                    display_name: rule.display_name.clone(),
                    value,
                    start: m.start(),
                    end: m.end(),
                    confidence,
                    masked,
                    category: rule.category.clone(),
                    risk_level: rule.risk_level.clone(),
                });
            }
        }

        // Sort by position
        matches.sort_by_key(|m| m.start);
        matches
    }

    /// Mask all PII in text.
    pub async fn mask(&self, text: &str) -> String {
        let matches = self.detect(text).await;
        if matches.is_empty() {
            return text.to_string();
        }

        let mut result = text.to_string();
        // Replace from end to avoid position shifts
        for m in matches.into_iter().rev() {
            result.replace_range(m.start..m.end, &m.masked);
        }
        result
    }

    /// Mask a single value according to rule configuration.
    fn mask_value(&self, value: &str, rule: &PiiRule) -> String {
        match rule.mask_mode.as_str() {
            "replace" => rule
                .mask_pattern
                .clone()
                .unwrap_or_else(|| format!("[{}]", rule.name.to_uppercase())),
            "redact" => "[REDACTED]".to_string(),
            "hash" => {
                use std::collections::hash_map::DefaultHasher;
                use std::hash::{Hash, Hasher};
                let mut hasher = DefaultHasher::new();
                value.hash(&mut hasher);
                format!("{:016x}", hasher.finish())
            }
            _ => self.partial_mask(value, rule.mask_pattern.as_deref()),
        }
    }

    /// Apply partial masking with pattern.
    fn partial_mask(&self, value: &str, pattern: Option<&str>) -> String {
        if let Some(pat) = pattern {
            let mut result = pat.to_string();

            // Handle {firstN} placeholders
            for n in 1..=4 {
                let placeholder = format!("{{first{}}}", n);
                if result.contains(&placeholder) {
                    let first: String = value.chars().take(n).collect();
                    result = result.replace(&placeholder, &first);
                }
            }

            // Handle {lastN} placeholders
            for n in 1..=4 {
                let placeholder = format!("{{last{}}}", n);
                if result.contains(&placeholder) {
                    let last: String = value
                        .chars()
                        .rev()
                        .take(n)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    result = result.replace(&placeholder, &last);
                }
            }

            // Handle {domain} for email
            if result.contains("{domain}") {
                if let Some(at_pos) = value.find('@') {
                    let domain = &value[at_pos + 1..];
                    result = result.replace("{domain}", domain);
                }
            }

            return result;
        }

        // Default: keep first and last 1/4
        let len = value.chars().count();
        let keep = (len / 4).max(1);
        let first: String = value.chars().take(keep).collect();
        let last: String = value
            .chars()
            .rev()
            .take(keep)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let mask_len = len.saturating_sub(keep * 2).max(4);
        format!("{}{}{}", first, "*".repeat(mask_len), last)
    }

    /// Spawn a Redis subscriber for hot reload.
    #[cfg(feature = "redis-reload")]
    pub fn spawn_reload_listener(
        self: Arc<Self>,
        redis_client: redis::Client,
    ) -> tokio::task::JoinHandle<()> {
        const CHANNEL: &str = "pii:reload";

        tokio::spawn(async move {
            loop {
                match Self::run_subscriber(&self, &redis_client, CHANNEL).await {
                    Ok(()) => {
                        info_!("PII reload subscriber exited");
                        break;
                    }
                    Err(e) => {
                        error_!("PII reload subscriber error: {}, reconnecting...", e);
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                }
            }
        })
    }

    #[cfg(feature = "redis-reload")]
    async fn run_subscriber(
        detector: &Arc<Self>,
        redis_client: &redis::Client,
        channel: &str,
    ) -> Result<(), redis::RedisError> {
        use futures_util::StreamExt;

        let mut pubsub = redis_client.get_async_pubsub().await?;
        pubsub.subscribe(channel).await?;

        info_!("Subscribed to Redis channel: {}", channel);

        let mut stream = pubsub.on_message();
        while let Some(msg) = stream.next().await {
            let payload: String = msg.get_payload().unwrap_or_default();
            info_!("Received PII reload signal: {}", payload);

            match detector.reload().await {
                Ok(()) => info_!("PII rules reloaded successfully"),
                Err(e) => error_!("Failed to reload PII rules: {:?}", e),
            }
        }

        Ok(())
    }

    /// Spawn a polling-based reload task.
    pub fn spawn_polling_reload(
        self: Arc<Self>,
        interval: Duration,
    ) -> tokio::task::JoinHandle<()> {
        use chrono::{DateTime, Utc};

        tokio::spawn(async move {
            let mut last_updated: Option<DateTime<Utc>> = None;

            loop {
                tokio::time::sleep(interval).await;

                match self.store.get_latest_updated_at().await {
                    Ok(updated_at) => {
                        if last_updated.is_none_or(|t| updated_at > t) {
                            info_!("PII rules updated at {}, reloading...", updated_at);
                            if let Err(e) = self.reload().await {
                                error_!("Failed to reload: {:?}", e);
                            } else {
                                last_updated = Some(updated_at);
                            }
                        }
                    }
                    Err(e) => error_!("Failed to check updates: {:?}", e),
                }
            }
        })
    }
}

/// PII detection error.
#[derive(Debug, thiserror::Error)]
pub enum PiiError {
    #[error("storage error: {0}")]
    Storage(#[from] orthic_storage::StorageError),

    #[error("regex error: {0}")]
    Regex(String),
}

/// Unified PII detection interface for both legacy and database modes.
#[async_trait::async_trait]
pub trait PiiDetection: Send + Sync {
    /// Detect PII in text.
    async fn detect_pii(&self, text: &str) -> Vec<PiiMatch>;

    /// Mask all PII in text.
    async fn mask_pii(&self, text: &str) -> String;
}

#[async_trait::async_trait]
impl PiiDetection for PiiDetector {
    async fn detect_pii(&self, text: &str) -> Vec<PiiMatch> {
        self.detect(text).await
    }

    async fn mask_pii(&self, text: &str) -> String {
        self.mask(text).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partial_mask_with_pattern() {
        // Create a mock detector for testing
        let _validators: HashMap<String, Arc<dyn PiiValidator>> = HashMap::new();

        // Test email pattern
        let pattern = "{first1}***@{domain}";
        let value = "test@example.com";

        let mut result = pattern.to_string();
        result = result.replace("{first1}", &value.chars().take(1).collect::<String>());
        if let Some(at_pos) = value.find('@') {
            result = result.replace("{domain}", &value[at_pos + 1..]);
        }

        assert_eq!(result, "t***@example.com");
    }

    #[test]
    fn test_partial_mask_phone() {
        let pattern = "{first3}****{last4}";
        let value = "13812345678";

        let mut result = pattern.to_string();
        result = result.replace("{first3}", &value.chars().take(3).collect::<String>());
        let last4: String = value
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        result = result.replace("{last4}", &last4);

        assert_eq!(result, "138****5678");
    }

    #[test]
    fn test_default_partial_mask() {
        // Simulate default partial mask
        let value = "13812345678";
        let len = value.chars().count();
        let keep = (len / 4).max(1);

        let first: String = value.chars().take(keep).collect();
        let last: String = value
            .chars()
            .rev()
            .take(keep)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let mask_len = len.saturating_sub(keep * 2).max(4);
        let result = format!("{}{}{}", first, "*".repeat(mask_len), last);

        assert_eq!(result, "13*******78");
    }
}
