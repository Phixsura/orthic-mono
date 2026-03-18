//! Audit logging middleware for admin API operations.
//!
//! Automatically records audit log entries for mutating operations
//! (POST, PUT, PATCH, DELETE) on `/api/admin/` endpoints.
//! Uses URL structure to determine resource type and action.

use axum::{
    body::Body,
    extract::State,
    http::{Method, Request},
    middleware::Next,
    response::Response,
};
use orthic_storage::{AuditLogChangeset, AuditStore};
use orthic_telemetry::{debug_, warn_};
use std::sync::Arc;

use super::auth::{extract_client_ip, UserContext};
use crate::state::AppState;

/// Audit logging middleware.
///
/// Intercepts mutating HTTP requests and writes audit log entries.
/// Runs AFTER auth middleware so `UserContext` is available.
pub async fn audit_middleware(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let method = request.method().clone();

    // Only audit mutating operations
    if !matches!(method, Method::POST | Method::PUT | Method::PATCH | Method::DELETE) {
        return next.run(request).await;
    }

    let path = request.uri().path().to_string();

    // Only audit /api/admin/ paths (skip IAM, health, etc.)
    if !path.starts_with("/api/admin/") {
        return next.run(request).await;
    }

    // Skip audit-logs endpoint itself to avoid recursion
    if path.contains("/audit-logs") {
        return next.run(request).await;
    }

    // Extract context before passing request to handler
    let user_ctx = request.extensions().get::<UserContext>().cloned();
    let client_ip = extract_client_ip(request.headers());
    let user_agent = request
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    // Parse resource info from URL
    let (resource_type, action, resource_id) = parse_audit_info(&path, &method);

    // Run the actual handler
    let response = next.run(request).await;

    // Determine success/failure from response status
    let status_code = response.status();
    let (audit_status, error_msg) = if status_code.is_success() {
        ("success", None)
    } else {
        ("failure", Some(format!("HTTP {}", status_code.as_u16())))
    };

    // Write audit log (fire-and-forget, don't block response)
    if let Some(user) = user_ctx {
        let org_id = user.org_id.clone();
        let pool = state.pool.clone();
        tokio::spawn(async move {
            let store = AuditStore::new(pool);
            let changeset = AuditLogChangeset::new()
                .actor_id(user.user_id)
                .actor_type("user")
                .actor_ip(Some(client_ip))
                .organization_id(org_id)
                .action(action)
                .resource_type(resource_type)
                .resource_id(resource_id)
                .user_agent(user_agent)
                .status(audit_status);

            let changeset = if let Some(err) = error_msg {
                changeset.error_message(Some(err))
            } else {
                changeset
            };

            if let Err(e) = store.log(changeset).await {
                warn_!(error = %e, "failed to write audit log");
            } else {
                debug_!("audit log recorded");
            }
        });
    }

    response
}

/// Parse resource type, action, and optional resource ID from a URL path.
///
/// Maps URL patterns like:
///   POST   /api/admin/providers        → ("provider", "provider.create", None)
///   PUT    /api/admin/providers/p_123   → ("provider", "provider.update", Some("p_123"))
///   DELETE /api/admin/providers/p_123   → ("provider", "provider.delete", Some("p_123"))
fn parse_audit_info(path: &str, method: &Method) -> (String, String, Option<String>) {
    // Strip /api/admin/ prefix
    let stripped = path
        .strip_prefix("/api/admin/")
        .unwrap_or(path);

    // Split into segments: e.g. "providers/p_123/keys" → ["providers", "p_123", "keys"]
    let segments: Vec<&str> = stripped.split('/').filter(|s| !s.is_empty()).collect();

    // First segment is the resource collection name
    let (resource_type, resource_id) = match segments.as_slice() {
        [] => ("unknown".to_string(), None),
        [collection] => (normalize_resource(collection), None),
        [collection, id] => (normalize_resource(collection), Some(id.to_string())),
        [collection, id, sub_resource, ..] => {
            // e.g. /providers/p_123/keys → resource_type="provider_key", resource_id=p_123
            let combined = format!("{}_{}", normalize_resource(collection), normalize_resource(sub_resource));
            (combined, Some(id.to_string()))
        }
    };

    let action_verb = match *method {
        Method::POST => "create",
        Method::PUT | Method::PATCH => "update",
        Method::DELETE => "delete",
        _ => "unknown",
    };

    let action = format!("{}.{}", resource_type, action_verb);

    (resource_type, action, resource_id)
}

/// Normalize a URL collection name to a singular resource type.
///   "providers" → "provider"
///   "api-keys" → "api_key"
///   "routes" → "route"
fn normalize_resource(segment: &str) -> String {
    let singular = segment
        .strip_suffix('s')
        .unwrap_or(segment);

    singular.replace('-', "_")
}
