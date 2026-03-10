//! Gateway service for LLM proxy.
//!
//! This is the main entry point for enterprise mode, providing:
//! - Chat completions via `ProxyService<EnterpriseHooks>` (with auth, quota, billing)
//! - Model listing via `/v1/models` endpoint
//!
//! Note: Management API has been moved to orthic-console crate.

use crate::config::HttpClientConfig;
use crate::core::server::BoxBody;
use crate::core::ProxyService;
use crate::feedback::FeedbackHandler;
use crate::hooks::EnterpriseHooks;
use crate::quota::QuotaChecker;
use crate::sidecar::OptionalSidecar;
use http::{header::HeaderValue, Method, Request, Response, StatusCode};
use orthic_common::LogId;
use orthic_providers::ProviderRegistry;
use orthic_storage::{encryption::EncryptionService, hash_key, BillingStore, GatewayCache};
use orthic_telemetry::{debug_, info_, info_span_, warn_};
use serde::Serialize;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;
use tracing::Instrument;

/// Health check paths that should use DEBUG level logging.
const HEALTH_CHECK_PATHS: &[&str] = &["/health", "/ready", "/livez", "/readyz", "/healthz"];

/// Readiness response for /ready endpoint.
#[derive(Debug, Serialize)]
pub struct ReadyResponse {
    pub status: &'static str,
    pub version: &'static str,
    pub service: &'static str,
    pub dependencies: DependencyChecks,
}

/// Dependency health checks.
#[derive(Debug, Serialize)]
pub struct DependencyChecks {
    pub database: DependencyStatus,
    pub redis: DependencyStatus,
}

/// Individual dependency status.
#[derive(Debug, Serialize)]
pub struct DependencyStatus {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Check if path is a health check endpoint.
fn is_health_check(path: &str) -> bool {
    HEALTH_CHECK_PATHS.contains(&path)
}

/// Extract client IP from request headers.
fn extract_client_ip(headers: &http::HeaderMap) -> String {
    // Try X-Forwarded-For first (may contain multiple IPs, take the first)
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first_ip) = xff.split(',').next() {
            return first_ip.trim().to_string();
        }
    }
    // Try X-Real-IP
    if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        return xri.to_string();
    }
    // Fallback
    "-".to_string()
}

/// OpenAI-compatible model object.
#[derive(Debug, Serialize)]
pub struct ModelObject {
    pub id: String,
    pub object: &'static str,
    pub created: i64,
    pub owned_by: String,
}

/// OpenAI-compatible model list response.
#[derive(Debug, Serialize)]
pub struct ModelListResponse {
    pub object: &'static str,
    pub data: Vec<ModelObject>,
}

/// Gateway service for enterprise mode.
///
/// Uses `ProxyService<EnterpriseHooks>` for chat completions with enterprise features.
pub struct GatewayService {
    proxy: Arc<ProxyService<EnterpriseHooks>>,
    gateway_cache: Arc<GatewayCache>,
    feedback_handler: FeedbackHandler,
}

impl GatewayService {
    /// Create a new gateway service with all enterprise dependencies.
    pub fn new(
        gateway_cache: Arc<GatewayCache>,
        quota_checker: QuotaChecker,
        billing_store: BillingStore,
        encryption_service: Arc<EncryptionService>,
        http_config: &HttpClientConfig,
        db_pool: orthic_storage::DbPool,
    ) -> Self {
        // Create enterprise hooks with cached store for high-performance lookups
        let hooks = EnterpriseHooks::new(
            gateway_cache.clone(),
            quota_checker,
            billing_store,
            encryption_service,
            http_config,
            db_pool.clone(),
        );

        // Create empty provider registry (hooks handle forwarding dynamically)
        let empty_registry = ProviderRegistry::new();
        let proxy = Arc::new(ProxyService::with_hooks(empty_registry, hooks));

        // Create feedback handler
        let feedback_handler = FeedbackHandler::new(gateway_cache.clone(), db_pool);

        Self {
            proxy,
            gateway_cache,
            feedback_handler,
        }
    }

    /// Create a new gateway service with Sidecar support for secure API key handling.
    ///
    /// When Sidecar is enabled and healthy, plaintext API keys never leave the Sidecar process.
    pub fn with_sidecar(
        gateway_cache: Arc<GatewayCache>,
        quota_checker: QuotaChecker,
        billing_store: BillingStore,
        encryption_service: Arc<EncryptionService>,
        http_config: &HttpClientConfig,
        db_pool: orthic_storage::DbPool,
        sidecar: OptionalSidecar,
    ) -> Self {
        // Create enterprise hooks with Sidecar support
        let hooks = EnterpriseHooks::with_sidecar(
            gateway_cache.clone(),
            quota_checker,
            billing_store,
            encryption_service,
            http_config,
            db_pool.clone(),
            sidecar,
        );

        // Create empty provider registry (hooks handle forwarding dynamically)
        let empty_registry = ProviderRegistry::new();
        let proxy = Arc::new(ProxyService::with_hooks(empty_registry, hooks));

        // Create feedback handler
        let feedback_handler = FeedbackHandler::new(gateway_cache.clone(), db_pool);

        Self {
            proxy,
            gateway_cache,
            feedback_handler,
        }
    }

    /// Handle incoming HTTP requests.
    ///
    /// Routes to ProxyService for chat completions.
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, Infallible> {
        let logid = LogId::new();
        let span = info_span_!("request", logid = %logid);
        let start = Instant::now();

        let path = req.uri().path().to_string();
        let method = req.method().clone();
        let is_health = is_health_check(&path);
        let client_ip = extract_client_ip(req.headers());
        let user_agent = req
            .headers()
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_string();
        let content_length = req
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);

        // Log request start (DEBUG for health checks, INFO for others)
        if is_health {
            debug_!(
                logid = %logid,
                method = %method,
                path = %path,
                client_ip = %client_ip,
                "request started"
            );
        } else {
            info_!(
                logid = %logid,
                method = %method,
                path = %path,
                client_ip = %client_ip,
                content_length = content_length,
                user_agent = %user_agent,
                "request started"
            );
        }

        let mut response = async {
            // Handle OpenAPI documentation if feature is enabled
            #[cfg(feature = "openapi")]
            if method == Method::GET && path == "/api-docs/openapi.json" {
                return self.handle_openapi_json();
            }

            // Handle health check endpoints
            if method == Method::GET
                && (path == "/health" || path == "/livez" || path == "/healthz")
            {
                return self.handle_health();
            }

            // Handle readiness check endpoint
            if method == Method::GET && (path == "/ready" || path == "/readyz") {
                return self.handle_ready().await;
            }

            // Handle /v1/models endpoint
            if method == Method::GET && path == "/v1/models" {
                return self.handle_list_models(&req).await;
            }

            // Handle /v1/feedback endpoint for B2B2C feedback submission
            if method == Method::POST && path == "/v1/feedback" {
                return self.feedback_handler.handle(req, &logid).await;
            }

            // Delegate to ProxyService for chat completions
            // First, extract API key from Authorization header and add to extensions
            self.handle_proxy_request(req).await
        }
        .instrument(span)
        .await;

        // Calculate request duration for logging
        let duration_ms = start.elapsed().as_millis() as u64;
        let status = response.status().as_u16();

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

        // Note: Core request metrics (tokens, cost, latency) are recorded in hooks.rs
        // where we have full context (workspace_id, route_id, etc.)

        // Log request completion (DEBUG for health checks, INFO/WARN for others)
        if is_health {
            debug_!(
                logid = %logid,
                method = %method,
                path = %path,
                status = status,
                duration_ms = duration_ms,
                "request completed"
            );
        } else if status >= 500 {
            warn_!(
                logid = %logid,
                method = %method,
                path = %path,
                status = status,
                duration_ms = duration_ms,
                client_ip = %client_ip,
                provider = %provider,
                model = %model,
                "request failed"
            );
        } else {
            info_!(
                logid = %logid,
                method = %method,
                path = %path,
                status = status,
                duration_ms = duration_ms,
                client_ip = %client_ip,
                provider = %provider,
                model = %model,
                "request completed"
            );
        }

        // Add logid header for request tracing
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }

        // Add CORS headers to expose X-Log-Id
        response
            .headers_mut()
            .insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
        response.headers_mut().insert(
            "Access-Control-Expose-Headers",
            HeaderValue::from_static(
                "X-Log-Id, X-Cache, X-Cache-Age, X-Span-Id, X-Route-Id, X-Provider-Id, X-Fallback-From, X-Session-Id, X-Response-Id",
            ),
        );

        Ok(response)
    }

    /// Handle liveness check (GET /health, /livez, /healthz).
    ///
    /// Returns 200 OK if the service is running. Does not check dependencies.
    fn handle_health(&self) -> Response<BoxBody> {
        json_response(StatusCode::OK, r#"{"status":"ok"}"#)
    }

    /// Handle readiness check (GET /ready, /readyz).
    ///
    /// Returns 200 OK if all dependencies are healthy, 503 otherwise.
    /// Checks database and Redis connectivity.
    async fn handle_ready(&self) -> Response<BoxBody> {
        let (db_ok, redis_ok, errors) = self.gateway_cache.health_check().await;
        let all_healthy = db_ok && redis_ok;

        let response = ReadyResponse {
            status: if all_healthy { "ok" } else { "degraded" },
            version: env!("CARGO_PKG_VERSION"),
            service: "orthic-gateway",
            dependencies: DependencyChecks {
                database: DependencyStatus {
                    connected: db_ok,
                    error: errors.iter().find(|e| e.starts_with("database:")).cloned(),
                },
                redis: DependencyStatus {
                    connected: redis_ok,
                    error: errors.iter().find(|e| e.starts_with("redis:")).cloned(),
                },
            },
        };

        let status_code = if all_healthy {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        };

        let json = match serde_json::to_vec(&response) {
            Ok(j) => j,
            Err(e) => {
                warn_!(error = %e, "failed to serialize readiness response");
                return json_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    r#"{"status":"error","message":"internal serialization error"}"#,
                );
            }
        };
        json_response(status_code, json)
    }

    /// Handle OpenAPI JSON request.
    #[cfg(feature = "openapi")]
    fn handle_openapi_json(&self) -> Response<BoxBody> {
        let json = crate::openapi::openapi_json();
        Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "application/json")
            .header("Access-Control-Allow-Origin", "*")
            .body(crate::core::server::full(json))
            .expect("static headers are valid")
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
            json_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                r#"{"error":"internal error"}"#,
            )
        })
    }

    /// Handle GET /v1/models endpoint.
    ///
    /// Returns OpenAI-compatible list of available routes for the authenticated user.
    async fn handle_list_models(&self, req: &Request<hyper::body::Incoming>) -> Response<BoxBody> {
        // Extract API key from Authorization header
        let api_key = match req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
        {
            Some(key) => key,
            None => {
                return error_response(
                    StatusCode::UNAUTHORIZED,
                    "Missing API key",
                    "invalid_request_error",
                    "missing_api_key",
                );
            }
        };

        // Hash the API key and look it up
        let key_hash = hash_key(api_key);
        let api_key_record = match self.gateway_cache.get_api_key_by_hash(&key_hash).await {
            Ok(record) => record,
            Err(e) => {
                warn_!(error = %e, "invalid API key");
                return error_response(
                    StatusCode::UNAUTHORIZED,
                    "Invalid API key",
                    "invalid_request_error",
                    "invalid_api_key",
                );
            }
        };

        // Check if API key is enabled
        if !api_key_record.enabled {
            return error_response(
                StatusCode::UNAUTHORIZED,
                "API key is disabled",
                "invalid_request_error",
                "api_key_disabled",
            );
        }

        // Get routes for workspace from database
        let routes = match self
            .gateway_cache
            .store()
            .list_routes(&api_key_record.workspace_id)
            .await
        {
            Ok(routes) => routes,
            Err(e) => {
                warn_!(error = %e, "failed to list routes");
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to list models",
                    "server_error",
                    "internal_error",
                );
            }
        };

        // Filter routes based on allowed_route_ids if specified
        let filtered_routes: Vec<_> =
            if let Some(ref allowed_ids) = api_key_record.allowed_route_ids {
                routes
                    .into_iter()
                    .filter(|r| r.enabled && allowed_ids.contains(&r.id))
                    .collect()
            } else {
                routes.into_iter().filter(|r| r.enabled).collect()
            };

        // Convert to OpenAI format
        let models: Vec<ModelObject> = filtered_routes
            .into_iter()
            .map(|route| ModelObject {
                id: route.name,
                object: "model",
                created: route.created_at.timestamp(),
                owned_by: route.workspace_id,
            })
            .collect();

        let response = ModelListResponse {
            object: "list",
            data: models,
        };

        let json = match serde_json::to_vec(&response) {
            Ok(j) => j,
            Err(e) => {
                warn_!(error = %e, "failed to serialize models response");
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to serialize response",
                    "server_error",
                    "internal_error",
                );
            }
        };
        json_response(StatusCode::OK, json)
    }
}

/// Build a JSON response with the given status code and body.
///
/// Uses `expect` because `Response::builder()` only fails with invalid
/// status codes or header values; our inputs are always valid constants.
fn json_response(status: StatusCode, body: impl Into<bytes::Bytes>) -> Response<BoxBody> {
    Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(crate::core::server::full(body))
        .expect("static headers are valid")
}

/// Build JSON error response in OpenAI format.
fn error_response(
    status: StatusCode,
    message: &str,
    error_type: &str,
    code: &str,
) -> Response<BoxBody> {
    let body = format!(
        r#"{{"error":{{"message":"{}","type":"{}","code":"{}"}}}}"#,
        message, error_type, code
    );
    json_response(status, body)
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
        use orthic_telemetry::{error_, info_, warn_};
        use std::sync::atomic::Ordering;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind(self.addr).await?;
        info_!(addr = %self.addr, "gateway server started");

        let shutdown = async {
            let ctrl_c = tokio::signal::ctrl_c();
            #[cfg(unix)]
            {
                let mut sigterm =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .expect("failed to install SIGTERM handler");
                tokio::select! {
                    _ = ctrl_c => info_!("received SIGINT, shutting down"),
                    _ = sigterm.recv() => info_!("received SIGTERM, shutting down"),
                }
            }
            #[cfg(not(unix))]
            {
                ctrl_c.await.ok();
                info_!("received SIGINT, shutting down");
            }
        };
        tokio::pin!(shutdown);

        // Connection tracking for drain
        let inflight = Arc::new(tokio::sync::Notify::new());

        loop {
            tokio::select! {
                result = listener.accept() => {
                    let (stream, _) = result?;
                    let io = TokioIo::new(stream);
                    let svc = self.service.clone();
                    let active_conns = self.active_connections.clone();
                    let done_notify = inflight.clone();

                    let count = active_conns.fetch_add(1, Ordering::Relaxed) + 1;
                    orthic_telemetry::metrics::set_active_connections("gateway", count);

                    tokio::spawn(async move {
                        let svc = service_fn(move |req| {
                            let svc = svc.clone();
                            async move { svc.handle(req).await }
                        });

                        if let Err(e) = http1::Builder::new()
                            .keep_alive(true)
                            .timer(hyper_util::rt::TokioTimer::new())
                            .header_read_timeout(std::time::Duration::from_secs(30))
                            .serve_connection(io, svc)
                            .await
                        {
                            error_!(error = %e, "connection error");
                        }

                        let count = active_conns.fetch_sub(1, Ordering::Relaxed) - 1;
                        orthic_telemetry::metrics::set_active_connections("gateway", count);
                        if count == 0 {
                            done_notify.notify_waiters();
                        }
                    });
                }
                _ = &mut shutdown => {
                    break;
                }
            }
        }

        // Drain: wait for in-flight connections to finish (max 30s)
        let active = self.active_connections.load(Ordering::Relaxed);
        if active > 0 {
            info_!(
                active_connections = active,
                "draining in-flight connections (max 30s)"
            );
            let drain_deadline = tokio::time::sleep(std::time::Duration::from_secs(30));
            tokio::pin!(drain_deadline);

            loop {
                if self.active_connections.load(Ordering::Relaxed) == 0 {
                    info_!("all connections drained");
                    break;
                }
                tokio::select! {
                    _ = inflight.notified() => {
                        if self.active_connections.load(Ordering::Relaxed) == 0 {
                            info_!("all connections drained");
                            break;
                        }
                    }
                    _ = &mut drain_deadline => {
                        let remaining = self.active_connections.load(Ordering::Relaxed);
                        warn_!(remaining = remaining, "drain timeout, forcing shutdown");
                        break;
                    }
                }
            }
        }

        info_!("gateway server stopped");
        Ok(())
    }
}
