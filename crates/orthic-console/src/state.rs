//! Application state for orthic-console.
//!
//! Contains shared resources used across all HTTP handlers.
//! Pre-built services avoid per-request instantiation overhead.

use orthic_storage::{EncryptionService, Store};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::config::Config;
use crate::middleware::JwtValidator;
use crate::service::{
    AlertService, ApiKeyService, AuditLogService, BillingService, CacheInvalidator, ChatLogService,
    DashboardService, FeedbackService, PiiRuleService, ProviderKeyService, ProviderService,
    RouteService, SessionService, UserMgmtService, WebhookService,
};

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

    /// Encryption service for Provider API keys.
    /// None if encryption is disabled.
    pub encryption: Option<Arc<EncryptionService>>,

    /// Cache invalidator for notifying gateways of config changes.
    pub cache_invalidator: CacheInvalidator,

    // Pre-built services
    pub api_key_service: ApiKeyService,
    pub route_service: RouteService,
    pub provider_service: ProviderService,
    pub provider_key_service: ProviderKeyService,
    pub billing_service: BillingService,
    pub webhook_service: WebhookService,
    pub audit_log_service: AuditLogService,
    pub chat_log_service: ChatLogService,
    pub feedback_service: FeedbackService,
    pub pii_rule_service: PiiRuleService,
    pub dashboard_service: DashboardService,
    pub user_mgmt_service: UserMgmtService,
    pub alert_service: AlertService,
    pub session_service: SessionService,

    /// Cached playground API key secrets: workspace_id → plaintext secret.
    pub playground_keys: Arc<RwLock<HashMap<String, String>>>,
    /// Shared HTTP client for playground proxy.
    pub http_client: reqwest::Client,
}

impl AppState {
    /// Create a new application state.
    pub fn new(
        pool: PgPool,
        jwt_validator: JwtValidator,
        config: Config,
        encryption: Option<EncryptionService>,
        cache_invalidator: CacheInvalidator,
    ) -> Self {
        let store = Store::new(pool.clone());
        let encryption = encryption.map(Arc::new);

        let api_key_service = ApiKeyService::new(store.clone(), cache_invalidator.clone());
        let route_service = RouteService::new(store.clone(), cache_invalidator.clone());
        let provider_service =
            ProviderService::new(store.clone(), encryption.clone(), cache_invalidator.clone());
        let provider_key_service = ProviderKeyService::new(store.clone(), encryption.clone());
        let billing_service = BillingService::new(store.clone());
        let webhook_service = WebhookService::new(store.clone());
        let audit_log_service = AuditLogService::new(store.clone());
        let chat_log_service = ChatLogService::new(store.clone());
        let feedback_service = FeedbackService::new(store.clone());
        let pii_rule_service = PiiRuleService::new(store.clone());
        let dashboard_service = DashboardService::new(store.clone());
        let user_mgmt_service = UserMgmtService::new(store.clone());
        let alert_service = AlertService::new(store.clone());
        let session_service = SessionService::new(store.clone());

        Self {
            pool,
            store,
            jwt_validator: Arc::new(jwt_validator),
            config: Arc::new(config),
            encryption,
            cache_invalidator,
            api_key_service,
            route_service,
            provider_service,
            provider_key_service,
            billing_service,
            webhook_service,
            audit_log_service,
            chat_log_service,
            feedback_service,
            pii_rule_service,
            dashboard_service,
            user_mgmt_service,
            alert_service,
            session_service,
            playground_keys: Arc::new(RwLock::new(HashMap::new())),
            http_client: reqwest::Client::new(),
        }
    }
}
