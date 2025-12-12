//! HTTP router configuration.

use crate::state::AppState;
use axum::{
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/agents", get(list_agents))
        .route("/api/workflows", get(list_workflows))
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({"status": "ok"}))
}

async fn list_agents() -> Json<Value> {
    // TODO: return agent list from state
    Json(json!({"agents": []}))
}

async fn list_workflows() -> Json<Value> {
    // TODO: return workflow list from state
    Json(json!({"workflows": []}))
}
