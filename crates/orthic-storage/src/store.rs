//! PostgreSQL-backed storage for providers, endpoints, routes, and API keys.

use crate::id::{gen_api_key, gen_id, hash_key, key_prefix, IdPrefix};

/// Escape special characters in LIKE pattern input.
/// Prevents user input containing `%` or `_` from being interpreted as wildcards.
fn escape_like_pattern(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
use crate::models::{
    AlertHistoryEntry, AlertRule, AlertRuleChangeset, ApiKey, ApiKeyChangeset, ApiKeyWithSecret,
    ByokMonthlyUsage, CustomDashboard, CustomDashboardChangeset, DashboardProject,
    DashboardProjectChangeset, DashboardVersion, Provider, ProviderChangeset, ProviderKey,
    ProviderKeyChangeset, ProviderModel, ProviderModelChangeset, Route, RouteChangeset,
    RouteConfig, RouteConfigChangeset, RouteWithDefaultConfig, SyntheticScenario,
    SyntheticTrafficConfig, SyntheticTrafficConfigChangeset, UsageRecordChangeset,
    WorkspaceInvitation, WorkspaceMemberWithUser,
    PlaygroundSession, PlaygroundSessionChangeset, PlaygroundSessionSummary,
    PromptTemplate, PromptTemplateChangeset, PromptTemplateSummary,
};
use crate::{DbPool, StorageError};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;

/// Column list for Provider SELECT/RETURNING queries.
/// Shared across all provider queries to keep the column set in sync.
const PROVIDER_COLUMNS: &str = "id, workspace_id, organization_id, name, provider_type, mode, \
    base_url, api_key_encrypted, api_key_nonce, \
    custom_headers_encrypted, custom_headers_nonce, source, \
    enabled, metadata, key_selection_mode, creator_id, created_at, updated_at";

/// Helper struct for dashboard project with count query.
#[derive(sqlx::FromRow)]
struct DashboardProjectWithCount {
    id: String,
    workspace_id: String,
    organization_id: String,
    name: String,
    description: Option<String>,
    creator_id: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    dashboard_count: i64,
}

/// Storage operations for providers, routes, and API keys.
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
        workspace_id: Option<&str>,
    ) -> Result<Vec<Provider>, StorageError> {
        let rows = match workspace_id {
            Some(ws_id) => {
                sqlx::query_as::<_, Provider>(&format!(
                    "SELECT {PROVIDER_COLUMNS} FROM model_providers \
                         WHERE (workspace_id = $1 OR source = 'platform') AND enabled = true \
                         ORDER BY name"
                ))
                .bind(ws_id)
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query_as::<_, Provider>(&format!(
                    "SELECT {PROVIDER_COLUMNS} FROM model_providers \
                         WHERE enabled = true ORDER BY name LIMIT 500"
                ))
                .fetch_all(&self.pool)
                .await?
            }
        };
        Ok(rows)
    }

    /// List providers with filtering, pagination, and count.
    ///
    /// Supports filtering by source, provider_type, and enabled status.
    /// Pagination is 1-based.
    #[allow(clippy::too_many_arguments)]
    pub async fn list_providers_filtered(
        &self,
        workspace_id: &str,
        source: Option<&str>,
        provider_type: Option<&str>,
        enabled: Option<bool>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<Provider>, i64), StorageError> {
        // Build dynamic query with optional filters
        let per_page = per_page.min(500);
        let offset = (page.saturating_sub(1)) * per_page;
        let limit = per_page;

        // Count query
        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM model_providers
            WHERE (workspace_id = $1 OR source = 'platform')
              AND ($2::text IS NULL OR source = $2)
              AND ($3::text IS NULL OR provider_type = $3)
              AND ($4::bool IS NULL OR enabled = $4)
            "#,
        )
        .bind(workspace_id)
        .bind(source)
        .bind(provider_type)
        .bind(enabled)
        .fetch_one(&self.pool)
        .await?;

        // Data query with pagination
        let rows = sqlx::query_as::<_, Provider>(&format!(
            "SELECT {PROVIDER_COLUMNS} FROM model_providers \
                 WHERE (workspace_id = $1 OR source = 'platform') \
                 AND ($2::text IS NULL OR source = $2) \
                 AND ($3::text IS NULL OR provider_type = $3) \
                 AND ($4::bool IS NULL OR enabled = $4) \
                 ORDER BY name LIMIT $5 OFFSET $6"
        ))
        .bind(workspace_id)
        .bind(source)
        .bind(provider_type)
        .bind(enabled)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((rows, count))
    }

    pub async fn get_provider(&self, id: &str) -> Result<Provider, StorageError> {
        sqlx::query_as::<_, Provider>(&format!(
            "SELECT {PROVIDER_COLUMNS} FROM model_providers WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider: {id}")))
    }

    /// Get multiple providers by their IDs in a single query.
    ///
    /// PERF (PERF-H002 fix): Batch fetch providers to avoid N+1 queries.
    /// Returns all found providers; missing IDs are silently ignored.
    pub async fn get_providers_by_ids(
        &self,
        ids: &[String],
    ) -> Result<Vec<Provider>, StorageError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        if ids.len() > 500 {
            return Err(StorageError::Invalid("batch size exceeds 500".into()));
        }

        sqlx::query_as::<_, Provider>(&format!(
            "SELECT {PROVIDER_COLUMNS} FROM model_providers WHERE id = ANY($1)"
        ))
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(StorageError::from)
    }

    /// Check if a provider with the given name exists in the workspace.
    pub async fn provider_exists_by_name(
        &self,
        workspace_id: &str,
        name: &str,
    ) -> Result<bool, StorageError> {
        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM model_providers
            WHERE workspace_id = $1 AND LOWER(name) = LOWER($2)
            "#,
        )
        .bind(workspace_id)
        .bind(name)
        .fetch_one(&self.pool)
        .await?;

        Ok(count > 0)
    }

    pub async fn create_provider(&self, p: ProviderChangeset) -> Result<Provider, StorageError> {
        let id = gen_id(IdPrefix::Provider);
        sqlx::query_as::<_, Provider>(&format!(
            "INSERT INTO model_providers \
                 (id, workspace_id, organization_id, name, provider_type, mode, \
                  base_url, api_key_encrypted, api_key_nonce, \
                  custom_headers_encrypted, custom_headers_nonce, source, \
                  metadata, creator_id) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) \
                 RETURNING {PROVIDER_COLUMNS}"
        ))
        .bind(&id)
        .bind(&p.workspace_id)
        .bind(&p.organization_id)
        .bind(&p.name)
        .bind(&p.provider_type)
        .bind(&p.mode)
        .bind(&p.base_url)
        .bind(&p.api_key_encrypted)
        .bind(&p.api_key_nonce)
        .bind(&p.custom_headers_encrypted)
        .bind(&p.custom_headers_nonce)
        .bind(&p.source)
        .bind(&p.metadata)
        .bind(&p.creator_id)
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
    // Provider Model operations
    // ========================================================

    /// List all models for a provider.
    pub async fn list_provider_models(
        &self,
        provider_id: &str,
        enabled_only: bool,
    ) -> Result<Vec<ProviderModel>, StorageError> {
        if enabled_only {
            sqlx::query_as::<_, ProviderModel>(
                r#"
                SELECT id, provider_id, model_id, display_name, owned_by, enabled,
                       capabilities, context_length, metadata, discovered_at, updated_at
                FROM provider_models
                WHERE provider_id = $1 AND enabled = true
                ORDER BY model_id
                LIMIT 1000
                "#,
            )
            .bind(provider_id)
            .fetch_all(&self.pool)
            .await
            .map_err(Into::into)
        } else {
            sqlx::query_as::<_, ProviderModel>(
                r#"
                SELECT id, provider_id, model_id, display_name, owned_by, enabled,
                       capabilities, context_length, metadata, discovered_at, updated_at
                FROM provider_models
                WHERE provider_id = $1
                ORDER BY model_id
                LIMIT 1000
                "#,
            )
            .bind(provider_id)
            .fetch_all(&self.pool)
            .await
            .map_err(Into::into)
        }
    }

    /// Get a provider model by ID.
    pub async fn get_provider_model(&self, id: &str) -> Result<ProviderModel, StorageError> {
        sqlx::query_as::<_, ProviderModel>(
            r#"
            SELECT id, provider_id, model_id, display_name, owned_by, enabled,
                   capabilities, context_length, metadata, discovered_at, updated_at
            FROM provider_models
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider_model: {id}")))
    }

    /// Upsert a provider model (insert or update on conflict).
    pub async fn upsert_provider_model(
        &self,
        changeset: ProviderModelChangeset,
    ) -> Result<ProviderModel, StorageError> {
        let id = gen_id(IdPrefix::ProviderModel);
        let provider_id = changeset
            .provider_id
            .as_ref()
            .ok_or_else(|| StorageError::Invalid("provider_id is required".to_string()))?;
        let model_id = changeset
            .model_id
            .as_ref()
            .ok_or_else(|| StorageError::Invalid("model_id is required".to_string()))?;

        sqlx::query_as::<_, ProviderModel>(
            r#"
            INSERT INTO provider_models
                (id, provider_id, model_id, display_name, owned_by, enabled,
                 capabilities, context_length, metadata)
            VALUES ($1, $2, $3, $4, $5, COALESCE($6, true), $7, $8, $9)
            ON CONFLICT (provider_id, model_id) DO UPDATE SET
                display_name = COALESCE(EXCLUDED.display_name, provider_models.display_name),
                owned_by = COALESCE(EXCLUDED.owned_by, provider_models.owned_by),
                capabilities = COALESCE(EXCLUDED.capabilities, provider_models.capabilities),
                context_length = COALESCE(EXCLUDED.context_length, provider_models.context_length),
                metadata = COALESCE(EXCLUDED.metadata, provider_models.metadata),
                updated_at = NOW()
            RETURNING id, provider_id, model_id, display_name, owned_by, enabled,
                      capabilities, context_length, metadata, discovered_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(provider_id)
        .bind(model_id)
        .bind(changeset.display_name.flatten())
        .bind(changeset.owned_by.flatten())
        .bind(changeset.enabled)
        .bind(changeset.capabilities.flatten())
        .bind(changeset.context_length.flatten())
        .bind(changeset.metadata.flatten())
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a provider model's enabled status.
    pub async fn update_provider_model_enabled(
        &self,
        id: &str,
        enabled: bool,
    ) -> Result<ProviderModel, StorageError> {
        sqlx::query_as::<_, ProviderModel>(
            r#"
            UPDATE provider_models
            SET enabled = $2, updated_at = NOW()
            WHERE id = $1
            RETURNING id, provider_id, model_id, display_name, owned_by, enabled,
                      capabilities, context_length, metadata, discovered_at, updated_at
            "#,
        )
        .bind(id)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider_model: {id}")))
    }

    /// Batch update enabled status for multiple models by their IDs.
    pub async fn batch_update_provider_models_enabled(
        &self,
        provider_id: &str,
        model_ids: &[String],
        enabled: bool,
    ) -> Result<u64, StorageError> {
        if model_ids.len() > 500 {
            return Err(StorageError::Invalid("batch size exceeds 500".into()));
        }
        let result = sqlx::query(
            r#"
            UPDATE provider_models
            SET enabled = $3, updated_at = NOW()
            WHERE provider_id = $1 AND id = ANY($2)
            "#,
        )
        .bind(provider_id)
        .bind(model_ids)
        .bind(enabled)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected())
    }

    // ========================================================
    // API Key operations
    // ========================================================

    pub async fn list_api_keys(&self, workspace_id: &str) -> Result<Vec<ApiKey>, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            SELECT id, workspace_id, organization_id, key_hash, key_prefix, name,
                   allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                   enabled, expires_at, last_used_at, metadata, creator_id,
                   created_at, updated_at
            FROM api_keys
            WHERE workspace_id = $1
            ORDER BY created_at DESC
            LIMIT 500
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    pub async fn get_api_key_by_hash(&self, hash: &str) -> Result<ApiKey, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            SELECT id, workspace_id, organization_id, key_hash, key_prefix, name,
                   allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                   enabled, expires_at, last_used_at, metadata, creator_id,
                   created_at, updated_at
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
                (id, workspace_id, organization_id, key_hash, key_prefix, name,
                 allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                 expires_at, metadata, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id, workspace_id, organization_id, key_hash, key_prefix, name,
                      allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                      enabled, expires_at, last_used_at, metadata, creator_id,
                      created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&k.workspace_id)
        .bind(&k.organization_id)
        .bind(&hash)
        .bind(&prefix)
        .bind(&k.name)
        .bind(&k.allowed_route_ids)
        .bind(k.rpm_limit)
        .bind(k.tpm_limit)
        .bind(k.rpd_limit)
        .bind(k.tpd_limit)
        .bind(k.expires_at)
        .bind(&k.metadata)
        .bind(&k.creator_id)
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

    /// Atomically create a new API key and revoke the old one in a single transaction.
    /// If either operation fails, both are rolled back.
    pub async fn rotate_api_key(
        &self,
        old_key_id: &str,
        k: ApiKeyChangeset,
    ) -> Result<ApiKeyWithSecret, StorageError> {
        let id = gen_id(IdPrefix::ApiKey);
        let secret = gen_api_key();
        let hash = hash_key(&secret);
        let prefix = key_prefix(&secret);

        let mut tx = self.pool.begin().await?;

        // 1. Create new key
        let key = sqlx::query_as::<_, ApiKey>(
            r#"
            INSERT INTO api_keys
                (id, workspace_id, organization_id, key_hash, key_prefix, name,
                 allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                 expires_at, metadata, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id, workspace_id, organization_id, key_hash, key_prefix, name,
                      allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                      enabled, expires_at, last_used_at, metadata, creator_id,
                      created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&k.workspace_id)
        .bind(&k.organization_id)
        .bind(&hash)
        .bind(&prefix)
        .bind(&k.name)
        .bind(&k.allowed_route_ids)
        .bind(k.rpm_limit)
        .bind(k.tpm_limit)
        .bind(k.rpd_limit)
        .bind(k.tpd_limit)
        .bind(k.expires_at)
        .bind(&k.metadata)
        .bind(&k.creator_id)
        .fetch_one(&mut *tx)
        .await?;

        // 2. Revoke old key
        let result =
            sqlx::query("UPDATE api_keys SET enabled = false, updated_at = NOW() WHERE id = $1")
                .bind(old_key_id)
                .execute(&mut *tx)
                .await?;

        if result.rows_affected() == 0 {
            tx.rollback().await?;
            return Err(StorageError::NotFound(format!("api_key: {old_key_id}")));
        }

        tx.commit().await?;
        Ok(ApiKeyWithSecret { key, secret })
    }

    pub async fn update_api_key_last_used(&self, id: &str) -> Result<(), StorageError> {
        sqlx::query("UPDATE api_keys SET last_used_at = NOW() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Get a single API key by ID within a workspace.
    pub async fn get_api_key_by_id(
        &self,
        workspace_id: &str,
        key_id: &str,
    ) -> Result<ApiKey, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            SELECT id, workspace_id, organization_id, key_hash, key_prefix, name,
                   allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                   enabled, expires_at, last_used_at, metadata, creator_id,
                   created_at, updated_at
            FROM api_keys
            WHERE id = $1 AND workspace_id = $2
            "#,
        )
        .bind(key_id)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("api_key: {key_id}")))
    }

    /// Get API key hash by ID (for cache invalidation).
    pub async fn get_api_key_hash(&self, id: &str) -> Result<String, StorageError> {
        let row: (String,) = sqlx::query_as("SELECT key_hash FROM api_keys WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("api_key: {id}")))?;
        Ok(row.0)
    }

    /// List API keys with filtering, pagination, and count.
    ///
    /// Supports filtering by enabled status and name substring.
    /// Pagination is 1-based.
    pub async fn list_api_keys_filtered(
        &self,
        workspace_id: &str,
        enabled: Option<bool>,
        name_contains: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<ApiKey>, i64), StorageError> {
        let per_page = per_page.min(500);
        let offset = (page.saturating_sub(1)) * per_page;
        let escaped_name = name_contains.map(escape_like_pattern);

        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM api_keys
            WHERE workspace_id = $1
              AND ($2::bool IS NULL OR enabled = $2)
              AND ($3::text IS NULL OR LOWER(name) LIKE '%' || LOWER($3) || '%' ESCAPE '\')
            "#,
        )
        .bind(workspace_id)
        .bind(enabled)
        .bind(escaped_name.as_deref())
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query_as::<_, ApiKey>(
            r#"
            SELECT id, workspace_id, organization_id, key_hash, key_prefix, name,
                   allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                   enabled, expires_at, last_used_at, metadata, creator_id,
                   created_at, updated_at
            FROM api_keys
            WHERE workspace_id = $1
              AND ($2::bool IS NULL OR enabled = $2)
              AND ($3::text IS NULL OR LOWER(name) LIKE '%' || LOWER($3) || '%' ESCAPE '\')
            ORDER BY created_at DESC
            LIMIT $4 OFFSET $5
            "#,
        )
        .bind(workspace_id)
        .bind(enabled)
        .bind(escaped_name.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((rows, count))
    }

    // ========================================================
    // Provider Key operations (Multi-Key Support)
    // ========================================================

    /// List all keys for a provider.
    pub async fn list_provider_keys(
        &self,
        provider_id: &str,
    ) -> Result<Vec<ProviderKey>, StorageError> {
        sqlx::query_as::<_, ProviderKey>(
            r#"
            SELECT id, provider_id, workspace_id, organization_id, name, description,
                   encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                   rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                   max_cost_usd, current_cost_usd, cost_reset_at,
                   health_status, last_used_at, last_error, error_count, consecutive_failures,
                   creator_id, created_at, updated_at, rotated_at
            FROM provider_keys
            WHERE provider_id = $1
            ORDER BY priority, weight DESC
            LIMIT 500
            "#,
        )
        .bind(provider_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List enabled keys for a provider (for key selection).
    pub async fn list_enabled_provider_keys(
        &self,
        provider_id: &str,
    ) -> Result<Vec<ProviderKey>, StorageError> {
        sqlx::query_as::<_, ProviderKey>(
            r#"
            SELECT id, provider_id, workspace_id, organization_id, name, description,
                   encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                   rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                   max_cost_usd, current_cost_usd, cost_reset_at,
                   health_status, last_used_at, last_error, error_count, consecutive_failures,
                   creator_id, created_at, updated_at, rotated_at
            FROM provider_keys
            WHERE provider_id = $1 AND enabled = true AND health_status != 'unhealthy'
            ORDER BY priority, weight DESC
            "#,
        )
        .bind(provider_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get a provider key by ID.
    pub async fn get_provider_key(&self, id: &str) -> Result<ProviderKey, StorageError> {
        sqlx::query_as::<_, ProviderKey>(
            r#"
            SELECT id, provider_id, workspace_id, organization_id, name, description,
                   encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                   rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                   max_cost_usd, current_cost_usd, cost_reset_at,
                   health_status, last_used_at, last_error, error_count, consecutive_failures,
                   creator_id, created_at, updated_at, rotated_at
            FROM provider_keys
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider_key: {id}")))
    }

    /// Create a new provider key.
    pub async fn create_provider_key(
        &self,
        k: ProviderKeyChangeset,
    ) -> Result<ProviderKey, StorageError> {
        let id = gen_id(IdPrefix::ProviderKey);
        sqlx::query_as::<_, ProviderKey>(
            r#"
            INSERT INTO provider_keys
                (id, provider_id, workspace_id, organization_id, name, description,
                 encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                 rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                 max_cost_usd, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)
            RETURNING id, provider_id, workspace_id, organization_id, name, description,
                      encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                      rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                      max_cost_usd, current_cost_usd, cost_reset_at,
                      health_status, last_used_at, last_error, error_count, consecutive_failures,
                      creator_id, created_at, updated_at, rotated_at
            "#,
        )
        .bind(&id)
        .bind(&k.provider_id)
        .bind(&k.workspace_id)
        .bind(&k.organization_id)
        .bind(&k.name)
        .bind(k.description.flatten())
        .bind(&k.encrypted_key)
        .bind(&k.key_nonce)
        .bind(k.key_prefix.flatten())
        .bind(k.enabled.unwrap_or(true))
        .bind(k.weight.unwrap_or(100))
        .bind(k.priority.unwrap_or(0))
        .bind(k.rate_limit_rpm.flatten())
        .bind(k.rate_limit_tpm.flatten())
        .bind(k.rate_limit_rpd.flatten())
        .bind(k.rate_limit_tpd.flatten())
        .bind(k.max_cost_usd.flatten())
        .bind(&k.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a provider key.
    pub async fn update_provider_key(
        &self,
        id: &str,
        k: ProviderKeyChangeset,
    ) -> Result<ProviderKey, StorageError> {
        sqlx::query_as::<_, ProviderKey>(
            r#"
            UPDATE provider_keys
            SET name = COALESCE($2, name),
                description = COALESCE($3, description),
                enabled = COALESCE($4, enabled),
                weight = COALESCE($5, weight),
                priority = COALESCE($6, priority),
                rate_limit_rpm = COALESCE($7, rate_limit_rpm),
                rate_limit_tpm = COALESCE($8, rate_limit_tpm),
                max_cost_usd = COALESCE($9, max_cost_usd),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, provider_id, workspace_id, organization_id, name, description,
                      encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                      rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                      max_cost_usd, current_cost_usd, cost_reset_at,
                      health_status, last_used_at, last_error, error_count, consecutive_failures,
                      creator_id, created_at, updated_at, rotated_at
            "#,
        )
        .bind(id)
        .bind(&k.name)
        .bind(k.description.flatten())
        .bind(k.enabled)
        .bind(k.weight)
        .bind(k.priority)
        .bind(k.rate_limit_rpm.flatten())
        .bind(k.rate_limit_tpm.flatten())
        .bind(k.max_cost_usd.flatten())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider_key: {id}")))
    }

    /// Rotate a provider key (update encrypted key).
    pub async fn rotate_provider_key(
        &self,
        id: &str,
        encrypted_key: &str,
        key_nonce: &str,
        key_prefix: Option<&str>,
    ) -> Result<ProviderKey, StorageError> {
        sqlx::query_as::<_, ProviderKey>(
            r#"
            UPDATE provider_keys
            SET encrypted_key = $2,
                key_nonce = $3,
                key_prefix = COALESCE($4, key_prefix),
                rotated_at = NOW(),
                error_count = 0,
                consecutive_failures = 0,
                health_status = 'healthy',
                last_error = NULL,
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, provider_id, workspace_id, organization_id, name, description,
                      encrypted_key, key_nonce, key_prefix, enabled, weight, priority,
                      rate_limit_rpm, rate_limit_tpm, rate_limit_rpd, rate_limit_tpd,
                      max_cost_usd, current_cost_usd, cost_reset_at,
                      health_status, last_used_at, last_error, error_count, consecutive_failures,
                      creator_id, created_at, updated_at, rotated_at
            "#,
        )
        .bind(id)
        .bind(encrypted_key)
        .bind(key_nonce)
        .bind(key_prefix)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider_key: {id}")))
    }

    /// Update provider key health status after a request.
    pub async fn update_provider_key_health(
        &self,
        id: &str,
        success: bool,
        error_message: Option<&str>,
    ) -> Result<(), StorageError> {
        if success {
            // Success: reset error count, update last_used_at
            sqlx::query(
                r#"
                UPDATE provider_keys
                SET last_used_at = NOW(),
                    error_count = 0,
                    consecutive_failures = 0,
                    health_status = 'healthy',
                    last_error = NULL,
                    updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(id)
            .execute(&self.pool)
            .await?;
        } else {
            // Failure: increment error count, update health status
            sqlx::query(
                r#"
                UPDATE provider_keys
                SET last_used_at = NOW(),
                    error_count = error_count + 1,
                    consecutive_failures = consecutive_failures + 1,
                    health_status = CASE
                        WHEN consecutive_failures + 1 >= 5 THEN 'unhealthy'
                        WHEN consecutive_failures + 1 >= 2 THEN 'degraded'
                        ELSE 'healthy'
                    END,
                    last_error = $2,
                    updated_at = NOW()
                WHERE id = $1
                "#,
            )
            .bind(id)
            .bind(error_message)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    /// Update provider key cost.
    pub async fn update_provider_key_cost(
        &self,
        id: &str,
        cost_delta: Decimal,
    ) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            UPDATE provider_keys
            SET current_cost_usd = current_cost_usd + $2,
                last_used_at = NOW(),
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(cost_delta)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Delete a provider key.
    pub async fn delete_provider_key(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM provider_keys WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("provider_key: {id}")));
        }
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
                (api_key_id, route_id, provider_id, workspace_id, model,
                 input_tokens, output_tokens, total_tokens, latency_ms, status, error_code,
                 provider_cost, service_fee, total_cost, is_byok, is_synthetic)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
            RETURNING id
            "#,
        )
        .bind(&u.api_key_id)
        .bind(&u.route_id)
        .bind(&u.provider_id)
        .bind(&u.workspace_id)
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
        .bind(u.is_synthetic)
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
        workspace_id: &str,
        month: chrono::NaiveDate,
    ) -> Result<ByokMonthlyUsage, StorageError> {
        // Upsert: get existing or create new
        sqlx::query_as::<_, ByokMonthlyUsage>(
            r#"
            INSERT INTO byok_monthly_usage (workspace_id, month)
            VALUES ($1, $2)
            ON CONFLICT (workspace_id, month) DO UPDATE SET updated_at = NOW()
            RETURNING workspace_id, month, request_count, free_limit, created_at, updated_at
            "#,
        )
        .bind(workspace_id)
        .bind(month)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Increment BYOK monthly request count.
    pub async fn increment_byok_usage(
        &self,
        workspace_id: &str,
        month: chrono::NaiveDate,
    ) -> Result<i64, StorageError> {
        let row: (i64,) = sqlx::query_as(
            r#"
            INSERT INTO byok_monthly_usage (workspace_id, month, request_count)
            VALUES ($1, $2, 1)
            ON CONFLICT (workspace_id, month)
            DO UPDATE SET request_count = byok_monthly_usage.request_count + 1,
                          updated_at = NOW()
            RETURNING request_count
            "#,
        )
        .bind(workspace_id)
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
        workspace_id: &str,
        month: chrono::NaiveDate,
        free_limit: i64,
    ) -> Result<(i64, bool), StorageError> {
        // This query atomically increments and checks in one operation
        // The comparison happens AFTER the increment, so if we were at limit-1,
        // this request becomes limit and is the last free one.
        let row: (i64, bool) = sqlx::query_as(
            r#"
            WITH incremented AS (
                INSERT INTO byok_monthly_usage (workspace_id, month, request_count, free_limit)
                VALUES ($1, $2, 1, $3)
                ON CONFLICT (workspace_id, month)
                DO UPDATE SET request_count = byok_monthly_usage.request_count + 1,
                              updated_at = NOW()
                RETURNING request_count
            )
            SELECT request_count, request_count <= $3 as within_limit
            FROM incremented
            "#,
        )
        .bind(workspace_id)
        .bind(month)
        .bind(free_limit)
        .fetch_one(&self.pool)
        .await?;
        Ok(row)
    }

    // ========================================================
    // Provider update
    // ========================================================

    /// Update provider with encrypted API key and custom headers.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_provider(
        &self,
        id: &str,
        name: Option<&str>,
        api_key_encrypted: Option<&str>,
        api_key_nonce: Option<&str>,
        custom_headers_encrypted: Option<&str>,
        custom_headers_nonce: Option<&str>,
        enabled: Option<bool>,
    ) -> Result<Provider, StorageError> {
        sqlx::query_as::<_, Provider>(&format!(
            "UPDATE model_providers \
                 SET name = COALESCE($2, name), \
                     api_key_encrypted = COALESCE($3, api_key_encrypted), \
                     api_key_nonce = COALESCE($4, api_key_nonce), \
                     custom_headers_encrypted = COALESCE($5, custom_headers_encrypted), \
                     custom_headers_nonce = COALESCE($6, custom_headers_nonce), \
                     enabled = COALESCE($7, enabled), \
                     updated_at = NOW() \
                 WHERE id = $1 \
                 RETURNING {PROVIDER_COLUMNS}"
        ))
        .bind(id)
        .bind(name)
        .bind(api_key_encrypted)
        .bind(api_key_nonce)
        .bind(custom_headers_encrypted)
        .bind(custom_headers_nonce)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider: {id}")))
    }

    /// Update provider with changeset (supports key_selection_mode).
    pub async fn update_provider_with_changeset(
        &self,
        id: &str,
        changeset: ProviderChangeset,
    ) -> Result<Provider, StorageError> {
        sqlx::query_as::<_, Provider>(&format!(
            "UPDATE model_providers \
                 SET name = COALESCE($2, name), \
                     enabled = COALESCE($3, enabled), \
                     key_selection_mode = COALESCE($4, key_selection_mode), \
                     updated_at = NOW() \
                 WHERE id = $1 \
                 RETURNING {PROVIDER_COLUMNS}"
        ))
        .bind(id)
        .bind(&changeset.name)
        .bind(changeset.enabled)
        .bind(&changeset.key_selection_mode)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("provider: {id}")))
    }

    // ========================================================
    // API Key update
    // ========================================================

    // TODO: Refactor to accept ApiKeyChangeset for consistency with other update methods
    // (e.g., update_provider_with_changeset). Currently uses positional Option args which
    // don't scale as new fields are added (rpd_limit, tpd_limit are already missing).
    pub async fn update_api_key(
        &self,
        id: &str,
        name: Option<&str>,
        allowed_route_ids: Option<Vec<String>>,
        rpm_limit: Option<i32>,
        tpm_limit: Option<i32>,
        enabled: Option<bool>,
    ) -> Result<ApiKey, StorageError> {
        sqlx::query_as::<_, ApiKey>(
            r#"
            UPDATE api_keys
            SET name = COALESCE($2, name),
                allowed_route_ids = COALESCE($3, allowed_route_ids),
                rpm_limit = COALESCE($4, rpm_limit),
                tpm_limit = COALESCE($5, tpm_limit),
                enabled = COALESCE($6, enabled),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, workspace_id, organization_id, key_hash, key_prefix, name,
                      allowed_route_ids, rpm_limit, tpm_limit, rpd_limit, tpd_limit,
                      enabled, expires_at, last_used_at, metadata, creator_id,
                      created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(name)
        .bind(allowed_route_ids)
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

    // ========================================================
    // Route operations
    // ========================================================

    /// List all routes for a workspace.
    pub async fn list_routes(&self, workspace_id: &str) -> Result<Vec<Route>, StorageError> {
        sqlx::query_as::<_, Route>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   enabled, metadata, creator_id, created_at, updated_at
            FROM routes
            WHERE workspace_id = $1 AND enabled = true
            ORDER BY name
            LIMIT 500
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List routes with their default configs (using the view).
    pub async fn list_routes_with_config(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<RouteWithDefaultConfig>, StorageError> {
        sqlx::query_as::<_, RouteWithDefaultConfig>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   enabled, metadata, created_at, updated_at,
                   config_id, strategy, config_yaml, primary_provider_id, primary_model
            FROM routes_with_default_config
            WHERE workspace_id = $1
            ORDER BY name
            LIMIT 500
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List routes with default configs, with filtering, pagination, and count.
    ///
    /// Supports filtering by enabled status and name substring.
    /// Pagination is 1-based.
    pub async fn list_routes_with_config_filtered(
        &self,
        workspace_id: &str,
        enabled: Option<bool>,
        name_contains: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<RouteWithDefaultConfig>, i64), StorageError> {
        let per_page = per_page.min(500);
        let offset = (page.saturating_sub(1)) * per_page;
        let escaped_name = name_contains.map(escape_like_pattern);

        let count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM routes_with_default_config
            WHERE workspace_id = $1
              AND ($2::bool IS NULL OR enabled = $2)
              AND ($3::text IS NULL OR LOWER(name) LIKE '%' || LOWER($3) || '%' ESCAPE '\')
            "#,
        )
        .bind(workspace_id)
        .bind(enabled)
        .bind(escaped_name.as_deref())
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query_as::<_, RouteWithDefaultConfig>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   enabled, metadata, created_at, updated_at,
                   config_id, strategy, config_yaml, primary_provider_id, primary_model
            FROM routes_with_default_config
            WHERE workspace_id = $1
              AND ($2::bool IS NULL OR enabled = $2)
              AND ($3::text IS NULL OR LOWER(name) LIKE '%' || LOWER($3) || '%' ESCAPE '\')
            ORDER BY name
            LIMIT $4 OFFSET $5
            "#,
        )
        .bind(workspace_id)
        .bind(enabled)
        .bind(escaped_name.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((rows, count))
    }

    /// Get a route by ID.
    pub async fn get_route(&self, id: &str) -> Result<Route, StorageError> {
        sqlx::query_as::<_, Route>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   enabled, metadata, creator_id, created_at, updated_at
            FROM routes
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route: {id}")))
    }

    /// Get a route by workspace and name.
    pub async fn get_route_by_name(
        &self,
        workspace_id: &str,
        name: &str,
    ) -> Result<Route, StorageError> {
        sqlx::query_as::<_, Route>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   enabled, metadata, creator_id, created_at, updated_at
            FROM routes
            WHERE workspace_id = $1 AND name = $2
            "#,
        )
        .bind(workspace_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route: {name}")))
    }

    /// Create a new route.
    pub async fn create_route(&self, r: RouteChangeset) -> Result<Route, StorageError> {
        let id = gen_id(IdPrefix::Route);
        sqlx::query_as::<_, Route>(
            r#"
            INSERT INTO routes
                (id, workspace_id, organization_id, name, description, metadata, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, workspace_id, organization_id, name, description,
                      enabled, metadata, creator_id, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&r.workspace_id)
        .bind(&r.organization_id)
        .bind(&r.name)
        .bind(&r.description)
        .bind(r.metadata.flatten())
        .bind(&r.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a route.
    pub async fn update_route(&self, id: &str, r: RouteChangeset) -> Result<Route, StorageError> {
        sqlx::query_as::<_, Route>(
            r#"
            UPDATE routes
            SET name = COALESCE($2, name),
                description = COALESCE($3, description),
                enabled = COALESCE($4, enabled),
                metadata = COALESCE($5, metadata),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, workspace_id, organization_id, name, description,
                      enabled, metadata, creator_id, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(&r.name)
        .bind(r.description.flatten())
        .bind(r.enabled)
        .bind(r.metadata.flatten())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route: {id}")))
    }

    /// Delete a route (and its configs via CASCADE).
    pub async fn delete_route(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM routes WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("route: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // RouteConfig operations
    // ========================================================

    /// List all configs for a route.
    pub async fn list_route_configs(
        &self,
        route_id: &str,
    ) -> Result<Vec<RouteConfig>, StorageError> {
        sqlx::query_as::<_, RouteConfig>(
            r#"
            SELECT id, route_id, tag, strategy, config_yaml,
                   primary_provider_id, primary_model, is_active, metadata,
                   creator_id, created_at, updated_at
            FROM route_configs
            WHERE route_id = $1
            ORDER BY tag
            LIMIT 100
            "#,
        )
        .bind(route_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List all configs that use a specific provider.
    pub async fn list_route_configs_by_provider(
        &self,
        provider_id: &str,
    ) -> Result<Vec<RouteConfig>, StorageError> {
        sqlx::query_as::<_, RouteConfig>(
            r#"
            SELECT id, route_id, tag, strategy, config_yaml,
                   primary_provider_id, primary_model, is_active, metadata,
                   creator_id, created_at, updated_at
            FROM route_configs
            WHERE primary_provider_id = $1
            "#,
        )
        .bind(provider_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get a route config by ID.
    pub async fn get_route_config(&self, id: &str) -> Result<RouteConfig, StorageError> {
        sqlx::query_as::<_, RouteConfig>(
            r#"
            SELECT id, route_id, tag, strategy, config_yaml,
                   primary_provider_id, primary_model, is_active, metadata,
                   creator_id, created_at, updated_at
            FROM route_configs
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route_config: {id}")))
    }

    /// Get a route config by route ID and tag.
    pub async fn get_route_config_by_tag(
        &self,
        route_id: &str,
        tag: &str,
    ) -> Result<RouteConfig, StorageError> {
        sqlx::query_as::<_, RouteConfig>(
            r#"
            SELECT id, route_id, tag, strategy, config_yaml,
                   primary_provider_id, primary_model, is_active, metadata,
                   creator_id, created_at, updated_at
            FROM route_configs
            WHERE route_id = $1 AND tag = $2 AND is_active = true
            "#,
        )
        .bind(route_id)
        .bind(tag)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route_config: {route_id}:{tag}")))
    }

    /// Get the latest route config by route ID (most recently created).
    /// Used as fallback when no "latest" tag exists.
    pub async fn get_latest_route_config(
        &self,
        route_id: &str,
    ) -> Result<RouteConfig, StorageError> {
        sqlx::query_as::<_, RouteConfig>(
            r#"
            SELECT id, route_id, tag, strategy, config_yaml,
                   primary_provider_id, primary_model, is_active, metadata,
                   creator_id, created_at, updated_at
            FROM route_configs
            WHERE route_id = $1 AND is_active = true
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .bind(route_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route_config: {route_id} (no configs)")))
    }

    /// Resolve a route by name and optional tag.
    /// This is the main entry point for runtime routing.
    /// Returns (Route, RouteConfig) for the resolved route.
    ///
    /// Resolution logic:
    /// - If tag is specified (e.g., "v1.0.1"), use that exact tag
    /// - If tag is "latest" or not specified:
    ///   1. First try to find a config with tag="latest"
    ///   2. If not found, fall back to the most recently created config
    pub async fn resolve_route(
        &self,
        workspace_id: &str,
        name: &str,
        tag: Option<&str>,
    ) -> Result<(Route, RouteConfig), StorageError> {
        let route = self.get_route_by_name(workspace_id, name).await?;

        if !route.enabled {
            return Err(StorageError::NotFound(format!("route disabled: {name}")));
        }

        let config = match tag {
            // Explicit tag specified - use exact match only
            Some(t) if t != "latest" => self.get_route_config_by_tag(&route.id, t).await?,
            // "latest" or no tag - try "latest" first, then fall back to most recent
            _ => {
                match self.get_route_config_by_tag(&route.id, "latest").await {
                    Ok(c) => c,
                    Err(StorageError::NotFound(_)) => {
                        // No "latest" tag, fall back to most recently created config
                        self.get_latest_route_config(&route.id).await?
                    }
                    Err(e) => return Err(e),
                }
            }
        };

        Ok((route, config))
    }

    /// Create a new route config.
    pub async fn create_route_config(
        &self,
        c: RouteConfigChangeset,
    ) -> Result<RouteConfig, StorageError> {
        let id = gen_id(IdPrefix::RouteConfig);
        sqlx::query_as::<_, RouteConfig>(
            r#"
            INSERT INTO route_configs
                (id, route_id, tag, strategy, config_yaml,
                 primary_provider_id, primary_model, metadata, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, route_id, tag, strategy, config_yaml,
                      primary_provider_id, primary_model, is_active, metadata,
                      creator_id, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&c.route_id)
        .bind(&c.tag)
        .bind(&c.strategy)
        .bind(&c.config_yaml)
        .bind(c.primary_provider_id.flatten())
        .bind(c.primary_model.flatten())
        .bind(c.metadata.flatten())
        .bind(&c.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a route config.
    pub async fn update_route_config(
        &self,
        id: &str,
        c: RouteConfigChangeset,
    ) -> Result<RouteConfig, StorageError> {
        sqlx::query_as::<_, RouteConfig>(
            r#"
            UPDATE route_configs
            SET tag = COALESCE($2, tag),
                strategy = COALESCE($3, strategy),
                config_yaml = COALESCE($4, config_yaml),
                primary_provider_id = COALESCE($5, primary_provider_id),
                primary_model = COALESCE($6, primary_model),
                is_active = COALESCE($7, is_active),
                metadata = COALESCE($8, metadata),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, route_id, tag, strategy, config_yaml,
                      primary_provider_id, primary_model, is_active, metadata,
                      creator_id, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(&c.tag)
        .bind(&c.strategy)
        .bind(&c.config_yaml)
        .bind(c.primary_provider_id.flatten())
        .bind(c.primary_model.flatten())
        .bind(c.is_active)
        .bind(c.metadata.flatten())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("route_config: {id}")))
    }

    /// Delete a route config.
    pub async fn delete_route_config(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM route_configs WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("route_config: {id}")));
        }
        Ok(())
    }

    /// Copy a route config with a new tag (for versioning).
    pub async fn copy_route_config(
        &self,
        source_id: &str,
        new_tag: &str,
        creator_id: &str,
    ) -> Result<RouteConfig, StorageError> {
        let source = self.get_route_config(source_id).await?;

        let changeset = RouteConfigChangeset::new()
            .route_id(&source.route_id)
            .tag(new_tag)
            .strategy(&source.strategy)
            .config_yaml(&source.config_yaml)
            .primary_provider_id(source.primary_provider_id)
            .primary_model(source.primary_model)
            .creator_id(creator_id);

        self.create_route_config(changeset).await
    }

    // ========================================================
    // Synthetic Traffic operations
    // ========================================================

    /// List all synthetic scenarios (system + custom).
    pub async fn list_synthetic_scenarios(
        &self,
        is_system: Option<bool>,
    ) -> Result<Vec<SyntheticScenario>, StorageError> {
        let rows = match is_system {
            Some(sys) => {
                sqlx::query_as::<_, SyntheticScenario>(
                    r#"
                    SELECT id, name, description, scenario_type, config, is_system, created_at
                    FROM synthetic_scenarios
                    WHERE is_system = $1
                    ORDER BY name
                    LIMIT 100
                    "#,
                )
                .bind(sys)
                .fetch_all(&self.pool)
                .await?
            }
            None => {
                sqlx::query_as::<_, SyntheticScenario>(
                    r#"
                    SELECT id, name, description, scenario_type, config, is_system, created_at
                    FROM synthetic_scenarios
                    ORDER BY is_system DESC, name
                    LIMIT 100
                    "#,
                )
                .fetch_all(&self.pool)
                .await?
            }
        };
        Ok(rows)
    }

    /// Get a synthetic scenario by ID.
    pub async fn get_synthetic_scenario(
        &self,
        id: &str,
    ) -> Result<Option<SyntheticScenario>, StorageError> {
        sqlx::query_as::<_, SyntheticScenario>(
            r#"
            SELECT id, name, description, scenario_type, config, is_system, created_at
            FROM synthetic_scenarios
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get synthetic traffic config for a workspace.
    pub async fn get_synthetic_config(
        &self,
        workspace_id: &str,
    ) -> Result<Option<SyntheticTrafficConfig>, StorageError> {
        sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            SELECT id, workspace_id, enabled, requests_per_minute, scenarios,
                   route_id, api_key_id, is_running, started_at, stopped_at,
                   requests_sent, stats, created_at, updated_at
            FROM synthetic_traffic_config
            WHERE workspace_id = $1
            "#,
        )
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List all enabled synthetic traffic configs (for background runner).
    pub async fn list_enabled_synthetic_configs(
        &self,
    ) -> Result<Vec<SyntheticTrafficConfig>, StorageError> {
        sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            SELECT id, workspace_id, enabled, requests_per_minute, scenarios,
                   route_id, api_key_id, is_running, started_at, stopped_at,
                   requests_sent, stats, created_at, updated_at
            FROM synthetic_traffic_config
            WHERE enabled = true
            LIMIT 100
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Create or update synthetic traffic config (upsert).
    pub async fn upsert_synthetic_config(
        &self,
        workspace_id: &str,
        changeset: SyntheticTrafficConfigChangeset,
    ) -> Result<SyntheticTrafficConfig, StorageError> {
        let id = gen_id(IdPrefix::SyntheticConfig);
        sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            INSERT INTO synthetic_traffic_config
                (id, workspace_id, enabled, requests_per_minute, scenarios,
                 route_id, api_key_id, is_running, started_at, requests_sent, stats)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            ON CONFLICT (workspace_id) DO UPDATE SET
                enabled = COALESCE($3, synthetic_traffic_config.enabled),
                requests_per_minute = COALESCE($4, synthetic_traffic_config.requests_per_minute),
                scenarios = COALESCE($5, synthetic_traffic_config.scenarios),
                route_id = COALESCE($6, synthetic_traffic_config.route_id),
                api_key_id = COALESCE($7, synthetic_traffic_config.api_key_id),
                is_running = COALESCE($8, synthetic_traffic_config.is_running),
                started_at = COALESCE($9, synthetic_traffic_config.started_at),
                requests_sent = COALESCE($10, synthetic_traffic_config.requests_sent),
                stats = COALESCE($11, synthetic_traffic_config.stats),
                updated_at = NOW()
            RETURNING id, workspace_id, enabled, requests_per_minute, scenarios,
                      route_id, api_key_id, is_running, started_at, stopped_at,
                      requests_sent, stats, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .bind(changeset.enabled)
        .bind(changeset.requests_per_minute)
        .bind(&changeset.scenarios)
        .bind(changeset.route_id.flatten())
        .bind(changeset.api_key_id.flatten())
        .bind(changeset.is_running)
        .bind(changeset.started_at.flatten())
        .bind(changeset.requests_sent)
        .bind(&changeset.stats)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update synthetic traffic config.
    pub async fn update_synthetic_config(
        &self,
        workspace_id: &str,
        changeset: SyntheticTrafficConfigChangeset,
    ) -> Result<SyntheticTrafficConfig, StorageError> {
        sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            UPDATE synthetic_traffic_config
            SET enabled = COALESCE($2, enabled),
                requests_per_minute = COALESCE($3, requests_per_minute),
                scenarios = COALESCE($4, scenarios),
                route_id = COALESCE($5, route_id),
                api_key_id = COALESCE($6, api_key_id),
                is_running = COALESCE($7, is_running),
                started_at = COALESCE($8, started_at),
                stopped_at = COALESCE($9, stopped_at),
                requests_sent = COALESCE($10, requests_sent),
                stats = COALESCE($11, stats),
                updated_at = NOW()
            WHERE workspace_id = $1
            RETURNING id, workspace_id, enabled, requests_per_minute, scenarios,
                      route_id, api_key_id, is_running, started_at, stopped_at,
                      requests_sent, stats, created_at, updated_at
            "#,
        )
        .bind(workspace_id)
        .bind(changeset.enabled)
        .bind(changeset.requests_per_minute)
        .bind(&changeset.scenarios)
        .bind(changeset.route_id.flatten())
        .bind(changeset.api_key_id.flatten())
        .bind(changeset.is_running)
        .bind(changeset.started_at.flatten())
        .bind(changeset.stopped_at.flatten())
        .bind(changeset.requests_sent)
        .bind(&changeset.stats)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("synthetic_config: {workspace_id}")))
    }

    /// Start synthetic traffic for a workspace.
    pub async fn start_synthetic_traffic(
        &self,
        workspace_id: &str,
    ) -> Result<SyntheticTrafficConfig, StorageError> {
        sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            UPDATE synthetic_traffic_config
            SET enabled = true,
                is_running = true,
                started_at = NOW(),
                stopped_at = NULL,
                updated_at = NOW()
            WHERE workspace_id = $1
            RETURNING id, workspace_id, enabled, requests_per_minute, scenarios,
                      route_id, api_key_id, is_running, started_at, stopped_at,
                      requests_sent, stats, created_at, updated_at
            "#,
        )
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("synthetic_config: {workspace_id}")))
    }

    /// Stop synthetic traffic for a workspace.
    pub async fn stop_synthetic_traffic(
        &self,
        workspace_id: &str,
    ) -> Result<SyntheticTrafficConfig, StorageError> {
        sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            UPDATE synthetic_traffic_config
            SET is_running = false,
                stopped_at = NOW(),
                updated_at = NOW()
            WHERE workspace_id = $1
            RETURNING id, workspace_id, enabled, requests_per_minute, scenarios,
                      route_id, api_key_id, is_running, started_at, stopped_at,
                      requests_sent, stats, created_at, updated_at
            "#,
        )
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("synthetic_config: {workspace_id}")))
    }

    /// Increment requests_sent counter for synthetic traffic.
    pub async fn increment_synthetic_requests(
        &self,
        workspace_id: &str,
        count: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            UPDATE synthetic_traffic_config
            SET requests_sent = requests_sent + $2,
                updated_at = NOW()
            WHERE workspace_id = $1
            "#,
        )
        .bind(workspace_id)
        .bind(count)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Update synthetic traffic stats.
    pub async fn update_synthetic_stats(
        &self,
        workspace_id: &str,
        stats: serde_json::Value,
    ) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            UPDATE synthetic_traffic_config
            SET stats = $2,
                updated_at = NOW()
            WHERE workspace_id = $1
            "#,
        )
        .bind(workspace_id)
        .bind(&stats)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// List all synthetic traffic configurations that are currently running.
    pub async fn list_running_synthetic_configs(
        &self,
    ) -> Result<Vec<SyntheticTrafficConfig>, StorageError> {
        let configs = sqlx::query_as::<_, SyntheticTrafficConfig>(
            r#"
            SELECT id, workspace_id, enabled, requests_per_minute, scenarios,
                   route_id, api_key_id, is_running, started_at, stopped_at,
                   requests_sent, stats, created_at, updated_at
            FROM synthetic_traffic_config
            WHERE is_running = true AND enabled = true
            LIMIT 100
            "#,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(configs)
    }

    // ========================================================
    // Dashboard Project operations
    // ========================================================

    /// List all dashboard projects for a workspace.
    pub async fn list_dashboard_projects(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<DashboardProject>, StorageError> {
        sqlx::query_as::<_, DashboardProject>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   creator_id, created_at, updated_at
            FROM dashboard_projects
            WHERE workspace_id = $1
            ORDER BY name
            LIMIT 500
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List dashboard projects with dashboard counts using a single query.
    pub async fn list_dashboard_projects_with_counts(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<(DashboardProject, i64)>, StorageError> {
        let rows: Vec<DashboardProjectWithCount> = sqlx::query_as(
            r#"
            SELECT p.id, p.workspace_id, p.organization_id, p.name, p.description,
                   p.creator_id, p.created_at, p.updated_at,
                   COUNT(d.id) as dashboard_count
            FROM dashboard_projects p
            LEFT JOIN custom_dashboards d ON d.project_id = p.id
            WHERE p.workspace_id = $1
            GROUP BY p.id, p.workspace_id, p.organization_id, p.name, p.description,
                     p.creator_id, p.created_at, p.updated_at
            ORDER BY p.name
            LIMIT 500
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let project = DashboardProject {
                    id: r.id,
                    workspace_id: r.workspace_id,
                    organization_id: r.organization_id,
                    name: r.name,
                    description: r.description,
                    creator_id: r.creator_id,
                    created_at: r.created_at,
                    updated_at: r.updated_at,
                };
                (project, r.dashboard_count)
            })
            .collect())
    }

    /// Get a dashboard project by ID, scoped to workspace.
    pub async fn get_dashboard_project(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> Result<DashboardProject, StorageError> {
        sqlx::query_as::<_, DashboardProject>(
            r#"
            SELECT id, workspace_id, organization_id, name, description,
                   creator_id, created_at, updated_at
            FROM dashboard_projects
            WHERE id = $1 AND workspace_id = $2
            "#,
        )
        .bind(id)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("dashboard_project: {id}")))
    }

    /// Create a new dashboard project.
    pub async fn create_dashboard_project(
        &self,
        p: DashboardProjectChangeset,
    ) -> Result<DashboardProject, StorageError> {
        let id = gen_id(IdPrefix::DashboardProject);
        sqlx::query_as::<_, DashboardProject>(
            r#"
            INSERT INTO dashboard_projects
                (id, workspace_id, organization_id, name, description, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, workspace_id, organization_id, name, description,
                      creator_id, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&p.workspace_id)
        .bind(&p.organization_id)
        .bind(&p.name)
        .bind(p.description.flatten())
        .bind(&p.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a dashboard project, scoped to workspace.
    pub async fn update_dashboard_project(
        &self,
        workspace_id: &str,
        id: &str,
        p: DashboardProjectChangeset,
    ) -> Result<DashboardProject, StorageError> {
        sqlx::query_as::<_, DashboardProject>(
            r#"
            UPDATE dashboard_projects
            SET name = COALESCE($2, name),
                description = COALESCE($3, description),
                updated_at = NOW()
            WHERE id = $1 AND workspace_id = $4
            RETURNING id, workspace_id, organization_id, name, description,
                      creator_id, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(&p.name)
        .bind(p.description.flatten())
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("dashboard_project: {id}")))
    }

    /// Delete a dashboard project (and its dashboards via CASCADE), scoped to workspace.
    pub async fn delete_dashboard_project(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> Result<(), StorageError> {
        let result =
            sqlx::query("DELETE FROM dashboard_projects WHERE id = $1 AND workspace_id = $2")
                .bind(id)
                .bind(workspace_id)
                .execute(&self.pool)
                .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("dashboard_project: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // Custom Dashboard operations
    // ========================================================

    /// List all dashboards for a workspace.
    pub async fn list_dashboards(
        &self,
        workspace_id: &str,
        project_id: Option<&str>,
    ) -> Result<Vec<CustomDashboard>, StorageError> {
        match project_id {
            Some(pid) => sqlx::query_as::<_, CustomDashboard>(
                r#"
                    SELECT id, workspace_id, organization_id, project_id, title, description,
                           tags, content, version, creator_id, updated_by, created_at, updated_at
                    FROM custom_dashboards
                    WHERE workspace_id = $1 AND project_id = $2
                    ORDER BY title
                    LIMIT 500
                    "#,
            )
            .bind(workspace_id)
            .bind(pid)
            .fetch_all(&self.pool)
            .await
            .map_err(Into::into),
            None => sqlx::query_as::<_, CustomDashboard>(
                r#"
                    SELECT id, workspace_id, organization_id, project_id, title, description,
                           tags, content, version, creator_id, updated_by, created_at, updated_at
                    FROM custom_dashboards
                    WHERE workspace_id = $1
                    ORDER BY title
                    LIMIT 500
                    "#,
            )
            .bind(workspace_id)
            .fetch_all(&self.pool)
            .await
            .map_err(Into::into),
        }
    }

    /// Get a dashboard by ID.
    pub async fn get_dashboard(&self, id: &str) -> Result<CustomDashboard, StorageError> {
        sqlx::query_as::<_, CustomDashboard>(
            r#"
            SELECT id, workspace_id, organization_id, project_id, title, description,
                   tags, content, version, creator_id, updated_by, created_at, updated_at
            FROM custom_dashboards
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("dashboard: {id}")))
    }

    /// Create a new dashboard.
    pub async fn create_dashboard(
        &self,
        d: CustomDashboardChangeset,
    ) -> Result<CustomDashboard, StorageError> {
        let id = gen_id(IdPrefix::Dashboard);
        sqlx::query_as::<_, CustomDashboard>(
            r#"
            INSERT INTO custom_dashboards
                (id, workspace_id, organization_id, project_id, title, description,
                 tags, content, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, workspace_id, organization_id, project_id, title, description,
                      tags, content, version, creator_id, updated_by, created_at, updated_at
            "#,
        )
        .bind(&id)
        .bind(&d.workspace_id)
        .bind(&d.organization_id)
        .bind(d.project_id.flatten())
        .bind(&d.title)
        .bind(d.description.flatten())
        .bind(d.tags.flatten())
        .bind(&d.content)
        .bind(&d.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Update a dashboard.
    pub async fn update_dashboard(
        &self,
        id: &str,
        d: CustomDashboardChangeset,
    ) -> Result<CustomDashboard, StorageError> {
        sqlx::query_as::<_, CustomDashboard>(
            r#"
            UPDATE custom_dashboards
            SET project_id = COALESCE($2, project_id),
                title = COALESCE($3, title),
                description = COALESCE($4, description),
                tags = COALESCE($5, tags),
                content = COALESCE($6, content),
                version = version + 1,
                updated_by = $7,
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, workspace_id, organization_id, project_id, title, description,
                      tags, content, version, creator_id, updated_by, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(d.project_id.flatten())
        .bind(&d.title)
        .bind(d.description.flatten())
        .bind(d.tags.flatten())
        .bind(&d.content)
        .bind(d.updated_by.flatten())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("dashboard: {id}")))
    }

    /// Update dashboard with optimistic locking.
    pub async fn update_dashboard_with_version(
        &self,
        id: &str,
        expected_version: i32,
        d: CustomDashboardChangeset,
    ) -> Result<CustomDashboard, StorageError> {
        let result = sqlx::query_as::<_, CustomDashboard>(
            r#"
            UPDATE custom_dashboards
            SET project_id = COALESCE($3, project_id),
                title = COALESCE($4, title),
                description = COALESCE($5, description),
                tags = COALESCE($6, tags),
                content = COALESCE($7, content),
                version = version + 1,
                updated_by = $8,
                updated_at = NOW()
            WHERE id = $1 AND version = $2
            RETURNING id, workspace_id, organization_id, project_id, title, description,
                      tags, content, version, creator_id, updated_by, created_at, updated_at
            "#,
        )
        .bind(id)
        .bind(expected_version)
        .bind(d.project_id.flatten())
        .bind(&d.title)
        .bind(d.description.flatten())
        .bind(d.tags.flatten())
        .bind(&d.content)
        .bind(d.updated_by.flatten())
        .fetch_optional(&self.pool)
        .await?;

        match result {
            Some(dashboard) => Ok(dashboard),
            None => {
                // Check if dashboard exists to provide better error message
                let exists = sqlx::query_scalar::<_, i64>(
                    "SELECT COUNT(*) FROM custom_dashboards WHERE id = $1",
                )
                .bind(id)
                .fetch_one(&self.pool)
                .await?;

                if exists == 0 {
                    Err(StorageError::NotFound(format!("dashboard: {id}")))
                } else {
                    Err(StorageError::Conflict(format!(
                        "dashboard: {id} version mismatch"
                    )))
                }
            }
        }
    }

    /// Delete a dashboard.
    pub async fn delete_dashboard(&self, id: &str) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM custom_dashboards WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("dashboard: {id}")));
        }
        Ok(())
    }

    /// Duplicate a dashboard.
    pub async fn duplicate_dashboard(
        &self,
        source_id: &str,
        new_title: &str,
        creator_id: &str,
    ) -> Result<CustomDashboard, StorageError> {
        let source = self.get_dashboard(source_id).await?;

        let changeset = CustomDashboardChangeset::new()
            .workspace_id(&source.workspace_id)
            .organization_id(&source.organization_id)
            .project_id(source.project_id)
            .title(new_title)
            .description(source.description)
            .tags(source.tags)
            .content(source.content)
            .creator_id(creator_id);

        self.create_dashboard(changeset).await
    }

    // ============================================================
    // Dashboard Version History Methods
    // ============================================================

    /// Create a new dashboard version snapshot.
    pub async fn create_dashboard_version(
        &self,
        dashboard_id: &str,
        version: i32,
        content: serde_json::Value,
        message: Option<String>,
        created_by: &str,
    ) -> Result<DashboardVersion, StorageError> {
        let id = gen_id(IdPrefix::DashboardVersion);

        let v = sqlx::query_as::<_, DashboardVersion>(
            r#"
            INSERT INTO dashboard_versions (id, dashboard_id, version, content, message, created_by)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(dashboard_id)
        .bind(version)
        .bind(&content)
        .bind(&message)
        .bind(created_by)
        .fetch_one(&self.pool)
        .await?;

        Ok(v)
    }

    /// List dashboard versions (most recent first).
    pub async fn list_dashboard_versions(
        &self,
        dashboard_id: &str,
        limit: i32,
    ) -> Result<Vec<DashboardVersion>, StorageError> {
        let versions = sqlx::query_as::<_, DashboardVersion>(
            r#"
            SELECT * FROM dashboard_versions
            WHERE dashboard_id = $1
            ORDER BY version DESC
            LIMIT $2
            "#,
        )
        .bind(dashboard_id)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(versions)
    }

    /// Get a specific dashboard version by version number.
    pub async fn get_dashboard_version(
        &self,
        dashboard_id: &str,
        version: i32,
    ) -> Result<DashboardVersion, StorageError> {
        let v = sqlx::query_as::<_, DashboardVersion>(
            r#"
            SELECT * FROM dashboard_versions
            WHERE dashboard_id = $1 AND version = $2
            "#,
        )
        .bind(dashboard_id)
        .bind(version)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            StorageError::NotFound(format!("Dashboard version {} not found", version))
        })?;

        Ok(v)
    }

    /// Delete old dashboard versions, keeping only the most recent N.
    pub async fn prune_dashboard_versions(
        &self,
        dashboard_id: &str,
        keep_count: i32,
    ) -> Result<i64, StorageError> {
        let result = sqlx::query(
            r#"
            DELETE FROM dashboard_versions
            WHERE dashboard_id = $1
              AND version NOT IN (
                SELECT version FROM dashboard_versions
                WHERE dashboard_id = $1
                ORDER BY version DESC
                LIMIT $2
              )
            "#,
        )
        .bind(dashboard_id)
        .bind(keep_count)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() as i64)
    }

    // ========================================================
    // Workspace Member operations
    // ========================================================

    /// Get a single workspace member with joined user info.
    pub async fn get_workspace_member(
        &self,
        workspace_id: &str,
        user_id: &str,
    ) -> Result<Option<WorkspaceMemberWithUser>, StorageError> {
        let member = sqlx::query_as::<_, WorkspaceMemberWithUser>(
            r#"
            SELECT wm.id, wm.workspace_id, wm.user_id, wm.role_id,
                   wm.created_at, wm.updated_at,
                   u.email, u.display_name, u.avatar_url, u.status, u.last_login_at
            FROM workspace_members wm
            JOIN users u ON wm.user_id = u.id
            WHERE wm.workspace_id = $1 AND wm.user_id = $2
            "#,
        )
        .bind(workspace_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(member)
    }

    /// List workspace members with joined user info, search, role/status filter, and pagination.
    pub async fn list_workspace_members(
        &self,
        workspace_id: &str,
        search: Option<&str>,
        role_filter: Option<&str>,
        status_filter: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<WorkspaceMemberWithUser>, i64), StorageError> {
        let offset = (page.saturating_sub(1)) * per_page;

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM workspace_members wm
            JOIN users u ON wm.user_id = u.id
            WHERE wm.workspace_id = $1
              AND ($2::TEXT IS NULL OR u.email ILIKE '%' || $2 || '%' OR u.display_name ILIKE '%' || $2 || '%')
              AND ($3::TEXT IS NULL OR wm.role_id = $3)
              AND ($4::TEXT IS NULL OR u.status = $4)
            "#,
        )
        .bind(workspace_id)
        .bind(search)
        .bind(role_filter)
        .bind(status_filter)
        .fetch_one(&self.pool)
        .await?;

        let members = sqlx::query_as::<_, WorkspaceMemberWithUser>(
            r#"
            SELECT wm.id, wm.workspace_id, wm.user_id, wm.role_id,
                   wm.created_at, wm.updated_at,
                   u.email, u.display_name, u.avatar_url, u.status, u.last_login_at
            FROM workspace_members wm
            JOIN users u ON wm.user_id = u.id
            WHERE wm.workspace_id = $1
              AND ($2::TEXT IS NULL OR u.email ILIKE '%' || $2 || '%' OR u.display_name ILIKE '%' || $2 || '%')
              AND ($3::TEXT IS NULL OR wm.role_id = $3)
              AND ($4::TEXT IS NULL OR u.status = $4)
            ORDER BY wm.created_at DESC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(workspace_id)
        .bind(search)
        .bind(role_filter)
        .bind(status_filter)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((members, total))
    }

    /// Create a workspace invitation.
    pub async fn create_workspace_invitation(
        &self,
        workspace_id: &str,
        inviter_id: &str,
        invitee_email: &str,
        role_id: &str,
        token: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<WorkspaceInvitation, StorageError> {
        let id = gen_id(IdPrefix::WorkspaceInvitation);
        let invitation = sqlx::query_as::<_, WorkspaceInvitation>(
            r#"
            INSERT INTO workspace_invitations (id, workspace_id, inviter_id, invitee_email, role_id, token, expires_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .bind(inviter_id)
        .bind(invitee_email)
        .bind(role_id)
        .bind(token)
        .bind(expires_at)
        .fetch_one(&self.pool)
        .await?;
        Ok(invitation)
    }

    /// Update a workspace member's role.
    pub async fn update_workspace_member_role(
        &self,
        workspace_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<(), StorageError> {
        let result = sqlx::query(
            r#"
            UPDATE workspace_members
            SET role_id = $1, updated_at = NOW()
            WHERE workspace_id = $2 AND user_id = $3
            "#,
        )
        .bind(role_id)
        .bind(workspace_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound("workspace member".to_string()));
        }
        Ok(())
    }

    /// Update a user's status.
    pub async fn update_workspace_member_status(
        &self,
        user_id: &str,
        status: &str,
    ) -> Result<(), StorageError> {
        let result = sqlx::query(
            r#"
            UPDATE users
            SET status = $1, updated_at = NOW()
            WHERE id = $2
            "#,
        )
        .bind(status)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound("user".to_string()));
        }
        Ok(())
    }

    // ========================================================
    // Alert Rule operations
    // ========================================================

    /// List alert rules for a workspace with pagination.
    pub async fn list_alert_rules(
        &self,
        workspace_id: &str,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<AlertRule>, i64), StorageError> {
        let offset = (page.saturating_sub(1)) * per_page;

        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM alert_rules WHERE workspace_id = $1")
                .bind(workspace_id)
                .fetch_one(&self.pool)
                .await?;

        let rules = sqlx::query_as::<_, AlertRule>(
            r#"
            SELECT * FROM alert_rules
            WHERE workspace_id = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(workspace_id)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((rules, total))
    }

    /// Get a single alert rule by workspace and ID.
    pub async fn get_alert_rule(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> Result<AlertRule, StorageError> {
        sqlx::query_as::<_, AlertRule>(
            "SELECT * FROM alert_rules WHERE workspace_id = $1 AND id = $2",
        )
        .bind(workspace_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("alert_rule: {id}")))
    }

    /// Create a new alert rule.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_alert_rule(
        &self,
        workspace_id: &str,
        organization_id: &str,
        name: &str,
        metric: &str,
        condition: &str,
        threshold: f64,
        period: Option<&str>,
        channels: Option<&[String]>,
        webhook_url: Option<&str>,
    ) -> Result<AlertRule, StorageError> {
        let rule = sqlx::query_as::<_, AlertRule>(
            r#"
            INSERT INTO alert_rules (workspace_id, organization_id, name, metric, condition, threshold, period, channels, webhook_url)
            VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, '5m'), COALESCE($8, '{}'), $9)
            RETURNING *
            "#,
        )
        .bind(workspace_id)
        .bind(organization_id)
        .bind(name)
        .bind(metric)
        .bind(condition)
        .bind(threshold)
        .bind(period)
        .bind(channels)
        .bind(webhook_url)
        .fetch_one(&self.pool)
        .await?;
        Ok(rule)
    }

    /// Update an existing alert rule using a changeset.
    pub async fn update_alert_rule(
        &self,
        workspace_id: &str,
        id: &str,
        changeset: AlertRuleChangeset,
    ) -> Result<AlertRule, StorageError> {
        // Fetch existing to merge with changeset
        let existing = self.get_alert_rule(workspace_id, id).await?;

        let name = changeset.name.unwrap_or(existing.name);
        let metric = changeset.metric.unwrap_or(existing.metric);
        let condition = changeset.condition.unwrap_or(existing.condition);
        let threshold = changeset.threshold.unwrap_or(existing.threshold);
        let period = changeset.period.unwrap_or(existing.period);
        let channels = changeset.channels.unwrap_or(existing.channels);
        let webhook_url = changeset.webhook_url.unwrap_or(existing.webhook_url);
        let enabled = changeset.enabled.unwrap_or(existing.enabled);

        let rule = sqlx::query_as::<_, AlertRule>(
            r#"
            UPDATE alert_rules
            SET name = $3, metric = $4, condition = $5, threshold = $6,
                period = $7, channels = $8, webhook_url = $9, enabled = $10,
                updated_at = NOW()
            WHERE workspace_id = $1 AND id = $2
            RETURNING *
            "#,
        )
        .bind(workspace_id)
        .bind(id)
        .bind(&name)
        .bind(&metric)
        .bind(&condition)
        .bind(threshold)
        .bind(&period)
        .bind(&channels)
        .bind(&webhook_url)
        .bind(enabled)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("alert_rule: {id}")))?;
        Ok(rule)
    }

    /// Delete an alert rule.
    pub async fn delete_alert_rule(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> Result<(), StorageError> {
        let result = sqlx::query("DELETE FROM alert_rules WHERE workspace_id = $1 AND id = $2")
            .bind(workspace_id)
            .bind(id)
            .execute(&self.pool)
            .await?;

        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("alert_rule: {id}")));
        }
        Ok(())
    }

    // ========================================================
    // Alert History operations
    // ========================================================

    /// List alert history for a workspace with optional status filter and pagination.
    pub async fn list_alert_history(
        &self,
        workspace_id: &str,
        status_filter: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<AlertHistoryEntry>, i64), StorageError> {
        let offset = (page.saturating_sub(1)) * per_page;

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM alert_history
            WHERE workspace_id = $1
              AND ($2::TEXT IS NULL OR status = $2)
            "#,
        )
        .bind(workspace_id)
        .bind(status_filter)
        .fetch_one(&self.pool)
        .await?;

        let entries = sqlx::query_as::<_, AlertHistoryEntry>(
            r#"
            SELECT * FROM alert_history
            WHERE workspace_id = $1
              AND ($2::TEXT IS NULL OR status = $2)
            ORDER BY triggered_at DESC
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(workspace_id)
        .bind(status_filter)
        .bind(per_page)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((entries, total))
    }

    // ========================================================
    // Playground Session operations
    // ========================================================

    /// Create a new playground session.
    pub async fn create_playground_session(
        &self,
        id: &str,
        cs: PlaygroundSessionChangeset,
    ) -> Result<PlaygroundSession, StorageError> {
        sqlx::query_as::<_, PlaygroundSession>(
            r#"
            INSERT INTO playground_sessions
                (id, workspace_id, organization_id, name, route_name, messages, settings)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(cs.workspace_id)
        .bind(cs.organization_id)
        .bind(cs.name)
        .bind(cs.route_name.flatten())
        .bind(cs.messages.unwrap_or(serde_json::json!([])))
        .bind(cs.settings.flatten())
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List playground sessions for a workspace (without messages for performance).
    pub async fn list_playground_sessions(
        &self,
        workspace_id: &str,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<PlaygroundSessionSummary>, i64), StorageError> {
        let offset = (page.saturating_sub(1)) * per_page;

        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM playground_sessions WHERE workspace_id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&self.pool)
        .await?;

        let items = sqlx::query_as::<_, PlaygroundSessionSummary>(
            r#"
            SELECT id, workspace_id, organization_id, name, route_name,
                   CAST(jsonb_array_length(messages) AS BIGINT) AS message_count,
                   settings, created_at, updated_at
            FROM playground_sessions
            WHERE workspace_id = $1
            ORDER BY updated_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(workspace_id)
        .bind(per_page.min(500))
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((items, total))
    }

    /// Get a single playground session with messages.
    pub async fn get_playground_session(
        &self,
        id: &str,
        workspace_id: &str,
    ) -> Result<PlaygroundSession, StorageError> {
        sqlx::query_as::<_, PlaygroundSession>(
            "SELECT * FROM playground_sessions WHERE id = $1 AND workspace_id = $2",
        )
        .bind(id)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("playground_session: {id}")))
    }

    /// Update a playground session.
    pub async fn update_playground_session(
        &self,
        id: &str,
        workspace_id: &str,
        cs: PlaygroundSessionChangeset,
    ) -> Result<PlaygroundSession, StorageError> {
        sqlx::query_as::<_, PlaygroundSession>(
            r#"
            UPDATE playground_sessions
            SET name = COALESCE($3, name),
                route_name = COALESCE($4, route_name),
                messages = COALESCE($5, messages),
                settings = COALESCE($6, settings),
                updated_at = NOW()
            WHERE id = $1 AND workspace_id = $2
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(workspace_id)
        .bind(cs.name)
        .bind(cs.route_name.flatten())
        .bind(cs.messages)
        .bind(cs.settings.flatten())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("playground_session: {id}")))
    }

    /// Delete a playground session.
    pub async fn delete_playground_session(
        &self,
        id: &str,
        workspace_id: &str,
    ) -> Result<bool, StorageError> {
        let result = sqlx::query(
            "DELETE FROM playground_sessions WHERE id = $1 AND workspace_id = $2",
        )
        .bind(id)
        .bind(workspace_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    // ============================================================
    // Prompt Templates
    // ============================================================

    /// Create a prompt template.
    pub async fn create_prompt_template(
        &self,
        id: &str,
        cs: PromptTemplateChangeset,
    ) -> Result<PromptTemplate, StorageError> {
        sqlx::query_as::<_, PromptTemplate>(
            r#"
            INSERT INTO prompt_templates
                (id, workspace_id, organization_id, name, description, template,
                 mode, variables_schema, tags, is_published, version, creator_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(cs.workspace_id)
        .bind(cs.organization_id)
        .bind(cs.name)
        .bind(cs.description.flatten())
        .bind(cs.template)
        .bind(cs.mode.unwrap_or_else(|| "prepend".to_string()))
        .bind(cs.variables_schema.flatten())
        .bind(cs.tags.unwrap_or_default())
        .bind(cs.is_published.unwrap_or(false))
        .bind(cs.version.unwrap_or(1))
        .bind(cs.creator_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// List prompt templates for a workspace with optional search and tag filter.
    pub async fn list_prompt_templates(
        &self,
        workspace_id: &str,
        search: Option<&str>,
        tag: Option<&str>,
        page: i64,
        per_page: i64,
    ) -> Result<(Vec<PromptTemplateSummary>, i64), StorageError> {
        let offset = (page.saturating_sub(1)) * per_page;

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM prompt_templates
            WHERE workspace_id = $1
              AND ($2::text IS NULL OR name ILIKE '%' || $2 || '%' OR description ILIKE '%' || $2 || '%')
              AND ($3::text IS NULL OR $3 = ANY(tags))
            "#,
        )
        .bind(workspace_id)
        .bind(search.map(|s| escape_like_pattern(s)))
        .bind(tag)
        .fetch_one(&self.pool)
        .await?;

        let items = sqlx::query_as::<_, PromptTemplateSummary>(
            r#"
            SELECT id, workspace_id, name, description, mode, tags,
                   is_published, version, creator_id, created_at, updated_at
            FROM prompt_templates
            WHERE workspace_id = $1
              AND ($2::text IS NULL OR name ILIKE '%' || $2 || '%' OR description ILIKE '%' || $2 || '%')
              AND ($3::text IS NULL OR $3 = ANY(tags))
            ORDER BY updated_at DESC
            LIMIT $4 OFFSET $5
            "#,
        )
        .bind(workspace_id)
        .bind(search.map(|s| escape_like_pattern(s)))
        .bind(tag)
        .bind(per_page.min(500))
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        Ok((items, total))
    }

    /// Get a single prompt template.
    pub async fn get_prompt_template(
        &self,
        id: &str,
        workspace_id: &str,
    ) -> Result<PromptTemplate, StorageError> {
        sqlx::query_as::<_, PromptTemplate>(
            "SELECT * FROM prompt_templates WHERE id = $1 AND workspace_id = $2",
        )
        .bind(id)
        .bind(workspace_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("prompt_template: {id}")))
    }

    /// Update a prompt template.
    pub async fn update_prompt_template(
        &self,
        id: &str,
        workspace_id: &str,
        cs: PromptTemplateChangeset,
    ) -> Result<PromptTemplate, StorageError> {
        sqlx::query_as::<_, PromptTemplate>(
            r#"
            UPDATE prompt_templates
            SET name = COALESCE($3, name),
                description = COALESCE($4, description),
                template = COALESCE($5, template),
                mode = COALESCE($6, mode),
                variables_schema = COALESCE($7, variables_schema),
                tags = COALESCE($8, tags),
                is_published = COALESCE($9, is_published),
                updated_at = NOW()
            WHERE id = $1 AND workspace_id = $2
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(workspace_id)
        .bind(cs.name)
        .bind(cs.description.flatten())
        .bind(cs.template)
        .bind(cs.mode)
        .bind(cs.variables_schema.flatten())
        .bind(cs.tags)
        .bind(cs.is_published)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("prompt_template: {id}")))
    }

    /// Delete a prompt template.
    pub async fn delete_prompt_template(
        &self,
        id: &str,
        workspace_id: &str,
    ) -> Result<bool, StorageError> {
        let result = sqlx::query(
            "DELETE FROM prompt_templates WHERE id = $1 AND workspace_id = $2",
        )
        .bind(id)
        .bind(workspace_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    /// List all versions of a prompt template by name.
    pub async fn list_prompt_template_versions(
        &self,
        workspace_id: &str,
        name: &str,
    ) -> Result<Vec<PromptTemplateSummary>, StorageError> {
        sqlx::query_as::<_, PromptTemplateSummary>(
            r#"
            SELECT id, workspace_id, name, description, mode, tags,
                   is_published, version, creator_id, created_at, updated_at
            FROM prompt_templates
            WHERE workspace_id = $1 AND name = $2
            ORDER BY version DESC
            "#,
        )
        .bind(workspace_id)
        .bind(name)
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    /// Get the highest version number for a template name in a workspace.
    pub async fn get_prompt_template_max_version(
        &self,
        workspace_id: &str,
        name: &str,
    ) -> Result<i32, StorageError> {
        let max: Option<i32> = sqlx::query_scalar(
            "SELECT MAX(version) FROM prompt_templates WHERE workspace_id = $1 AND name = $2",
        )
        .bind(workspace_id)
        .bind(name)
        .fetch_one(&self.pool)
        .await?;

        Ok(max.unwrap_or(0))
    }

    /// List distinct tags used by prompt templates in a workspace.
    pub async fn list_prompt_template_tags(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<String>, StorageError> {
        let tags: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT DISTINCT unnest(tags)
            FROM prompt_templates
            WHERE workspace_id = $1
            ORDER BY 1
            "#,
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(tags)
    }
}
