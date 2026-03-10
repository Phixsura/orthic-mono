//! Shared initialization logic for orthic-user servers.
//!
//! This module provides common setup code used by both HTTP and gRPC servers:
//! - Configuration loading and validation
//! - Database connection pooling
//! - Service initialization (JWT, Session, Login, MFA, etc.)
//!
//! # Usage
//!
//! ```ignore
//! let context = init::initialize().await?;
//! // Use context.state for HTTP or context.services for gRPC
//! ```

use chrono::Duration;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::sync::Arc;

use crate::auth::{
    AuditService, JwtConfig, JwtService, LoginConfig, LoginService, MfaConfig, MfaService,
    PasswordHasher, PasswordResetConfig, PasswordResetService, SessionConfig, SessionService,
};
use crate::config::{self, Config, JwtAlgorithm};
use crate::store::{
    InMemoryMfaTokenStore, PgAuthAuditStore, PgOrganizationStore, PgResetTokenStore,
    PgSessionStore, PgUserStore,
};
use orthic_storage::WorkspaceStore;

#[cfg(feature = "http")]
use crate::http::AppState;

#[cfg(feature = "grpc")]
use crate::grpc::GrpcState;

/// Initialized services and stores.
pub struct Services {
    pub jwt_service: Arc<JwtService>,
    pub user_store: Arc<PgUserStore>,
    pub session_store: Arc<PgSessionStore>,
    pub org_store: Arc<PgOrganizationStore>,
    pub workspace_store: Arc<WorkspaceStore>,
    pub mfa_token_store: Arc<InMemoryMfaTokenStore>,
    pub reset_token_store: Arc<PgResetTokenStore>,
    pub audit_store: Arc<PgAuthAuditStore>,
    pub session_service: Arc<SessionService>,
    pub login_service: Arc<LoginService>,
    pub mfa_service: Arc<MfaService>,
    pub reset_service: Arc<PasswordResetService>,
    pub password_hasher: Arc<PasswordHasher>,
}

/// Initialization context containing all bootstrapped resources.
pub struct InitContext {
    /// Loaded and validated configuration.
    pub config: Config,
    /// Database connection pool.
    pub pool: PgPool,
    /// Initialized services.
    pub services: Services,
}

impl InitContext {
    /// Build HTTP AppState from the initialization context.
    ///
    /// Note: Encryption is disabled by default. Use `into_app_state_with_encryption`
    /// to enable SSO secret encryption.
    #[cfg(feature = "http")]
    pub fn into_app_state(self) -> AppState {
        let env = self.config.env.clone();
        AppState::new(
            self.services.jwt_service,
            self.services.user_store,
            self.services.session_store,
            self.services.org_store,
            self.services.workspace_store,
            self.services.mfa_token_store,
            self.services.session_service,
            self.services.login_service,
            self.services.mfa_service,
            self.services.reset_service,
            None, // Encryption disabled by default
            self.pool,
            env,
            Vec::new(),
        )
    }

    /// Build HTTP AppState with encryption service for SSO secrets.
    #[cfg(feature = "http")]
    pub fn into_app_state_with_encryption(
        self,
        encryption: Arc<orthic_storage::EncryptionService>,
    ) -> AppState {
        let env = self.config.env.clone();
        AppState::new(
            self.services.jwt_service,
            self.services.user_store,
            self.services.session_store,
            self.services.org_store,
            self.services.workspace_store,
            self.services.mfa_token_store,
            self.services.session_service,
            self.services.login_service,
            self.services.mfa_service,
            self.services.reset_service,
            Some(encryption),
            self.pool,
            env,
            Vec::new(),
        )
    }

    /// Build gRPC State from the initialization context.
    #[cfg(feature = "grpc")]
    pub fn into_grpc_state(self) -> GrpcState {
        GrpcState::new(
            self.services.jwt_service,
            self.services.user_store,
            self.services.session_store,
            self.services.org_store,
            self.services.mfa_token_store,
            self.services.session_service,
            self.services.login_service,
            self.services.mfa_service,
            self.services.reset_service,
        )
    }
}

/// Initialize telemetry, load config, connect to database, and create all services.
///
/// This is the main entry point for server initialization.
///
/// # Errors
///
/// Returns an error if:
/// - Configuration loading fails
/// - Configuration validation fails
/// - Database connection fails
/// - Migration fails
/// - JWT key loading fails (for RS256)
pub async fn initialize() -> anyhow::Result<InitContext> {
    use orthic_telemetry::{error_, info_};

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

    // Validate all configuration
    if let Err(e) = config.validate() {
        error_!(error = %e, "invalid configuration");
        anyhow::bail!("invalid configuration: {}", e);
    }
    info_!("configuration validated successfully");

    // Connect to database
    let pool = connect_database(&config).await?;

    // Initialize services
    let services = init_services(&config, pool.clone()).await?;

    Ok(InitContext {
        config,
        pool,
        services,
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

    // Verify database connectivity
    sqlx::query("SELECT 1").execute(&pool).await?;

    info_!("database connection established");

    Ok(pool)
}

/// Initialize all services from configuration.
async fn init_services(config: &Config, pool: PgPool) -> anyhow::Result<Services> {
    // Create stores
    let user_store = Arc::new(PgUserStore::new(pool.clone()));
    let session_store = Arc::new(PgSessionStore::new(pool.clone()));
    let org_store = Arc::new(PgOrganizationStore::new(pool.clone()));
    let workspace_store = Arc::new(WorkspaceStore::new(pool.clone()));
    let mfa_token_store = Arc::new(InMemoryMfaTokenStore::new());
    let reset_token_store = Arc::new(PgResetTokenStore::new(pool.clone()));
    let audit_store = Arc::new(PgAuthAuditStore::new(pool.clone()));

    // Create password hasher
    let password_hasher = Arc::new(PasswordHasher::new());

    // Create JWT service
    let jwt_service = create_jwt_service(config)?;

    // Create session service with workspace store for JWT workspace_id resolution
    let session_config = SessionConfig {
        max_sessions_per_user: config.session.max_sessions_per_user as i64,
        refresh_token_ttl: Duration::seconds(config.session.ttl_secs as i64),
        ..Default::default()
    };
    let session_service = Arc::new(SessionService::with_workspace_store(
        session_store.clone(),
        jwt_service.clone(),
        workspace_store.clone(),
        session_config,
    ));

    // Create audit service
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    // Create login service
    let login_config = LoginConfig::default();
    let login_service = Arc::new(LoginService::new(
        user_store.clone(),
        session_service.clone(),
        org_store.clone(),
        mfa_token_store.clone(),
        password_hasher.clone(),
        jwt_service.clone(),
        workspace_store.clone(),
        audit_service.clone(),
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

    Ok(Services {
        jwt_service,
        user_store,
        session_store,
        org_store,
        workspace_store,
        mfa_token_store,
        reset_token_store,
        audit_store,
        session_service,
        login_service,
        mfa_service,
        reset_service,
        password_hasher,
    })
}

/// Create JWT service from configuration.
fn create_jwt_service(config: &Config) -> anyhow::Result<Arc<JwtService>> {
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
                anyhow::anyhow!(
                    "Failed to read private key from {}: {}",
                    private_key_path,
                    e
                )
            })?;
            let public_key = std::fs::read(public_key_path).map_err(|e| {
                anyhow::anyhow!("Failed to read public key from {}: {}", public_key_path, e)
            })?;

            Arc::new(JwtService::new(&private_key, &public_key, jwt_config)?)
        }
    };

    Ok(jwt_service)
}
