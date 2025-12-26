//! orthic-user standalone server.
//!
//! Runs the HTTP (and optionally gRPC) server for user authentication.

use chrono::Duration;
use orthic_telemetry::{error_, info_};
use orthic_user::auth::{
    JwtConfig, JwtService, LoginConfig, LoginService, MfaConfig, MfaService, PasswordHasher,
    PasswordResetConfig, PasswordResetService, SessionConfig, SessionService,
};
use orthic_user::config::{self, JwtAlgorithm};
use orthic_user::http::{build_router, AppState};
use orthic_user::store::{
    InMemoryMfaTokenStore, PgAuthAuditStore, PgOrganizationStore, PgResetTokenStore,
    PgSessionStore, PgUserStore,
};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize telemetry
    orthic_telemetry::init();

    info_!("starting orthic-user server");

    // Load configuration
    let config = match config::load_from_args() {
        Ok(cfg) => cfg,
        Err(e) => {
            error_!(error = %e, "failed to load configuration");
            anyhow::bail!("failed to load configuration: {}", e);
        }
    };

    info_!(env = %config.env, "loaded configuration");

    // Validate JWT configuration
    if let Err(e) = config.jwt.validate() {
        error_!(error = %e, "invalid JWT configuration");
        anyhow::bail!("invalid JWT configuration: {}", e);
    }

    // Create database pool
    if config.database.url.is_empty() {
        error_!("database.url is required");
        anyhow::bail!("database.url is required");
    }

    info_!(database_url = %config.database.url, "connecting to database");
    let pool = PgPoolOptions::new()
        .max_connections(config.database.max_connections)
        .min_connections(config.database.min_connections)
        .connect(&config.database.url)
        .await?;

    // Run migrations (skip if already applied)
    info_!("checking migrations");
    if let Err(e) = sqlx::migrate!("../orthic-storage/migrations")
        .run(&pool)
        .await
    {
        // Ignore "relation already exists" errors - database was already initialized
        let err_str = e.to_string();
        if !err_str.contains("already exists") {
            return Err(e.into());
        }
        info_!("migrations already applied, continuing");
    }

    // Create stores
    let user_store = Arc::new(PgUserStore::new(pool.clone()));
    let session_store = Arc::new(PgSessionStore::new(pool.clone()));
    let org_store = Arc::new(PgOrganizationStore::new(pool.clone()));
    let mfa_token_store = Arc::new(InMemoryMfaTokenStore::new());
    let reset_token_store = Arc::new(PgResetTokenStore::new(pool.clone()));
    let _audit_store = Arc::new(PgAuthAuditStore::new(pool.clone()));

    // Create password hasher
    let password_hasher = Arc::new(PasswordHasher::new());

    // Create JWT service from config
    let jwt_config = JwtConfig {
        access_token_ttl: Duration::seconds(config.jwt.access_token_ttl_secs as i64),
        refresh_token_ttl: Duration::seconds(config.jwt.refresh_token_ttl_secs as i64),
        issuer: config.jwt.issuer.clone(),
        audience: config.jwt.audience.clone(),
    };

    let jwt_service = match config.jwt.algorithm {
        JwtAlgorithm::Hs256 => {
            let secret = config.jwt.secret.as_ref().expect("JWT secret validated");
            Arc::new(JwtService::new_hs256(secret.as_bytes(), jwt_config))
        }
        JwtAlgorithm::Rs256 => {
            let private_key_path = config
                .jwt
                .private_key_path
                .as_ref()
                .expect("JWT private key path validated");
            let public_key_path = config
                .jwt
                .public_key_path
                .as_ref()
                .expect("JWT public key path validated");

            // Read key files
            let private_key = std::fs::read(private_key_path).map_err(|e| {
                anyhow::anyhow!("Failed to read private key from {}: {}", private_key_path, e)
            })?;
            let public_key = std::fs::read(public_key_path).map_err(|e| {
                anyhow::anyhow!("Failed to read public key from {}: {}", public_key_path, e)
            })?;

            Arc::new(JwtService::new(&private_key, &public_key, jwt_config)?)
        }
    };

    // Create session service
    let session_config = SessionConfig {
        max_sessions_per_user: config.session.max_sessions_per_user as u32,
        refresh_token_ttl: Duration::seconds(config.session.ttl_secs as i64),
        ..Default::default()
    };
    let session_service = Arc::new(SessionService::new(
        session_store.clone(),
        jwt_service.clone(),
        session_config,
    ));

    // Create login service
    let login_config = LoginConfig::default();
    let login_service = Arc::new(LoginService::<
        PgUserStore,
        PgSessionStore,
        PgOrganizationStore,
        InMemoryMfaTokenStore,
        PgAuthAuditStore,
    >::new(
        user_store.clone(),
        session_service.clone(),
        org_store.clone(),
        mfa_token_store.clone(),
        password_hasher.clone(),
        jwt_service.clone(),
        login_config,
    ));

    // Create MFA service
    let mfa_config = MfaConfig::default();
    let mfa_service = Arc::new(MfaService::new(user_store.clone(), mfa_config));

    // Create password reset service
    let reset_config = PasswordResetConfig::default();
    let reset_service = Arc::new(PasswordResetService::new(
        user_store.clone(),
        session_store.clone(),
        reset_token_store.clone(),
        password_hasher.clone(),
        reset_config,
    ));

    // Create app state
    let state = AppState::new(
        jwt_service,
        user_store,
        session_store,
        org_store,
        mfa_token_store,
        session_service,
        login_service,
        mfa_service,
        reset_service,
    );

    // Build router
    let app = build_router(state);

    // Start server
    let addr = config.server.addr();
    info_!(addr = %addr, "starting HTTP server");

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
