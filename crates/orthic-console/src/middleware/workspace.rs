//! Workspace ID extractors for Axum handlers.
//!
//! Provides compile-time enforcement of workspace context extraction,
//! replacing scattered ad-hoc patterns across handler modules.
//!
//! Two extractors cover all use cases:
//! - `StrictWorkspaceId`: requires workspace_id in JWT claims (401 if missing)
//! - `FallbackWorkspaceId`: workspace_id → org_id → user_id chain (never fails)

use axum::{
    extract::FromRequestParts,
    http::request::Parts,
};
use std::sync::Arc;

use super::auth::UserContext;
use crate::error::ConsoleError;
use crate::state::AppState;

/// Strict workspace ID extractor.
///
/// Requires `workspace_id` to be present in the JWT claims.
/// Returns 401 if the user has no workspace context.
///
/// Use for operations that require an explicit workspace:
/// list, get, update, delete on workspace-scoped resources.
///
/// # Example
///
/// ```ignore
/// async fn list_keys(
///     StrictWorkspaceId(workspace_id): StrictWorkspaceId,
///     Extension(user): Extension<UserContext>,
///     State(state): State<Arc<AppState>>,
/// ) -> Result<Json<ApiKeyListResponse>, ConsoleError> {
///     // workspace_id is guaranteed to be present
/// }
/// ```
#[derive(Debug, Clone)]
pub struct StrictWorkspaceId(pub String);

impl FromRequestParts<Arc<AppState>> for StrictWorkspaceId {
    type Rejection = ConsoleError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let user = parts
            .extensions
            .get::<UserContext>()
            .ok_or_else(ConsoleError::token_missing)?;

        let workspace_id = user
            .workspace_id
            .clone()
            .ok_or_else(ConsoleError::workspace_context_missing)?;

        Ok(StrictWorkspaceId(workspace_id))
    }
}

/// Fallback workspace ID extractor.
///
/// Uses a fallback chain: workspace_id → org_id → user_id.
/// Always succeeds (user_id is always present in JWT claims).
///
/// Use for create operations where a new user may not yet have
/// a workspace assigned.
///
/// # Example
///
/// ```ignore
/// async fn create_key(
///     FallbackWorkspaceId(workspace_id): FallbackWorkspaceId,
///     Extension(user): Extension<UserContext>,
///     State(state): State<Arc<AppState>>,
/// ) -> Result<Json<ApiKeyWithSecretResponse>, ConsoleError> {
///     // workspace_id always has a value
/// }
/// ```
#[derive(Debug, Clone)]
pub struct FallbackWorkspaceId(pub String);

impl FromRequestParts<Arc<AppState>> for FallbackWorkspaceId {
    type Rejection = ConsoleError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let user = parts
            .extensions
            .get::<UserContext>()
            .ok_or_else(ConsoleError::token_missing)?;

        let workspace_id = user
            .workspace_id
            .clone()
            .or_else(|| user.org_id.clone())
            .unwrap_or_else(|| user.user_id.clone());

        Ok(FallbackWorkspaceId(workspace_id))
    }
}
