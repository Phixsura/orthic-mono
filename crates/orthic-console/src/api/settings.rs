//! Settings API handlers.
//!
//! Provides endpoints for:
//! - GET /api/settings/definitions - List all definitions
//! - GET /api/settings/definitions/:key - Get single definition
//! - GET /api/settings/values - Get a value (with inheritance)
//! - PUT /api/settings/values - Set a value
//! - DELETE /api/settings/values - Delete a value
//! - GET /api/settings/values/source - Get value with source info
//! - POST /api/settings/batch - Batch get multiple values
//! - GET /api/settings/audit - Get audit log

use crate::dto::settings::{
    AuditLogEntryResponse, AuditLogListResponse, AuditLogParams, BatchGetRequest, BatchGetResponse,
    DeleteValueParams, DeleteValueResponse, GetValueParams, ListDefinitionsParams, SetValueRequest,
    SettingDefinitionResponse, SettingDefinitionsListResponse, SettingScopeResponse,
    SettingValueResponse, SettingValueWithSourceResponse,
};
use crate::middleware::UserContext;
use crate::service::{
    AuditLogQuery, BatchGetParams, GetValueQuery, ListDefinitionsQuery, SetValueParams,
    SettingsService,
};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::{get, post},
    Extension, Json, Router,
};
use std::sync::Arc;

/// Create settings routes.
pub fn settings_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/definitions", get(list_definitions))
        .route("/definitions/{key}", get(get_definition))
        .route(
            "/values",
            get(get_value).put(set_value).delete(delete_value),
        )
        .route("/values/source", get(get_value_with_source))
        .route("/batch", post(batch_get))
        .route("/audit", get(get_audit_log))
}

/// GET /api/settings/definitions - List all setting definitions.
async fn list_definitions(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<ListDefinitionsParams>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    let query = ListDefinitionsQuery {
        category: params.category,
        include_disabled: params.include_disabled,
    };

    match service.list_definitions(query).await {
        Ok(items) => {
            let response = SettingDefinitionsListResponse {
                definitions: items.into_iter().map(Into::into).collect(),
            };
            Json(response).into_response()
        }
        Err(e) => e.into_response(),
    }
}

/// GET /api/settings/definitions/:key - Get a single definition.
async fn get_definition(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Path(key): Path<String>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    match service.get_definition(&key).await {
        Ok(def) => Json(SettingDefinitionResponse::from(def)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/settings/values - Get a setting value.
async fn get_value(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<GetValueParams>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    let scope_type = params.scope.clone().unwrap_or_else(|| "global".to_string());
    let scope_id = params.scope_id.clone();

    let query = GetValueQuery {
        key: params.key.clone(),
        scope: params.scope,
        scope_id: params.scope_id,
    };

    match service.get_value(query).await {
        Ok(value) => Json(SettingValueResponse {
            key: params.key,
            value,
            scope: SettingScopeResponse {
                scope_type,
                id: scope_id,
            },
        })
        .into_response(),
        Err(e) => e.into_response(),
    }
}

/// PUT /api/settings/values - Set a setting value.
async fn set_value(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Json(req): Json<SetValueRequest>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    let params = SetValueParams {
        key: req.key,
        scope: req.scope,
        scope_id: req.scope_id,
        value: req.value,
        comment: req.comment,
    };

    match service.set_value(&user.user_id, params).await {
        Ok(()) => axum::http::StatusCode::NO_CONTENT.into_response(),
        Err(e) => e.into_response(),
    }
}

/// DELETE /api/settings/values - Delete a setting value.
async fn delete_value(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<UserContext>,
    Query(params): Query<DeleteValueParams>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    match service
        .delete_value(
            &user.user_id,
            &params.key,
            params.scope.as_deref(),
            params.scope_id.as_deref(),
        )
        .await
    {
        Ok(deleted) => Json(DeleteValueResponse { deleted }).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/settings/values/source - Get value with source info.
async fn get_value_with_source(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<GetValueParams>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    let query = GetValueQuery {
        key: params.key,
        scope: params.scope,
        scope_id: params.scope_id,
    };

    match service.get_value_with_source(query).await {
        Ok(result) => Json(SettingValueWithSourceResponse::from(result)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/settings/batch - Batch get multiple values.
async fn batch_get(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Json(req): Json<BatchGetRequest>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    let params = BatchGetParams {
        keys: req.keys,
        scope: req.scope,
        scope_id: req.scope_id,
    };

    match service.batch_get(params).await {
        Ok(settings) => Json(BatchGetResponse { settings }).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/settings/audit - Get audit log.
async fn get_audit_log(
    State(state): State<Arc<AppState>>,
    Extension(_user): Extension<UserContext>,
    Query(params): Query<AuditLogParams>,
) -> impl IntoResponse {
    let service = SettingsService::new(state.store.pool().clone());

    let query = AuditLogQuery {
        key: params.key,
        scope: params.scope,
        scope_id: params.scope_id,
        from: params.from,
        to: params.to,
        limit: params.limit,
    };

    match service.get_audit_log(query).await {
        Ok(entries) => {
            let response = AuditLogListResponse {
                entries: entries
                    .into_iter()
                    .map(AuditLogEntryResponse::from)
                    .collect(),
            };
            Json(response).into_response()
        }
        Err(e) => e.into_response(),
    }
}
