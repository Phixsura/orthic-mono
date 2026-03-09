//! Provider registry for managing multiple providers.

use crate::{ChatStream, Provider, ProviderError, UniversalRequest, UniversalResponse};
use std::collections::HashMap;
use std::sync::Arc;

/// Registry holding all configured providers.
pub struct ProviderRegistry {
    providers: HashMap<String, Arc<dyn Provider>>,
    default: Option<String>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
            default: None,
        }
    }

    /// Register a provider.
    pub fn register<P: Provider + 'static>(&mut self, provider: P) {
        let name = provider.name().to_string();
        self.providers.insert(name, Arc::new(provider));
    }

    /// Set default provider.
    pub fn set_default(&mut self, name: &str) {
        if self.providers.contains_key(name) {
            self.default = Some(name.to_string());
        }
    }

    /// Get provider by name.
    pub fn get(&self, name: &str) -> Option<Arc<dyn Provider>> {
        self.providers.get(name).cloned()
    }

    /// Get default provider.
    pub fn default_provider(&self) -> Option<Arc<dyn Provider>> {
        self.default
            .as_ref()
            .and_then(|n| self.providers.get(n).cloned())
    }

    /// List all registered provider names.
    pub fn list(&self) -> Vec<&str> {
        self.providers.keys().map(|s| s.as_str()).collect()
    }

    /// Route request to appropriate provider.
    pub async fn chat(&self, req: &UniversalRequest) -> Result<UniversalResponse, ProviderError> {
        let provider = self.resolve(&req.model)?;
        provider.chat(req).await
    }

    /// Route streaming request.
    pub async fn chat_stream(&self, req: &UniversalRequest) -> Result<ChatStream, ProviderError> {
        let provider = self.resolve(&req.model)?;
        provider.chat_stream(req).await
    }

    fn resolve(&self, model: &str) -> Result<Arc<dyn Provider>, ProviderError> {
        // Try exact match first
        if let Some(p) = self.providers.get(model) {
            return Ok(p.clone());
        }

        // Try prefix match (e.g., "gpt-4" -> "openai").
        // Sort by name length descending for deterministic longest-prefix-first matching.
        let mut entries: Vec<_> = self.providers.iter().collect();
        entries.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

        for (name, provider) in entries {
            if model.starts_with(name.as_str()) {
                return Ok(provider.clone());
            }
        }

        // Fall back to default
        self.default_provider()
            .ok_or_else(|| ProviderError::Unavailable(format!("no provider for model: {}", model)))
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}
