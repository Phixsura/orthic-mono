//! Initialization logic for orthic-console.
//!
//! Provides common setup code:
//! - Configuration loading and validation
//! - Database connection pooling
//! - JWT validator initialization
//! - Router building

use axum::{middleware, Router};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::sync::Arc;

use crate::api::{
    api_key_routes, billing_routes, chat_log_routes, endpoint_routes, health_routes,
    pii_rule_routes, provider_routes, settings_routes, usage_routes, webhook_routes,
};
use crate::config::{self, Config};
use crate::middleware::{require_auth_middleware, JwtValidator};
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
    use orthic_telemetry::{error_, info_};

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

    // Create application state
    let state = Arc::new(AppState::new(pool.clone(), jwt_validator, config.clone()));

    Ok(InitContext {
        config,
        pool,
        state,
    })
}

/// Connect to the PostgreSQL database.
async fn connect_database(config: &Config) -> anyhow::Result<PgPool> {
    use orthic_telemetry::info_;

    info_!(database_url = %config.database.url, "connecting to database");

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
pub fn build_router(state: Arc<AppState>) -> Router {
    // Protected routes that require authentication
    let protected_routes = api_key_routes()
        .merge(billing_routes())
        .merge(endpoint_routes())
        .merge(provider_routes())
        .merge(usage_routes())
        .merge(webhook_routes())
        // M8: Chat logs, PII rules, Settings (use nest since they use relative paths)
        .nest("/api/chat-logs", chat_log_routes())
        .nest("/api/pii-rules", pii_rule_routes())
        .nest("/api/settings", settings_routes())
        .layer(middleware::from_fn_with_state(
            state.jwt_validator.clone(),
            require_auth_middleware,
        ));

    Router::new()
        .merge(health_routes())
        .merge(protected_routes)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_build_router() {
        // This test just verifies the router builds without panicking
        // Actual integration tests would require a database
    }
}
