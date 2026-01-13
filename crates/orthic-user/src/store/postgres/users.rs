//! PostgreSQL implementation of UserStore.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use std::net::IpAddr;

use super::helpers::{is_unique_violation, row_to_user};
use crate::error::UserError;
use crate::store::{ListUsersOptions, UserStore};
use crate::types::{CreateUser, UpdateUser, User, UserStatus};

/// PostgreSQL implementation of UserStore.
#[derive(Clone)]
pub struct PgUserStore {
    pool: PgPool,
}

impl PgUserStore {
    /// Create a new PostgreSQL user store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Get password hash for authentication.
    pub async fn get_password_hash(&self, user_id: &str) -> Result<Option<String>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT password_hash FROM user_passwords WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| r.get("password_hash")))
    }
}

#[async_trait]
impl UserStore for PgUserStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, email_verified, display_name, avatar_url, locale,
                   phone, phone_verified, mfa_enabled, mfa_secret, status,
                   failed_login_count, locked_until, last_login_at, last_login_ip,
                   created_at, updated_at, deleted_at
            FROM users
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_user(&r)))
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, email_verified, display_name, avatar_url, locale,
                   phone, phone_verified, mfa_enabled, mfa_secret, status,
                   failed_login_count, locked_until, last_login_at, last_login_ip,
                   created_at, updated_at, deleted_at
            FROM users
            WHERE email = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_user(&r)))
    }

    async fn get_by_phone(&self, phone: &str) -> Result<Option<User>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, email_verified, display_name, avatar_url, locale,
                   phone, phone_verified, mfa_enabled, mfa_secret, status,
                   failed_login_count, locked_until, last_login_at, last_login_ip,
                   created_at, updated_at, deleted_at
            FROM users
            WHERE phone = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(phone)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_user(&r)))
    }

    async fn create(&self, user: CreateUser) -> Result<User, UserError> {
        let id = format!("usr_{}", uuid::Uuid::new_v4());
        let locale = user.locale.unwrap_or_else(|| "en-US".into());

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        sqlx::query(
            r#"
            INSERT INTO users (id, email, display_name, locale, phone, status)
            VALUES ($1, $2, $3, $4, $5, 'pending')
            "#,
        )
        .bind(&id)
        .bind(&user.email)
        .bind(&user.display_name)
        .bind(&locale)
        .bind(&user.phone)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if is_unique_violation(&e) {
                UserError::AlreadyExists(user.email.clone())
            } else {
                UserError::Internal(e.to_string())
            }
        })?;

        if let Some(ref password_hash) = user.password_hash {
            sqlx::query(
                r#"
                INSERT INTO user_passwords (user_id, password_hash)
                VALUES ($1, $2)
                "#,
            )
            .bind(&id)
            .bind(password_hash)
            .execute(&mut *tx)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(&id)
            .await?
            .ok_or_else(|| UserError::Internal("failed to fetch created user".into()))
    }

    async fn update(&self, id: &str, update: UpdateUser) -> Result<User, UserError> {
        sqlx::query(
            r#"
            UPDATE users SET
                display_name = COALESCE($2, display_name),
                avatar_url = COALESCE($3, avatar_url),
                locale = COALESCE($4, locale),
                phone = COALESCE($5, phone),
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .bind(&update.display_name)
        .bind(&update.avatar_url)
        .bind(&update.locale)
        .bind(&update.phone)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(id)
            .await?
            .ok_or_else(|| UserError::NotFound(id.into()))
    }

    async fn delete(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE users SET deleted_at = NOW(), updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn list(&self, options: ListUsersOptions) -> Result<Vec<User>, UserError> {
        let mut query = String::from(
            r#"
            SELECT u.id, u.email, u.email_verified, u.display_name, u.avatar_url, u.locale,
                   u.phone, u.phone_verified, u.mfa_enabled, u.mfa_secret, u.status,
                   u.failed_login_count, u.locked_until, u.last_login_at, u.last_login_ip,
                   u.created_at, u.updated_at, u.deleted_at
            FROM users u
            WHERE u.deleted_at IS NULL
            "#,
        );

        let mut bindings: Vec<String> = vec![];
        let mut param_idx = 1;

        if let Some(ref org_id) = options.organization_id {
            query.push_str(&format!(
                " AND u.id IN (SELECT user_id FROM organization_members WHERE organization_id = ${})",
                param_idx
            ));
            bindings.push(org_id.clone());
            param_idx += 1;
        }

        if let Some(ref status) = options.status {
            query.push_str(&format!(" AND u.status = ${}", param_idx));
            bindings.push(status.as_str().to_string());
            param_idx += 1;
        }

        if let Some(ref search) = options.search {
            query.push_str(&format!(
                " AND (u.email ILIKE ${} OR u.display_name ILIKE ${})",
                param_idx,
                param_idx + 1
            ));
            let search_pattern = format!("%{}%", search);
            bindings.push(search_pattern.clone());
            bindings.push(search_pattern);
            param_idx += 2;
        }

        query.push_str(&format!(
            " ORDER BY u.created_at DESC OFFSET ${} LIMIT ${}",
            param_idx,
            param_idx + 1
        ));

        let mut q = sqlx::query(&query);
        for binding in &bindings {
            q = q.bind(binding);
        }
        let sanitized_limit = crate::store::sanitize_limit(options.limit);
        let sanitized_offset = crate::store::sanitize_offset(options.offset);
        q = q.bind(sanitized_offset as i64).bind(sanitized_limit as i64);

        let rows = q
            .fetch_all(&self.pool)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows.iter().map(row_to_user).collect())
    }

    async fn count(&self, options: ListUsersOptions) -> Result<u64, UserError> {
        let mut query =
            String::from("SELECT COUNT(*) as count FROM users u WHERE u.deleted_at IS NULL");
        let mut bindings: Vec<String> = vec![];
        let mut param_idx = 1;

        if let Some(ref org_id) = options.organization_id {
            query.push_str(&format!(
                " AND u.id IN (SELECT user_id FROM organization_members WHERE organization_id = ${})",
                param_idx
            ));
            bindings.push(org_id.clone());
            param_idx += 1;
        }

        if let Some(ref status) = options.status {
            query.push_str(&format!(" AND u.status = ${}", param_idx));
            bindings.push(status.as_str().to_string());
            param_idx += 1;
        }

        if let Some(ref search) = options.search {
            query.push_str(&format!(
                " AND (u.email ILIKE ${} OR u.display_name ILIKE ${})",
                param_idx,
                param_idx + 1
            ));
            let search_pattern = format!("%{}%", search);
            bindings.push(search_pattern.clone());
            bindings.push(search_pattern);
        }

        let mut q = sqlx::query(&query);
        for binding in &bindings {
            q = q.bind(binding);
        }

        let row = q
            .fetch_one(&self.pool)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        let count: i64 = row.get("count");
        Ok(count as u64)
    }

    async fn get_password_hash(&self, id: &str) -> Result<Option<String>, UserError> {
        let row = sqlx::query_as::<_, (Option<String>,)>(
            r#"
            SELECT password_hash
            FROM user_passwords
            WHERE user_id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Database(e.to_string()))?;

        Ok(row.and_then(|(hash,)| hash))
    }

    async fn update_password(&self, id: &str, password_hash: &str) -> Result<(), UserError> {
        sqlx::query(
            r#"
            INSERT INTO user_passwords (user_id, password_hash, updated_at)
            VALUES ($1, $2, NOW())
            ON CONFLICT (user_id) DO UPDATE SET
                password_hash = EXCLUDED.password_hash,
                updated_at = NOW()
            "#,
        )
        .bind(id)
        .bind(password_hash)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(())
    }

    async fn update_status(&self, id: &str, status: UserStatus) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE users SET status = $2, updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .bind(status.as_str())
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn increment_failed_logins(&self, id: &str) -> Result<i32, UserError> {
        let row = sqlx::query(
            r#"
            UPDATE users SET
                failed_login_count = failed_login_count + 1,
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            RETURNING failed_login_count
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        row.map(|r| r.get("failed_login_count"))
            .ok_or_else(|| UserError::NotFound(id.into()))
    }

    async fn record_successful_login(&self, id: &str, ip: Option<IpAddr>) -> Result<(), UserError> {
        let ip_str = ip.map(|i| i.to_string());

        let result = sqlx::query(
            r#"
            UPDATE users SET
                failed_login_count = 0,
                last_login_at = NOW(),
                last_login_ip = $2,
                locked_until = NULL,
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .bind(ip_str)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn lock_until(&self, id: &str, until: DateTime<Utc>) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE users SET
                locked_until = $2,
                status = 'locked',
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .bind(until)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn unlock(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE users SET
                locked_until = NULL,
                failed_login_count = 0,
                status = 'active',
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn verify_email(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE users SET
                email_verified = TRUE,
                status = CASE WHEN status = 'pending' THEN 'active' ELSE status END,
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn verify_phone(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE users SET
                phone_verified = TRUE,
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        Ok(())
    }

    async fn enable_mfa(
        &self,
        id: &str,
        secret: &str,
        recovery_code_hashes: &[String],
    ) -> Result<(), UserError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        let result = sqlx::query(
            r#"
            UPDATE users SET
                mfa_enabled = TRUE,
                mfa_secret = $2,
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .bind(secret)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        if !recovery_code_hashes.is_empty() {
            let ids: Vec<String> = recovery_code_hashes
                .iter()
                .map(|_| format!("mrc_{}", uuid::Uuid::new_v4()))
                .collect();
            let user_ids: Vec<&str> = recovery_code_hashes.iter().map(|_| id).collect();

            sqlx::query(
                r#"
                INSERT INTO mfa_recovery_codes (id, user_id, code_hash, created_at)
                SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], ARRAY_FILL(NOW(), ARRAY[$4::int]))
                "#,
            )
            .bind(&ids)
            .bind(&user_ids)
            .bind(recovery_code_hashes)
            .bind(recovery_code_hashes.len() as i32)
            .execute(&mut *tx)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(())
    }

    async fn get_mfa_secret(&self, id: &str) -> Result<Option<String>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT mfa_secret FROM users WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.and_then(|r| r.get("mfa_secret")))
    }

    async fn disable_mfa(&self, id: &str) -> Result<(), UserError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        let result = sqlx::query(
            r#"
            UPDATE users SET
                mfa_enabled = FALSE,
                mfa_secret = NULL,
                updated_at = NOW()
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(id.into()));
        }

        sqlx::query(
            r#"
            DELETE FROM mfa_recovery_codes WHERE user_id = $1
            "#,
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(())
    }

    async fn use_recovery_code(&self, user_id: &str, code_hash: &str) -> Result<bool, UserError> {
        let result = sqlx::query(
            r#"
            UPDATE mfa_recovery_codes
            SET used_at = NOW()
            WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(code_hash)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(result.rows_affected() > 0)
    }

    async fn count_recovery_codes(&self, user_id: &str) -> Result<usize, UserError> {
        let row = sqlx::query(
            r#"
            SELECT COUNT(*) as count FROM mfa_recovery_codes
            WHERE user_id = $1 AND used_at IS NULL
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        let count: i64 = row.get("count");
        Ok(count as usize)
    }

    async fn replace_recovery_codes(
        &self,
        user_id: &str,
        code_hashes: &[String],
    ) -> Result<(), UserError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        sqlx::query(
            r#"
            DELETE FROM mfa_recovery_codes WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if !code_hashes.is_empty() {
            let ids: Vec<String> = code_hashes
                .iter()
                .map(|_| format!("mrc_{}", uuid::Uuid::new_v4()))
                .collect();
            let user_ids: Vec<&str> = code_hashes.iter().map(|_| user_id).collect();

            sqlx::query(
                r#"
                INSERT INTO mfa_recovery_codes (id, user_id, code_hash, created_at)
                SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], ARRAY_FILL(NOW(), ARRAY[$4::int]))
                "#,
            )
            .bind(&ids)
            .bind(&user_ids)
            .bind(code_hashes)
            .bind(code_hashes.len() as i32)
            .execute(&mut *tx)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(())
    }
}
