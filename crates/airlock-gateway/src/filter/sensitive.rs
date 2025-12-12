//! Sensitive word filtering using Aho-Corasick.

use aho_corasick::AhoCorasick;

/// Sensitive word filter.
pub struct SensitiveWordFilter {
    matcher: Option<AhoCorasick>,
}

impl SensitiveWordFilter {
    pub fn new(words: &[&str]) -> Self {
        let matcher = if words.is_empty() {
            None
        } else {
            Some(AhoCorasick::new(words).unwrap())
        };
        Self { matcher }
    }

    pub fn contains(&self, text: &str) -> bool {
        self.matcher
            .as_ref()
            .is_some_and(|m| m.is_match(text))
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
