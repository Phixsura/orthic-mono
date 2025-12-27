//! PostgreSQL-backed storage for providers, endpoints, and API keys.

use crate::id::{gen_api_key, gen_id, hash_key, key_prefix, IdPrefix};
use crate::models::{
    ApiKey, ApiKeyChangeset, ApiKeyWithSecret, ByokMonthlyUsage, Endpoint, EndpointChangeset,
    Provider, ProviderChangeset, UsageRecordChangeset,
};
use crate::{DbPool, StorageError};

/// Storage operations for providers, endpoints, and API keys.
#[derive(Clone)]
pub struct Store {
    pool: DbPool,
}

impl Store {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &DbPool {
        &self.pool
    }

    // ========================================================
    // Provider operations
    // ========================================================

    pub async fn list_providers(
        &self,
        owner_id: Option<&str>,
    ) -> Result<Vec<Provider>, StorageError> {
        let rows = match owner_id {
            Some(oid) => {
                sqlx::query_as::<_, Provider>(
                    r#"
                    SELECT id, name, provider_type, mode, base_url, api_key,
                           api_key_encrypted, api_key_nonce, source,
                           owner_id, owner_type, organization_id, enabled, metadata,
                           created_at, updated_at
                    FROM model_providers
                    WHERE (owner_id = $1 OR source = 'platform') AND enabled = true
                    ORDER BY name
                    "#,
                )
                .bind(oid)
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query_as::<_, Provider>(
                    r#"
                    SELECT id, name, provider_type, mode, base_url, api_key,
                           api_key_encrypted, api_key_nonce, source,
                           owner_id, owner_type, organization_id, enabled, metadata,
                           created_at, updated_at
                    FROM model_providers
                    WHERE enabled = true
                    ORDER BY name
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
        };
        Ok(rows)
    }

    pub async fn get_provider(&self, id: &str) -> Result<Provider, StorageError> {
        sqlx::query_as::<_, Provider>(
            r#"
            SELECT id, name, provider_type, mode, base_url, api_key,
                   api_key_encrypted, api_key_nonce, source,
                   owner_id, owner_type, organization_id, enabled, metadata,
                   created_at, updated_at
            FROM model_providers
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider: {id}")))
    }

    pub async fn create_provider(&self, p: ProviderChangeset) -> Result<Provider, StorageError> {
        let id = gen_id(IdPrefix::Provider);
        sqlx::query_as::<_, Provider>(
            r#"
            INSERT INTO model_providers
                (id, name, provider_type, mode, base_url, api_key,
                 api_key_encrypted, api_key_nonce, source, owner_id, owner_type,
                 organization_id, metadata)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            RETURNING id, name, provider_type, mode, base_url, api_key,
                      api_key_encrypted, api_key_nonce, source,
                      owner_id, owner_type, organization_id, enabled, metadata,
                      created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&p.name)
        .bind(&p.provider_type)
        .bind(&p.mode)
        .bind(&p.base_url)
        .bind(&p.api_key)
        .bind(&p.api_key_encrypted)
        .bind(&p.api_key_nonce)
        .bind(&p.source)
        .bind(&p.owner_id)
        .bind(&p.owner_type)
        .bind(&p.organization_id)
        .bind(&p.metadata)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn delete_provider(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM model_providers WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("provider: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // Endpoint operations
    // ========================================================

    pub async fn list_endpoints(&self, owner_id: &str) -> Result<Vec<Endpoint>, StorageError> {
        sqlx::query_as::<_, Endpoint>(
            r#"
            SELECT id, name, model, provider_id, owner_id, owner_type, organization_id,
                   rpm_limit, tpm_limit, rpd_limit, tpd_limit, tpm_limit_monthly,
                   rpm_limit_monthly, fallback_endpoint_id, enabled, metadata, pii_action,
                   created_at, updated_at
            FROM endpoints
            WHERE owner_id = $1 AND enabled = true
            ORDER BY name
            "#,
        )
        .bind(owner_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn get_endpoint(&self, id: &str) -> Result<Endpoint, StorageError> {
        sqlx::query_as::<_, Endpoint>(
            r#"
            SELECT id, name, model, provider_id, owner_id, owner_type, organization_id,
                   rpm_limit, tpm_limit, rpd_limit, tpd_limit, tpm_limit_monthly,
                   rpm_limit_monthly, fallback_endpoint_id, enabled, metadata, pii_action,
                   created_at, updated_at
            FROM endpoints
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("endpoint: {id}")))
    }

    pub async fn create_endpoint(&self, e: EndpointChangeset) -> Result<Endpoint, StorageError> {
        let id = gen_id(IdPrefix::Endpoint);
        sqlx::query_as::<_, Endpoint>(
            r#"
            INSERT INTO endpoints
                (id, name, model, provider_id, owner_id, owner_type, organization_id,
                 rpm_limit, tpm_limit, rpd_limit, tpd_limit, tpm_limit_monthly,
                 rpm_limit_monthly, fallback_endpoint_id, metadata, pii_action)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
            RETURNING id, name, model, provider_id, owner_id, owner_type, organization_id,
                      rpm_limit, tpm_limit, rpd_limit, tpd_limit, tpm_limit_monthly,
                      rpm_limit_monthly, fallback_endpoint_id, enabled, metadata, pii_action,
                      created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&e.name)
        .bind(&e.model)
        .bind(&e.provider_id)
        .bind(&e.owner_id)
        .bind(&e.owner_type)
        .bind(&e.organization_id)
        .bind(e.rpm_limit)
        .bind(e.tpm_limit)
        .bind(e.rpd_limit)
        .bind(e.tpd_limit)
        .bind(e.tpm_limit_monthly)
        .bind(e.rpm_limit_monthly)
        .bind(&e.fallback_endpoint_id)
        .bind(&e.metadata)
        .bind(&e.pii_action)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn update_endpoint(
        &self,
        id: &str,
        rpm_limit: Option<i32>,
        tpm_limit: Option<i32>,
        enabled: Option<bool>,
    ) -> Result<Endpoint, StorageError> {
        sqlx::query_as::<_, Endpoint>(
            r#"
            UPDATE endpoints
            SET rpm_limit = COALESCE($2, rpm_limit),
                tpm_limit = COALESCE($3, tpm_limit),
                enabled = COALESCE($4, enabled),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, name, model, provider_id, owner_id, owner_type, organization_id,
                      rpm_limit, tpm_limit, rpd_limit, tpd_limit, tpm_limit_monthly,
                      rpm_limit_monthly, fallback_endpoint_id, enabled, metadata, pii_action,
                      created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(rpm_limit)
        .bind(tpm_limit)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("endpoint: {id}")))
    }

    /// Update endpoint PII action setting.
    pub async fn update_endpoint_pii_action(
        &self,
        id: &str,
        pii_action: Option<String>,
    ) -> Result<Endpoint, StorageError> {
        sqlx::query_as::<_, Endpoint>(
            r#"
            UPDATE endpoints
            SET pii_action = $2,
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, name, model, provider_id, owner_id, owner_type, organization_id,
                      rpm_limit, tpm_limit, rpd_limit, tpd_limit, tpm_limit_monthly,
                      rpm_limit_monthly, fallback_endpoint_id, enabled, metadata, pii_action,
                      created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(pii_action)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("endpoint: {id}")))
    }

    pub async fn delete_endpoint(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM endpoints WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("endpoint: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // API Key operations
    // ========================================================

    pub async fn list_api_keys(&self, owner_id: &str) -> Result<Vec<ApiKey>, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            SELECT id, key_hash, key_prefix, name, owner_id, owner_type, organization_id,
                   allowed_endpoint_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                   enabled, expires_at, last_used_at, metadata, created_at, updated_at
            FROM api_keys
            WHERE owner_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(owner_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn get_api_key_by_hash(&self, hash: &str) -> Result<ApiKey, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            SELECT id, key_hash, key_prefix, name, owner_id, owner_type, organization_id,
                   allowed_endpoint_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                   enabled, expires_at, last_used_at, metadata, created_at, updated_at
            FROM api_keys
            WHERE key_hash = $1 AND enabled = true
              AND (expires_at IS NULL OR expires_at > NOW())
            "#,
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound("api_key".to_string()))
    }

    pub async fn create_api_key(
        &self,
        k: ApiKeyChangeset,
    ) -> Result<ApiKeyWithSecret, StorageError> {
        let id = gen_id(IdPrefix::ApiKey);
        let secret = gen_api_key();
        let hash = hash_key(&secret);
        let prefix = key_prefix(&secret);

        let key = sqlx::query_as::<_, ApiKey>(
            r#"
            INSERT INTO api_keys
                (id, key_hash, key_prefix, name, owner_id, owner_type, organization_id,
                 allowed_endpoint_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                 expires_at, metadata)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id, key_hash, key_prefix, name, owner_id, owner_type, organization_id,
                      allowed_endpoint_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                      enabled, expires_at, last_used_at, metadata, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&hash)
        .bind(&prefix)
        .bind(&k.name)
        .bind(&k.owner_id)
        .bind(&k.owner_type)
        .bind(&k.organization_id)
        .bind(&k.allowed_endpoint_ids)
        .bind(k.rpm_limit)
        .bind(k.tpm_limit)
        .bind(k.rpd_limit)
        .bind(k.tpd_limit)
        .bind(k.expires_at)
        .bind(&k.metadata)
        .fetch_one(&self.pool)
        .await?;

        Ok(ApiKeyWithSecret { key, secret })
    }

    pub async fn revoke_api_key(&self, id: &str) -> Result<(), StorageError> {
        let result =
            sqlx::query("UPDATE api_keys SET enabled = false, updated_at = NOW() WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("api_key: {id}")));
        }
        Ok(())
    }

    pub async fn update_api_key_last_used(&self, id: &str) -> Result<(), StorageError> {
        sqlx::query("UPDATE api_keys SET last_used_at = NOW() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ========================================================
    // Usage operations
    // ========================================================

    pub async fn record_usage(&self, u: UsageRecordChangeset) -> Result<i64, StorageError> {
        let input = u.input_tokens.unwrap_or(0);
        let output = u.output_tokens.unwrap_or(0);
        let total = input + output;
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO usage_records
                (api_key_id, endpoint_id, provider_id, owner_id, model,
                 input_tokens, output_tokens, total_tokens, latency_ms, status, error_code,
                 provider_cost, service_fee, total_cost, is_byok)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            RETURNING id
            "#,
        )
        .bind(&u.api_key_id)
        .bind(&u.endpoint_id)
        .bind(&u.provider_id)
        .bind(&u.owner_id)
        .bind(&u.model)
        .bind(u.input_tokens)
        .bind(u.output_tokens)
        .bind(total)
        .bind(u.latency_ms)
        .bind(&u.status)
        .bind(&u.error_code)
        .bind(u.provider_cost)
        .bind(u.service_fee)
        .bind(u.total_cost)
        .bind(u.is_byok)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    // ========================================================
    // BYOK Monthly Usage
    // ========================================================

    /// Get or create BYOK monthly usage record.
    pub async fn get_byok_monthly_usage(
        &self,
        owner_id: &str,
        month: chrono::NaiveDate,
    ) -> Result<ByokMonthlyUsage, StorageError> {
        // Upsert: get existing or create new
        sqlx::query_as::<_, ByokMonthlyUsage>(
            r#"
            INSERT INTO byok_monthly_usage (owner_id, month)
            VALUES ($1, $2)
            ON CONFLICT (owner_id, month) DO UPDATE SET updated_at = NOW()
            RETURNING owner_id, month, request_count, free_limit, created_at, updated_at
            "#,
        )
        .bind(owner_id)
        .bind(month)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Increment BYOK monthly request count.
    pub async fn increment_byok_usage(
        &self,
        owner_id: &str,
        month: chrono::NaiveDate,
    ) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO byok_monthly_usage (owner_id, month, request_count)
            VALUES ($1, $2, 1)
            ON CONFLICT (owner_id, month)
            DO UPDATE SET request_count = byok_monthly_usage.request_count + 1,
                          updated_at = NOW()
            RETURNING request_count
            "#,
        )
        .bind(owner_id)
        .bind(month)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.0)
    }

    /// Atomic increment and check if within free tier limit.
    /// Returns (current_count, is_within_free_tier) in a single atomic operation.
    /// This prevents race conditions where concurrent requests both think they're within limit.
    pub async fn increment_byok_usage_atomic(
        &self,
        owner_id: &str,
        month: chrono::NaiveDate,
        free_limit: i64,
    ) -> Result<(i64, bool), StorageError> {
        // This query atomically increments and checks in one operation
        // The comparison happens AFTER the increment, so if we were at limit-1,
        // this request becomes limit and is the last free one.
        let row: (i64, bool) = sqlx::query_as(
            r#"
            WITH incremented AS (
                INSERT INTO byok_monthly_usage (owner_id, month, request_count, free_limit)
                VALUES ($1, $2, 1, $3)
                ON CONFLICT (owner_id, month)
                DO UPDATE SET request_count = byok_monthly_usage.request_count + 1,
                              updated_at = NOW()
                RETURNING request_count
            )
            SELECT request_count, request_count <= $3 as within_limit
            FROM incremented
            "#,
        )
        .bind(owner_id)
        .bind(month)
        .bind(free_limit)
        .fetch_one(&self.pool)
        .await?;
        Ok(row)
    }

    // ========================================================
    // Provider update
    // ========================================================

    pub async fn update_provider(
        &self,
        id: &str,
        name: Option<&str>,
        api_key: Option<&str>,
        enabled: Option<bool>,
    ) -> Result<Provider, StorageError> {
        sqlx::query_as::<_, Provider>(
            r#"
            UPDATE model_providers
            SET name = COALESCE($2, name),
                api_key = COALESCE($3, api_key),
                enabled = COALESCE($4, enabled),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, name, provider_type, mode, base_url, api_key,
                      api_key_encrypted, api_key_nonce, source,
                      owner_id, owner_type, organization_id, enabled, metadata,
                      created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(api_key)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider: {id}")))
    }

    /// Update provider with encrypted API key.
    pub async fn update_provider_encrypted(
        &self,
        id: &str,
        name: Option<&str>,
        api_key_encrypted: Option<&[u8]>,
        api_key_nonce: Option<&[u8]>,
        enabled: Option<bool>,
    ) -> Result<Provider, StorageError> {
        sqlx::query_as::<_, Provider>(
            r#"
            UPDATE model_providers
            SET name = COALESCE($2, name),
                api_key = NULL,
                api_key_encrypted = COALESCE($3, api_key_encrypted),
                api_key_nonce = COALESCE($4, api_key_nonce),
                enabled = COALESCE($5, enabled),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, name, provider_type, mode, base_url, api_key,
                      api_key_encrypted, api_key_nonce, source,
                      owner_id, owner_type, organization_id, enabled, metadata,
                      created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(api_key_encrypted)
        .bind(api_key_nonce)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider: {id}")))
    }

    // ========================================================
    // API Key update
    // ========================================================

    pub async fn update_api_key(
        &self,
        id: &str,
        name: Option<&str>,
        allowed_endpoint_ids: Option<Vec<String>>,
        rpm_limit: Option<i32>,
        tpm_limit: Option<i32>,
        enabled: Option<bool>,
    ) -> Result<ApiKey, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            UPDATE api_keys
            SET name = COALESCE($2, name),
                allowed_endpoint_ids = COALESCE($3, allowed_endpoint_ids),
                rpm_limit = COALESCE($4, rpm_limit),
                tpm_limit = COALESCE($5, tpm_limit),
                enabled = COALESCE($6, enabled),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, key_hash, key_prefix, name, owner_id, owner_type, organization_id,
                      allowed_endpoint_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                      enabled, expires_at, last_used_at, metadata, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(allowed_endpoint_ids)
        .bind(rpm_limit)
        .bind(tpm_limit)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("api_key: {id}")))
    }

    pub async fn delete_api_key(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM api_keys WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("api_key: {id}")));
        }
        Ok(())
    }
}
