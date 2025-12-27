//! Provider setup and configuration for simple (env-based) mode.
//!
//! In enterprise mode (database config), providers are loaded dynamically
//! at request time using DynamicForwarder - no static registry needed.
//!
//! Supports three provider modes:
//! - Compatible: OpenAI-compatible API (default)
//! - Native: Provider-specific API (Anthropic Messages API)
//! - Proxy: Passthrough forwarding

use airlock_providers::{
    Anthropic, CompatibleAdapter, Passthrough, ProviderConfig, ProviderRegistry,
};
use orthic_telemetry::info_;

/// Provider mode determines how to communicate with the LLM provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProviderMode {
    /// OpenAI-compatible API (works with most providers)
    #[default]
    Compatible,
    /// Provider-specific native API
    Native,
    /// Passthrough proxy (no transformation)
    Proxy,
}

impl ProviderMode {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "native" => Self::Native,
            "proxy" => Self::Proxy,
            _ => Self::Compatible,
        }
    }

    pub fn from_env() -> Self {
        Self::from_str(&std::env::var("AIRLOCK_PROVIDER_MODE").unwrap_or_default())
    }
}

/// Build provider registry from environment variables.
pub fn build_registry() -> ProviderRegistry {
    let mode = ProviderMode::from_env();
    info_!(mode = ?mode, "provider mode");

    let mut registry = ProviderRegistry::new();

    // Register OpenAI provider
    if let Ok(api_key) = std::env::var("OPENAI_API_KEY") {
        register_openai(&mut registry, api_key, mode);
    }

    // Register Anthropic provider
    if let Ok(api_key) = std::env::var("ANTHROPIC_API_KEY") {
        register_anthropic(&mut registry, api_key, mode);
    }

    // Set default provider (prefer OpenAI, fallback to Anthropic)
    if registry.get("openai").is_some() {
        registry.set_default("openai");
    } else if registry.get("anthropic").is_some() {
        registry.set_default("anthropic");
    } else {
        info_!("no API keys configured, no providers available");
    }

    registry
}

fn register_openai(registry: &mut ProviderRegistry, api_key: String, mode: ProviderMode) {
    let base_url = std::env::var("OPENAI_BASE_URL")
        .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());

    let cfg = ProviderConfig {
        name: "openai".to_string(),
        base_url,
        api_key: Some(api_key),
        timeout_ms: 60000,
        max_retries: 3,
        ..Default::default()
    };

    match mode {
        ProviderMode::Compatible | ProviderMode::Native => {
            // OpenAI native = compatible (same API)
            registry.register(CompatibleAdapter::new(cfg));
        }
        ProviderMode::Proxy => {
            registry.register(Passthrough::new(cfg));
        }
    }

    info_!(provider = "openai", mode = ?mode, "provider registered");
}

fn register_anthropic(registry: &mut ProviderRegistry, api_key: String, mode: ProviderMode) {
    let base_url = std::env::var("ANTHROPIC_BASE_URL")
        .unwrap_or_else(|_| "https://api.anthropic.com".to_string());

    let cfg = ProviderConfig {
        name: "anthropic".to_string(),
        base_url,
        api_key: Some(api_key),
        timeout_ms: 60000,
        max_retries: 3,
        ..Default::default()
    };

    match mode {
        ProviderMode::Compatible => {
            // Use OpenAI-compatible adapter for Anthropic
            // Note: Anthropic doesn't have native OpenAI-compatible endpoint
            // This requires a translation layer or external proxy
            registry.register(CompatibleAdapter::new(cfg));
        }
        ProviderMode::Native => {
            // Use native Anthropic Messages API
            registry.register(Anthropic::new(cfg));
        }
        ProviderMode::Proxy => {
            registry.register(Passthrough::new(cfg));
        }
    }

    info_!(provider = "anthropic", mode = ?mode, "provider registered");
}
