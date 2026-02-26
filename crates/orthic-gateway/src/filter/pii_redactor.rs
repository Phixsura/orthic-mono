//! PII redaction engine with reversible and irreversible modes.
//!
//! Provides unified PII redaction that works with any `PiiMatch` source:
//! - **Irreversible**: Replaces PII with indexed placeholders like `[PII_EMAIL_1]`
//! - **Reversible**: Replaces PII with unique tokens, stores mapping for restoration

use crate::filter::pii::PiiMatch;
use std::collections::HashMap;

/// Redaction mode for PII handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactionMode {
    /// Irreversible: Replace PII with indexed placeholders like `[PII_EMAIL_1]`
    Irreversible,
    /// Reversible: Replace PII with encrypted tokens, store mapping for later restoration
    Reversible,
}

/// Result of a redaction operation.
#[derive(Debug, Clone)]
pub struct RedactionResult {
    /// The redacted text.
    pub redacted_text: String,
    /// Number of PII items redacted.
    pub redacted_count: usize,
    /// Mapping from placeholder to original value (for reversible mode).
    /// Empty for irreversible mode.
    pub restore_map: HashMap<String, String>,
}

/// PII redaction engine supporting reversible and irreversible modes.
pub struct PiiRedactor {
    mode: RedactionMode,
}

impl PiiRedactor {
    pub fn new(mode: RedactionMode) -> Self {
        Self { mode }
    }

    /// Redact PII matches from text.
    ///
    /// For irreversible mode: replaces with indexed placeholders like `[PII_EMAIL_1]`, `[PII_PHONE_2]`
    /// For reversible mode: replaces with unique tokens like `[PII_REV_abc123]` and builds restore map
    pub fn redact(&self, text: &str, matches: &[PiiMatch]) -> RedactionResult {
        if matches.is_empty() {
            return RedactionResult {
                redacted_text: text.to_string(),
                redacted_count: 0,
                restore_map: HashMap::new(),
            };
        }

        let mut result = text.to_string();
        let mut restore_map = HashMap::new();
        let mut counter = 0usize;

        // Process matches from end to avoid position shifts
        let mut sorted_matches: Vec<_> = matches.iter().collect();
        sorted_matches.sort_by(|a, b| b.start.cmp(&a.start));

        for m in sorted_matches {
            counter += 1;
            let placeholder = match self.mode {
                RedactionMode::Irreversible => {
                    // Category-based placeholder: [PII_EMAIL_1]
                    let type_name = m.rule_name.to_uppercase();
                    format!("[PII_{type_name}_{counter}]")
                }
                RedactionMode::Reversible => {
                    // Generate a unique token
                    let token = format!("PII_REV_{:08x}", simple_hash(&m.value, counter));
                    let placeholder = format!("[{token}]");
                    restore_map.insert(placeholder.clone(), m.value.clone());
                    placeholder
                }
            };

            result.replace_range(m.start..m.end, &placeholder);
        }

        RedactionResult {
            redacted_text: result,
            redacted_count: counter,
            restore_map,
        }
    }

    /// Restore PII values in text using the restore map from a previous redaction.
    /// Only works for reversible mode.
    pub fn restore(&self, text: &str, restore_map: &HashMap<String, String>) -> String {
        let mut result = text.to_string();
        for (placeholder, original) in restore_map {
            result = result.replace(placeholder, original);
        }
        result
    }
}

/// Simple hash function for generating reversible tokens.
/// NOT cryptographic - just for generating unique placeholders.
fn simple_hash(value: &str, counter: usize) -> u32 {
    let mut hash: u32 = 5381;
    for byte in value.bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(byte as u32);
    }
    hash = hash.wrapping_mul(33).wrapping_add(counter as u32);
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_match(rule_name: &str, value: &str, start: usize, end: usize) -> PiiMatch {
        PiiMatch {
            rule_name: rule_name.to_string(),
            display_name: rule_name.to_string(),
            value: value.to_string(),
            start,
            end,
            confidence: 0.95,
            masked: format!("[{}]", rule_name.to_uppercase()),
            category: "test".to_string(),
            risk_level: "medium".to_string(),
        }
    }

    #[test]
    fn test_irreversible_redaction() {
        let redactor = PiiRedactor::new(RedactionMode::Irreversible);
        let text = "Contact me at test@example.com please";
        //                         ^14              ^30
        let matches = vec![make_match("email", "test@example.com", 14, 30)];

        let result = redactor.redact(text, &matches);

        assert_eq!(result.redacted_count, 1);
        assert!(result.redacted_text.contains("[PII_EMAIL_1]"));
        assert!(!result.redacted_text.contains("test@example.com"));
        assert!(result.restore_map.is_empty());
    }

    #[test]
    fn test_reversible_redaction() {
        let redactor = PiiRedactor::new(RedactionMode::Reversible);
        let text = "Contact me at test@example.com please";
        let matches = vec![make_match("email", "test@example.com", 14, 30)];

        let result = redactor.redact(text, &matches);

        assert_eq!(result.redacted_count, 1);
        assert!(!result.redacted_text.contains("test@example.com"));
        assert!(result.redacted_text.contains("[PII_REV_"));
        assert_eq!(result.restore_map.len(), 1);

        // Verify restore map contains the original value
        let original = result.restore_map.values().next().unwrap();
        assert_eq!(original, "test@example.com");
    }

    #[test]
    fn test_restore() {
        let redactor = PiiRedactor::new(RedactionMode::Reversible);
        let text = "Contact me at test@example.com please";
        let matches = vec![make_match("email", "test@example.com", 14, 30)];

        let result = redactor.redact(text, &matches);
        let restored = redactor.restore(&result.redacted_text, &result.restore_map);

        assert_eq!(restored, text);
    }

    #[test]
    fn test_roundtrip() {
        let redactor = PiiRedactor::new(RedactionMode::Reversible);
        let text = "Email: user@corp.com, Phone: 123-456-7890";
        let matches = vec![
            make_match("email", "user@corp.com", 7, 20),
            make_match("phone", "123-456-7890", 29, 41),
        ];

        // Redact
        let result = redactor.redact(text, &matches);
        assert_eq!(result.redacted_count, 2);
        assert!(!result.redacted_text.contains("user@corp.com"));
        assert!(!result.redacted_text.contains("123-456-7890"));

        // Simulate LLM modifying surrounding text but preserving tokens
        let modified = result
            .redacted_text
            .replace("Email:", "E-mail:")
            .replace("Phone:", "Tel:");

        // Restore
        let restored = redactor.restore(&modified, &result.restore_map);
        assert!(restored.contains("user@corp.com"));
        assert!(restored.contains("123-456-7890"));
        assert!(restored.contains("E-mail:"));
        assert!(restored.contains("Tel:"));
    }

    #[test]
    fn test_empty_matches() {
        let redactor = PiiRedactor::new(RedactionMode::Irreversible);
        let text = "No PII here";

        let result = redactor.redact(text, &[]);

        assert_eq!(result.redacted_text, text);
        assert_eq!(result.redacted_count, 0);
        assert!(result.restore_map.is_empty());
    }

    #[test]
    fn test_multiple_same_type() {
        let redactor = PiiRedactor::new(RedactionMode::Irreversible);
        let text = "Emails: alice@a.com and bob@b.com";
        let matches = vec![
            make_match("email", "alice@a.com", 8, 19),
            make_match("email", "bob@b.com", 24, 33),
        ];

        let result = redactor.redact(text, &matches);

        assert_eq!(result.redacted_count, 2);
        // Sorted by end position descending, so bob@b.com (later) gets counter=1, alice@a.com gets counter=2
        assert!(result.redacted_text.contains("[PII_EMAIL_1]"));
        assert!(result.redacted_text.contains("[PII_EMAIL_2]"));
        assert!(!result.redacted_text.contains("alice@a.com"));
        assert!(!result.redacted_text.contains("bob@b.com"));
    }

    #[test]
    fn test_simple_hash_deterministic() {
        let h1 = simple_hash("test@example.com", 1);
        let h2 = simple_hash("test@example.com", 1);
        assert_eq!(h1, h2);

        // Different counter produces different hash
        let h3 = simple_hash("test@example.com", 2);
        assert_ne!(h1, h3);

        // Different value produces different hash
        let h4 = simple_hash("other@example.com", 1);
        assert_ne!(h1, h4);
    }
}
