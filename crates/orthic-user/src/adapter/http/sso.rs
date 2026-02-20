//! SSO configuration HTTP routes.
//!
//! Provides RESTful API endpoints for SSO (Single Sign-On) configuration management.
//!
//! Routes are nested under `/organizations/{org_id}/sso`:
//! - GET  /                 - List SSO configurations
//! - POST /                 - Create SSO configuration
//! - GET  /{sso_id}         - Get SSO configuration
//! - PUT  /{sso_id}         - Update SSO configuration
//! - DELETE /{sso_id}       - Delete SSO configuration
//! - POST /{sso_id}/enable  - Enable SSO configuration
//! - POST /{sso_id}/disable - Disable SSO configuration
//! - POST /{sso_id}/primary - Set as primary SSO configuration

use axum::{
    extract::{Path, State},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use utoipa::ToSchema;

use super::error::ApiError;
use super::extract::AuthUser;
use super::AppState;
use orthic_storage::{EncryptionService, SsoConfig, SsoConfigStore};

// ============================================================
// Path Parameters
// ============================================================

#[derive(Debug, Deserialize)]
pub struct OrgSsoPath {
    pub org_id: String,
}

#[derive(Debug, Deserialize)]
pub struct SsoConfigPath {
    pub org_id: String,
    pub sso_id: String,
}

// ============================================================
// Request/Response Types
// ============================================================

/// Request to create an SSO configuration.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSsoConfigRequest {
    /// Name of the SSO configuration.
    pub name: String,
    /// Provider type: "saml", "oidc", or "ldap".
    pub provider_type: String,
    /// Whether to enable immediately.
    #[serde(default)]
    pub enabled: bool,
    /// Whether this is the primary SSO provider.
    #[serde(default)]
    pub is_primary: bool,
    /// Email domain hints for auto-detection.
    pub domain_hints: Option<Vec<String>>,
    /// Whether to auto-provision users on first SSO login.
    #[serde(default)]
    pub auto_provision: bool,
    /// Default role ID for auto-provisioned users.
    pub default_role_id: Option<String>,
}

/// Request to update an SSO configuration.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSsoConfigRequest {
    /// Name of the SSO configuration.
    pub name: Option<String>,
    /// Whether this configuration is enabled.
    pub enabled: Option<bool>,
    /// Email domain hints for auto-detection.
    pub domain_hints: Option<Vec<String>>,
    /// Whether to auto-provision users on first SSO login.
    pub auto_provision: Option<bool>,
    /// Default role ID for auto-provisioned users.
    pub default_role_id: Option<String>,
    /// Attribute mapping configuration.
    pub attribute_mapping: Option<serde_json::Value>,
    /// Additional metadata.
    pub metadata: Option<serde_json::Value>,
}

/// Request to update SAML configuration.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSamlConfigRequest {
    /// SAML Entity ID.
    pub entity_id: Option<String>,
    /// SSO URL.
    pub sso_url: Option<String>,
    /// Single Logout URL.
    pub slo_url: Option<String>,
    /// X.509 Certificate.
    pub certificate: Option<String>,
    /// Whether to sign requests.
    pub request_signing: Option<bool>,
    /// Whether to require signed assertions.
    pub want_assertions_signed: Option<bool>,
    /// NameID format.
    pub name_id_format: Option<String>,
}

/// Request to update OIDC configuration.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateOidcConfigRequest {
    /// OIDC Issuer URL.
    pub issuer: Option<String>,
    /// Client ID.
    pub client_id: Option<String>,
    /// Client Secret (will be encrypted).
    pub client_secret: Option<String>,
    /// OAuth scopes.
    pub scopes: Option<Vec<String>>,
    /// Authorization endpoint URL.
    pub authorization_url: Option<String>,
    /// Token endpoint URL.
    pub token_url: Option<String>,
    /// UserInfo endpoint URL.
    pub userinfo_url: Option<String>,
    /// JWKS URL.
    pub jwks_url: Option<String>,
}

/// Request to update LDAP configuration.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateLdapConfigRequest {
    /// LDAP server URL.
    pub url: Option<String>,
    /// Bind DN.
    pub bind_dn: Option<String>,
    /// Bind password (will be encrypted).
    pub bind_password: Option<String>,
    /// Base DN.
    pub base_dn: Option<String>,
    /// User search filter.
    pub user_filter: Option<String>,
    /// Group search filter.
    pub group_filter: Option<String>,
    /// Email attribute name.
    pub email_attribute: Option<String>,
    /// Name attribute name.
    pub name_attribute: Option<String>,
    /// Whether to use TLS.
    pub use_tls: Option<bool>,
    /// Whether to skip TLS verification.
    pub skip_verify: Option<bool>,
}

/// SSO configuration response.
#[derive(Debug, Serialize, ToSchema)]
pub struct SsoConfigResponse {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub provider_type: String,
    pub enabled: bool,
    pub is_primary: bool,
    pub domain_hints: Option<Vec<String>>,
    pub auto_provision: bool,
    pub default_role_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<SsoConfig> for SsoConfigResponse {
    fn from(config: SsoConfig) -> Self {
        Self {
            id: config.id,
            organization_id: config.organization_id,
            name: config.name,
            provider_type: config.provider_type,
            enabled: config.enabled,
            is_primary: config.is_primary,
            domain_hints: config.domain_hints,
            auto_provision: config.auto_provision,
            default_role_id: config.default_role_id,
            created_at: config.created_at.to_rfc3339(),
            updated_at: config.updated_at.to_rfc3339(),
        }
    }
}

/// List SSO configurations response.
#[derive(Debug, Serialize, ToSchema)]
pub struct ListSsoConfigsResponse {
    pub status: String,
    pub data: Vec<SsoConfigResponse>,
}

/// Single SSO configuration response wrapper.
#[derive(Debug, Serialize, ToSchema)]
pub struct GetSsoConfigResponse {
    pub status: String,
    pub data: SsoConfigResponse,
}

/// Success response for mutations.
#[derive(Debug, Serialize, ToSchema)]
pub struct SsoConfigMutationResponse {
    pub status: String,
    pub data: SsoConfigResponse,
}

/// Delete response.
#[derive(Debug, Serialize, ToSchema)]
pub struct DeleteSsoConfigResponse {
    pub status: String,
    pub message: String,
}

// ============================================================
// Encryption Helpers
// ============================================================

/// Encrypt a secret value using the encryption service.
///
/// Returns encrypted value in format: `ciphertext_hex:nonce_base64`
/// This combined format is used because the SSO config schema stores
/// the encrypted value in a single column.
async fn encrypt_secret(
    encryption: &Option<Arc<EncryptionService>>,
    org_id: &str,
    secret: &str,
) -> Result<String, ApiError> {
    match encryption {
        Some(enc) => {
            let encrypted = enc
                .encrypt_api_key(Some(org_id), secret)
                .await
                .map_err(|e| ApiError::internal(format!("Encryption failed: {}", e)))?;

            // Store as combined format: ciphertext_hex:nonce_base64
            let ciphertext_hex = hex::encode(&encrypted.ciphertext);
            let nonce_b64 = {
                use base64::{engine::general_purpose::STANDARD, Engine};
                STANDARD.encode(&encrypted.nonce)
            };
            Ok(format!("{}:{}", ciphertext_hex, nonce_b64))
        }
        None => {
            // No encryption service available - return error
            // In production, encryption should always be enabled for secrets
            Err(ApiError::internal(
                "Encryption service not configured. Cannot store secrets securely.",
            ))
        }
    }
}

// ============================================================
// Handlers
// ============================================================

/// List SSO configurations for an organization.
async fn list_sso_configs_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgSsoPath>,
) -> Result<Json<ListSsoConfigsResponse>, ApiError> {
    // Verify user has access to organization
    verify_org_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);
    let configs = sso_store.list_sso_configs(&path.org_id).await?;

    Ok(Json(ListSsoConfigsResponse {
        status: "success".to_string(),
        data: configs.into_iter().map(Into::into).collect(),
    }))
}

/// Create a new SSO configuration.
async fn create_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<OrgSsoPath>,
    Json(body): Json<CreateSsoConfigRequest>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    // Verify user has admin access to organization
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);
    let config = sso_store
        .create_sso_config(
            &path.org_id,
            &body.name,
            &body.provider_type,
            body.enabled,
            body.is_primary,
            body.domain_hints,
            body.auto_provision,
            body.default_role_id.as_deref(),
        )
        .await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Get a specific SSO configuration.
async fn get_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
) -> Result<Json<GetSsoConfigResponse>, ApiError> {
    // Verify user has access to organization
    verify_org_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);
    let config = sso_store.get_sso_config(&path.sso_id).await?;

    // Verify config belongs to the org
    if config.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    Ok(Json(GetSsoConfigResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Update an SSO configuration.
async fn update_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
    Json(body): Json<UpdateSsoConfigRequest>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    // Verify user has admin access to organization
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    let config = sso_store
        .update_sso_config(
            &path.sso_id,
            body.name.as_deref(),
            body.enabled,
            body.domain_hints,
            body.auto_provision,
            body.default_role_id.as_ref().map(|s| Some(s.as_str())),
            body.attribute_mapping,
            body.metadata,
        )
        .await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Update SAML configuration.
async fn update_saml_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
    Json(body): Json<UpdateSamlConfigRequest>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    let config = sso_store
        .update_saml_config(
            &path.sso_id,
            body.entity_id.as_deref(),
            body.sso_url.as_deref(),
            body.slo_url.as_deref(),
            body.certificate.as_deref(),
            body.request_signing,
            body.want_assertions_signed,
            body.name_id_format.as_deref(),
        )
        .await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Update OIDC configuration.
async fn update_oidc_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
    Json(body): Json<UpdateOidcConfigRequest>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    // Encrypt client_secret if provided
    let client_secret_encrypted = match &body.client_secret {
        Some(secret) => Some(encrypt_secret(&state.encryption, &path.org_id, secret).await?),
        None => None,
    };

    let config = sso_store
        .update_oidc_config(
            &path.sso_id,
            body.issuer.as_deref(),
            body.client_id.as_deref(),
            client_secret_encrypted.as_deref(),
            body.scopes,
            body.authorization_url.as_deref(),
            body.token_url.as_deref(),
            body.userinfo_url.as_deref(),
            body.jwks_url.as_deref(),
        )
        .await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Update LDAP configuration.
async fn update_ldap_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
    Json(body): Json<UpdateLdapConfigRequest>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    // Encrypt bind_password if provided
    let bind_password_encrypted = match &body.bind_password {
        Some(password) => Some(encrypt_secret(&state.encryption, &path.org_id, password).await?),
        None => None,
    };

    let config = sso_store
        .update_ldap_config(
            &path.sso_id,
            body.url.as_deref(),
            body.bind_dn.as_deref(),
            bind_password_encrypted.as_deref(),
            body.base_dn.as_deref(),
            body.user_filter.as_deref(),
            body.group_filter.as_deref(),
            body.email_attribute.as_deref(),
            body.name_attribute.as_deref(),
            body.use_tls,
            body.skip_verify,
        )
        .await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Delete an SSO configuration.
async fn delete_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
) -> Result<Json<DeleteSsoConfigResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    sso_store.delete_sso_config(&path.sso_id).await?;

    Ok(Json(DeleteSsoConfigResponse {
        status: "success".to_string(),
        message: "SSO configuration deleted".to_string(),
    }))
}

/// Enable an SSO configuration.
async fn enable_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    let config = sso_store.enable(&path.sso_id).await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Disable an SSO configuration.
async fn disable_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    let config = sso_store.disable(&path.sso_id).await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

/// Set as primary SSO configuration.
async fn set_primary_sso_config_handler(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(path): Path<SsoConfigPath>,
) -> Result<Json<SsoConfigMutationResponse>, ApiError> {
    verify_org_admin_access(&state, &claims.sub, &path.org_id).await?;

    let sso_store = create_sso_store(&state);

    // Verify config exists and belongs to the org
    let existing = sso_store.get_sso_config(&path.sso_id).await?;
    if existing.organization_id != path.org_id {
        return Err(ApiError::not_found("SSO configuration not found"));
    }

    let config = sso_store.set_primary(&path.sso_id).await?;

    Ok(Json(SsoConfigMutationResponse {
        status: "success".to_string(),
        data: config.into(),
    }))
}

// ============================================================
// Helper Functions
// ============================================================

/// Create an SsoConfigStore from AppState.
fn create_sso_store(state: &AppState) -> Arc<SsoConfigStore> {
    // SsoConfigStore uses the same pool as WorkspaceStore
    // We need to get the pool from workspace_store
    Arc::new(SsoConfigStore::new(state.workspace_store.pool().clone()))
}

/// Verify user has access to the organization.
async fn verify_org_access(state: &AppState, user_id: &str, org_id: &str) -> Result<(), ApiError> {
    // Check if user is a member of the organization
    let is_member = state.org_store.is_member(org_id, user_id).await?;
    if !is_member {
        return Err(ApiError::forbidden("Not a member of this organization"));
    }
    Ok(())
}

/// Verify user has admin access to the organization.
async fn verify_org_admin_access(
    state: &AppState,
    user_id: &str,
    org_id: &str,
) -> Result<(), ApiError> {
    // Check if user is an admin of the organization
    let role = state.org_store.get_member_role(org_id, user_id).await?;
    match role {
        Some(r) if r == "admin" || r == "owner" => Ok(()),
        Some(_) => Err(ApiError::forbidden(
            "Admin access required for this operation",
        )),
        None => Err(ApiError::forbidden("Not a member of this organization")),
    }
}

// ============================================================
// Router
// ============================================================

/// Build SSO configuration routes.
///
/// Routes (all under /organizations/:org_id/sso):
/// - GET    /                     - List SSO configurations
/// - POST   /                     - Create SSO configuration
/// - GET    /:sso_id              - Get SSO configuration
/// - PUT    /:sso_id              - Update SSO configuration
/// - DELETE /:sso_id              - Delete SSO configuration
/// - PUT    /:sso_id/saml         - Update SAML configuration
/// - PUT    /:sso_id/oidc         - Update OIDC configuration
/// - PUT    /:sso_id/ldap         - Update LDAP configuration
/// - POST   /:sso_id/enable       - Enable SSO configuration
/// - POST   /:sso_id/disable      - Disable SSO configuration
/// - POST   /:sso_id/primary      - Set as primary SSO configuration
pub fn sso_routes(state: AppState) -> Router {
    Router::new()
        // List and create
        .route("/", get(list_sso_configs_handler))
        .route("/", post(create_sso_config_handler))
        // CRUD for specific config
        .route("/{sso_id}", get(get_sso_config_handler))
        .route("/{sso_id}", put(update_sso_config_handler))
        .route("/{sso_id}", delete(delete_sso_config_handler))
        // Protocol-specific updates
        .route("/{sso_id}/saml", put(update_saml_config_handler))
        .route("/{sso_id}/oidc", put(update_oidc_config_handler))
        .route("/{sso_id}/ldap", put(update_ldap_config_handler))
        // Actions
        .route("/{sso_id}/enable", post(enable_sso_config_handler))
        .route("/{sso_id}/disable", post(disable_sso_config_handler))
        .route("/{sso_id}/primary", post(set_primary_sso_config_handler))
        .with_state(state)
}
