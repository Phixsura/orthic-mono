//! User storage trait.

use async_trait::async_trait;

use crate::error::UserError;
use crate::types::{CreateUser, UpdateUser, User, UserStatus};

/// Options for listing users.
#[derive(Debug, Clone, Default)]
pub struct ListUsersOptions {
    /// Filter by organization membership.
    pub organization_id: Option<String>,

    /// Filter by status.
    pub status: Option<UserStatus>,

    /// Search by email or display name.
    pub search: Option<String>,

    /// Pagination offset.
    pub offset: i64,

    /// Pagination limit.
    pub limit: i64,
}

/// User storage trait.
#[async_trait]
pub trait UserStore: Send + Sync {
    /// Get a user by ID.
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, UserError>;

    /// Get a user by email.
    async fn get_by_email(&self, email: &str) -> Result<Option<User>, UserError>;

    /// Get a user by phone number.
    async fn get_by_phone(&self, phone: &str) -> Result<Option<User>, UserError>;

    /// Create a new user.
    async fn create(&self, user: CreateUser) -> Result<User, UserError>;

    /// Update a user.
    async fn update(&self, id: &str, update: UpdateUser) -> Result<User, UserError>;

    /// Soft delete a user.
    async fn delete(&self, id: &str) -> Result<(), UserError>;

    /// List users with options.
    async fn list(&self, options: ListUsersOptions) -> Result<Vec<User>, UserError>;

    /// Count users matching options.
    async fn count(&self, options: ListUsersOptions) -> Result<i64, UserError>;

    /// Get user password hash.
    async fn get_password_hash(&self, id: &str) -> Result<Option<String>, UserError>;

    /// Update user password hash.
    async fn update_password(&self, id: &str, password_hash: &str) -> Result<(), UserError>;

    /// Update user status.
    async fn update_status(&self, id: &str, status: UserStatus) -> Result<(), UserError>;

    /// Increment failed login count.
    async fn increment_failed_logins(&self, id: &str) -> Result<i32, UserError>;

    /// Reset failed login count and update last login.
    async fn record_successful_login(
        &self,
        id: &str,
        ip: Option<std::net::IpAddr>,
    ) -> Result<(), UserError>;

    /// Lock user account until a specific time.
    async fn lock_until(
        &self,
        id: &str,
        until: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), UserError>;

    /// Unlock user account.
    async fn unlock(&self, id: &str) -> Result<(), UserError>;

    /// Verify user's email.
    async fn verify_email(&self, id: &str) -> Result<(), UserError>;

    /// Verify user's phone.
    async fn verify_phone(&self, id: &str) -> Result<(), UserError>;

    // MFA methods

    /// Enable MFA for user with secret and recovery codes.
    async fn enable_mfa(
        &self,
        id: &str,
        secret: &str,
        recovery_code_hashes: &[String],
    ) -> Result<(), UserError>;

    /// Get MFA secret for user.
    async fn get_mfa_secret(&self, id: &str) -> Result<Option<String>, UserError>;

    /// Disable MFA for user.
    async fn disable_mfa(&self, id: &str) -> Result<(), UserError>;

    /// Use a recovery code (returns true if code was valid and used).
    async fn use_recovery_code(&self, user_id: &str, code_hash: &str) -> Result<bool, UserError>;

    /// Count remaining recovery codes.
    async fn count_recovery_codes(&self, user_id: &str) -> Result<usize, UserError>;

    /// Replace all recovery codes with new ones.
    async fn replace_recovery_codes(
        &self,
        user_id: &str,
        code_hashes: &[String],
    ) -> Result<(), UserError>;
}

/// Extension methods for UserStore.
#[async_trait]
pub trait UserStoreExt: UserStore {
    /// Get a user by ID, returning error if not found.
    async fn get_by_id_or_error(&self, id: &str) -> Result<User, UserError> {
        self.get_by_id(id)
            .await?
            .ok_or_else(|| UserError::NotFound(id.into()))
    }

    /// Get a user by email, returning error if not found.
    async fn get_by_email_or_error(&self, email: &str) -> Result<User, UserError> {
        self.get_by_email(email)
            .await?
            .ok_or_else(|| UserError::NotFound(email.into()))
    }
}

// Blanket implementation
impl<T: UserStore> UserStoreExt for T {}
