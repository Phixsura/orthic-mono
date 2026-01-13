//! Simple PII detection without database dependency.
//!
//! Provides built-in regex patterns for common PII types:
//! - Email, Phone, SSN, Credit Card, IP Address
//! - Bank Account, Passport, Driver's License
//!
//! This detector is designed for RouteConfig integration and
//! can be used directly in guardrails handlers without PostgreSQL.

use crate::filter::pii::{PiiDetection, PiiMatch};
use crate::filter::validators::{LuhnValidator, PiiValidator};
use crate::routing::PiiType;
use regex::Regex;
use std::collections::HashMap;
use std::sync::Arc;

/// Simple PII detector with built-in patterns.
///
/// Unlike `PiiDetector`, this requires no database and uses
/// built-in regex patterns configured via `PiiType`.
pub struct SimplePiiDetector {
    /// Enabled PII types from RouteConfig.
    enabled_types: Vec<PiiType>,
    /// Pre-compiled regex patterns.
    patterns: HashMap<PiiType, CompiledPattern>,
    /// Optional validators for certain types.
    validators: HashMap<PiiType, Arc<dyn PiiValidator>>,
}

struct CompiledPattern {
    regex: Regex,
    display_name: &'static str,
    mask_pattern: &'static str,
    category: &'static str,
}

impl SimplePiiDetector {
    /// Create a new simple PII detector for the specified types.
    pub fn new(types: Vec<PiiType>) -> Self {
        let mut patterns = HashMap::new();
        let mut validators: HashMap<PiiType, Arc<dyn PiiValidator>> = HashMap::new();

        // Pre-compile patterns for enabled types
        for pii_type in &types {
            if let Some(pattern) = Self::get_pattern(pii_type) {
                patterns.insert(pii_type.clone(), pattern);
            }
        }

        // Add validators for types that need them
        validators.insert(PiiType::CreditCard, Arc::new(LuhnValidator));

        Self {
            enabled_types: types,
            patterns,
            validators,
        }
    }

    /// Create a detector that checks all PII types.
    pub fn all_types() -> Self {
        Self::new(vec![
            PiiType::Email,
            PiiType::Phone,
            PiiType::Ssn,
            PiiType::CreditCard,
            PiiType::IpAddress,
            PiiType::BankAccount,
            PiiType::Passport,
            PiiType::DriversLicense,
        ])
    }

    /// Get the built-in pattern for a PII type.
    fn get_pattern(pii_type: &PiiType) -> Option<CompiledPattern> {
        let (pattern, display_name, mask_pattern, category) = match pii_type {
            PiiType::Email => (
                r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}",
                "Email Address",
                "[EMAIL]",
                "contact",
            ),
            PiiType::Phone => (
                // Matches various phone formats: +1-xxx-xxx-xxxx, (xxx) xxx-xxxx, etc.
                r"(?:\+?1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}|\d{11}",
                "Phone Number",
                "[PHONE]",
                "contact",
            ),
            PiiType::Ssn => (
                // US SSN: xxx-xx-xxxx
                r"\b\d{3}[-\s]?\d{2}[-\s]?\d{4}\b",
                "SSN",
                "[SSN]",
                "government_id",
            ),
            PiiType::CreditCard => (
                // Credit card: 13-19 digits with optional separators
                r"\b(?:\d{4}[-\s]?){3}\d{1,4}\b|\b\d{13,19}\b",
                "Credit Card",
                "[CREDIT_CARD]",
                "financial",
            ),
            PiiType::IpAddress => (
                // IPv4 address
                r"\b(?:(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\.){3}(?:25[0-5]|2[0-4][0-9]|[01]?[0-9][0-9]?)\b",
                "IP Address",
                "[IP_ADDRESS]",
                "network",
            ),
            PiiType::BankAccount => (
                // Bank account: 8-17 digits
                r"\b\d{8,17}\b",
                "Bank Account",
                "[BANK_ACCOUNT]",
                "financial",
            ),
            PiiType::Passport => (
                // Passport: alphanumeric, 6-9 characters
                r"\b[A-Z]{1,2}\d{6,8}\b",
                "Passport",
                "[PASSPORT]",
                "government_id",
            ),
            PiiType::DriversLicense => (
                // Driver's license: alphanumeric, various formats
                r"\b[A-Z]{1,2}\d{5,8}\b",
                "Driver's License",
                "[DRIVERS_LICENSE]",
                "government_id",
            ),
            PiiType::IdCard => (
                // ID Card: various formats, typically alphanumeric
                r"\b[A-Z0-9]{6,18}\b",
                "ID Card",
                "[ID_CARD]",
                "government_id",
            ),
            // Name and Address require NLP, return None
            PiiType::Name | PiiType::Address => return None,
        };

        Some(CompiledPattern {
            regex: Regex::new(pattern).expect("invalid built-in pattern"),
            display_name,
            mask_pattern,
            category,
        })
    }

    /// Check if any PII types are enabled.
    pub fn has_types(&self) -> bool {
        !self.enabled_types.is_empty()
    }

    /// Detect PII in text.
    pub fn detect(&self, text: &str) -> Vec<PiiMatch> {
        let mut matches = Vec::new();

        for pii_type in &self.enabled_types {
            let Some(pattern) = self.patterns.get(pii_type) else {
                continue;
            };

            for m in pattern.regex.find_iter(text) {
                let value = m.as_str().to_string();

                // Apply validator if present
                if let Some(validator) = self.validators.get(pii_type) {
                    // For credit card, remove separators before validation
                    let clean_value: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
                    if !validator.validate(&clean_value) {
                        continue; // Validation failed
                    }
                }

                matches.push(PiiMatch {
                    rule_name: format!("{:?}", pii_type).to_lowercase(),
                    display_name: pattern.display_name.to_string(),
                    value: value.clone(),
                    start: m.start(),
                    end: m.end(),
                    confidence: 0.9, // Built-in patterns have fixed confidence
                    masked: pattern.mask_pattern.to_string(),
                    category: pattern.category.to_string(),
                    risk_level: "medium".to_string(),
                });
            }
        }

        // Sort by position
        matches.sort_by_key(|m| m.start);
        matches
    }

    /// Mask all PII in text.
    pub fn mask(&self, text: &str) -> String {
        let matches = self.detect(text);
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
}

impl Default for SimplePiiDetector {
    fn default() -> Self {
        Self::all_types()
    }
}

#[async_trait::async_trait]
impl PiiDetection for SimplePiiDetector {
    async fn detect_pii(&self, text: &str) -> Vec<PiiMatch> {
        // Synchronous implementation wrapped for async interface
        self.detect(text)
    }

    async fn mask_pii(&self, text: &str) -> String {
        self.mask(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_email() {
        let detector = SimplePiiDetector::new(vec![PiiType::Email]);
        let matches = detector.detect("Contact me at test@example.com please");

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "test@example.com");
        assert_eq!(matches[0].display_name, "Email Address");
    }

    #[test]
    fn test_detect_phone() {
        let detector = SimplePiiDetector::new(vec![PiiType::Phone]);

        let matches = detector.detect("Call me at 123-456-7890");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].display_name, "Phone Number");

        let matches2 = detector.detect("My number is (123) 456-7890");
        assert_eq!(matches2.len(), 1);
    }

    #[test]
    fn test_detect_credit_card() {
        let detector = SimplePiiDetector::new(vec![PiiType::CreditCard]);

        // Valid card (passes Luhn)
        let matches = detector.detect("Card: 4111111111111111");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].display_name, "Credit Card");

        // With separators
        let matches2 = detector.detect("Card: 4111-1111-1111-1111");
        assert_eq!(matches2.len(), 1);
    }

    #[test]
    fn test_detect_ip_address() {
        let detector = SimplePiiDetector::new(vec![PiiType::IpAddress]);

        let matches = detector.detect("Server IP: 192.168.1.100");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "192.168.1.100");
    }

    #[test]
    fn test_detect_ssn() {
        let detector = SimplePiiDetector::new(vec![PiiType::Ssn]);

        let matches = detector.detect("SSN: 123-45-6789");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].display_name, "SSN");
    }

    #[test]
    fn test_mask_multiple() {
        let detector = SimplePiiDetector::new(vec![PiiType::Email, PiiType::Phone]);

        let masked = detector.mask("Email: test@example.com, Phone: 123-456-7890");
        assert!(masked.contains("[EMAIL]"));
        assert!(masked.contains("[PHONE]"));
        assert!(!masked.contains("test@example.com"));
        assert!(!masked.contains("123-456-7890"));
    }

    #[test]
    fn test_all_types() {
        let detector = SimplePiiDetector::all_types();
        assert!(detector.has_types());

        let text = "Email: a@b.com, Phone: 123-456-7890, IP: 10.0.0.1, SSN: 123-45-6789";
        let matches = detector.detect(text);

        // Should detect multiple types
        assert!(matches.len() >= 3);
    }

    #[test]
    fn test_empty_types() {
        let detector = SimplePiiDetector::new(vec![]);
        assert!(!detector.has_types());

        let matches = detector.detect("test@example.com");
        assert!(matches.is_empty());
    }

    #[tokio::test]
    async fn test_async_interface() {
        let detector = SimplePiiDetector::new(vec![PiiType::Email]);

        let matches = detector.detect_pii("test@example.com").await;
        assert_eq!(matches.len(), 1);

        let masked = detector.mask_pii("test@example.com").await;
        assert_eq!(masked, "[EMAIL]");
    }
}
