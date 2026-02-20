//! Sensitive word filtering using Aho-Corasick.

use aho_corasick::AhoCorasick;

/// Sensitive word filter.
pub struct SensitiveWordFilter {
    matcher: Option<AhoCorasick>,
}

impl SensitiveWordFilter {
    /// Create a new sensitive word filter.
    ///
    /// LOW-007 fix: Handle AhoCorasick construction failure gracefully.
    /// In practice, AhoCorasick accepts any string patterns, so failure
    /// is extremely rare. If it does fail, we fall back to an empty filter.
    pub fn new(words: &[&str]) -> Self {
        let matcher = if words.is_empty() {
            None
        } else {
            // LOW-007: Use ok() instead of unwrap() to handle edge cases gracefully
            AhoCorasick::new(words).ok()
        };
        Self { matcher }
    }

    pub fn contains(&self, text: &str) -> bool {
        self.matcher.as_ref().is_some_and(|m| m.is_match(text))
    }

    pub fn find_all(&self, text: &str) -> Vec<String> {
        self.matcher
            .as_ref()
            .map(|m| {
                m.find_iter(text)
                    .map(|mat| text[mat.start()..mat.end()].to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn replace(&self, text: &str, replacement: &str) -> String {
        self.matcher
            .as_ref()
            .map(|m| m.replace_all(text, &[replacement]))
            .unwrap_or_else(|| text.to_string())
    }
}

impl Default for SensitiveWordFilter {
    fn default() -> Self {
        Self::new(&[])
    }
}
