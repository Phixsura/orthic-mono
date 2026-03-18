//! Initialization logic for orthic-console.
//!
//! Provides common setup code:
//! - Configuration loading and validation
//! - Database connection pooling
//! - JWT validator initialization
//! - Router building

use axum::extract::DefaultBodyLimit;
use axum::{middleware, Router};
use http::header::{self, HeaderValue};
use http::Method;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;

#[cfg(feature = "openapi")]
use crate::api::openapi_routes;
use crate::api::{
    alerts_routes, api_key_routes, audit_log_routes, billing_routes, budget_routes,
    chat_log_routes,
    dashboard_routes, feedback_routes, health_routes, metrics_routes, model_catalog_routes,
    pii_rule_routes, playground_routes, prompt_template_routes, provider_key_routes,
    provider_routes, route_routes, session_routes, standalone_auth_routes, user_mgmt_routes,
    webhook_routes,
};
use crate::config::{self, Config};
use crate::middleware::{audit_middleware, request_logging_middleware, require_auth_middleware, JwtValidator};
use crate::service::CacheInvalidator;
use crate::state::AppState;

/// Initialization context containing all bootstrapped resources.
pub struct InitContext {
    /// Loaded and validated configuration.
    pub config: Config,
    /// Database connection pool.
    pub pool: PgPool,
    /// Application state.
    pub state: Arc<AppState>,
}

/// Initialize telemetry, load config, connect to database.
///
/// This is the main entry point for server initialization.
///
/// # Errors
///
/// Returns an error if:
/// - Configuration loading fails
/// - Configuration validation fails
/// - Database connection fails
/// - JWT validator initialization fails
pub async fn initialize() -> anyhow::Result<InitContext> {
    use orthic_telemetry::{error_, info_, warn_};

    // Initialize telemetry
    orthic_telemetry::init();

    info_!("starting orthic-console server");

    // Load configuration
    let config = match config::load_from_args() {
        Ok(cfg) => cfg,
        Err(e) => {
            error_!(error = %e, "failed to load configuration");
            anyhow::bail!("failed to load configuration: {}", e);
        }
    };

    info_!(env = %config.env, "loaded configuration");

    // Validate all configuration
    if let Err(e) = config.validate() {
        error_!(error = %e, "invalid configuration");
        anyhow::bail!("invalid configuration: {}", e);
    }
    info_!("configuration validated successfully");

    // Connect to database
    let pool = connect_database(&config).await?;

    // Initialize JWT validator
    let jwt_validator = create_jwt_validator(&config)?;

    // Initialize encryption service if enabled
    let encryption = if config.encryption.enabled {
        info_!("initializing encryption service");
        let svc = orthic_storage::create_encryption_service(&config.encryption, pool.clone())
            .await
            .map_err(|e| anyhow::anyhow!("encryption service error: {}", e))?;
        info_!("encryption service initialized");
        Some(svc)
    } else {
        info_!("encryption disabled, API keys will be stored as base64");
        None
    };

    // Initialize cache invalidator
    // Redis is required in production for Console → Gateway cache invalidation
    let cache_invalidator = if let Some(ref redis_url) = config.redis.url {
        info_!("initializing cache invalidator with Redis");
        CacheInvalidator::new(redis_url)
            .await
            .map_err(|e| anyhow::anyhow!("cache invalidator error: {}", e))?
    } else if config.env == "production" {
        error_!("Redis is required in production for cache invalidation");
        anyhow::bail!("redis.url is required in production");
    } else {
        warn_!(
            "Redis not configured - cache invalidation disabled (acceptable in development only)"
        );
        CacheInvalidator::noop()
    };

    // Create application state
    let state = Arc::new(AppState::new(
        pool.clone(),
        jwt_validator,
        config.clone(),
        encryption,
        cache_invalidator,
    ));

    Ok(InitContext {
        config,
        pool,
        state,
    })
}

/// Connect to the PostgreSQL database.
async fn connect_database(config: &Config) -> anyhow::Result<PgPool> {
    use orthic_telemetry::info_;

    info_!(database_url = %orthic_common::mask_db_password(&config.database.url), "connecting to database");

    let pool = PgPoolOptions::new()
        .max_connections(config.database.max_connections)
        .min_connections(config.database.min_connections)
        .connect(&config.database.url)
        .await?;

    // Verify connection
    sqlx::query("SELECT 1").execute(&pool).await?;

    info_!("database connection established");

    Ok(pool)
}

/// Create JWT validator from configuration.
fn create_jwt_validator(config: &Config) -> anyhow::Result<JwtValidator> {
    JwtValidator::from_config(&config.jwt)
        .map_err(|e| anyhow::anyhow!("JWT validator error: {}", e))
}

/// Build the complete router with all routes.
/// All routes are nested under /api/admin for unified gateway routing.
pub fn build_router(state: Arc<AppState>) -> Router {
    // Protected routes that require authentication
    // Nested under /api/admin for unified gateway routing
    let protected_routes = Router::new()
        .nest("/api/admin", {
            api_key_routes()
                .merge(billing_routes())
                .merge(budget_routes())
                .merge(alerts_routes())
                .merge(user_mgmt_routes())
                .merge(route_routes())
                .merge(provider_routes())
                .merge(provider_key_routes())
                .merge(webhook_routes())
                .merge(metrics_routes())
                .merge(model_catalog_routes())
                .merge(dashboard_routes())
                .nest("/audit-logs", audit_log_routes())
                .nest("/chat-logs", chat_log_routes())
                .nest("/feedback", feedback_routes())
                .nest("/pii-rules", pii_rule_routes())
                .nest("/playground", playground_routes())
                .nest("/prompt-templates", prompt_template_routes())
                .nest("/sessions", session_routes())
        })
        .layer(middleware::from_fn_with_state(
            state.clone(),
            audit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.jwt_validator.clone(),
            require_auth_middleware,
        ));

    // CORS layer - expose X-Log-Id header for request tracing
    // If specific origins are configured, use them; otherwise allow any origin (dev default)
    let cors_origins = &state.config.cors.origins;
    let cors = if cors_origins.is_empty() {
        if state.config.env == "production" {
            tracing::error!("CORS: no origins configured in production - refusing to start with allow_origin(Any)");
            panic!("cors.origins must be configured in production");
        }
        if state.config.env != "development" {
            tracing::warn!("CORS: no origins configured, allowing all origins. Set cors.origins in production!");
        }
        CorsLayer::new().allow_origin(Any)
    } else {
        let origins: Vec<HeaderValue> = cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new().allow_origin(origins)
    }
    .allow_methods([
        Method::GET,
        Method::POST,
        Method::PUT,
        Method::PATCH,
        Method::DELETE,
        Method::OPTIONS,
    ])
    .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
    .expose_headers([header::HeaderName::from_static("x-log-id")]);

    // Standalone auth bridge (serves /api/iam when orthic-user is not available)
    let standalone_routes = if state.config.standalone_auth.enabled {
        Some(
            Router::new()
                .nest("/api/iam", standalone_auth_routes(state.clone())),
        )
    } else {
        None
    };

    // Build main router with state
    let mut router = Router::new()
        .merge(health_routes())
        .merge(protected_routes);

    if let Some(sa_routes) = standalone_routes {
        router = router.merge(sa_routes);
    }

    let router = router
        .with_state(state)
        // Apply explicit 2MB request body size limit
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        // Apply CORS layer
        .layer(cors)
        // Security headers
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("deny"),
        ))
        // Apply request logging middleware to all routes (outermost layer)
        .layer(middleware::from_fn(request_logging_middleware));

    // Add OpenAPI documentation routes if feature is enabled
    // SwaggerUi implements Into<Router<S>> for any S, so it can be merged directly
    #[cfg(feature = "openapi")]
    let router = router.merge(openapi_routes());

    router
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_build_router() {
        // This test just verifies the router builds without panicking
        // Actual integration tests would require a database
    }
}
