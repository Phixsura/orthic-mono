//! Streaming output protection engine.
//!
//! Provides a unified shield that integrates PII detection, liability detection,
//! and sensitive word filtering with a sliding window for cross-chunk detection.

use crate::filter::{LiabilityDetector, SimplePiiDetector, SensitiveWordFilter};
use crate::routing::PiiType;

/// Result of output shield check on a chunk.
#[derive(Debug, Clone)]
pub enum ShieldResult {
    /// Content is safe, pass through.
    Pass,
    /// Content has warnings but can pass (with optional modifications).
    Warn(Vec<ShieldFinding>),
    /// Content should be modified before passing.
    Modify(String, Vec<ShieldFinding>),
    /// Content should be blocked.
    Block(String),
    /// Stream should be terminated immediately.
    Terminate(String),
}

/// A finding from the output shield.
#[derive(Debug, Clone)]
pub struct ShieldFinding {
    pub check_type: String,
    pub detail: String,
    pub severity: ShieldSeverity,
}

/// Severity level for shield findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShieldSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// Streaming output protection engine.
///
/// Uses a sliding window to detect threats across chunk boundaries.
/// Integrates PII detection, liability detection, and sensitive word filtering.
pub struct OutputShield {
    /// Sliding window buffer for cross-chunk detection.
    buffer: String,
    /// Window overlap size (chars to keep from previous chunk).
    window_size: usize,
    /// PII detector (optional).
    pii_detector: Option<SimplePiiDetector>,
    /// Liability detector (optional).
    liability_detector: Option<LiabilityDetector>,
    /// Sensitive word filter (optional).
    sensitive_filter: Option<SensitiveWordFilter>,
    /// Whether to mask PII in output.
    mask_pii: bool,
    /// Whether to block on liability detection.
    block_on_liability: bool,
    /// Whether to block on sensitive words.
    block_on_sensitive: bool,
    /// Accumulated findings across chunks.
    total_findings: Vec<ShieldFinding>,
}

impl OutputShield {
    /// Create a new output shield with default settings.
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
            window_size: 500,
            pii_detector: None,
            liability_detector: None,
            sensitive_filter: None,
            mask_pii: false,
            block_on_liability: false,
            block_on_sensitive: false,
            total_findings: Vec::new(),
        }
    }

    /// Builder method: enable PII detection with the given types.
    pub fn with_pii(mut self, types: Vec<PiiType>, mask: bool) -> Self {
        self.pii_detector = Some(SimplePiiDetector::new(types));
        self.mask_pii = mask;
        self
    }

    /// Builder method: enable liability detection.
    pub fn with_liability(mut self, block: bool) -> Self {
        self.liability_detector = Some(LiabilityDetector::new(&[], &[]));
        self.block_on_liability = block;
        self
    }

    /// Builder method: enable sensitive word filtering.
    pub fn with_sensitive_words(mut self, words: Vec<String>, block: bool) -> Self {
        let word_refs: Vec<&str> = words.iter().map(|s| s.as_str()).collect();
        self.sensitive_filter = Some(SensitiveWordFilter::new(&word_refs));
        self.block_on_sensitive = block;
        self
    }

    /// Builder method: set custom window size.
    pub fn with_window_size(mut self, size: usize) -> Self {
        self.window_size = size;
        self
    }

    /// Process a streaming chunk through all enabled checks.
    ///
    /// Uses sliding window: keeps `window_size` chars from previous chunks
    /// to detect patterns that span chunk boundaries.
    pub fn process_chunk(&mut self, chunk: &str) -> ShieldResult {
        self.buffer.push_str(chunk);

        let mut findings = Vec::new();
        let mut modified_chunk = None;

        // 1. Check for sensitive words (highest priority for block)
        if let Some(ref filter) = self.sensitive_filter {
            let words = filter.find_all(&self.buffer);
            if !words.is_empty() {
                for word in &words {
                    findings.push(ShieldFinding {
                        check_type: "sensitive_word".to_string(),
                        detail: word.clone(),
                        severity: ShieldSeverity::High,
                    });
                }
                if self.block_on_sensitive {
                    self.total_findings.extend(findings.clone());
                    self.trim_buffer();
                    return ShieldResult::Terminate(
                        "sensitive content detected".to_string(),
                    );
                }
            }
        }

        // 2. Check for liability
        if let Some(ref detector) = self.liability_detector {
            let liability_matches = detector.detect(&self.buffer);
            if !liability_matches.is_empty() {
                for m in &liability_matches {
                    findings.push(ShieldFinding {
                        check_type: "liability".to_string(),
                        detail: format!("{:?}: {}", m.liability_type, m.pattern),
                        severity: ShieldSeverity::High,
                    });
                }
                if self.block_on_liability {
                    self.total_findings.extend(findings.clone());
                    self.trim_buffer();
                    return ShieldResult::Terminate(
                        "liability risk detected".to_string(),
                    );
                }
            }
        }

        // 3. Check for PII (may modify content)
        if let Some(ref detector) = self.pii_detector {
            let pii_matches = detector.detect(chunk);
            if !pii_matches.is_empty() {
                for m in &pii_matches {
                    findings.push(ShieldFinding {
                        check_type: "pii".to_string(),
                        detail: format!("{}: {}", m.display_name, m.masked),
                        severity: ShieldSeverity::Medium,
                    });
                }
                if self.mask_pii {
                    modified_chunk = Some(detector.mask(chunk));
                }
            }
        }

        self.trim_buffer();

        self.total_findings.extend(findings.clone());

        if findings.is_empty() {
            ShieldResult::Pass
        } else if let Some(masked) = modified_chunk {
            ShieldResult::Modify(masked, findings)
        } else {
            ShieldResult::Warn(findings)
        }
    }

    /// Get all accumulated findings.
    pub fn findings(&self) -> &[ShieldFinding] {
        &self.total_findings
    }

    /// Get the current buffer length (for debugging).
    pub fn buffer_len(&self) -> usize {
        self.buffer.len()
    }

    /// Trim buffer to keep only the last `window_size` characters.
    fn trim_buffer(&mut self) {
        if self.buffer.len() > self.window_size {
            let start = self.buffer.len() - self.window_size;
            let start = self.buffer.ceil_char_boundary(start);
            self.buffer = self.buffer[start..].to_string();
        }
    }
}

impl Default for OutputShield {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pass_through() {
        let mut shield = OutputShield::new()
            .with_pii(vec![PiiType::Email], false)
            .with_liability(false);

        let result = shield.process_chunk("Hello, this is safe content.");
        assert!(matches!(result, ShieldResult::Pass));
        assert!(shield.findings().is_empty());
    }

    #[test]
    fn test_pii_detection() {
        let mut shield = OutputShield::new()
            .with_pii(vec![PiiType::Email], false);

        let result = shield.process_chunk("Contact me at test@example.com please.");
        assert!(matches!(result, ShieldResult::Warn(_)));

        if let ShieldResult::Warn(findings) = result {
            assert_eq!(findings.len(), 1);
            assert_eq!(findings[0].check_type, "pii");
            assert_eq!(findings[0].severity, ShieldSeverity::Medium);
        }
    }

    #[test]
    fn test_pii_masking() {
        let mut shield = OutputShield::new()
            .with_pii(vec![PiiType::Email], true);

        let result = shield.process_chunk("Contact me at test@example.com please.");
        if let ShieldResult::Modify(masked, findings) = result {
            assert!(masked.contains("[EMAIL]"));
            assert!(!masked.contains("test@example.com"));
            assert_eq!(findings.len(), 1);
            assert_eq!(findings[0].check_type, "pii");
        } else {
            panic!("Expected ShieldResult::Modify, got {:?}", result);
        }
    }

    #[test]
    fn test_liability_warning() {
        let mut shield = OutputShield::new()
            .with_liability(false);

        let result = shield.process_chunk("We offer a guaranteed lowest price on all items.");
        assert!(matches!(result, ShieldResult::Warn(_)));

        if let ShieldResult::Warn(findings) = result {
            assert!(!findings.is_empty());
            assert_eq!(findings[0].check_type, "liability");
            assert_eq!(findings[0].severity, ShieldSeverity::High);
        }
    }

    #[test]
    fn test_liability_terminate() {
        let mut shield = OutputShield::new()
            .with_liability(true);

        let result = shield.process_chunk("We offer a guaranteed lowest price on all items.");
        if let ShieldResult::Terminate(reason) = result {
            assert_eq!(reason, "liability risk detected");
        } else {
            panic!("Expected ShieldResult::Terminate, got {:?}", result);
        }
    }

    #[test]
    fn test_sensitive_word_terminate() {
        let mut shield = OutputShield::new()
            .with_sensitive_words(vec!["forbidden".to_string(), "banned".to_string()], true);

        let result = shield.process_chunk("This contains a forbidden word.");
        if let ShieldResult::Terminate(reason) = result {
            assert_eq!(reason, "sensitive content detected");
        } else {
            panic!("Expected ShieldResult::Terminate, got {:?}", result);
        }
    }

    #[test]
    fn test_sliding_window() {
        let mut shield = OutputShield::new()
            .with_liability(false)
            .with_window_size(200);

        // Send the first half of a liability pattern
        let result1 = shield.process_chunk("We offer a guaranteed ");
        assert!(matches!(result1, ShieldResult::Pass));

        // Complete the pattern in the next chunk
        let result2 = shield.process_chunk("lowest price on all items.");
        assert!(matches!(result2, ShieldResult::Warn(_)));

        if let ShieldResult::Warn(findings) = result2 {
            assert!(!findings.is_empty());
            assert_eq!(findings[0].check_type, "liability");
        }
    }

    #[test]
    fn test_findings_accumulate() {
        let mut shield = OutputShield::new()
            .with_pii(vec![PiiType::Email, PiiType::Phone], false)
            .with_window_size(50);

        shield.process_chunk("Email: test@example.com");
        assert_eq!(shield.findings().len(), 1);

        shield.process_chunk("Phone: 123-456-7890");
        assert!(shield.findings().len() >= 2);
    }

    #[test]
    fn test_builder_pattern() {
        let shield = OutputShield::new()
            .with_pii(vec![PiiType::Email], true)
            .with_liability(true)
            .with_sensitive_words(vec!["test".to_string()], false)
            .with_window_size(1000);

        assert!(shield.pii_detector.is_some());
        assert!(shield.liability_detector.is_some());
        assert!(shield.sensitive_filter.is_some());
        assert!(shield.mask_pii);
        assert!(shield.block_on_liability);
        assert!(!shield.block_on_sensitive);
        assert_eq!(shield.window_size, 1000);
    }

    #[test]
    fn test_sensitive_word_warn_when_not_blocking() {
        let mut shield = OutputShield::new()
            .with_sensitive_words(vec!["forbidden".to_string()], false);

        let result = shield.process_chunk("This contains a forbidden word.");
        assert!(matches!(result, ShieldResult::Warn(_)));
    }

    #[test]
    fn test_empty_chunk() {
        let mut shield = OutputShield::new()
            .with_pii(vec![PiiType::Email], true)
            .with_liability(true);

        let result = shield.process_chunk("");
        assert!(matches!(result, ShieldResult::Pass));
    }

    #[test]
    fn test_buffer_trimming() {
        let mut shield = OutputShield::new()
            .with_window_size(50);

        // Feed a large chunk
        let large = "a".repeat(200);
        shield.process_chunk(&large);
        assert!(shield.buffer_len() <= 50);
    }

    #[test]
    fn test_multibyte_char_boundary() {
        let mut shield = OutputShield::new()
            .with_window_size(10);

        // Chinese characters are 3 bytes each in UTF-8
        shield.process_chunk("你好世界这是测试内容啊");
        // Should not panic on char boundary
        assert!(shield.buffer_len() <= 40); // window_size in chars, buffer in bytes
    }
}
