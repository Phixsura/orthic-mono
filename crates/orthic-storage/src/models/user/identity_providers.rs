//! IdentityProvider entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// IdentityProvider entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct IdentityProvider {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub protocol: String,
    pub status: String,
    pub nonce: Option<String>,
    pub oidc_issuer_url: Option<String>,
    pub oidc_client_id: Option<String>,
    pub oidc_client_secret: Option<String>,
    pub oidc_client_secret_encrypted: Option<String>,
    pub oidc_client_secret_nonce: Option<String>,
    pub oidc_scopes: Option<Vec<String>>,
    pub saml_entity_id: Option<String>,
    pub saml_sso_url: Option<String>,
    pub saml_slo_url: Option<String>,
    pub saml_certificate: Option<String>,
    pub saml_nameid_format: Option<String>,
    pub saml_sign_requests: Option<bool>,
    pub saml_require_signed_response: Option<bool>,
    pub auto_provision_users: Option<bool>,
    pub default_role_id: Option<String>,
    pub email_domains: Option<Vec<String>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// IdentityProvider changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IdentityProviderChangeset {
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub protocol: Option<String>,
    pub status: Option<String>,
    pub nonce: Option<Option<String>>,
    pub oidc_issuer_url: Option<Option<String>>,
    pub oidc_client_id: Option<Option<String>>,
    pub oidc_client_secret: Option<Option<String>>,
    pub oidc_client_secret_encrypted: Option<Option<String>>,
    pub oidc_client_secret_nonce: Option<Option<String>>,
    pub oidc_scopes: Option<Option<Vec<String>>>,
    pub saml_entity_id: Option<Option<String>>,
    pub saml_sso_url: Option<Option<String>>,
    pub saml_slo_url: Option<Option<String>>,
    pub saml_certificate: Option<Option<String>>,
    pub saml_nameid_format: Option<Option<String>>,
    pub saml_sign_requests: Option<Option<bool>>,
    pub saml_require_signed_response: Option<Option<bool>>,
    pub auto_provision_users: Option<Option<bool>>,
    pub default_role_id: Option<Option<String>>,
    pub email_domains: Option<Option<Vec<String>>>,
}

impl IdentityProviderChangeset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn organization_id(mut self, v: impl Into<String>) -> Self {
        self.organization_id = Some(v.into());
        self
    }

    pub fn name(mut self, v: impl Into<String>) -> Self {
        self.name = Some(v.into());
        self
    }

    pub fn protocol(mut self, v: impl Into<String>) -> Self {
        self.protocol = Some(v.into());
        self
    }

    pub fn status(mut self, v: impl Into<String>) -> Self {
        self.status = Some(v.into());
        self
    }

    pub fn nonce(mut self, v: Option<String>) -> Self {
        self.nonce = Some(v);
        self
    }

    pub fn oidc_issuer_url(mut self, v: Option<String>) -> Self {
        self.oidc_issuer_url = Some(v);
        self
    }

    pub fn oidc_client_id(mut self, v: Option<String>) -> Self {
        self.oidc_client_id = Some(v);
        self
    }

    pub fn oidc_client_secret(mut self, v: Option<String>) -> Self {
        self.oidc_client_secret = Some(v);
        self
    }

    pub fn oidc_client_secret_encrypted(mut self, v: Option<String>) -> Self {
        self.oidc_client_secret_encrypted = Some(v);
        self
    }

    pub fn oidc_client_secret_nonce(mut self, v: Option<String>) -> Self {
        self.oidc_client_secret_nonce = Some(v);
        self
    }

    pub fn oidc_scopes(mut self, v: Option<Vec<String>>) -> Self {
        self.oidc_scopes = Some(v);
        self
    }

    pub fn saml_entity_id(mut self, v: Option<String>) -> Self {
        self.saml_entity_id = Some(v);
        self
    }

    pub fn saml_sso_url(mut self, v: Option<String>) -> Self {
        self.saml_sso_url = Some(v);
        self
    }

    pub fn saml_slo_url(mut self, v: Option<String>) -> Self {
        self.saml_slo_url = Some(v);
        self
    }

    pub fn saml_certificate(mut self, v: Option<String>) -> Self {
        self.saml_certificate = Some(v);
        self
    }

    pub fn saml_nameid_format(mut self, v: Option<String>) -> Self {
        self.saml_nameid_format = Some(v);
        self
    }

    pub fn saml_sign_requests(mut self, v: Option<bool>) -> Self {
        self.saml_sign_requests = Some(v);
        self
    }

    pub fn saml_require_signed_response(mut self, v: Option<bool>) -> Self {
        self.saml_require_signed_response = Some(v);
        self
    }

    pub fn auto_provision_users(mut self, v: Option<bool>) -> Self {
        self.auto_provision_users = Some(v);
        self
    }

    pub fn default_role_id(mut self, v: Option<String>) -> Self {
        self.default_role_id = Some(v);
        self
    }

    pub fn email_domains(mut self, v: Option<Vec<String>>) -> Self {
        self.email_domains = Some(v);
        self
    }

}

