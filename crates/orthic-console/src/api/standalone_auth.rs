//! Standalone auth bridge for dashboard access without orthic-user.
//!
//! Serves `/api/iam` endpoints that the dashboard expects from orthic-user.
//! Enabled via `standalone_auth.enabled = true` in console config.

use axum::{
    extract::State,
    middleware,
    response::IntoResponse,
    routing::{get, post},
    Extension, Json, Router,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::ConsoleError;
use crate::middleware::{encode_token, Claims, UserContext};
use crate::state::AppState;

/// Hardcoded user ID for bootstrap/standalone mode.
const BOOTSTRAP_USER_ID: &str = "usr_bootstrap";

// ============================================================
// Request / Response types (match dashboard TypeScript interfaces)
// ============================================================

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Deserialize)]
pub struct SwitchWorkspaceRequest {
    pub workspace_id: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: String,
    pub user: UserResponse,
}

#[derive(Serialize)]
pub struct UserResponse {
    pub id: String,
    pub email: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub mfa_enabled: bool,
    pub locale: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct OrgResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub role: String,
}

#[derive(Serialize)]
pub struct WorkspacesResponse {
    pub workspaces: Vec<WsResponse>,
}

#[derive(Serialize)]
pub struct WsResponse {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub description: Option<String>,
    pub workspace_type: String,
    pub created_at: String,
    pub updated_at: String,
    pub role: Option<String>,
}

#[derive(Serialize)]
pub struct SwitchWorkspaceResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: String,
    pub workspace_id: String,
}

// ============================================================
// Routes
// ============================================================

pub fn standalone_auth_routes(state: Arc<AppState>) -> Router<Arc<AppState>> {
    // Public routes (no auth required)
    let public = Router::new()
        .route("/auth/login", post(login))
        .route("/auth/refresh", post(refresh))
        .route("/auth/logout", post(logout));

    // Protected routes (require valid JWT)
    let protected = Router::new()
        .route("/users/me", get(get_me))
        .route("/organizations", get(get_organizations))
        .route("/workspaces", get(get_workspaces))
        .route("/workspaces/switch", post(switch_workspace))
        .layer(middleware::from_fn_with_state(
            state.jwt_validator.clone(),
            crate::middleware::auth_middleware,
        ));

    public.merge(protected)
}

// ============================================================
// Handlers
// ============================================================

async fn login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ConsoleError> {
    let sa = &state.config.standalone_auth;
    let admin_email = sa.admin_email.as_deref().unwrap_or("");
    let admin_password = sa.admin_password.as_deref().unwrap_or("");

    // Constant-time comparison to prevent timing attacks
    if !constant_time_eq(req.email.as_bytes(), admin_email.as_bytes())
        || !constant_time_eq(req.password.as_bytes(), admin_password.as_bytes())
    {
        return Err(ConsoleError::token_invalid("invalid email or password"));
    }

    // Find org owned by bootstrap user
    let org = sqlx::query_as::<_, orthic_storage::Organization>(
        "SELECT * FROM organizations WHERE owner_user_id = $1 AND deleted_at IS NULL LIMIT 1",
    )
    .bind(BOOTSTRAP_USER_ID)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ConsoleError::database_error(e.to_string()))?
    .ok_or_else(|| {
        ConsoleError::validation_error(
            "no bootstrap organization found - run 'orthic bootstrap' first",
        )
    })?;

    // Find default workspace
    let workspace = sqlx::query_as::<_, orthic_storage::Workspace>(
        "SELECT * FROM workspaces WHERE organization_id = $1 AND is_default = true AND deleted_at IS NULL LIMIT 1",
    )
    .bind(&org.id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| ConsoleError::database_error(e.to_string()))?;

    let workspace_id = workspace.as_ref().map(|w| w.id.clone());

    let jwt_secret = state.config.jwt.secret.as_deref().unwrap_or("");
    let (access_token, expires_at) = make_token(
        jwt_secret,
        &state.config.jwt.issuer,
        BOOTSTRAP_USER_ID,
        &req.email,
        &org.id,
        workspace_id.as_deref(),
        24,
    )?;
    let (refresh_token, _) = make_token(
        jwt_secret,
        &state.config.jwt.issuer,
        BOOTSTRAP_USER_ID,
        &req.email,
        &org.id,
        workspace_id.as_deref(),
        24 * 30,
    )?;

    // Fire-and-forget audit log for login
    {
        let pool = state.pool.clone();
        let org_id = org.id.clone();
        let email = req.email.clone();
        tokio::spawn(async move {
            let store = orthic_storage::AuditStore::new(pool);
            let changeset = orthic_storage::AuditLogChangeset::new()
                .actor_id(BOOTSTRAP_USER_ID)
                .actor_type("user")
                .organization_id(Some(org_id))
                .action("auth.login")
                .resource_type("user")
                .resource_id(Some(email))
                .status("success");
            let _ = store.log(changeset).await;
        });
    }

    Ok(Json(AuthResponse {
        access_token,
        refresh_token,
        expires_at,
        user: build_user_response(BOOTSTRAP_USER_ID.into(), req.email),
    }))
}

async fn refresh(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, ConsoleError> {
    // Decode refresh token (allow expired for refresh)
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validation.validate_exp = false;
    validation.set_issuer(&[&state.config.jwt.issuer]);

    let jwt_secret = state.config.jwt.secret.as_deref().unwrap_or("");
    let token_data = jsonwebtoken::decode::<Claims>(
        &req.refresh_token,
        &jsonwebtoken::DecodingKey::from_secret(jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|e| ConsoleError::token_invalid(e.to_string()))?;

    let claims = token_data.claims;

    let (access_token, expires_at) = make_token(
        jwt_secret,
        &state.config.jwt.issuer,
        &claims.sub,
        &claims.email,
        claims.org_id.as_deref().unwrap_or(""),
        claims.workspace_id.as_deref(),
        24,
    )?;
    let (refresh_token, _) = make_token(
        jwt_secret,
        &state.config.jwt.issuer,
        &claims.sub,
        &claims.email,
        claims.org_id.as_deref().unwrap_or(""),
        claims.workspace_id.as_deref(),
        24 * 30,
    )?;

    Ok(Json(AuthResponse {
        access_token,
        refresh_token,
        expires_at,
        user: build_user_response(claims.sub, claims.email),
    }))
}

async fn logout() -> impl IntoResponse {
    Json(serde_json::json!({ "success": true }))
}

async fn get_me(
    Extension(ctx): Extension<UserContext>,
) -> Result<Json<UserResponse>, ConsoleError> {
    Ok(Json(build_user_response(ctx.user_id, ctx.email)))
}

async fn get_organizations(
    State(state): State<Arc<AppState>>,
    Extension(ctx): Extension<UserContext>,
) -> Result<Json<Vec<OrgResponse>>, ConsoleError> {
    let orgs: Vec<orthic_storage::Organization> = sqlx::query_as(
        "SELECT * FROM organizations WHERE owner_user_id = $1 AND deleted_at IS NULL",
    )
    .bind(&ctx.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ConsoleError::database_error(e.to_string()))?;

    let result: Vec<OrgResponse> = orgs
        .into_iter()
        .map(|o| OrgResponse {
            id: o.id,
            name: o.name,
            description: o.description,
            created_at: o.created_at.to_rfc3339(),
            role: "owner".into(),
        })
        .collect();

    Ok(Json(result))
}

async fn get_workspaces(
    State(state): State<Arc<AppState>>,
    Extension(ctx): Extension<UserContext>,
) -> Result<Json<WorkspacesResponse>, ConsoleError> {
    let org_id = ctx.org_id.as_deref().unwrap_or("");

    let workspaces: Vec<orthic_storage::Workspace> = sqlx::query_as(
        "SELECT * FROM workspaces WHERE organization_id = $1 AND deleted_at IS NULL",
    )
    .bind(org_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| ConsoleError::database_error(e.to_string()))?;

    let result: Vec<WsResponse> = workspaces
        .into_iter()
        .map(|w| WsResponse {
            id: w.id,
            organization_id: w.organization_id,
            name: w.name,
            description: w.description,
            workspace_type: w.workspace_type,
            created_at: w.created_at.to_rfc3339(),
            updated_at: w.updated_at.to_rfc3339(),
            role: Some("admin".into()),
        })
        .collect();

    Ok(Json(WorkspacesResponse { workspaces: result }))
}

async fn switch_workspace(
    State(state): State<Arc<AppState>>,
    Extension(ctx): Extension<UserContext>,
    Json(req): Json<SwitchWorkspaceRequest>,
) -> Result<Json<SwitchWorkspaceResponse>, ConsoleError> {
    let org_id = ctx.org_id.as_deref().unwrap_or("");

    // Verify workspace belongs to the org (existence check only)
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id = $1 AND organization_id = $2 AND deleted_at IS NULL)",
    )
    .bind(&req.workspace_id)
    .bind(org_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| ConsoleError::database_error(e.to_string()))?;

    if !exists {
        return Err(ConsoleError::validation_error(
            "workspace not found in organization",
        ));
    }

    let jwt_secret = state.config.jwt.secret.as_deref().unwrap_or("");
    let (access_token, expires_at) = make_token(
        jwt_secret,
        &state.config.jwt.issuer,
        &ctx.user_id,
        &ctx.email,
        org_id,
        Some(&req.workspace_id),
        24,
    )?;
    let (refresh_token, _) = make_token(
        jwt_secret,
        &state.config.jwt.issuer,
        &ctx.user_id,
        &ctx.email,
        org_id,
        Some(&req.workspace_id),
        24 * 30,
    )?;

    Ok(Json(SwitchWorkspaceResponse {
        access_token,
        refresh_token,
        expires_at,
        workspace_id: req.workspace_id,
    }))
}

// ============================================================
// Helpers
// ============================================================

fn build_user_response(id: String, email: String) -> UserResponse {
    let now = Utc::now().to_rfc3339();
    UserResponse {
        id,
        email,
        display_name: Some("Admin".into()),
        avatar_url: None,
        mfa_enabled: false,
        locale: "en".into(),
        created_at: now.clone(),
        updated_at: now,
    }
}

/// Generate a JWT token, returning (token, expires_at_iso).
fn make_token(
    secret: &str,
    issuer: &str,
    user_id: &str,
    email: &str,
    org_id: &str,
    workspace_id: Option<&str>,
    expiry_hours: i64,
) -> Result<(String, String), ConsoleError> {
    let now = Utc::now();
    let exp = now + Duration::hours(expiry_hours);

    let claims = Claims {
        sub: user_id.into(),
        iss: issuer.into(),
        aud: Some("orthic".into()),
        exp: exp.timestamp(),
        iat: now.timestamp(),
        nbf: now.timestamp(),
        jti: uuid::Uuid::new_v4().to_string(),
        email: email.into(),
        org_id: if org_id.is_empty() {
            None
        } else {
            Some(org_id.into())
        },
        workspace_id: workspace_id.map(|s| s.into()),
        roles: vec!["org_owner".into(), "ws_admin".into()],
        sid: None,
        claims_version: 1,
    };

    let token = encode_token(secret, &claims).map_err(ConsoleError::validation_error)?;

    Ok((token, exp.to_rfc3339()))
}

/// Constant-time byte comparison to prevent timing side-channel attacks.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        // Compare against b anyway to avoid leaking length info via timing,
        // but always return false for mismatched lengths.
        let _ = a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y));
        return false;
    }
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}
