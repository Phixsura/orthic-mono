//! SSO configuration entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// SSO configuration entity.
///
/// Stores SSO (Single Sign-On) configurations for enterprise organizations.
///
/// provider_type:
/// - "saml": SAML 2.0 protocol
/// - "oidc": OpenID Connect protocol
/// - "ldap": LDAP/Active Directory
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct SsoConfig {
    pub id: String,
    pub organization_id: String,
    pub name: String,
    pub provider_type: String,
    pub enabled: bool,
    pub is_primary: bool,

    // Common settings
    pub domain_hints: Option<Vec<String>>,
    pub auto_provision: bool,
    pub default_role_id: Option<String>,

    // SAML configuration
    pub saml_entity_id: Option<String>,
    pub saml_sso_url: Option<String>,
    pub saml_slo_url: Option<String>,
    pub saml_certificate: Option<String>,
    pub saml_request_signing: Option<bool>,
    pub saml_want_assertions_signed: Option<bool>,
    pub saml_name_id_format: Option<String>,

    // OIDC configuration
    pub oidc_issuer: Option<String>,
    pub oidc_client_id: Option<String>,
    pub oidc_client_secret_encrypted: Option<String>,
    pub oidc_scopes: Option<Vec<String>>,
    pub oidc_authorization_url: Option<String>,
    pub oidc_token_url: Option<String>,
    pub oidc_userinfo_url: Option<String>,
    pub oidc_jwks_url: Option<String>,

    // LDAP configuration
    pub ldap_url: Option<String>,
    pub ldap_bind_dn: Option<String>,
    pub ldap_bind_password_encrypted: Option<String>,
    pub ldap_base_dn: Option<String>,
    pub ldap_user_filter: Option<String>,
    pub ldap_group_filter: Option<String>,
    pub ldap_email_attribute: Option<String>,
    pub ldap_name_attribute: Option<String>,
    pub ldap_use_tls: Option<bool>,
    pub ldap_skip_verify: Option<bool>,

    // Attribute mapping
    pub attribute_mapping: Option<serde_json::Value>,

    // Metadata
    pub metadata: Option<serde_json::Value>,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// SSO configuration changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SsoConfigChangeset {
    pub organization_id: Option<String>,
    pub name: Option<String>,
    pub provider_type: Option<String>,
    pub enabled: Option<bool>,
    pub is_primary: Option<bool>,

    // Common settings
    pub domain_hints: Option<Option<Vec<String>>>,
    pub auto_provision: Option<bool>,
    pub default_role_id: Option<Option<String>>,

    // SAML configuration
    pub saml_entity_id: Option<Option<String>>,
    pub saml_sso_url: Option<Option<String>>,
    pub saml_slo_url: Option<Option<String>>,
    pub saml_certificate: Option<Option<String>>,
    pub saml_request_signing: Option<Option<bool>>,
    pub saml_want_assertions_signed: Option<Option<bool>>,
    pub saml_name_id_format: Option<Option<String>>,

    // OIDC configuration
    pub oidc_issuer: Option<Option<String>>,
    pub oidc_client_id: Option<Option<String>>,
    pub oidc_client_secret_encrypted: Option<Option<String>>,
    pub oidc_scopes: Option<Option<Vec<String>>>,
    pub oidc_authorization_url: Option<Option<String>>,
    pub oidc_token_url: Option<Option<String>>,
    pub oidc_userinfo_url: Option<Option<String>>,
    pub oidc_jwks_url: Option<Option<String>>,

    // LDAP configuration
    pub ldap_url: Option<Option<String>>,
    pub ldap_bind_dn: Option<Option<String>>,
    pub ldap_bind_password_encrypted: Option<Option<String>>,
    pub ldap_base_dn: Option<Option<String>>,
    pub ldap_user_filter: Option<Option<String>>,
    pub ldap_group_filter: Option<Option<String>>,
    pub ldap_email_attribute: Option<Option<String>>,
    pub ldap_name_attribute: Option<Option<String>>,
    pub ldap_use_tls: Option<Option<bool>>,
    pub ldap_skip_verify: Option<Option<bool>>,

    // Attribute mapping
    pub attribute_mapping: Option<Option<serde_json::Value>>,

    // Metadata
    pub metadata: Option<Option<serde_json::Value>>,
    pub last_sync_at: Option<Option<DateTime<Utc>>>,
}

impl SsoConfigChangeset {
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

    pub fn provider_type(mut self, v: impl Into<String>) -> Self {
        self.provider_type = Some(v.into());
        self
    }

    pub fn enabled(mut self, v: bool) -> Self {
        self.enabled = Some(v);
        self
    }

    pub fn is_primary(mut self, v: bool) -> Self {
        self.is_primary = Some(v);
        self
    }

    pub fn domain_hints(mut self, v: Option<Vec<String>>) -> Self {
        self.domain_hints = Some(v);
        self
    }

    pub fn auto_provision(mut self, v: bool) -> Self {
        self.auto_provision = Some(v);
        self
    }

    pub fn default_role_id(mut self, v: Option<String>) -> Self {
        self.default_role_id = Some(v);
        self
    }

    // SAML setters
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

    pub fn saml_request_signing(mut self, v: Option<bool>) -> Self {
        self.saml_request_signing = Some(v);
        self
    }

    pub fn saml_want_assertions_signed(mut self, v: Option<bool>) -> Self {
        self.saml_want_assertions_signed = Some(v);
        self
    }

    pub fn saml_name_id_format(mut self, v: Option<String>) -> Self {
        self.saml_name_id_format = Some(v);
        self
    }

    // OIDC setters
    pub fn oidc_issuer(mut self, v: Option<String>) -> Self {
        self.oidc_issuer = Some(v);
        self
    }

    pub fn oidc_client_id(mut self, v: Option<String>) -> Self {
        self.oidc_client_id = Some(v);
        self
    }

    pub fn oidc_client_secret_encrypted(mut self, v: Option<String>) -> Self {
        self.oidc_client_secret_encrypted = Some(v);
        self
    }

    pub fn oidc_scopes(mut self, v: Option<Vec<String>>) -> Self {
        self.oidc_scopes = Some(v);
        self
    }

    pub fn oidc_authorization_url(mut self, v: Option<String>) -> Self {
        self.oidc_authorization_url = Some(v);
        self
    }

    pub fn oidc_token_url(mut self, v: Option<String>) -> Self {
        self.oidc_token_url = Some(v);
        self
    }

    pub fn oidc_userinfo_url(mut self, v: Option<String>) -> Self {
        self.oidc_userinfo_url = Some(v);
        self
    }

    pub fn oidc_jwks_url(mut self, v: Option<String>) -> Self {
        self.oidc_jwks_url = Some(v);
        self
    }

    // LDAP setters
    pub fn ldap_url(mut self, v: Option<String>) -> Self {
        self.ldap_url = Some(v);
        self
    }

    pub fn ldap_bind_dn(mut self, v: Option<String>) -> Self {
        self.ldap_bind_dn = Some(v);
        self
    }

    pub fn ldap_bind_password_encrypted(mut self, v: Option<String>) -> Self {
        self.ldap_bind_password_encrypted = Some(v);
        self
    }

    pub fn ldap_base_dn(mut self, v: Option<String>) -> Self {
        self.ldap_base_dn = Some(v);
        self
    }

    pub fn ldap_user_filter(mut self, v: Option<String>) -> Self {
        self.ldap_user_filter = Some(v);
        self
    }

    pub fn ldap_group_filter(mut self, v: Option<String>) -> Self {
        self.ldap_group_filter = Some(v);
        self
    }

    pub fn ldap_email_attribute(mut self, v: Option<String>) -> Self {
        self.ldap_email_attribute = Some(v);
        self
    }

    pub fn ldap_name_attribute(mut self, v: Option<String>) -> Self {
        self.ldap_name_attribute = Some(v);
        self
    }

    pub fn ldap_use_tls(mut self, v: Option<bool>) -> Self {
        self.ldap_use_tls = Some(v);
        self
    }

    pub fn ldap_skip_verify(mut self, v: Option<bool>) -> Self {
        self.ldap_skip_verify = Some(v);
        self
    }

    // Other setters
    pub fn attribute_mapping(mut self, v: Option<serde_json::Value>) -> Self {
        self.attribute_mapping = Some(v);
        self
    }

    pub fn metadata(mut self, v: Option<serde_json::Value>) -> Self {
        self.metadata = Some(v);
        self
    }

    pub fn last_sync_at(mut self, v: Option<DateTime<Utc>>) -> Self {
        self.last_sync_at = Some(v);
        self
    }
}
