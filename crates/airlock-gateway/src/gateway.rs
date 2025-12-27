//! Gateway service combining ProxyService with ManagementApi.
//!
//! This is the main entry point for enterprise mode, providing:
//! - Chat completions via `ProxyService<EnterpriseHooks>` (with auth, quota, billing)
//! - Management API for endpoint/provider/key management
//!
//! This replaces the deprecated `EnterpriseService` by composing:
//! - `airlock_core::ProxyService` (open-source core)
//! - `EnterpriseHooks` (enterprise extensions via hooks)
//! - `ManagementApi` (enterprise admin endpoints)

use crate::api::ManagementApi;
use crate::config::HttpClientConfig;
use crate::filter::PiiDetection;
use crate::hooks::EnterpriseHooks;
use crate::quota::QuotaChecker;
use airlock_core::server::BoxBody;
use airlock_core::ProxyService;
use airlock_providers::ProviderRegistry;
use http::{header::HeaderValue, Request, Response, StatusCode};
use orthic_common::LogId;
use orthic_settings::{CachedSettingsStore, PgSettingsStore};
use orthic_storage::{
    encryption::EncryptionService, BillingStore, CachedStore, ChatLogStore, PiiRuleStore,
};
use orthic_telemetry::{debug_, info_span_, warn_};
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;
use tracing::Instrument;

/// Gateway service for enterprise mode.
///
/// Combines:
/// - `ProxyService<EnterpriseHooks>` for chat completions with enterprise features
/// - `ManagementApi` for admin endpoints (`/api/v1/*`)
pub struct GatewayService {
    proxy: Arc<ProxyService<EnterpriseHooks>>,
    management_api: ManagementApi,
}

impl GatewayService {
    /// Create a new gateway service with all enterprise dependencies.
    pub fn new(cached_store: Arc<CachedStore>, quota: QuotaChecker, billing: BillingStore) -> Self {
        Self::with_options(cached_store, quota, billing, None, None)
    }

    /// Create a new gateway service with optional encryption support.
    pub fn with_encryption(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Option<Arc<EncryptionService>>,
    ) -> Self {
        Self::with_options(cached_store, quota, billing, encryption, None)
    }

    /// Create a new gateway service with HTTP client configuration.
    pub fn with_http_config(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        http_config: &HttpClientConfig,
    ) -> Self {
        Self::with_options(cached_store, quota, billing, None, Some(http_config))
    }

    /// Create a new gateway service with all options.
    pub fn with_options(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Option<Arc<EncryptionService>>,
        http_config: Option<&HttpClientConfig>,
    ) -> Self {
        Self::with_all_options(
            cached_store,
            quota,
            billing,
            encryption,
            http_config,
            None,
            None,
            None,
        )
    }

    /// Create a new gateway service with all options including Redis, settings, and PII detector.
    #[allow(clippy::too_many_arguments)]
    pub fn with_all_options(
        cached_store: Arc<CachedStore>,
        quota: QuotaChecker,
        billing: BillingStore,
        encryption: Option<Arc<EncryptionService>>,
        http_config: Option<&HttpClientConfig>,
        redis_url: Option<&str>,
        settings: Option<Arc<CachedSettingsStore<PgSettingsStore>>>,
        pii_detector: Option<Arc<dyn PiiDetection>>,
    ) -> Self {
        // Create enterprise hooks with cached store for high-performance lookups
        // Pass settings for dynamic per-tenant configuration and PII detector
        let hooks = EnterpriseHooks::with_all_options(
            cached_store.clone(),
            quota,
            billing.clone(),
            crate::forwarder::RetryConfig::default(),
            None, // signature_verifier
            encryption.clone(),
            http_config,
            settings.clone(),
            pii_detector,
        );

        // Create chat log store for log queries
        let chat_logs = ChatLogStore::new(cached_store.store().pool().clone());

        // Create PII rule store
        let pii_rules = PiiRuleStore::new(cached_store.store().pool().clone());

        // Create management API with underlying store (for direct database access)
        let management_api = match (encryption, redis_url) {
            (Some(enc), Some(url)) => ManagementApi::with_encryption_and_redis(
                cached_store.store().clone(),
                billing,
                chat_logs,
                pii_rules,
                enc,
                url,
            ),
            (Some(enc), None) => ManagementApi::with_encryption(
                cached_store.store().clone(),
                billing,
                chat_logs,
                pii_rules,
                enc,
            ),
            (None, Some(url)) => ManagementApi::with_redis(
                cached_store.store().clone(),
                billing,
                chat_logs,
                pii_rules,
                url,
            ),
            (None, None) => {
                ManagementApi::new(cached_store.store().clone(), billing, chat_logs, pii_rules)
            }
        };

        // Add settings store if provided
        let management_api = if let Some(settings_store) = settings {
            management_api.with_settings(settings_store)
        } else {
            management_api
        };

        // Create empty provider registry (hooks handle forwarding dynamically)
        let empty_registry = ProviderRegistry::new();
        let proxy = Arc::new(ProxyService::with_hooks(empty_registry, hooks));

        Self {
            proxy,
            management_api,
        }
    }

    /// Handle incoming HTTP requests.
    ///
    /// Routes to either ManagementApi or ProxyService based on path.
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, Infallible> {
        let logid = LogId::new();
        let span = info_span_!("request", logid = %logid);
        let start = Instant::now();

        let path = req.uri().path().to_string();
        let method = req.method().clone();

        debug_!(method = %method, path = %path, "incoming request");

        let mut response = async {
            // Handle management API (/api/v1/*) with authentication
            if path.starts_with("/api/v1/") {
                return self.handle_management_api(req).await;
            }

            // Delegate to ProxyService for chat completions
            // First, extract API key from Authorization header and add to extensions
            self.handle_proxy_request(req).await
        }
        .instrument(span)
        .await;

        // Record request metrics
        let duration_ms = start.elapsed().as_millis() as u64;
        let success = response.status().is_success();

        // Extract provider/model from response headers if available
        let provider = response
            .headers()
            .get("x-provider")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown");
        let model = response
            .headers()
            .get("x-model")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown");

        orthic_telemetry::metrics::record_request(provider, model, duration_ms, success);

        // Add logid header for request tracing
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }

        Ok(response)
    }

    /// Handle management API requests.
    async fn handle_management_api(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Response<BoxBody> {
        // Extract owner_id from X-Owner-Id header
        let owner_id = req
            .headers()
            .get("x-owner-id")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        match owner_id {
            Some(id) if !id.is_empty() => {
                if let Some(resp) = self.management_api.route(req, &id).await {
                    resp
                } else {
                    self.not_found()
                }
            }
            _ => {
                warn_!("management API request without authentication");
                self.error_response(
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "Authentication required. Please provide X-Owner-Id header.",
                )
            }
        }
    }

    /// Handle proxy requests by delegating to ProxyService.
    ///
    /// Extracts API key from Authorization header and injects it into
    /// the request extensions so hooks can access it.
    async fn handle_proxy_request(
        &self,
        mut req: Request<hyper::body::Incoming>,
    ) -> Response<BoxBody> {
        // Extract API key from Authorization header
        let api_key = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_string());

        // Store API key in request extensions for hooks to access
        if let Some(key) = api_key {
            req.extensions_mut().insert(ApiKeyExtension(key));
        }

        // Delegate to ProxyService
        self.proxy.handle(req).await.unwrap_or_else(|_| {
            // This should never happen as ProxyService returns Infallible
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(airlock_core::server::full("internal error"))
                .unwrap()
        })
    }

    fn not_found(&self) -> Response<BoxBody> {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(airlock_core::server::full("not found"))
            .unwrap()
    }

    fn error_response(&self, status: StatusCode, code: &str, msg: &str) -> Response<BoxBody> {
        Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .body(airlock_core::server::full(format!(
                r#"{{"error":{{"code":"{}","message":"{}"}}}}"#,
                code, msg
            )))
            .unwrap()
    }
}

/// Extension type for storing API key in request extensions.
#[derive(Debug, Clone)]
pub struct ApiKeyExtension(pub String);

/// Gateway server wrapper.
pub struct GatewayServer {
    addr: std::net::SocketAddr,
    service: Arc<GatewayService>,
    /// Active connection counter for metrics.
    active_connections: Arc<std::sync::atomic::AtomicI64>,
}

impl GatewayServer {
    pub fn new(addr: std::net::SocketAddr, service: GatewayService) -> Self {
        Self {
            addr,
            service: Arc::new(service),
            active_connections: Arc::new(std::sync::atomic::AtomicI64::new(0)),
        }
    }

    pub async fn run(self) -> std::io::Result<()> {
        use hyper::server::conn::http1;
        use hyper::service::service_fn;
        use hyper_util::rt::TokioIo;
        use orthic_telemetry::{error_, info_};
        use std::sync::atomic::Ordering;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind(self.addr).await?;
        info_!(addr = %self.addr, "gateway server started");

        loop {
            let (stream, _) = listener.accept().await?;
            let io = TokioIo::new(stream);
            let svc = self.service.clone();
            let active_conns = self.active_connections.clone();

            // Increment active connections
            let count = active_conns.fetch_add(1, Ordering::Relaxed) + 1;
            orthic_telemetry::metrics::update_active_connections(count);

            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    let svc = svc.clone();
                    async move { svc.handle(req).await }
                });

                if let Err(e) = http1::Builder::new().serve_connection(io, svc).await {
                    error_!(error = %e, "connection error");
                }

                // Decrement active connections when done
                let count = active_conns.fetch_sub(1, Ordering::Relaxed) - 1;
                orthic_telemetry::metrics::update_active_connections(count);
            });
        }
    }
}
