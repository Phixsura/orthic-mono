//! orthic-user standalone server.
//!
//! Runs the HTTP (and optionally gRPC) server for user authentication.

use chrono::Duration;
use orthic_telemetry::info_;
use orthic_user::auth::{
    JwtConfig, JwtService, LoginConfig, LoginService, MfaConfig, MfaService, PasswordHasher,
    PasswordResetConfig, PasswordResetService, SessionConfig, SessionService,
};
use orthic_user::http::{build_router, AppState};
use orthic_user::store::{
    InMemoryMfaTokenStore, PgAuthAuditStore, PgOrganizationStore, PgResetTokenStore,
    PgSessionStore, PgUserStore,
};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize telemetry
    orthic_telemetry::init();

    info_!("starting orthic-user server");

    // Load configuration from environment
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://localhost:5432/airlock".to_string());
    let listen_addr = std::env::var("LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    let jwt_secret = match std::env::var("JWT_SECRET") {
        Ok(secret) => secret,
        Err(_) => {
            // Generate a random secret for development
            use rand::RngCore;
            let mut secret = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut secret);
            let generated = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, secret);
            orthic_telemetry::warn_!(
                "JWT_SECRET not set, using auto-generated secret. \
                 This will break token validation across restarts and multi-instance deployments. \
                 Set JWT_SECRET environment variable for production use."
            );
            generated
        }
    };

    // Create database pool
    info_!(database_url = %database_url, "connecting to database");
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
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

    // Create JWT service (using HS256 for development)
    let jwt_config = JwtConfig {
        access_token_ttl: Duration::hours(1),
        refresh_token_ttl: Duration::days(7),
        issuer: "orthic-user".to_string(),
        audience: Some("orthic".to_string()),
    };
    let jwt_service = Arc::new(JwtService::new_hs256(jwt_secret.as_bytes(), jwt_config));

    // Create session service
    let session_config = SessionConfig::default();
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
    let addr: std::net::SocketAddr = listen_addr.parse()?;
    info_!(addr = %addr, "starting HTTP server");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
