//! SSO configuration storage operations.

use crate::id::{gen_id, IdPrefix};
use crate::models::SsoConfig;
use crate::{DbPool, StorageError};

/// Storage operations for SSO configurations.
#[derive(Clone)]
pub struct SsoConfigStore {
    pool: DbPool,
}

impl SsoConfigStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// List SSO configurations for an organization.
    pub async fn list_sso_configs(&self, org_id: &str) -> Result<Vec<SsoConfig>, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            SELECT id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            FROM sso_configs
            WHERE organization_id = $1
            ORDER BY is_primary DESC, name
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get an SSO configuration by ID.
    pub async fn get_sso_config(&self, id: &str) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            SELECT id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            FROM sso_configs
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Get the primary SSO configuration for an organization.
    pub async fn get_primary_sso_config(
        &self,
        org_id: &str,
    ) -> Result<Option<SsoConfig>, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            SELECT id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            FROM sso_configs
            WHERE organization_id = $1 AND is_primary = true AND enabled = true
            "#,
        )
        .bind(org_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Find SSO configuration by email domain hint.
    /// Used during login to determine which SSO provider to use.
    pub async fn get_sso_config_by_domain(
        &self,
        domain: &str,
    ) -> Result<Option<SsoConfig>, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            SELECT id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            FROM sso_configs
            WHERE enabled = true AND $1 = ANY(domain_hints)
            ORDER BY is_primary DESC
            LIMIT 1
            "#,
        )
        .bind(domain)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Create a new SSO configuration.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_sso_config(
        &self,
        org_id: &str,
        name: &str,
        provider_type: &str,
        enabled: bool,
        is_primary: bool,
        domain_hints: Option<Vec<String>>,
        auto_provision: bool,
        default_role_id: Option<&str>,
    ) -> Result<SsoConfig, StorageError> {
        let id = gen_id(IdPrefix::SsoConfig);

        // If setting as primary, first unset any existing primary
        if is_primary {
            self.unset_primary(org_id).await?;
        }

        sqlx::query_as::<_, SsoConfig>(
            r#"
            INSERT INTO sso_configs
                (id, organization_id, name, provider_type, enabled, is_primary,
                 domain_hints, auto_provision, default_role_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(org_id)
        .bind(name)
        .bind(provider_type)
        .bind(enabled)
        .bind(is_primary)
        .bind(&domain_hints)
        .bind(auto_provision)
        .bind(default_role_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update basic SSO configuration fields.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_sso_config(
        &self,
        id: &str,
        name: Option<&str>,
        enabled: Option<bool>,
        domain_hints: Option<Vec<String>>,
        auto_provision: Option<bool>,
        default_role_id: Option<Option<&str>>,
        attribute_mapping: Option<serde_json::Value>,
        metadata: Option<serde_json::Value>,
    ) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET name = COALESCE($2, name),
                enabled = COALESCE($3, enabled),
                domain_hints = COALESCE($4, domain_hints),
                auto_provision = COALESCE($5, auto_provision),
                default_role_id = COALESCE($6, default_role_id),
                attribute_mapping = COALESCE($7, attribute_mapping),
                metadata = COALESCE($8, metadata),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(enabled)
        .bind(&domain_hints)
        .bind(auto_provision)
        .bind(default_role_id.map(|o| o.map(|s| s.to_string())))
        .bind(attribute_mapping)
        .bind(metadata)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Update SAML-specific configuration.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_saml_config(
        &self,
        id: &str,
        entity_id: Option<&str>,
        sso_url: Option<&str>,
        slo_url: Option<&str>,
        certificate: Option<&str>,
        request_signing: Option<bool>,
        want_assertions_signed: Option<bool>,
        name_id_format: Option<&str>,
    ) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET saml_entity_id = COALESCE($2, saml_entity_id),
                saml_sso_url = COALESCE($3, saml_sso_url),
                saml_slo_url = COALESCE($4, saml_slo_url),
                saml_certificate = COALESCE($5, saml_certificate),
                saml_request_signing = COALESCE($6, saml_request_signing),
                saml_want_assertions_signed = COALESCE($7, saml_want_assertions_signed),
                saml_name_id_format = COALESCE($8, saml_name_id_format),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(entity_id)
        .bind(sso_url)
        .bind(slo_url)
        .bind(certificate)
        .bind(request_signing)
        .bind(want_assertions_signed)
        .bind(name_id_format)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Update OIDC-specific configuration.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_oidc_config(
        &self,
        id: &str,
        issuer: Option<&str>,
        client_id: Option<&str>,
        client_secret_encrypted: Option<&str>,
        scopes: Option<Vec<String>>,
        authorization_url: Option<&str>,
        token_url: Option<&str>,
        userinfo_url: Option<&str>,
        jwks_url: Option<&str>,
    ) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET oidc_issuer = COALESCE($2, oidc_issuer),
                oidc_client_id = COALESCE($3, oidc_client_id),
                oidc_client_secret_encrypted = COALESCE($4, oidc_client_secret_encrypted),
                oidc_scopes = COALESCE($5, oidc_scopes),
                oidc_authorization_url = COALESCE($6, oidc_authorization_url),
                oidc_token_url = COALESCE($7, oidc_token_url),
                oidc_userinfo_url = COALESCE($8, oidc_userinfo_url),
                oidc_jwks_url = COALESCE($9, oidc_jwks_url),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(issuer)
        .bind(client_id)
        .bind(client_secret_encrypted)
        .bind(&scopes)
        .bind(authorization_url)
        .bind(token_url)
        .bind(userinfo_url)
        .bind(jwks_url)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Update LDAP-specific configuration.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_ldap_config(
        &self,
        id: &str,
        url: Option<&str>,
        bind_dn: Option<&str>,
        bind_password_encrypted: Option<&str>,
        base_dn: Option<&str>,
        user_filter: Option<&str>,
        group_filter: Option<&str>,
        email_attribute: Option<&str>,
        name_attribute: Option<&str>,
        use_tls: Option<bool>,
        skip_verify: Option<bool>,
    ) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET ldap_url = COALESCE($2, ldap_url),
                ldap_bind_dn = COALESCE($3, ldap_bind_dn),
                ldap_bind_password_encrypted = COALESCE($4, ldap_bind_password_encrypted),
                ldap_base_dn = COALESCE($5, ldap_base_dn),
                ldap_user_filter = COALESCE($6, ldap_user_filter),
                ldap_group_filter = COALESCE($7, ldap_group_filter),
                ldap_email_attribute = COALESCE($8, ldap_email_attribute),
                ldap_name_attribute = COALESCE($9, ldap_name_attribute),
                ldap_use_tls = COALESCE($10, ldap_use_tls),
                ldap_skip_verify = COALESCE($11, ldap_skip_verify),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(url)
        .bind(bind_dn)
        .bind(bind_password_encrypted)
        .bind(base_dn)
        .bind(user_filter)
        .bind(group_filter)
        .bind(email_attribute)
        .bind(name_attribute)
        .bind(use_tls)
        .bind(skip_verify)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Delete an SSO configuration.
    pub async fn delete_sso_config(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM sso_configs WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("sso_config: {id}")));
        }
        Ok(())
    }

    /// Set an SSO configuration as primary for its organization.
    pub async fn set_primary(&self, id: &str) -> Result<SsoConfig, StorageError> {
        // Get the config to find its org_id
        let config = self.get_sso_config(id).await?;

        // Unset any existing primary
        self.unset_primary(&config.organization_id).await?;

        // Set this one as primary
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET is_primary = true, updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Enable an SSO configuration.
    pub async fn enable(&self, id: &str) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET enabled = true, updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Disable an SSO configuration.
    pub async fn disable(&self, id: &str) -> Result<SsoConfig, StorageError> {
        sqlx::query_as::<_, SsoConfig>(
            r#"
            UPDATE sso_configs
            SET enabled = false, updated_at = NOW()
            WHERE id = $1
            RETURNING id, organization_id, name, provider_type, enabled, is_primary,
                   domain_hints, auto_provision, default_role_id,
                   saml_entity_id, saml_sso_url, saml_slo_url, saml_certificate,
                   saml_request_signing, saml_want_assertions_signed, saml_name_id_format,
                   oidc_issuer, oidc_client_id, oidc_client_secret_encrypted, oidc_scopes,
                   oidc_authorization_url, oidc_token_url, oidc_userinfo_url, oidc_jwks_url,
                   ldap_url, ldap_bind_dn, ldap_bind_password_encrypted, ldap_base_dn,
                   ldap_user_filter, ldap_group_filter, ldap_email_attribute, ldap_name_attribute,
                   ldap_use_tls, ldap_skip_verify,
                   attribute_mapping, metadata, last_sync_at, created_at, updated_at
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("sso_config: {id}")))
    }

    /// Update last sync timestamp.
    pub async fn update_last_sync(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query(
            r#"
            UPDATE sso_configs
            SET last_sync_at = NOW(), updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("sso_config: {id}")));
        }
        Ok(())
    }

    /// Internal helper to unset primary for an organization.
    async fn unset_primary(&self, org_id: &str) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            UPDATE sso_configs
            SET is_primary = false, updated_at = NOW()
            WHERE organization_id = $1 AND is_primary = true
            "#,
        )
        .bind(org_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
