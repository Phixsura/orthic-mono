//! Common test utilities for orthic-user tests.
//!
//! This module provides helper functions to create test data that matches
//! the generated model types (using String for enum fields).

use chrono::{DateTime, Utc};
use orthic_user::types::{
    IdentityProvider, IdpStatus, Organization, OrganizationMember, OrganizationType, SsoProtocol,
    User, UserStatus,
};

/// Create a test User with default values.
pub fn create_test_user(id: &str, email: &str) -> User {
    let now = Utc::now();
    User {
        id: id.to_string(),
        email: email.to_string(),
        email_verified: true,
        display_name: Some(format!("User {}", id)),
        avatar_url: None,
        locale: "en-US".to_string(),
        phone: None,
        phone_verified: false,
        mfa_enabled: false,
        mfa_secret: None,
        status: UserStatus::Active.as_str().to_string(),
        failed_login_count: 0,
        locked_until: None,
        last_login_at: None,
        last_login_ip: None,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

/// Create a test User with a specific status.
pub fn create_test_user_with_status(id: &str, email: &str, status: UserStatus) -> User {
    let mut user = create_test_user(id, email);
    user.status = status.as_str().to_string();
    user
}

/// Create a test Organization.
pub fn create_test_organization(id: &str, name: &str, owner_id: &str) -> Organization {
    let now = Utc::now();
    Organization {
        id: id.to_string(),
        name: name.to_string(),
        slug: id.to_string(),
        owner_user_id: owner_id.to_string(),
        org_type: OrganizationType::Team.as_str().to_string(),
        description: None,
        logo_url: None,
        website: None,
        settings: None,
        max_members: Some(100),
        max_routes: Some(50),
        max_api_keys: Some(100),
        allowed_email_domains: None,
        security_policy: None,
        sso_required: false,
        status: "active".to_string(),
        deleted_at: None,
        created_at: now,
        updated_at: now,
    }
}

/// Create a test OrganizationMember.
pub fn create_test_member(id: &str, org_id: &str, user_id: &str, role: &str) -> OrganizationMember {
    let now = Utc::now();
    OrganizationMember {
        id: id.to_string(),
        organization_id: org_id.to_string(),
        user_id: user_id.to_string(),
        role_id: role.to_string(), // role_id stores the role name for now
        invited_by: None,
        joined_at: now,
        created_at: now,
        updated_at: now,
    }
}

/// Create a test OIDC IdentityProvider.
pub fn create_test_oidc_provider(id: &str, org_id: &str) -> IdentityProvider {
    let now = Utc::now();
    IdentityProvider {
        id: id.to_string(),
        organization_id: org_id.to_string(),
        name: "Test OIDC IdP".to_string(),
        protocol: SsoProtocol::Oidc.as_str().to_string(),
        status: IdpStatus::Active.as_str().to_string(),
        nonce: None,
        oidc_issuer_url: Some("https://idp.example.com".to_string()),
        oidc_client_id: Some("test_client_id".to_string()),
        oidc_client_secret: None,
        oidc_client_secret_encrypted: None,
        oidc_client_secret_nonce: None,
        oidc_scopes: Some(vec![
            "openid".to_string(),
            "email".to_string(),
            "profile".to_string(),
        ]),
        saml_entity_id: None,
        saml_sso_url: None,
        saml_slo_url: None,
        saml_certificate: None,
        saml_nameid_format: Some("emailAddress".to_string()),
        saml_sign_requests: Some(false),
        saml_require_signed_response: Some(true),
        auto_provision_users: Some(true),
        default_role_id: None,
        email_domains: Some(vec!["example.com".to_string()]),
        created_at: now,
        updated_at: now,
    }
}

/// Create a test SAML IdentityProvider.
pub fn create_test_saml_provider(id: &str, org_id: &str) -> IdentityProvider {
    let now = Utc::now();
    IdentityProvider {
        id: id.to_string(),
        organization_id: org_id.to_string(),
        name: "Test SAML IdP".to_string(),
        protocol: SsoProtocol::Saml.as_str().to_string(),
        status: IdpStatus::Active.as_str().to_string(),
        nonce: None,
        oidc_issuer_url: None,
        oidc_client_id: None,
        oidc_client_secret: None,
        oidc_client_secret_encrypted: None,
        oidc_client_secret_nonce: None,
        oidc_scopes: Some(vec![]),
        saml_entity_id: Some("https://idp.example.com".to_string()),
        saml_sso_url: Some("https://idp.example.com/sso".to_string()),
        saml_slo_url: None,
        saml_certificate: Some("MIIC...".to_string()),
        saml_nameid_format: Some("emailAddress".to_string()),
        saml_sign_requests: Some(false),
        saml_require_signed_response: Some(false), // Disable for tests
        auto_provision_users: Some(true),
        default_role_id: None,
        email_domains: None,
        created_at: now,
        updated_at: now,
    }
}

/// Create a test IdentityProvider with a specific status.
pub fn create_test_idp_with_status(
    id: &str,
    org_id: &str,
    protocol: SsoProtocol,
    status: IdpStatus,
) -> IdentityProvider {
    let mut idp = match protocol {
        SsoProtocol::Oidc => create_test_oidc_provider(id, org_id),
        SsoProtocol::Saml => create_test_saml_provider(id, org_id),
    };
    idp.status = status.as_str().to_string();
    idp
}
