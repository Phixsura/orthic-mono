//! Shared helper functions for PostgreSQL stores.

use orthic_telemetry::warn_;
use sqlx::Row;

use crate::types::{
    AuthAuditEvent, AuthAuditLog, IdentityProvider, Organization, Session, SocialAccount,
    SocialProvider, User, UserIdentity,
};

/// Check if a sqlx error is a unique constraint violation (duplicate key).
///
/// PostgreSQL error code 23505 indicates a unique_violation.
pub fn is_unique_violation(e: &sqlx::Error) -> bool {
    if let sqlx::Error::Database(db_err) = e {
        db_err.code().map(|c| c == "23505").unwrap_or(false)
    } else {
        false
    }
}

pub fn row_to_user(row: &sqlx::postgres::PgRow) -> User {
    User {
        id: row.get("id"),
        email: row.get("email"),
        email_verified: row.get("email_verified"),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
        locale: row.get("locale"),
        phone: row.get("phone"),
        phone_verified: row.get("phone_verified"),
        mfa_enabled: row.get("mfa_enabled"),
        mfa_secret: row.get("mfa_secret"),
        status: row.get("status"),
        failed_login_count: row.get("failed_login_count"),
        locked_until: row.get("locked_until"),
        last_login_at: row.get("last_login_at"),
        last_login_ip: row.get("last_login_ip"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

pub fn row_to_session(row: &sqlx::postgres::PgRow) -> Session {
    Session {
        id: row.get("id"),
        user_id: row.get("user_id"),
        token_hash: row.get("token_hash"),
        token_family: row.get("token_family"),
        auth_method: row.get("auth_method"),
        organization_id: row.get("organization_id"),
        ip_address: row.get("ip_address"),
        user_agent: row.get("user_agent"),
        expires_at: row.get("expires_at"),
        last_active_at: row.get("last_active_at"),
        revoked_at: row.get("revoked_at"),
        created_at: row.get("created_at"),
    }
}

pub fn row_to_organization(row: &sqlx::postgres::PgRow) -> Organization {
    Organization {
        id: row.get("id"),
        name: row.get("name"),
        slug: row.get("slug"),
        owner_user_id: row.get("owner_user_id"),
        org_type: row.get("org_type"),
        description: row.get("description"),
        logo_url: row.get("logo_url"),
        website: row.get("website"),
        settings: row.get("settings"),
        max_members: row.get("max_members"),
        max_routes: row.get("max_routes"),
        max_api_keys: row.get("max_api_keys"),
        allowed_email_domains: row.get("allowed_email_domains"),
        security_policy: row.get("security_policy"),
        sso_required: row.get("sso_required"),
        status: row.get("status"),
        deleted_at: row.get("deleted_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

pub fn row_to_social_account(row: &sqlx::postgres::PgRow) -> SocialAccount {
    SocialAccount {
        id: row.get("id"),
        user_id: row.get("user_id"),
        provider: row.get("provider"),
        provider_user_id: row.get("provider_user_id"),
        email: row.get("email"),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
        access_token: row.get("access_token"),
        refresh_token: row.get("refresh_token"),
        token_expires_at: row.get("token_expires_at"),
        raw_profile: row.get("raw_profile"),
        wechat_union_id: row.get("wechat_union_id"),
        last_login_at: row.get("last_login_at"),
        created_at: row.get("created_at"),
    }
}

pub fn row_to_identity_provider(row: &sqlx::postgres::PgRow) -> IdentityProvider {
    IdentityProvider {
        id: row.get("id"),
        organization_id: row.get("organization_id"),
        name: row.get("name"),
        protocol: row.get("protocol"),
        status: row.get("status"),
        nonce: row.get("nonce"),
        oidc_issuer_url: row.get("oidc_issuer_url"),
        oidc_client_id: row.get("oidc_client_id"),
        oidc_client_secret: row.get("oidc_client_secret"),
        oidc_client_secret_encrypted: row.get("oidc_client_secret_encrypted"),
        oidc_client_secret_nonce: row.get("oidc_client_secret_nonce"),
        oidc_scopes: row.get("oidc_scopes"),
        saml_entity_id: row.get("saml_entity_id"),
        saml_sso_url: row.get("saml_sso_url"),
        saml_slo_url: row.get("saml_slo_url"),
        saml_certificate: row.get("saml_certificate"),
        saml_nameid_format: row.get("saml_nameid_format"),
        saml_sign_requests: row.get("saml_sign_requests"),
        saml_require_signed_response: row.get("saml_require_signed_response"),
        auto_provision_users: row.get("auto_provision_users"),
        default_role_id: row.get("default_role_id"),
        email_domains: row.get("email_domains"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

pub fn row_to_user_identity(row: &sqlx::postgres::PgRow) -> UserIdentity {
    UserIdentity {
        id: row.get("id"),
        user_id: row.get("user_id"),
        provider_id: row.get("provider_id"),
        subject: row.get("subject"),
        email: row.get("email"),
        raw_profile: row.get("raw_profile"),
        last_login_at: row.get("last_login_at"),
        created_at: row.get("created_at"),
    }
}

pub fn row_to_social_merge_token(row: &sqlx::postgres::PgRow) -> crate::store::SocialMergeToken {
    let provider_str: String = row.get("provider");
    crate::store::SocialMergeToken {
        id: row.get("id"),
        existing_user_id: row.get("existing_user_id"),
        provider: provider_str.parse().unwrap_or(SocialProvider::Google),
        provider_user_id: row.get("provider_user_id"),
        profile_json: row.get("profile_json"),
        expires_at: row.get("expires_at"),
        used_at: row.get("used_at"),
        created_at: row.get("created_at"),
    }
}

pub fn row_to_auth_audit_log(row: &sqlx::postgres::PgRow) -> AuthAuditLog {
    let event_type_str: String = row.get("event_type");
    let ip_str: Option<String> = row.get("ip_address");

    AuthAuditLog {
        id: row.get("id"),
        event_type: parse_auth_audit_event(&event_type_str),
        user_id: row.get("user_id"),
        organization_id: row.get("organization_id"),
        details: row.get("details"),
        ip_address: ip_str.and_then(|s| s.parse().ok()),
        user_agent: row.get("user_agent"),
        created_at: row.get("created_at"),
    }
}

pub fn parse_auth_audit_event(s: &str) -> AuthAuditEvent {
    match s {
        "login_success" => AuthAuditEvent::LoginSuccess,
        "login_failed" => AuthAuditEvent::LoginFailed,
        "logout" => AuthAuditEvent::Logout,
        "token_refresh" => AuthAuditEvent::TokenRefresh,
        "password_change" => AuthAuditEvent::PasswordChange,
        "password_reset" => AuthAuditEvent::PasswordReset,
        "mfa_enabled" => AuthAuditEvent::MfaEnabled,
        "mfa_disabled" => AuthAuditEvent::MfaDisabled,
        "session_revoked" => AuthAuditEvent::SessionRevoked,
        "user_locked" => AuthAuditEvent::UserLocked,
        "user_unlocked" => AuthAuditEvent::UserUnlocked,
        "sso_login" => AuthAuditEvent::SsoLogin,
        "social_login" => AuthAuditEvent::SocialLogin,
        "unknown" => AuthAuditEvent::Unknown,
        unknown => {
            warn_!(event_type = %unknown, "Unknown auth audit event type in database");
            AuthAuditEvent::Unknown
        }
    }
}
