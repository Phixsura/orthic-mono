//! PostgreSQL implementation of token stores (reset tokens, phone codes).

use async_trait::async_trait;
use sqlx::{PgPool, Row};

use crate::auth::{phone::PhoneCode, ResetToken};
use crate::error::AuthError;
use crate::store::{CreatePhoneCode, CreateResetToken, PhoneCodeStore, ResetTokenStore};

/// PostgreSQL implementation of ResetTokenStore.
#[derive(Clone)]
pub struct PgResetTokenStore {
    pool: PgPool,
}

impl PgResetTokenStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ResetTokenStore for PgResetTokenStore {
    async fn create(&self, token: CreateResetToken) -> Result<String, AuthError> {
        let id = format!("prt_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at, created_at)
            VALUES ($1, $2, $3, $4, NOW())
            "#,
        )
        .bind(&id)
        .bind(&token.user_id)
        .bind(&token.token_hash)
        .bind(token.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create reset token: {}", e)))?;

        Ok(id)
    }

    async fn find_by_hash(&self, hash: &str) -> Result<Option<ResetToken>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, expires_at, used_at, created_at
            FROM password_reset_tokens
            WHERE token_hash = $1
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to query reset token: {}", e)))?;

        Ok(row.map(|r| ResetToken {
            id: r.get("id"),
            user_id: r.get("user_id"),
            token_hash: r.get("token_hash"),
            expires_at: r.get("expires_at"),
            used_at: r.get("used_at"),
            created_at: r.get("created_at"),
        }))
    }

    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE password_reset_tokens
            SET used_at = NOW()
            WHERE id = $1 AND used_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to mark token as used: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::InvalidResetToken);
        }

        Ok(())
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM password_reset_tokens
            WHERE expires_at < NOW() OR used_at IS NOT NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to cleanup tokens: {}", e)))?;

        Ok(result.rows_affected() as i64)
    }
}

/// PostgreSQL implementation of PhoneCodeStore.
#[derive(Clone)]
pub struct PgPhoneCodeStore {
    pool: PgPool,
}

impl PgPhoneCodeStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PhoneCodeStore for PgPhoneCodeStore {
    async fn create(&self, code: CreatePhoneCode) -> Result<String, AuthError> {
        let id = format!("pvc_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO phone_verification_codes (id, phone, code_hash, expires_at, created_at)
            VALUES ($1, $2, $3, $4, NOW())
            "#,
        )
        .bind(&id)
        .bind(&code.phone)
        .bind(&code.code_hash)
        .bind(code.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create phone code: {}", e)))?;

        Ok(id)
    }

    async fn find_recent(&self, phone: &str) -> Result<Option<PhoneCode>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, phone, code_hash, expires_at, verified_at, attempts, created_at
            FROM phone_verification_codes
            WHERE phone = $1
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .bind(phone)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to query phone code: {}", e)))?;

        Ok(row.map(|r| PhoneCode {
            id: r.get("id"),
            phone: r.get("phone"),
            code_hash: r.get("code_hash"),
            expires_at: r.get("expires_at"),
            verified_at: r.get("verified_at"),
            attempts: r.get("attempts"),
            created_at: r.get("created_at"),
        }))
    }

    async fn increment_attempts(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE phone_verification_codes
            SET attempts = attempts + 1
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to increment attempts: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::PhoneCodeInvalid);
        }

        Ok(())
    }

    async fn mark_as_verified(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE phone_verification_codes
            SET verified_at = NOW()
            WHERE id = $1 AND verified_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to mark code as verified: {}", e)))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::PhoneCodeAlreadyUsed);
        }

        Ok(())
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM phone_verification_codes
            WHERE expires_at < NOW() OR verified_at IS NOT NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to cleanup codes: {}", e)))?;

        Ok(result.rows_affected() as i64)
    }
}
