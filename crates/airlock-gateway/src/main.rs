//! Airlock LLM Gateway binary.
//!
//! Configuration sources (set AIRLOCK_CONFIG_SOURCE):
//! - "env" (default): Load from environment variables, uses simple ProxyService
//! - "database": Load from PostgreSQL with full auth/quota/billing pipeline via GatewayService

mod providers;

use airlock_core::{ProxyService, Server};
use airlock_gateway::{quota::QuotaChecker, GatewayServer, GatewayService};
use orthic_storage::{BillingStore, CachedStore, Store};
use std::sync::Arc;
use orthic_telemetry::{error_, info_};
use std::net::SocketAddr;

/// Configuration source for providers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ConfigSource {
    #[default]
    Env,
    Database,
}

impl ConfigSource {
    fn from_env() -> Self {
        match std::env::var("AIRLOCK_CONFIG_SOURCE")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "database" | "db" | "postgres" | "pg" => Self::Database,
            _ => Self::Env,
        }
    }
}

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

    let config_source = ConfigSource::from_env();
    info_!(source = ?config_source, "config source");

    let addr: SocketAddr = std::env::var("AIRLOCK_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8080".to_string())
        .parse()?;

    match config_source {
        ConfigSource::Env => {
            // Simple mode: just provider registry, no auth/quota/billing
            let registry = providers::build_registry();
            let service = ProxyService::new(registry);
            let server = Server::new(addr, service);

            info_!(addr = %addr, "airlock starting (simple mode)");
            server.run().await?;
        }
        ConfigSource::Database => {
            // Enterprise mode: full auth/quota/billing pipeline
            // Uses DynamicForwarder - no static ProviderRegistry needed
            let database_url = std::env::var("DATABASE_URL")
                .expect("DATABASE_URL required when AIRLOCK_CONFIG_SOURCE=database");

            let pool = orthic_storage::create_pool(Some(&database_url))
                .await
                .map_err(|e| {
                    error_!(error = %e, "failed to connect to database");
                    e
                })?;
            info_!("database pool created");

            // Initialize store and services
            let store = Store::new(pool.clone());
            let billing = BillingStore::new(pool.clone());

            // Initialize Redis for quota (required for enterprise mode)
            let redis_url =
                std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
            let quota = QuotaChecker::connect(&redis_url).await.map_err(|e| {
                error_!(error = %e, "failed to connect to Redis");
                e
            })?;
            info_!("redis connected");

            // Create cached store with Redis Pub/Sub invalidation
            let cached_store = Arc::new(CachedStore::new(store, &redis_url).await.map_err(|e| {
                error_!(error = %e, "failed to create cached store");
                e
            })?);

            // Start cache invalidation subscriber (listens for config changes)
            cached_store.start_invalidation_subscriber(&redis_url);
            info_!("cache invalidation subscriber started");

            // GatewayService composes:
            // - ProxyService<EnterpriseHooks> for chat completions
            // - ManagementApi for admin endpoints
            // Provider info is cached with immediate invalidation via Redis Pub/Sub
            let service = GatewayService::new(cached_store, quota, billing);
            let server = GatewayServer::new(addr, service);

            info_!(addr = %addr, "airlock starting (enterprise mode)");
            server.run().await?;
        }
    }

    Ok(())
}
