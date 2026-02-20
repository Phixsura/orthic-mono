//! PostgreSQL implementation of SSO identity stores.

use async_trait::async_trait;
use sqlx::{PgPool, Row};

use super::helpers::{is_unique_violation, row_to_identity_provider, row_to_user_identity};
use crate::error::AuthError;
use crate::store::{
    CreateIdentityProvider, CreateUserIdentity, IdentityProviderStore, UpdateIdentityProvider,
    UserIdentityStore,
};
use crate::types::{IdentityProvider, UserIdentity};

/// PostgreSQL implementation of IdentityProviderStore.
#[derive(Clone)]
pub struct PgIdentityProviderStore {
    pool: PgPool,
}

impl PgIdentityProviderStore {
    /// Create a new PostgreSQL identity provider store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl IdentityProviderStore for PgIdentityProviderStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<IdentityProvider>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, organization_id, name, protocol, status,
                   oidc_issuer_url, oidc_client_id, oidc_scopes,
                   saml_entity_id, saml_sso_url, saml_certificate,
                   saml_nameid_format, saml_sign_requests,
                   auto_provision_users, default_role_id, email_domains,
                   created_at, updated_at
            FROM identity_providers
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to get IdP: {}", e)))?;

        Ok(row.map(|r| row_to_identity_provider(&r)))
    }

    async fn get_by_organization(
        &self,
        organization_id: &str,
    ) -> Result<Vec<IdentityProvider>, AuthError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, name, protocol, status,
                   oidc_issuer_url, oidc_client_id, oidc_scopes,
                   saml_entity_id, saml_sso_url, saml_certificate,
                   saml_nameid_format, saml_sign_requests,
                   auto_provision_users, default_role_id, email_domains,
                   created_at, updated_at
            FROM identity_providers
            WHERE organization_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(organization_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to list IdPs: {}", e)))?;

        Ok(rows.iter().map(row_to_identity_provider).collect())
    }

    async fn get_active_by_organization(
        &self,
        organization_id: &str,
    ) -> Result<Vec<IdentityProvider>, AuthError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, name, protocol, status,
                   oidc_issuer_url, oidc_client_id, oidc_scopes,
                   saml_entity_id, saml_sso_url, saml_certificate,
                   saml_nameid_format, saml_sign_requests,
                   auto_provision_users, default_role_id, email_domains,
                   created_at, updated_at
            FROM identity_providers
            WHERE organization_id = $1 AND status = 'active'
            ORDER BY name ASC
            "#,
        )
        .bind(organization_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to list active IdPs: {}", e)))?;

        Ok(rows.iter().map(row_to_identity_provider).collect())
    }

    async fn create(&self, idp: CreateIdentityProvider) -> Result<IdentityProvider, AuthError> {
        let id = format!("idp_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO identity_providers (
                id, organization_id, name, protocol, status,
                oidc_issuer_url, oidc_client_id, oidc_client_secret, oidc_client_secret_nonce, oidc_scopes,
                saml_entity_id, saml_sso_url, saml_certificate,
                auto_provision_users, default_role_id, email_domains
            )
            VALUES ($1, $2, $3, $4, 'inactive', $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            "#,
        )
        .bind(&id)
        .bind(&idp.organization_id)
        .bind(&idp.name)
        .bind(&idp.protocol)
        .bind(&idp.oidc_issuer_url)
        .bind(&idp.oidc_client_id)
        .bind(&idp.oidc_client_secret_encrypted)
        .bind(&idp.oidc_client_secret_nonce)
        .bind(&idp.oidc_scopes)
        .bind(&idp.saml_entity_id)
        .bind(&idp.saml_sso_url)
        .bind(&idp.saml_certificate)
        .bind(idp.auto_provision_users)
        .bind(&idp.default_role_id)
        .bind(&idp.email_domains)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create IdP: {}", e)))?;

        self.get_by_id(&id)
            .await?
            .ok_or_else(|| AuthError::Internal("Failed to fetch created IdP".into()))
    }

    async fn update(
        &self,
        id: &str,
        update: UpdateIdentityProvider,
    ) -> Result<IdentityProvider, AuthError> {
        let mut set_clauses = vec!["updated_at = NOW()".to_string()];
        let mut param_idx = 2;

        if update.name.is_some() {
            set_clauses.push(format!("name = ${}", param_idx));
            param_idx += 1;
        }
        if update.status.is_some() {
            set_clauses.push(format!("status = ${}", param_idx));
            param_idx += 1;
        }
        if update.oidc_issuer_url.is_some() {
            set_clauses.push(format!("oidc_issuer_url = ${}", param_idx));
            param_idx += 1;
        }
        if update.oidc_client_id.is_some() {
            set_clauses.push(format!("oidc_client_id = ${}", param_idx));
            param_idx += 1;
        }
        if update.oidc_client_secret_encrypted.is_some() {
            set_clauses.push(format!("oidc_client_secret = ${}", param_idx));
            param_idx += 1;
            set_clauses.push(format!("oidc_client_secret_nonce = ${}", param_idx));
            param_idx += 1;
        }
        if update.oidc_scopes.is_some() {
            set_clauses.push(format!("oidc_scopes = ${}", param_idx));
            param_idx += 1;
        }
        if update.auto_provision_users.is_some() {
            set_clauses.push(format!("auto_provision_users = ${}", param_idx));
            param_idx += 1;
        }
        if update.default_role_id.is_some() {
            set_clauses.push(format!("default_role_id = ${}", param_idx));
            param_idx += 1;
        }
        if update.email_domains.is_some() {
            set_clauses.push(format!("email_domains = ${}", param_idx));
        }

        let query = format!(
            "UPDATE identity_providers SET {} WHERE id = $1",
            set_clauses.join(", ")
        );

        let mut q = sqlx::query(&query).bind(id);

        if let Some(ref name) = update.name {
            q = q.bind(name);
        }
        if let Some(ref status) = update.status {
            q = q.bind(status.as_str());
        }
        if let Some(ref url) = update.oidc_issuer_url {
            q = q.bind(url);
        }
        if let Some(ref client_id) = update.oidc_client_id {
            q = q.bind(client_id);
        }
        if let Some(ref secret) = update.oidc_client_secret_encrypted {
            q = q.bind(secret);
            q = q.bind(&update.oidc_client_secret_nonce);
        }
        if let Some(ref scopes) = update.oidc_scopes {
            q = q.bind(scopes);
        }
        if let Some(auto_provision) = update.auto_provision_users {
            q = q.bind(auto_provision);
        }
        if let Some(ref role_id) = update.default_role_id {
            q = q.bind(role_id);
        }
        if let Some(ref domains) = update.email_domains {
            q = q.bind(domains);
        }

        q.execute(&self.pool)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to update IdP: {}", e)))?;

        self.get_by_id(id)
            .await?
            .ok_or_else(|| AuthError::SsoFailed("Identity provider not found".into()))
    }

    async fn delete(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM identity_providers WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to delete IdP: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SsoFailed("Identity provider not found".into()));
        }

        Ok(())
    }

    async fn get_client_secret(&self, id: &str) -> Result<Option<(Vec<u8>, Vec<u8>)>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT oidc_client_secret, oidc_client_secret_nonce
            FROM identity_providers
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to get client secret: {}", e)))?;

        match row {
            Some(r) => {
                let secret: Option<Vec<u8>> = r.get("oidc_client_secret");
                let nonce: Option<Vec<u8>> = r.get("oidc_client_secret_nonce");
                match (secret, nonce) {
                    (Some(s), Some(n)) => Ok(Some((s, n))),
                    _ => Ok(None),
                }
            }
            None => Ok(None),
        }
    }

    async fn set_client_secret(
        &self,
        id: &str,
        encrypted: Vec<u8>,
        nonce: Vec<u8>,
    ) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE identity_providers
            SET oidc_client_secret = $2,
                oidc_client_secret_nonce = $3,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(&encrypted)
        .bind(&nonce)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to set client secret: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SsoFailed("Identity provider not found".into()));
        }

        Ok(())
    }
}

/// PostgreSQL implementation of UserIdentityStore.
#[derive(Clone)]
pub struct PgUserIdentityStore {
    pool: PgPool,
}

impl PgUserIdentityStore {
    /// Create a new PostgreSQL user identity store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserIdentityStore for PgUserIdentityStore {
    async fn find_by_provider_subject(
        &self,
        provider_id: &str,
        subject: &str,
    ) -> Result<Option<UserIdentity>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, provider_id, subject, email, raw_profile, last_login_at, created_at
            FROM user_identities
            WHERE provider_id = $1 AND subject = $2
            "#,
        )
        .bind(provider_id)
        .bind(subject)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to find identity: {}", e)))?;

        Ok(row.map(|r| row_to_user_identity(&r)))
    }

    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<UserIdentity>, AuthError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, provider_id, subject, email, raw_profile, last_login_at, created_at
            FROM user_identities
            WHERE user_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to list identities: {}", e)))?;

        Ok(rows.iter().map(row_to_user_identity).collect())
    }

    async fn create(&self, identity: CreateUserIdentity) -> Result<UserIdentity, AuthError> {
        let id = format!("uid_{}", uuid::Uuid::new_v4());

        let row = sqlx::query(
            r#"
            INSERT INTO user_identities (id, user_id, provider_id, subject, email, raw_profile, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, NOW())
            RETURNING id, user_id, provider_id, subject, email, raw_profile, last_login_at, created_at
            "#,
        )
        .bind(&id)
        .bind(&identity.user_id)
        .bind(&identity.provider_id)
        .bind(&identity.subject)
        .bind(&identity.email)
        .bind(&identity.raw_profile)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                AuthError::SsoFailed("Identity already linked".into())
            } else {
                AuthError::Internal(format!("Failed to create identity: {}", e))
            }
        })?;

        Ok(row_to_user_identity(&row))
    }

    async fn update_last_login(&self, id: &str) -> Result<(), AuthError> {
        sqlx::query(
            r#"
            UPDATE user_identities SET last_login_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to update last login: {}", e)))?;

        Ok(())
    }

    async fn update_profile(
        &self,
        id: &str,
        raw_profile: serde_json::Value,
    ) -> Result<(), AuthError> {
        sqlx::query(
            r#"
            UPDATE user_identities SET raw_profile = $2
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(raw_profile)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to update profile: {}", e)))?;

        Ok(())
    }

    async fn delete(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM user_identities WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to delete identity: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SsoFailed("Identity not found".into()));
        }

        Ok(())
    }

    async fn delete_by_user_id(&self, user_id: &str) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM user_identities WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to delete identities: {}", e)))?;

        Ok(result.rows_affected() as i64)
    }
}
