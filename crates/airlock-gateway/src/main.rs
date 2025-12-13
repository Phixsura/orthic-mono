//! Airlock LLM Gateway binary.

use airlock_core::{ProxyService, Server};
use airlock_providers::ProviderRegistry;
use orthic_telemetry::info_;
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize telemetry
    orthic_telemetry::init();

    // Load config (use default if file doesn't exist)
    let config: orthic_config::Config =
        orthic_config::load("config/airlock.toml", "AIRLOCK").unwrap_or_default();
    info_!(env = %config.env, "config loaded");

    // Create provider registry
    let providers = ProviderRegistry::new();
    // TODO: register providers from config

    // Create service
    let service = ProxyService::new(providers);

    // Start server
    let addr: SocketAddr = "0.0.0.0:8080".parse()?;
    let server = Server::new(addr, service);

    info_!(addr = %addr, "airlock starting");
    server.run().await?;

    Ok(())
}
