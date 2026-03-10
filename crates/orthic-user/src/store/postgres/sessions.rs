//! PostgreSQL implementation of SessionStore.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};

use super::helpers::row_to_session;
use crate::error::AuthError;
use crate::store::{CreateSession, ListSessionsOptions, SessionStore};
use crate::types::Session;

/// PostgreSQL implementation of SessionStore.
#[derive(Clone)]
pub struct PgSessionStore {
    pool: PgPool,
}

impl PgSessionStore {
    /// Create a new PostgreSQL session store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionStore for PgSessionStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Session>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, token_family, auth_method,
                   organization_id, ip_address, user_agent, expires_at,
                   last_active_at, revoked_at, created_at
            FROM user_sessions
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_session(&r)))
    }

    async fn get_by_token_hash(&self, hash: &str) -> Result<Option<Session>, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, token_family, auth_method,
                   organization_id, ip_address, user_agent, expires_at,
                   last_active_at, revoked_at, created_at
            FROM user_sessions
            WHERE token_hash = $1
            "#,
        )
        .bind(hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_session(&r)))
    }

    async fn create(&self, session: CreateSession) -> Result<Session, AuthError> {
        let ip_str = session.ip_address.map(|i| i.to_string());

        sqlx::query(
            r#"
            INSERT INTO user_sessions (
                id, user_id, token_hash, token_family, auth_method,
                organization_id, ip_address, user_agent, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(&session.id)
        .bind(&session.user_id)
        .bind(&session.token_hash)
        .bind(&session.token_family)
        .bind(session.auth_method.as_str())
        .bind(&session.organization_id)
        .bind(ip_str)
        .bind(&session.user_agent)
        .bind(session.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        self.get_by_id(&session.id)
            .await?
            .ok_or_else(|| AuthError::Internal("failed to fetch created session".into()))
    }

    async fn touch(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE user_sessions SET last_active_at = NOW()
            WHERE id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SessionNotFound(id.into()));
        }

        Ok(())
    }

    async fn update_token(
        &self,
        id: &str,
        new_hash: &str,
        new_family: &str,
        new_expires_at: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE user_sessions SET
                token_hash = $2,
                token_family = $3,
                expires_at = $4,
                last_active_at = NOW()
            WHERE id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(id)
        .bind(new_hash)
        .bind(new_family)
        .bind(new_expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SessionNotFound(id.into()));
        }

        Ok(())
    }

    async fn revoke(&self, id: &str) -> Result<(), AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE user_sessions SET revoked_at = NOW()
            WHERE id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(AuthError::SessionNotFound(id.into()));
        }

        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE user_sessions SET revoked_at = NOW()
            WHERE user_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(result.rows_affected() as i64)
    }

    async fn revoke_all_except(
        &self,
        user_id: &str,
        keep_session_id: &str,
    ) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            UPDATE user_sessions SET revoked_at = NOW()
            WHERE user_id = $1 AND id != $2 AND revoked_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(keep_session_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(result.rows_affected() as i64)
    }

    async fn list(&self, options: ListSessionsOptions) -> Result<Vec<Session>, AuthError> {
        let mut query = String::from(
            r#"
            SELECT id, user_id, token_hash, token_family, auth_method,
                   organization_id, ip_address, user_agent, expires_at,
                   last_active_at, revoked_at, created_at
            FROM user_sessions
            WHERE 1=1
            "#,
        );
        let mut bindings: Vec<String> = vec![];
        let mut param_idx = 1;

        if let Some(ref user_id) = options.user_id {
            query.push_str(&format!(" AND user_id = ${}", param_idx));
            bindings.push(user_id.clone());
            param_idx += 1;
        }

        if !options.include_revoked {
            query.push_str(" AND revoked_at IS NULL");
        }

        if !options.include_expired {
            query.push_str(" AND expires_at > NOW()");
        }

        query.push_str(" ORDER BY created_at DESC");

        let _ = param_idx;

        let mut q = sqlx::query(&query);
        for binding in &bindings {
            q = q.bind(binding);
        }

        let rows = q
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(rows.iter().map(row_to_session).collect())
    }

    async fn count_active_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT COUNT(*) as count FROM user_sessions
            WHERE user_id = $1 AND revoked_at IS NULL AND expires_at > NOW()
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let count: i64 = row.get("count");
        Ok(count)
    }

    async fn atomic_create_if_under_limit(
        &self,
        session: CreateSession,
        max_sessions: i64,
    ) -> Result<crate::store::AtomicCreateResult, AuthError> {
        use crate::store::AtomicCreateResult;

        // Start transaction
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        // SECURITY (MED-005 fix): Lock user's sessions with FOR UPDATE to prevent concurrent creates.
        // Wrap FOR UPDATE in a subquery because PostgreSQL forbids aggregates with FOR UPDATE.
        let count_row = sqlx::query(
            r#"
            SELECT COUNT(*) as count FROM (
                SELECT 1 FROM user_sessions
                WHERE user_id = $1 AND revoked_at IS NULL AND expires_at > NOW()
                FOR UPDATE
            ) locked
            "#,
        )
        .bind(&session.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let active_count: i64 = count_row.get("count");

        // Check limit within transaction
        if active_count >= max_sessions {
            tx.rollback()
                .await
                .map_err(|e| AuthError::Internal(e.to_string()))?;
            return Ok(AtomicCreateResult::LimitExceeded {
                active_count,
                limit: max_sessions,
            });
        }

        // Create session within transaction
        let ip_str = session.ip_address.map(|i| i.to_string());

        sqlx::query(
            r#"
            INSERT INTO user_sessions (
                id, user_id, token_hash, token_family, auth_method,
                organization_id, ip_address, user_agent, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(&session.id)
        .bind(&session.user_id)
        .bind(&session.token_hash)
        .bind(&session.token_family)
        .bind(session.auth_method.as_str())
        .bind(&session.organization_id)
        .bind(ip_str)
        .bind(&session.user_agent)
        .bind(session.expires_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        // Fetch created session
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, token_family, auth_method,
                   organization_id, ip_address, user_agent, expires_at,
                   last_active_at, revoked_at, created_at
            FROM user_sessions
            WHERE id = $1
            "#,
        )
        .bind(&session.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let created_session = row_to_session(&row);

        // Commit transaction
        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(AtomicCreateResult::Success(created_session))
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM user_sessions
            WHERE expires_at < NOW() - INTERVAL '30 days'
               OR (revoked_at IS NOT NULL AND revoked_at < NOW() - INTERVAL '7 days')
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(result.rows_affected() as i64)
    }

    async fn check_family_reuse(
        &self,
        family: &str,
        current_session_id: &str,
    ) -> Result<bool, AuthError> {
        let row = sqlx::query(
            r#"
            SELECT COUNT(*) as count FROM user_sessions
            WHERE token_family = $1 AND id != $2
            "#,
        )
        .bind(family)
        .bind(current_session_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let count: i64 = row.get("count");
        Ok(count > 0)
    }

    async fn atomic_refresh(
        &self,
        token_hash: &str,
        expected_family: &str,
        new_hash: &str,
        new_family: &str,
        new_expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<crate::store::AtomicRefreshResult, AuthError> {
        use crate::store::AtomicRefreshResult;

        // Start transaction
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        // SECURITY: Lock the session row to prevent concurrent refresh attempts
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, token_family, auth_method,
                   organization_id, ip_address, user_agent, expires_at,
                   last_active_at, revoked_at, created_at
            FROM user_sessions
            WHERE token_hash = $1
            FOR UPDATE
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let session = match row {
            Some(r) => row_to_session(&r),
            None => {
                // Rollback and return NotFound
                tx.rollback()
                    .await
                    .map_err(|e| AuthError::Internal(e.to_string()))?;
                return Ok(AtomicRefreshResult::NotFound);
            }
        };

        // Check if session is revoked or expired
        if session.revoked_at.is_some() || session.expires_at < chrono::Utc::now() {
            tx.rollback()
                .await
                .map_err(|e| AuthError::Internal(e.to_string()))?;
            return Ok(AtomicRefreshResult::Expired);
        }

        // SECURITY: Check family reuse within the same transaction (row is locked)
        // This prevents TOCTOU race condition
        let reuse_row = sqlx::query(
            r#"
            SELECT COUNT(*) as count FROM user_sessions
            WHERE token_family = $1 AND id != $2
            "#,
        )
        .bind(expected_family)
        .bind(&session.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let reuse_count: i64 = reuse_row.get("count");
        if reuse_count > 0 {
            // Token family reuse detected - this is a stolen token
            tx.rollback()
                .await
                .map_err(|e| AuthError::Internal(e.to_string()))?;
            return Ok(AtomicRefreshResult::TokenReused(session.user_id));
        }

        // Update session with new token (rotation)
        sqlx::query(
            r#"
            UPDATE user_sessions SET
                token_hash = $2,
                token_family = $3,
                expires_at = $4,
                last_active_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(&session.id)
        .bind(new_hash)
        .bind(new_family)
        .bind(new_expires_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        // Fetch the updated session
        let updated_row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, token_family, auth_method,
                   organization_id, ip_address, user_agent, expires_at,
                   last_active_at, revoked_at, created_at
            FROM user_sessions
            WHERE id = $1
            "#,
        )
        .bind(&session.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| AuthError::Internal(e.to_string()))?;

        let updated_session = row_to_session(&updated_row);

        // Commit transaction
        tx.commit()
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(AtomicRefreshResult::Success(updated_session))
    }
}
