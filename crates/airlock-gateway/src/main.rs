//! Airlock LLM Gateway binary.

use airlock_core::{ProxyService, Server};
use airlock_providers::{CompatibleAdapter, ProviderConfig, ProviderRegistry};
use orthic_telemetry::info_;
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Install rustls crypto provider (ring)
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    orthic_telemetry::init();

    let config: orthic_config::Config =
        orthic_config::load("config/airlock.toml", "AIRLOCK").unwrap_or_default();
    info_!(env = %config.env, "config loaded");

    let mut providers = ProviderRegistry::new();

    // Register OpenAI provider from environment
    if let Ok(api_key) = std::env::var("OPENAI_API_KEY") {
        let cfg = ProviderConfig {
            name: "openai".to_string(),
            base_url: std::env::var("OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),
            api_key: Some(api_key),
            timeout_ms: 60000,
            max_retries: 3,
        };
        providers.register(CompatibleAdapter::new(cfg));
        providers.set_default("openai");
        info_!("openai provider registered");
    } else {
        info_!("OPENAI_API_KEY not set, no providers available");
    }

    let service = ProxyService::new(providers);

    let addr: SocketAddr = "0.0.0.0:8080".parse()?;
    let server = Server::new(addr, service);

    info_!(addr = %addr, "airlock starting");
    server.run().await?;

    Ok(())
}
