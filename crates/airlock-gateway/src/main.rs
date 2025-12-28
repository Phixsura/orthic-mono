//! Airlock LLM Gateway binary.
//!
//! # Configuration
//!
//! Configuration is loaded with the following priority (highest to lowest):
//! 1. Environment variables (AIRLOCK__*)
//! 2. Config file (--config or AIRLOCK_CONFIG)
//! 3. Embedded compile-time config (debug=development, release=release)
//!
//! # Modes
//!
//! - Simple mode (default): Uses env-configured providers, no database required
//! - Enterprise mode: Full auth/quota/billing with PostgreSQL + Redis
//!
//! Set `mode = "enterprise"` in config or `AIRLOCK__MODE=enterprise` to enable.

mod providers;

use airlock_core::{ProxyService, Server};
use airlock_gateway::{
    config::{Config, RateLimitAlgorithm},
    filter::{PiiDetection, PiiDetector},
    quota::QuotaChecker,
    ChatLogRetention, GatewayServer, GatewayService,
};
use orthic_settings::{CacheConfig as SettingsCacheConfig, CachedSettingsStore, PgSettingsStore};
use orthic_storage::{
    encryption::EncryptionService, BillingStore, CachedStore, ChatLogStore, PiiRuleStore, Store,
};
use orthic_telemetry::{error_, info_, warn_};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Install rustls crypto provider (ring)
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    // Load config: embedded -> file -> env vars
    let config = airlock_gateway::config::load_from_args().unwrap_or_else(|e| {
        eprintln!("config error: {e}, using defaults");
        Config::default()
    });

    // Initialize logging/tracing
    let otel_enabled = init_telemetry(&config).await;

    info_!(
        env = %config.env,
        mode = %config.mode(),
        "config loaded"
    );

    // Initialize Prometheus metrics if enabled
    if config.metrics.enabled {
        let metrics_addr = format!("0.0.0.0:{}", config.metrics.port);
        match orthic_telemetry::metrics::init_metrics(&metrics_addr) {
            Ok(_) => info_!(port = config.metrics.port, "metrics server started"),
            Err(e) => warn_!(error = %e, "failed to start metrics server"),
        }
    }

    let addr: SocketAddr = config.server.addr().parse()?;

    let result = if config.is_enterprise() {
        run_enterprise(config, addr).await
    } else {
        run_simple(addr).await
    };

    // Shutdown OTel if enabled
    if otel_enabled {
        orthic_telemetry::otel::shutdown_otel();
    }

    result
}

/// Initialize telemetry (logging + optional distributed tracing).
///
/// Returns true if OTel tracing was enabled.
async fn init_telemetry(config: &Config) -> bool {
    if config.tracing.enabled {
        // Initialize with OpenTelemetry
        let otel_config = orthic_telemetry::otel::OtelConfig::new(&config.tracing.service_name)
            .with_endpoint(&config.tracing.otlp_endpoint)
            .with_sample_rate(config.tracing.sample_rate)
            .with_console(true); // Also log to console

        match orthic_telemetry::otel::init_otel(otel_config).await {
            Ok(_) => {
                // Can't use info_! here since subscriber just got initialized
                eprintln!(
                    "OpenTelemetry tracing enabled: endpoint={}, sample_rate={}",
                    config.tracing.otlp_endpoint, config.tracing.sample_rate
                );
                true
            }
            Err(e) => {
                eprintln!("Failed to initialize OpenTelemetry: {e}, falling back to basic logging");
                orthic_telemetry::init();
                false
            }
        }
    } else {
        // Basic logging only
        orthic_telemetry::init();
        false
    }
}

/// Simple mode: env-configured providers, no database.
async fn run_simple(addr: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
    let registry = providers::build_registry();
    let service = ProxyService::new(registry);
    let server = Server::new(addr, service);

    info_!(addr = %addr, "airlock starting (simple mode)");
    server.run().await?;
    Ok(())
}

/// Enterprise mode: full auth/quota/billing pipeline.
async fn run_enterprise(
    config: Config,
    addr: SocketAddr,
) -> Result<(), Box<dyn std::error::Error>> {
    // Database connection
    let db_url = &config.database.url;
    if db_url.is_empty() {
        return Err("database.url required for enterprise mode".into());
    }

    let pool = orthic_storage::create_pool(Some(db_url))
        .await
        .map_err(|e| {
            error_!(error = %e, "failed to connect to database");
            e
        })?;
    info_!("database pool created");

    let store = Store::new(pool.clone());
    let billing = BillingStore::new(pool.clone());

    // Redis connection
    let redis_url = &config.redis.url;
    if redis_url.is_empty() {
        return Err("redis.url required for enterprise mode".into());
    }

    // Create QuotaChecker based on configured algorithm
    let quota = match config.quota.algorithm {
        RateLimitAlgorithm::FixedWindow => {
            info_!(
                algorithm = "fixed_window",
                "using fixed window rate limiting"
            );
            QuotaChecker::connect(redis_url).await.map_err(|e| {
                error_!(error = %e, "failed to connect to Redis");
                e
            })?
        }
        RateLimitAlgorithm::TokenBucket => {
            let burst = config.quota.token_bucket.burst_divisor;
            info_!(
                algorithm = "token_bucket",
                burst_divisor = burst,
                "using token bucket rate limiting"
            );
            QuotaChecker::connect_with_bucket(redis_url)
                .await
                .map_err(|e| {
                    error_!(error = %e, "failed to connect to Redis");
                    e
                })?
        }
    };
    info_!("redis connected");

    // Cached store with Redis Pub/Sub invalidation
    let cached_store = Arc::new(CachedStore::new(store, redis_url).await.map_err(|e| {
        error_!(error = %e, "failed to create cached store");
        e
    })?);

    cached_store.start_invalidation_subscriber(redis_url);
    info_!("cache invalidation subscriber started");

    // Initialize encryption service if enabled
    let encryption = if config.encryption.enabled {
        match init_encryption(&config, pool.clone()).await {
            Ok(enc) => {
                info_!(
                    source = ?config.encryption.master_key_source,
                    dek_strategy = ?config.encryption.dek_strategy,
                    "encryption service initialized"
                );
                Some(Arc::new(enc))
            }
            Err(e) => {
                error_!(error = %e, "failed to initialize encryption service");
                return Err(e);
            }
        }
    } else {
        info_!("encryption disabled");
        None
    };

    // Start chat log retention cleanup (runs daily)
    let chat_log_store = ChatLogStore::new(pool.clone());
    let retention = ChatLogRetention::with_defaults(chat_log_store);
    let _retention_handle = retention.spawn(std::time::Duration::from_secs(86400)); // 24 hours
    info_!(retention_days = 7, "chat log retention task started");

    // Initialize settings store with caching
    let settings = {
        let pg_store = PgSettingsStore::new(pool.clone());
        let cache_config = SettingsCacheConfig {
            default_ttl_seconds: 60, // 1 minute cache
            max_entries: 1000,
            cache_definitions: true,
        };
        Arc::new(CachedSettingsStore::new(pg_store, cache_config))
    };
    info_!("settings store initialized");

    // Initialize PII detector with hot-reload
    let pii_rule_store = PiiRuleStore::new(pool.clone());
    let pii_detector: Option<Arc<dyn PiiDetection>> = match PiiDetector::new(pii_rule_store).await {
        Ok(detector) => {
            let detector = Arc::new(detector);

            // Start hot-reload listener (Redis Pub/Sub or polling fallback)
            #[cfg(feature = "redis-reload")]
            {
                if let Ok(redis_client) = redis::Client::open(redis_url.as_str()) {
                    let _reload_handle = detector.clone().spawn_reload_listener(redis_client);
                    info_!("PII detector started with Redis hot-reload");
                } else {
                    let _reload_handle = detector
                        .clone()
                        .spawn_polling_reload(Duration::from_secs(60));
                    info_!("PII detector started with polling hot-reload (Redis unavailable)");
                }
            }

            #[cfg(not(feature = "redis-reload"))]
            {
                let _reload_handle = detector
                    .clone()
                    .spawn_polling_reload(Duration::from_secs(60));
                info_!("PII detector started with polling hot-reload");
            }

            Some(detector)
        }
        Err(e) => {
            warn_!(error = %e, "PII detector initialization failed, continuing without PII detection");
            None
        }
    };

    let service = GatewayService::with_all_options(
        cached_store,
        quota,
        billing,
        encryption,
        Some(&config.http_client),
        Some(redis_url),
        Some(settings),
        pii_detector,
    );
    let server = GatewayServer::new(addr, service);

    info_!(addr = %addr, "airlock starting (enterprise mode)");
    server.run().await?;
    Ok(())
}

/// Initialize encryption service based on configuration.
async fn init_encryption(
    config: &Config,
    pool: orthic_storage::DbPool,
) -> Result<EncryptionService, Box<dyn std::error::Error + Send + Sync>> {
    use orthic_storage::encryption::create_encryption_service;

    create_encryption_service(&config.encryption, pool)
        .await
        .map_err(|e| e.into())
}
