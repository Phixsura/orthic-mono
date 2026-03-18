//! Playground chat proxy and session persistence.
//!
//! - `/chat/completions` — proxies to gateway (SSE passthrough)
//! - `/sessions` — CRUD for playground conversation sessions

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, Response, StatusCode},
    routing::{get, post},
    Extension, Json, Router,
};
use orthic_storage::{gen_id, IdPrefix, PlaygroundSessionChangeset};
use orthic_telemetry::{info_, warn_};
use std::sync::Arc;

use crate::dto::{
    normalize_pagination, CreatePlaygroundSessionRequest, ListPlaygroundSessionsParams,
    PlaygroundSessionListResponse, PlaygroundSessionResponse, PlaygroundSessionSummaryResponse,
    UpdatePlaygroundSessionRequest,
};
use crate::error::ConsoleError;
use crate::middleware::{StrictWorkspaceId, UserContext};
use crate::service::CreateApiKeyParams;
use crate::state::AppState;

type ConsoleResult<T> = Result<T, ConsoleError>;

/// Internal API key name — filtered from the keys list UI.
const PLAYGROUND_KEY_NAME: &str = "__playground__";

pub fn playground_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/chat/completions", post(proxy_chat_completions))
        .route("/sessions", get(list_sessions).post(create_session))
        .route(
            "/sessions/{id}",
            get(get_session).patch(update_session).delete(delete_session),
        )
}

// ============================================================
// Session CRUD handlers
// ============================================================

async fn list_sessions(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListPlaygroundSessionsParams>,
) -> ConsoleResult<Json<PlaygroundSessionListResponse>> {
    let (page, per_page) = normalize_pagination(params.page, params.per_page);
    let (items, total) = state
        .store
        .list_playground_sessions(&workspace_id, page, per_page)
        .await
        .map_err(ConsoleError::from)?;

    let total_pages = (total + per_page - 1) / per_page;
    Ok(Json(PlaygroundSessionListResponse {
        data: items.into_iter().map(PlaygroundSessionSummaryResponse::from).collect(),
        total,
        page,
        per_page,
        total_pages,
    }))
}

async fn create_session(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<CreatePlaygroundSessionRequest>,
) -> ConsoleResult<(StatusCode, Json<PlaygroundSessionResponse>)> {
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(ConsoleError::validation_error("session name is required"));
    }

    let org_id = user.org_id.unwrap_or_else(|| workspace_id.clone());
    let id = gen_id(IdPrefix::PlaygroundSession);
    let cs = PlaygroundSessionChangeset::new()
        .workspace_id(&workspace_id)
        .organization_id(&org_id)
        .name(&name)
        .route_name(req.route_name)
        .settings(req.settings);

    let session = state
        .store
        .create_playground_session(&id, cs)
        .await
        .map_err(ConsoleError::from)?;

    info_!(workspace_id = %workspace_id, session_id = %id, "playground session created");
    Ok((StatusCode::CREATED, Json(PlaygroundSessionResponse::from(session))))
}

async fn get_session(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<Json<PlaygroundSessionResponse>> {
    let session = state
        .store
        .get_playground_session(&id, &workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    Ok(Json(PlaygroundSessionResponse::from(session)))
}

async fn update_session(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdatePlaygroundSessionRequest>,
) -> ConsoleResult<Json<PlaygroundSessionResponse>> {
    let mut cs = PlaygroundSessionChangeset::new();
    if let Some(name) = req.name {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ConsoleError::validation_error("session name cannot be empty"));
        }
        cs.name = Some(trimmed);
    }
    if let Some(route_name) = req.route_name {
        cs.route_name = Some(Some(route_name));
    }
    if let Some(messages) = req.messages {
        cs.messages = Some(messages);
    }
    if let Some(settings) = req.settings {
        cs.settings = Some(Some(settings));
    }

    let session = state
        .store
        .update_playground_session(&id, &workspace_id, cs)
        .await
        .map_err(ConsoleError::from)?;

    Ok(Json(PlaygroundSessionResponse::from(session)))
}

async fn delete_session(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ConsoleResult<StatusCode> {
    let deleted = state
        .store
        .delete_playground_session(&id, &workspace_id)
        .await
        .map_err(ConsoleError::from)?;

    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ConsoleError::not_found("playground session not found"))
    }
}

// ============================================================
// Chat proxy (existing)
// ============================================================

/// Proxy a chat completions request to the gateway.
async fn proxy_chat_completions(
    StrictWorkspaceId(workspace_id): StrictWorkspaceId,
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    body: Bytes,
) -> Result<Response<Body>, ConsoleError> {
    let secret = get_or_create_playground_key(&state, &workspace_id, &user).await?;
    let gateway_url = &state.config.playground.gateway_url;
    let url = format!("{}/v1/chat/completions", gateway_url);

    let gw_resp = state
        .http_client
        .post(&url)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {}", secret))
        .body(body.clone())
        .send()
        .await
        .map_err(|e| ConsoleError::internal(format!("gateway request failed: {}", e)))?;

    if gw_resp.status() == StatusCode::UNAUTHORIZED || gw_resp.status() == StatusCode::FORBIDDEN {
        warn_!(workspace_id = %workspace_id, status = %gw_resp.status(), "playground key rejected, rotating");
        invalidate_playground_key(&state, &workspace_id);
        let new_secret =
            get_or_create_playground_key(&state, &workspace_id, &user).await?;

        let retry_resp = state
            .http_client
            .post(&url)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {}", new_secret))
            .body(body)
            .send()
            .await
            .map_err(|e| ConsoleError::internal(format!("gateway retry failed: {}", e)))?;

        return build_proxy_response(retry_resp);
    }

    build_proxy_response(gw_resp)
}

fn build_proxy_response(resp: reqwest::Response) -> Result<Response<Body>, ConsoleError> {
    let status = resp.status();
    let content_type = resp.headers().get(header::CONTENT_TYPE).cloned();

    let mut builder = Response::builder().status(status.as_u16());
    if let Some(ct) = content_type {
        builder = builder.header(header::CONTENT_TYPE, ct);
    }
    if let Some(log_id) = resp.headers().get("x-log-id").cloned() {
        builder = builder.header("x-log-id", log_id);
    }

    let stream = resp.bytes_stream();
    let body = Body::from_stream(stream);

    builder
        .body(body)
        .map_err(|e| ConsoleError::internal(format!("response build error: {}", e)))
}

async fn get_or_create_playground_key(
    state: &AppState,
    workspace_id: &str,
    user: &UserContext,
) -> Result<String, ConsoleError> {
    {
        let cache = state.playground_keys.read().unwrap();
        if let Some(secret) = cache.get(workspace_id) {
            return Ok(secret.clone());
        }
    }

    let org_id = user
        .org_id
        .clone()
        .unwrap_or_else(|| workspace_id.to_string());

    let result = state
        .api_key_service
        .create(CreateApiKeyParams {
            name: Some(PLAYGROUND_KEY_NAME.to_string()),
            workspace_id: workspace_id.to_string(),
            organization_id: org_id,
            creator_id: user.user_id.clone(),
            allowed_route_ids: None,
            rpm_limit: Some(60),
            tpm_limit: None,
            rpd_limit: Some(1000),
            tpd_limit: None,
            expires_at: None,
            metadata: Some(serde_json::json!({"internal": true, "purpose": "playground"})),
        })
        .await?;

    let secret = result.secret.clone();
    {
        let mut cache = state.playground_keys.write().unwrap();
        cache.insert(workspace_id.to_string(), secret.clone());
    }

    info_!(workspace_id = %workspace_id, key_id = %result.key.id, "playground API key created");
    Ok(secret)
}

fn invalidate_playground_key(state: &AppState, workspace_id: &str) {
    let mut cache = state.playground_keys.write().unwrap();
    cache.remove(workspace_id);
}
