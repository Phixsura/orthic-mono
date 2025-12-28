//! Application state for orthic-console.
//!
//! Contains shared resources used across all HTTP handlers.

use orthic_storage::Store;
use sqlx::PgPool;
use std::sync::Arc;

use crate::config::Config;
use crate::middleware::JwtValidator;

/// Application state shared across all routes.
#[derive(Clone)]
pub struct AppState {
    /// Database connection pool.
    pub pool: PgPool,

    /// Storage layer for database operations.
    pub store: Store,

    /// JWT validator for token verification.
    pub jwt_validator: Arc<JwtValidator>,

    /// Application configuration.
    pub config: Arc<Config>,
}

impl AppState {
    /// Create a new application state.
    pub fn new(pool: PgPool, jwt_validator: JwtValidator, config: Config) -> Self {
        let store = Store::new(pool.clone());
        Self {
            pool,
            store,
            jwt_validator: Arc::new(jwt_validator),
            config: Arc::new(config),
        }
    }
}
