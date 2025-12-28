//! Identity provider (Enterprise SSO) storage trait.

use async_trait::async_trait;

use crate::error::AuthError;
use crate::types::{IdentityProvider, IdpStatus};

/// Parameters for creating an identity provider.
#[derive(Debug, Clone)]
pub struct CreateIdentityProvider {
    /// Organization ID.
    pub organization_id: String,

    /// Display name.
    pub name: String,

    /// SSO protocol (oidc or saml).
    pub protocol: String,

    /// OIDC: Issuer URL.
    pub oidc_issuer_url: Option<String>,

    /// OIDC: Client ID.
    pub oidc_client_id: Option<String>,

    /// OIDC: Client secret (encrypted).
    pub oidc_client_secret_encrypted: Option<Vec<u8>>,

    /// OIDC: Client secret nonce.
    pub oidc_client_secret_nonce: Option<Vec<u8>>,

    /// OIDC: Requested scopes.
    pub oidc_scopes: Vec<String>,

    /// SAML: SP Entity ID.
    pub saml_entity_id: Option<String>,

    /// SAML: IdP SSO URL.
    pub saml_sso_url: Option<String>,

    /// SAML: IdP certificate (PEM).
    pub saml_certificate: Option<String>,

    /// Auto-provision users on first login.
    pub auto_provision_users: bool,

    /// Default role for auto-provisioned users.
    pub default_role_id: Option<String>,

    /// Restrict to specific email domains.
    pub email_domains: Option<Vec<String>>,
}

/// Parameters for updating an identity provider.
#[derive(Debug, Clone, Default)]
pub struct UpdateIdentityProvider {
    /// Display name.
    pub name: Option<String>,

    /// Status.
    pub status: Option<IdpStatus>,

    /// OIDC: Issuer URL.
    pub oidc_issuer_url: Option<String>,

    /// OIDC: Client ID.
    pub oidc_client_id: Option<String>,

    /// OIDC: Client secret (encrypted).
    pub oidc_client_secret_encrypted: Option<Vec<u8>>,

    /// OIDC: Client secret nonce.
    pub oidc_client_secret_nonce: Option<Vec<u8>>,

    /// OIDC: Requested scopes.
    pub oidc_scopes: Option<Vec<String>>,

    /// Auto-provision users on first login.
    pub auto_provision_users: Option<bool>,

    /// Default role for auto-provisioned users.
    pub default_role_id: Option<Option<String>>,

    /// Restrict to specific email domains.
    pub email_domains: Option<Option<Vec<String>>>,
}

/// Identity provider storage trait.
#[async_trait]
pub trait IdentityProviderStore: Send + Sync {
    /// Get an identity provider by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<IdentityProvider>, AuthError>;

    /// Get identity providers for an organization.
    async fn get_by_organization(
        &self,
        organization_id: &str,
    ) -> Result<Vec<IdentityProvider>, AuthError>;

    /// Get active identity providers for an organization.
    async fn get_active_by_organization(
        &self,
        organization_id: &str,
    ) -> Result<Vec<IdentityProvider>, AuthError>;

    /// Create a new identity provider.
    async fn create(&self, idp: CreateIdentityProvider) -> Result<IdentityProvider, AuthError>;

    /// Update an identity provider.
    async fn update(
        &self,
        id: &str,
        update: UpdateIdentityProvider,
    ) -> Result<IdentityProvider, AuthError>;

    /// Delete an identity provider.
    async fn delete(&self, id: &str) -> Result<(), AuthError>;

    /// Get the encrypted client secret.
    /// Returns (encrypted_data, nonce) for AES-256-GCM decryption.
    async fn get_client_secret(&self, id: &str) -> Result<Option<(Vec<u8>, Vec<u8>)>, AuthError>;

    /// Set the encrypted client secret.
    /// Stores (encrypted_data, nonce) from AES-256-GCM encryption.
    async fn set_client_secret(
        &self,
        id: &str,
        encrypted: Vec<u8>,
        nonce: Vec<u8>,
    ) -> Result<(), AuthError>;
}
