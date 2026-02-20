//! PostgreSQL implementation of social login stores.

use async_trait::async_trait;
use sqlx::PgPool;

use super::helpers::{row_to_social_account, row_to_social_merge_token};
use crate::error::AuthError;
use crate::store::{
    CreateSocialAccount, CreateSocialMergeToken, SocialAccountStore, SocialMergeToken,
    SocialMergeTokenStore,
};
use crate::types::{SocialAccount, SocialProvider};

/// PostgreSQL implementation of SocialAccountStore.
#[derive(Clone)]
pub struct PgSocialAccountStore {
    pool: PgPool,
}

impl PgSocialAccountStore {
    /// Create a new PostgreSQL social account store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SocialAccountStore for PgSocialAccountStore {
    async fn find_by_provider_id(
        &self,
        provider: SocialProvider,
        provider_user_id: &str,
    ) -> Result<Option<SocialAccount>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, provider, provider_user_id, email, display_name,
                   avatar_url, raw_profile, wechat_union_id, last_login_at, created_at
            FROM social_accounts
            WHERE provider = $1 AND provider_user_id = $2
            "#,
        )
        .bind(provider.as_str())
        .bind(provider_user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to find social account: {}", e)))?;

        Ok(row.map(|r| row_to_social_account(&r)))
    }

    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<SocialAccount>, AuthError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, provider, provider_user_id, email, display_name,
                   avatar_url, raw_profile, wechat_union_id, last_login_at, created_at
            FROM social_accounts
            WHERE user_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to find social accounts: {}", e)))?;

        Ok(rows.iter().map(row_to_social_account).collect())
    }

    async fn find_by_wechat_union_id(
        &self,
        union_id: &str,
    ) -> Result<Option<SocialAccount>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, provider, provider_user_id, email, display_name,
                   avatar_url, raw_profile, wechat_union_id, last_login_at, created_at
            FROM social_accounts
            WHERE wechat_union_id = $1
            "#,
        )
        .bind(union_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to find social account: {}", e)))?;

        Ok(row.map(|r| row_to_social_account(&r)))
    }

    async fn link(&self, account: CreateSocialAccount) -> Result<SocialAccount, AuthError> {
        let id = format!("sa_{}", uuid::Uuid::new_v4());

        let row = sqlx::query(
            r#"
            INSERT INTO social_accounts (
                id, user_id, provider, provider_user_id, email, display_name,
                avatar_url, raw_profile, wechat_union_id, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
            RETURNING id, user_id, provider, provider_user_id, email, display_name,
                      avatar_url, raw_profile, wechat_union_id, last_login_at, created_at
            "#,
        )
        .bind(&id)
        .bind(&account.user_id)
        .bind(account.provider.as_str())
        .bind(&account.provider_user_id)
        .bind(&account.email)
        .bind(&account.display_name)
        .bind(&account.avatar_url)
        .bind(&account.raw_profile)
        .bind(&account.wechat_union_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            if e.to_string().contains("uq_social_accounts_provider") {
                AuthError::SocialLoginFailed("Social account already linked to another user".into())
            } else {
                AuthError::Internal(format!("Failed to link social account: {}", e))
            }
        })?;

        Ok(row_to_social_account(&row))
    }

    async fn unlink(&self, user_id: &str, provider: SocialProvider) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM social_accounts
            WHERE user_id = $1 AND provider = $2
            "#,
        )
        .bind(user_id)
        .bind(provider.as_str())
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to unlink social account: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SocialLoginFailed(
                "Social account not found".into(),
            ));
        }

        Ok(())
    }

    async fn update_last_login(&self, id: &str) -> Result<(), AuthError> {
        sqlx::query(
            r#"
            UPDATE social_accounts
            SET last_login_at = NOW()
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
        display_name: Option<String>,
        avatar_url: Option<String>,
        raw_profile: Option<serde_json::Value>,
    ) -> Result<(), AuthError> {
        sqlx::query(
            r#"
            UPDATE social_accounts
            SET display_name = COALESCE($2, display_name),
                avatar_url = COALESCE($3, avatar_url),
                raw_profile = COALESCE($4, raw_profile)
            WHERE id = $1
            "#,
        )
        .bind(id)
        .bind(display_name)
        .bind(avatar_url)
        .bind(raw_profile)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to update profile: {}", e)))?;

        Ok(())
    }
}

/// PostgreSQL implementation of SocialMergeTokenStore.
#[derive(Clone)]
pub struct PgSocialMergeTokenStore {
    pool: PgPool,
}

impl PgSocialMergeTokenStore {
    /// Create a new PostgreSQL social merge token store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SocialMergeTokenStore for PgSocialMergeTokenStore {
    async fn create(&self, token: CreateSocialMergeToken) -> Result<String, AuthError> {
        let id = format!("smt_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO social_merge_tokens (
                id, existing_user_id, provider, provider_user_id, profile_json, token_hash, expires_at, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
            "#,
        )
        .bind(&id)
        .bind(&token.existing_user_id)
        .bind(token.provider.as_str())
        .bind(&token.provider_user_id)
        .bind(&token.profile_json)
        .bind(&token.token_hash)
        .bind(token.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create merge token: {}", e)))?;

        Ok(id)
    }

    async fn find_by_hash(&self, hash: &str) -> Result<Option<SocialMergeToken>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, existing_user_id, provider, provider_user_id, profile_json, expires_at, used_at, created_at
            FROM social_merge_tokens
            WHERE token_hash = $1 AND used_at IS NULL
            "#,
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to find merge token: {}", e)))?;

        Ok(row.map(|r| row_to_social_merge_token(&r)))
    }

    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError> {
        sqlx::query(
            r#"
            UPDATE social_merge_tokens
            SET used_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to mark token as used: {}", e)))?;

        Ok(())
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM social_merge_tokens
            WHERE expires_at < NOW() OR used_at IS NOT NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to cleanup tokens: {}", e)))?;

        Ok(result.rows_affected() as i64)
    }
}
