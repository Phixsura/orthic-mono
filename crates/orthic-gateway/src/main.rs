//! Orthic Gateway LLM Gateway binary.
//!
//! # Configuration
//!
//! Configuration is loaded with the following priority (highest to lowest):
//! 1. Environment variables (ORTHIC__*)
//! 2. Config file (--config or ORTHIC_CONFIG)
//! 3. Embedded compile-time config (debug=development, release=release)
//!
//! # Requirements
//!
//! Requires PostgreSQL and Redis for auth/quota/billing functionality.

use orthic_gateway::{
    config::{Config, RateLimitAlgorithm},
    quota::QuotaChecker,
    sidecar::{OptionalSidecar, SidecarClient},
    ChatLogRetention, GatewayServer, GatewayService,
};
use orthic_storage::{
    encryption::EncryptionService, BillingStore, ChatLogStore, GatewayCache, Store,
};
use orthic_telemetry::{error_, info_, warn_};
use std::net::SocketAddr;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Install rustls crypto provider (ring)
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    // Load config: embedded -> file -> env vars
    let config = match orthic_gateway::config::load_from_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("fatal: config error: {e}");
            return Err(e.to_string().into());
        }
    };

    // Initialize logging/tracing
    let otel_enabled = init_telemetry(&config).await;

    info_!(env = %config.env, "config loaded");

    // Initialize Prometheus metrics if enabled
    if config.metrics.enabled {
        let metrics_addr = format!("0.0.0.0:{}", config.metrics.port);
        match orthic_telemetry::metrics::init_metrics(&metrics_addr) {
            Ok(_) => info_!(port = config.metrics.port, "metrics server started"),
            Err(e) => warn_!(error = %e, "failed to start metrics server"),
        }
    }

    let addr: SocketAddr = config.server.addr().parse()?;

    let result = run(config, addr).await;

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

/// Run the gateway with full auth/quota/billing pipeline.
async fn run(config: Config, addr: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
    // ============================================================
    // Phase 1: Configuration Validation
    // ============================================================
    info_!("validating configuration...");

    // Database configuration validation
    let db_url = &config.database.url;
    if db_url.is_empty() {
        error_!("database.url is required");
        return Err("database.url is required - Gateway cannot start without PostgreSQL".into());
    }
    if !db_url.starts_with("postgres://") && !db_url.starts_with("postgresql://") {
        error_!("invalid database URL format");
        return Err("database.url must start with postgres:// or postgresql://".into());
    }

    // Redis configuration validation
    let redis_url = &config.redis.url;
    if redis_url.is_empty() {
        error_!("redis.url is required");
        return Err("redis.url is required - Gateway cannot start without Redis".into());
    }
    if !redis_url.starts_with("redis://") && !redis_url.starts_with("rediss://") {
        error_!("invalid Redis URL format");
        return Err("redis.url must start with redis:// or rediss://".into());
    }

    // Encryption validation
    if !config.encryption.enabled {
        error_!("encryption must be enabled in production");
        return Err("encryption.enabled must be true - API key encryption is mandatory".into());
    }

    info_!("configuration validated successfully");

    // ============================================================
    // Phase 2: Database Connection
    // ============================================================
    info_!("connecting to database...");

    let pool = orthic_storage::create_pool(Some(db_url))
        .await
        .map_err(|e| {
            error_!(error = %e, url = %db_url, "failed to connect to database");
            format!(
                "database connection failed: {} - ensure PostgreSQL is running",
                e
            )
        })?;

    // Verify database connectivity with a simple query
    orthic_storage::health_check(&pool).await.map_err(|e| {
        error_!(error = %e, "database health check failed");
        format!(
            "database health check failed: {} - ensure PostgreSQL is running and accessible",
            e
        )
    })?;

    info_!("database connected and verified");

    let store = Store::new(pool.clone());
    let billing = BillingStore::new(pool.clone());

    // ============================================================
    // Phase 3: Redis Connection
    // ============================================================
    info_!("connecting to Redis...");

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
    let gateway_cache = Arc::new(GatewayCache::new(store, redis_url).await.map_err(|e| {
        error_!(error = %e, "failed to create cached store");
        e
    })?);

    gateway_cache.start_invalidation_subscriber(redis_url);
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

    // Encryption is required
    let encryption = encryption.expect("encryption service is required");

    // Initialize Sidecar for secure API key handling
    // The sidecar connection is dynamic - it will automatically:
    // - Fallback to legacy mode if sidecar becomes unhealthy
    // - Switch back to sidecar mode when it recovers
    let sidecar = if config.sidecar.enabled {
        let sidecar_config = config.sidecar.to_sidecar_config();
        let client = Arc::new(SidecarClient::new(sidecar_config));

        // Try initial connection (non-blocking - health monitor will keep retrying)
        match client.connect_and_verify().await {
            Ok(()) => {
                // Already logged by mark_healthy
            }
            Err(e) => {
                warn_!(
                    address = %config.sidecar.address,
                    error = %e,
                    "initial sidecar connection failed - will retry in background"
                );
            }
        }

        // Spawn background health monitor for dynamic fallback/recovery
        let _health_monitor = client.spawn_health_monitor();

        OptionalSidecar::with_arc_client(client)
    } else {
        info_!("sidecar disabled - using legacy decryption mode");
        OptionalSidecar::disabled()
    };

    // Create gateway service with Sidecar support
    let service = GatewayService::with_sidecar(
        gateway_cache,
        quota,
        billing,
        encryption,
        &config.http_client,
        pool,
        sidecar,
    );
    let server = GatewayServer::new(addr, service);

    info_!(addr = %addr, "orthic-gateway starting");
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
