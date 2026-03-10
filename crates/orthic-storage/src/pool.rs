//! Database connection pool.

use crate::StorageError;
use orthic_telemetry::info_;
use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

/// Type alias for the PostgreSQL connection pool.
pub type DbPool = PgPool;

/// Default pool configuration values.
///
/// These values are tuned for production workloads:
/// - Max connections: 100 handles high concurrency without exhausting PostgreSQL limits
/// - Min connections: 10 ensures quick response under load without cold starts
const DEFAULT_MAX_CONNECTIONS: u32 = 100;
const DEFAULT_MIN_CONNECTIONS: u32 = 10;
const DEFAULT_ACQUIRE_TIMEOUT_SECS: u64 = 30;
const DEFAULT_IDLE_TIMEOUT_SECS: u64 = 600;

/// Create a new database connection pool.
///
/// # Environment Variables
/// - `DATABASE_URL`: PostgreSQL connection string (required if url not provided)
/// - `DATABASE_POOL_SIZE`: Maximum number of connections (default: 100)
/// - `DATABASE_MIN_CONNECTIONS`: Minimum number of connections (default: 10)
/// - `DATABASE_ACQUIRE_TIMEOUT_SECS`: Connection acquire timeout in seconds (default: 30)
///
/// # Example
/// ```ignore
/// let pool = create_pool(Some("postgres://user:pass@localhost/db")).await?;
/// ```
pub async fn create_pool(url: Option<&str>) -> Result<DbPool, StorageError> {
    let database_url = match url {
        Some(u) => u.to_string(),
        None => std::env::var("DATABASE_URL")
            .map_err(|_| StorageError::Config("DATABASE_URL not set".into()))?,
    };

    // Read configuration from environment variables with sensible defaults
    let max_connections = std::env::var("DATABASE_POOL_SIZE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_MAX_CONNECTIONS);

    let min_connections = std::env::var("DATABASE_MIN_CONNECTIONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_MIN_CONNECTIONS);

    let acquire_timeout = std::env::var("DATABASE_ACQUIRE_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_ACQUIRE_TIMEOUT_SECS);

    // Use connect_lazy to avoid blocking startup
    // Connection will be established on first use
    //
    // TODO(robustness): Per-query statement timeouts are not currently enforced.
    // The pool's acquire_timeout guards against connection exhaustion, but individual
    // queries can run indefinitely. Consider setting `statement_timeout` via
    // `.after_connect()` or using `SET LOCAL statement_timeout` in critical paths.
    // This is a broader architectural change that requires evaluating each query path.
    let pool = PgPoolOptions::new()
        .max_connections(max_connections)
        .min_connections(min_connections)
        .acquire_timeout(Duration::from_secs(acquire_timeout))
        .idle_timeout(Duration::from_secs(DEFAULT_IDLE_TIMEOUT_SECS))
        .connect_lazy(&database_url)?;

    // Verify connection works with a quick test
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .map_err(|e| StorageError::Pool(format!("connection test failed: {e}")))?;

    info_!(
        max_connections = max_connections,
        min_connections = min_connections,
        acquire_timeout_secs = acquire_timeout,
        "database pool created"
    );
    Ok(pool)
}

/// Check database health.
pub async fn health_check(pool: &DbPool) -> Result<(), StorageError> {
    sqlx::query("SELECT 1")
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(StorageError::from)
}
