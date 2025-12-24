//! PostgreSQL implementation of user storage traits.
//!
//! Uses sqlx with the PostgreSQL driver.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use std::net::IpAddr;

use super::{
    CreateIdentityProvider, CreateOrganization, CreatePhoneCode, CreateProject, CreateResetToken,
    CreateSession, CreateSocialAccount, CreateSocialMergeToken, CreateUserIdentity,
    IdentityProviderStore, ListOrgsOptions, ListSessionsOptions, ListUsersOptions,
    OrganizationStore, PhoneCodeStore, ProjectStore, ResetTokenStore, SessionStore,
    SocialAccountStore, SocialMergeToken, SocialMergeTokenStore, UpdateIdentityProvider,
    UpdateOrganization, UserIdentityStore, UserStore,
};
use crate::error::{AuthError, UserError};
use crate::types::{
    AuthMethod, IdentityProvider, IdpStatus, Organization, OrganizationInvitation,
    OrganizationMember, OrganizationType, Project, ProjectMember, Session, SocialAccount,
    SocialProvider, SsoProtocol, User, UserIdentity, UserStatus,
};

// ============================================================
// PostgreSQL UserStore
// ============================================================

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
}

#[async_trait]
impl UserStore for PgUserStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, email_verified, display_name, avatar_url, locale,
                   phone, phone_verified, mfa_enabled, status,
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
                   phone, phone_verified, mfa_enabled, status,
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
                   phone, phone_verified, mfa_enabled, status,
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

    async fn create(&self, user: crate::types::CreateUser) -> Result<User, UserError> {
        let id = format!("usr_{}", uuid::Uuid::new_v4());
        let locale = user.locale.unwrap_or_else(|| "en-US".into());

        // Start transaction
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        // Insert user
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
            if e.to_string().contains("duplicate key") {
                UserError::AlreadyExists(user.email.clone())
            } else {
                UserError::Internal(e.to_string())
            }
        })?;

        // Insert password if provided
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

        // Fetch and return the created user
        self.get_by_id(&id)
            .await?
            .ok_or_else(|| UserError::Internal("failed to fetch created user".into()))
    }

    async fn update(
        &self,
        id: &str,
        update: crate::types::UpdateUser,
    ) -> Result<User, UserError> {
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
                   u.phone, u.phone_verified, u.mfa_enabled, u.status,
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

        // Build and execute the query with dynamic bindings
        let mut q = sqlx::query(&query);
        for binding in &bindings {
            q = q.bind(binding);
        }
        q = q.bind(options.offset as i64).bind(options.limit as i64);

        let rows = q
            .fetch_all(&self.pool)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows.iter().map(row_to_user).collect())
    }

    async fn count(&self, options: ListUsersOptions) -> Result<u64, UserError> {
        let mut query = String::from("SELECT COUNT(*) as count FROM users u WHERE u.deleted_at IS NULL");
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

    async fn record_successful_login(
        &self,
        id: &str,
        ip: Option<IpAddr>,
    ) -> Result<(), UserError> {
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

        // Update user with MFA secret and enable MFA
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

        // Insert recovery codes
        for hash in recovery_code_hashes {
            let code_id = format!("mrc_{}", uuid::Uuid::new_v4());
            sqlx::query(
                r#"
                INSERT INTO mfa_recovery_codes (id, user_id, code_hash, created_at)
                VALUES ($1, $2, $3, NOW())
                "#,
            )
            .bind(&code_id)
            .bind(id)
            .bind(hash)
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

        // Clear MFA secret and disable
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

        // Delete all recovery codes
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

        // Delete all existing codes
        sqlx::query(
            r#"
            DELETE FROM mfa_recovery_codes WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        // Insert new codes
        for hash in code_hashes {
            let code_id = format!("mrc_{}", uuid::Uuid::new_v4());
            sqlx::query(
                r#"
                INSERT INTO mfa_recovery_codes (id, user_id, code_hash, created_at)
                VALUES ($1, $2, $3, NOW())
                "#,
            )
            .bind(&code_id)
            .bind(user_id)
            .bind(hash)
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

/// Helper to get password hash for a user.
impl PgUserStore {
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

// ============================================================
// PostgreSQL SessionStore
// ============================================================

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
        let id = format!("sess_{}", uuid::Uuid::new_v4());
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
        .bind(&id)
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

        self.get_by_id(&id)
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

    async fn revoke_all_for_user(&self, user_id: &str) -> Result<u64, AuthError> {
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

        Ok(result.rows_affected())
    }

    async fn revoke_all_except(&self, user_id: &str, keep_session_id: &str) -> Result<u64, AuthError> {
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

        Ok(result.rows_affected())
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

        if let Some(ref user_id) = options.user_id {
            query.push_str(&format!(" AND user_id = '{}'", user_id));
        }

        if !options.include_revoked {
            query.push_str(" AND revoked_at IS NULL");
        }

        if !options.include_expired {
            query.push_str(" AND expires_at > NOW()");
        }

        query.push_str(" ORDER BY created_at DESC");

        let rows = sqlx::query(&query)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        Ok(rows.iter().map(row_to_session).collect())
    }

    async fn count_active_for_user(&self, user_id: &str) -> Result<u64, AuthError> {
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
        Ok(count as u64)
    }

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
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

        Ok(result.rows_affected())
    }

    async fn check_family_reuse(&self, family: &str, current_session_id: &str) -> Result<bool, AuthError> {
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
}

// ============================================================
// PostgreSQL OrganizationStore
// ============================================================

/// PostgreSQL implementation of OrganizationStore.
#[derive(Clone)]
pub struct PgOrganizationStore {
    pool: PgPool,
}

impl PgOrganizationStore {
    /// Create a new PostgreSQL organization store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl OrganizationStore for PgOrganizationStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Organization>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, slug as description, owner_user_id,
                   settings as security_policy, status,
                   created_at, updated_at
            FROM organizations
            WHERE id = $1 AND status != 'deleted'
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_organization(&r)))
    }

    async fn create(&self, org: CreateOrganization) -> Result<Organization, UserError> {
        let id = format!("org_{}", uuid::Uuid::new_v4());

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        // Insert organization
        sqlx::query(
            r#"
            INSERT INTO organizations (id, name, slug, owner_user_id, status)
            VALUES ($1, $2, $3, $4, 'active')
            "#,
        )
        .bind(&id)
        .bind(&org.name)
        .bind(&org.description.clone().unwrap_or_else(|| org.name.to_lowercase().replace(' ', "-")))
        .bind(&org.owner_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        // Add owner as member
        let member_id = format!("om_{}", uuid::Uuid::new_v4());
        sqlx::query(
            r#"
            INSERT INTO organization_members (id, organization_id, user_id, role)
            VALUES ($1, $2, $3, 'owner')
            "#,
        )
        .bind(&member_id)
        .bind(&id)
        .bind(&org.owner_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(&id)
            .await?
            .ok_or_else(|| UserError::Internal("failed to fetch created organization".into()))
    }

    async fn update(&self, id: &str, update: UpdateOrganization) -> Result<Organization, UserError> {
        sqlx::query(
            r#"
            UPDATE organizations SET
                name = COALESCE($2, name),
                slug = COALESCE($3, slug),
                updated_at = NOW()
            WHERE id = $1 AND status != 'deleted'
            "#,
        )
        .bind(id)
        .bind(&update.name)
        .bind(&update.description)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(id)
            .await?
            .ok_or_else(|| UserError::OrganizationNotFound(id.into()))
    }

    async fn delete(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE organizations SET status = 'deleted', updated_at = NOW()
            WHERE id = $1 AND status != 'deleted'
            "#,
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::OrganizationNotFound(id.into()));
        }

        Ok(())
    }

    async fn list(&self, options: ListOrgsOptions) -> Result<Vec<Organization>, UserError> {
        let mut query = String::from(
            r#"
            SELECT o.id, o.name, o.slug as description, o.owner_user_id,
                   o.settings as security_policy, o.status,
                   o.created_at, o.updated_at
            FROM organizations o
            WHERE o.status != 'deleted'
            "#,
        );

        if let Some(ref user_id) = options.user_id {
            query.push_str(&format!(
                " AND o.id IN (SELECT organization_id FROM organization_members WHERE user_id = '{}')",
                user_id
            ));
        }

        if let Some(ref search) = options.search {
            query.push_str(&format!(" AND o.name ILIKE '%{}%'", search));
        }

        query.push_str(&format!(
            " ORDER BY o.created_at DESC OFFSET {} LIMIT {}",
            options.offset, options.limit
        ));

        let rows = sqlx::query(&query)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows.iter().map(row_to_organization).collect())
    }

    async fn get_personal_workspace(&self, user_id: &str) -> Result<Option<Organization>, UserError> {
        // Personal workspaces would be identified by some marker
        // For now, return the first org owned by the user
        let row = sqlx::query(
            r#"
            SELECT id, name, slug as description, owner_user_id,
                   settings as security_policy, status,
                   created_at, updated_at
            FROM organizations
            WHERE owner_user_id = $1 AND status != 'deleted'
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| row_to_organization(&r)))
    }

    async fn get_members(&self, org_id: &str) -> Result<Vec<OrganizationMember>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, user_id, role, created_at
            FROM organization_members
            WHERE organization_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .iter()
            .map(|r| OrganizationMember {
                id: r.get("id"),
                organization_id: r.get("organization_id"),
                user_id: r.get("user_id"),
                role: r.get("role"),
                invited_by: None,
                joined_at: r.get("created_at"),
            })
            .collect())
    }

    async fn add_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
        invited_by: Option<&str>,
    ) -> Result<OrganizationMember, UserError> {
        let id = format!("om_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO organization_members (id, organization_id, user_id, role)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(&id)
        .bind(org_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            if e.to_string().contains("duplicate key") {
                UserError::AlreadyExists(format!("member {}:{}", org_id, user_id))
            } else {
                UserError::Internal(e.to_string())
            }
        })?;

        Ok(OrganizationMember {
            id,
            organization_id: org_id.into(),
            user_id: user_id.into(),
            role: role.into(),
            invited_by: invited_by.map(Into::into),
            joined_at: Utc::now(),
        })
    }

    async fn remove_member(&self, org_id: &str, user_id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            DELETE FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(format!("member {}:{}", org_id, user_id)));
        }

        Ok(())
    }

    async fn update_member_role(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE organization_members SET role = $3, updated_at = NOW()
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(format!("member {}:{}", org_id, user_id)));
        }

        Ok(())
    }

    async fn is_member(&self, org_id: &str, user_id: &str) -> Result<bool, UserError> {
        let row = sqlx::query(
            r#"
            SELECT 1 FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.is_some())
    }

    async fn get_member_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT role FROM organization_members
            WHERE organization_id = $1 AND user_id = $2
            "#,
        )
        .bind(org_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| r.get("role")))
    }

    async fn create_invitation(
        &self,
        org_id: &str,
        role: &str,
        email: Option<&str>,
        max_uses: Option<i32>,
        expires_at: Option<DateTime<Utc>>,
        created_by: &str,
    ) -> Result<OrganizationInvitation, UserError> {
        let id = format!("inv_{}", uuid::Uuid::new_v4());
        let code = format!("{}", uuid::Uuid::new_v4()).replace('-', "");

        sqlx::query(
            r#"
            INSERT INTO organization_invitations (id, organization_id, code, role, email, max_uses, expires_at, created_by)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(&id)
        .bind(org_id)
        .bind(&code)
        .bind(role)
        .bind(email)
        .bind(max_uses)
        .bind(expires_at)
        .bind(created_by)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(OrganizationInvitation {
            id,
            organization_id: org_id.into(),
            code,
            role: role.into(),
            email: email.map(Into::into),
            max_uses,
            use_count: 0,
            created_by: created_by.into(),
            expires_at,
            created_at: Utc::now(),
        })
    }

    async fn get_invitation_by_code(
        &self,
        code: &str,
    ) -> Result<Option<OrganizationInvitation>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, organization_id, code, role, email, max_uses, use_count,
                   created_by, expires_at, created_at
            FROM organization_invitations
            WHERE code = $1
            "#,
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| OrganizationInvitation {
            id: r.get("id"),
            organization_id: r.get("organization_id"),
            code: r.get("code"),
            role: r.get("role"),
            email: r.get("email"),
            max_uses: r.get("max_uses"),
            use_count: r.get("use_count"),
            created_by: r.get("created_by"),
            expires_at: r.get("expires_at"),
            created_at: r.get("created_at"),
        }))
    }

    async fn use_invitation(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE organization_invitations SET use_count = use_count + 1
            WHERE id = $1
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

    async fn delete_invitation(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            DELETE FROM organization_invitations WHERE id = $1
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
}

// ============================================================
// PostgreSQL ProjectStore
// ============================================================

/// PostgreSQL implementation of ProjectStore.
#[derive(Clone)]
pub struct PgProjectStore {
    pool: PgPool,
}

impl PgProjectStore {
    /// Create a new PostgreSQL project store.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProjectStore for PgProjectStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Project>, UserError> {
        let row = sqlx::query(
            r#"
            SELECT id, organization_id, name, description, owner_user_id,
                   is_default, metadata, created_at, updated_at, deleted_at
            FROM projects
            WHERE id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(row.map(|r| Project {
            id: r.get("id"),
            organization_id: r.get("organization_id"),
            name: r.get("name"),
            description: r.get("description"),
            owner_user_id: r.get("owner_user_id"),
            is_default: r.get("is_default"),
            metadata: r.get("metadata"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
            deleted_at: r.get("deleted_at"),
        }))
    }

    async fn create(&self, project: CreateProject) -> Result<Project, UserError> {
        let id = format!("proj_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO projects (id, organization_id, name, description, owner_user_id)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(&id)
        .bind(&project.organization_id)
        .bind(&project.name)
        .bind(&project.description)
        .bind(&project.owner_user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        self.get_by_id(&id)
            .await?
            .ok_or_else(|| UserError::Internal("failed to fetch created project".into()))
    }

    async fn delete(&self, id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            UPDATE projects SET deleted_at = NOW(), updated_at = NOW()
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

    async fn list_by_org(&self, org_id: &str) -> Result<Vec<Project>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, organization_id, name, description, owner_user_id,
                   is_default, metadata, created_at, updated_at, deleted_at
            FROM projects
            WHERE organization_id = $1 AND deleted_at IS NULL
            ORDER BY created_at ASC
            "#,
        )
        .bind(org_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .iter()
            .map(|r| Project {
                id: r.get("id"),
                organization_id: r.get("organization_id"),
                name: r.get("name"),
                description: r.get("description"),
                owner_user_id: r.get("owner_user_id"),
                is_default: r.get("is_default"),
                metadata: r.get("metadata"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
                deleted_at: r.get("deleted_at"),
            })
            .collect())
    }

    async fn get_members(&self, project_id: &str) -> Result<Vec<ProjectMember>, UserError> {
        let rows = sqlx::query(
            r#"
            SELECT id, project_id, user_id, role, invited_by, created_at
            FROM project_members
            WHERE project_id = $1
            "#,
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(rows
            .iter()
            .map(|r| ProjectMember {
                id: r.get("id"),
                project_id: r.get("project_id"),
                user_id: r.get("user_id"),
                role: r.get("role"),
                invited_by: r.get("invited_by"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    async fn add_member(
        &self,
        project_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<ProjectMember, UserError> {
        let id = format!("pm_{}", uuid::Uuid::new_v4());

        sqlx::query(
            r#"
            INSERT INTO project_members (id, project_id, user_id, role)
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(&id)
        .bind(project_id)
        .bind(user_id)
        .bind(role)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(ProjectMember {
            id,
            project_id: project_id.into(),
            user_id: user_id.into(),
            role: role.into(),
            invited_by: None,
            created_at: Utc::now(),
        })
    }

    async fn remove_member(&self, project_id: &str, user_id: &str) -> Result<(), UserError> {
        let result = sqlx::query(
            r#"
            DELETE FROM project_members
            WHERE project_id = $1 AND user_id = $2
            "#,
        )
        .bind(project_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| UserError::Internal(e.to_string()))?;

        if result.rows_affected() == 0 {
            return Err(UserError::NotFound(format!(
                "member {}:{}",
                project_id, user_id
            )));
        }

        Ok(())
    }
}

// ============================================================
// Helper Functions
// ============================================================

fn row_to_user(row: &sqlx::postgres::PgRow) -> User {
    let status_str: String = row.get("status");
    let last_login_ip: Option<String> = row.get("last_login_ip");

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
        status: status_str.parse().unwrap_or_default(),
        failed_login_count: row.get("failed_login_count"),
        locked_until: row.get("locked_until"),
        last_login_at: row.get("last_login_at"),
        last_login_ip: last_login_ip.and_then(|s| s.parse().ok()),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: row.get("deleted_at"),
    }
}

fn row_to_session(row: &sqlx::postgres::PgRow) -> Session {
    let auth_method_str: String = row.get("auth_method");
    let ip_str: Option<String> = row.get("ip_address");

    Session {
        id: row.get("id"),
        user_id: row.get("user_id"),
        token_hash: row.get("token_hash"),
        token_family: row.get("token_family"),
        auth_method: auth_method_str.parse().unwrap_or(AuthMethod::Password),
        organization_id: row.get("organization_id"),
        ip_address: ip_str.and_then(|s| s.parse().ok()),
        user_agent: row.get("user_agent"),
        expires_at: row.get("expires_at"),
        last_active_at: row.get("last_active_at"),
        revoked_at: row.get("revoked_at"),
        created_at: row.get("created_at"),
    }
}

fn row_to_organization(row: &sqlx::postgres::PgRow) -> Organization {
    Organization {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        org_type: OrganizationType::Team, // Default for now
        sso_required: false,
        allowed_email_domains: None,
        security_policy: row.get("security_policy"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        deleted_at: None,
    }
}

// ============================================================
// PgResetTokenStore
// ============================================================

/// PostgreSQL implementation of ResetTokenStore.
#[derive(Clone)]
pub struct PgResetTokenStore {
    pool: sqlx::PgPool,
}

impl PgResetTokenStore {
    pub fn new(pool: sqlx::PgPool) -> Self {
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
        .bind(&token.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create reset token: {}", e)))?;

        Ok(id)
    }

    async fn find_by_hash(&self, hash: &str) -> Result<Option<crate::auth::ResetToken>, AuthError> {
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

        Ok(row.map(|r| crate::auth::ResetToken {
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

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM password_reset_tokens
            WHERE expires_at < NOW() OR used_at IS NOT NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to cleanup tokens: {}", e)))?;

        Ok(result.rows_affected())
    }
}

// ============================================================
// PgPhoneCodeStore
// ============================================================

/// PostgreSQL implementation of PhoneCodeStore.
#[derive(Clone)]
pub struct PgPhoneCodeStore {
    pool: sqlx::PgPool,
}

impl PgPhoneCodeStore {
    pub fn new(pool: sqlx::PgPool) -> Self {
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
        .bind(&code.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to create phone code: {}", e)))?;

        Ok(id)
    }

    async fn find_recent(
        &self,
        phone: &str,
    ) -> Result<Option<crate::auth::phone::PhoneCode>, AuthError> {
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

        Ok(row.map(|r| crate::auth::phone::PhoneCode {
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

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM phone_verification_codes
            WHERE expires_at < NOW() OR verified_at IS NOT NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to cleanup codes: {}", e)))?;

        Ok(result.rows_affected())
    }
}

// ============================================================
// PostgreSQL SocialAccountStore
// ============================================================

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

fn row_to_social_account(row: &sqlx::postgres::PgRow) -> SocialAccount {
    let provider_str: String = row.get("provider");
    SocialAccount {
        id: row.get("id"),
        user_id: row.get("user_id"),
        provider: provider_str.parse().unwrap_or(SocialProvider::Google),
        provider_user_id: row.get("provider_user_id"),
        email: row.get("email"),
        display_name: row.get("display_name"),
        avatar_url: row.get("avatar_url"),
        token_expires_at: None, // Not stored in DB
        raw_profile: row.get("raw_profile"),
        wechat_union_id: row.get("wechat_union_id"),
        last_login_at: row.get("last_login_at"),
        created_at: row.get("created_at"),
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
            return Err(AuthError::SocialLoginFailed("Social account not found".into()));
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

// ============================================================
// PostgreSQL SocialMergeTokenStore
// ============================================================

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

fn row_to_social_merge_token(row: &sqlx::postgres::PgRow) -> SocialMergeToken {
    let provider_str: String = row.get("provider");
    SocialMergeToken {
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
        .bind(&token.expires_at)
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

    async fn cleanup_expired(&self) -> Result<u64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM social_merge_tokens
            WHERE expires_at < NOW() OR used_at IS NOT NULL
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to cleanup tokens: {}", e)))?;

        Ok(result.rows_affected())
    }
}

// ============================================================
// PostgreSQL IdentityProviderStore
// ============================================================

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

fn row_to_identity_provider(row: &sqlx::postgres::PgRow) -> IdentityProvider {
    let protocol_str: String = row.get("protocol");
    let status_str: String = row.get("status");
    let scopes: Option<Vec<String>> = row.get("oidc_scopes");
    let email_domains: Option<Vec<String>> = row.get("email_domains");

    IdentityProvider {
        id: row.get("id"),
        organization_id: row.get("organization_id"),
        name: row.get("name"),
        protocol: protocol_str.parse().unwrap_or(SsoProtocol::Oidc),
        status: status_str.parse().unwrap_or(IdpStatus::Inactive),
        oidc_issuer_url: row.get("oidc_issuer_url"),
        oidc_client_id: row.get("oidc_client_id"),
        oidc_scopes: scopes.unwrap_or_else(|| vec!["openid".into(), "email".into(), "profile".into()]),
        saml_entity_id: row.get("saml_entity_id"),
        saml_sso_url: row.get("saml_sso_url"),
        saml_certificate: row.get("saml_certificate"),
        saml_nameid_format: row.get::<Option<String>, _>("saml_nameid_format")
            .unwrap_or_else(|| "emailAddress".into()),
        saml_sign_requests: row.get::<Option<bool>, _>("saml_sign_requests").unwrap_or(false),
        auto_provision_users: row.get::<Option<bool>, _>("auto_provision_users").unwrap_or(true),
        default_role_id: row.get("default_role_id"),
        email_domains,
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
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

    async fn get_by_organization(&self, organization_id: &str) -> Result<Vec<IdentityProvider>, AuthError> {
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

    async fn get_active_by_organization(&self, organization_id: &str) -> Result<Vec<IdentityProvider>, AuthError> {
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

    async fn update(&self, id: &str, update: UpdateIdentityProvider) -> Result<IdentityProvider, AuthError> {
        // Build dynamic update query
        let mut set_clauses = vec!["updated_at = NOW()".to_string()];
        let mut param_idx = 2; // $1 is id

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
            // param_idx += 1; // last one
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

    async fn set_client_secret(&self, id: &str, encrypted: Vec<u8>, nonce: Vec<u8>) -> Result<(), AuthError> {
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

// ============================================================
// PostgreSQL UserIdentityStore
// ============================================================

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

fn row_to_user_identity(row: &sqlx::postgres::PgRow) -> UserIdentity {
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
            if e.to_string().contains("duplicate key") {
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

    async fn update_profile(&self, id: &str, raw_profile: serde_json::Value) -> Result<(), AuthError> {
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

    async fn delete_by_user_id(&self, user_id: &str) -> Result<u64, AuthError> {
        let result = sqlx::query(
            r#"
            DELETE FROM user_identities WHERE user_id = $1
            "#,
        )
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| AuthError::Internal(format!("Failed to delete identities: {}", e)))?;

        Ok(result.rows_affected())
    }
}
