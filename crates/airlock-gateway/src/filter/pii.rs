//! PII (Personally Identifiable Information) detection.

use regex::Regex;

/// PII type.
#[derive(Debug, Clone, Copy)]
pub enum PiiType {
    Email,
    Phone,
    IdCard,
    CreditCard,
}

/// PII match.
#[derive(Debug)]
pub struct PiiMatch {
    pub pii_type: PiiType,
    pub value: String,
    pub start: usize,
    pub end: usize,
}

/// PII filter.
pub struct PiiFilter {
    email_regex: Regex,
    phone_regex: Regex,
}

impl PiiFilter {
    pub fn new() -> Self {
        Self {
            email_regex: Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").unwrap(),
            phone_regex: Regex::new(r"1[3-9]\d{9}").unwrap(),
        }
    }

    pub fn detect(&self, text: &str) -> Vec<PiiMatch> {
        let mut matches = Vec::new();

        for mat in self.email_regex.find_iter(text) {
            matches.push(PiiMatch {
                pii_type: PiiType::Email,
                value: mat.as_str().to_string(),
                start: mat.start(),
                end: mat.end(),
            });
        }

        for mat in self.phone_regex.find_iter(text) {
            matches.push(PiiMatch {
                pii_type: PiiType::Phone,
                value: mat.as_str().to_string(),
                start: mat.start(),
                end: mat.end(),
            });
        }

        matches
    }

    pub fn mask(&self, text: &str) -> String {
        let mut result = text.to_string();
        result = self.email_regex.replace_all(&result, "[EMAIL]").to_string();
        result = self.phone_regex.replace_all(&result, "[PHONE]").to_string();
        result
    }
}

impl Default for PiiFilter {
    fn default() -> Self {
        Self::new()
    }
}
