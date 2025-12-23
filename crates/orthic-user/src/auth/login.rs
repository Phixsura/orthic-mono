//! Email and password login service.
//!
//! Handles user authentication via email and password, including:
//! - Account status checks (locked, suspended, deleted)
//! - Password verification with Argon2id
//! - Failed login attempt tracking and account locking
//! - MFA detection and challenge flow
//! - Session creation and JWT generation

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::auth::jwt::JwtService;
use crate::auth::password::PasswordHasher;
use crate::auth::session::SessionService;
use crate::error::AuthError;
use crate::store::{SessionStore, UserStore};
use crate::types::{AuthMethod, User, UserStatus};

/// Login request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    /// User email address.
    pub email: String,

    /// User password (plain text, will be verified with Argon2id).
    pub password: String,

    /// Optional organization ID to login to.
    /// If not provided and user belongs to multiple orgs, will require org selection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,

    /// Client IP address (for audit logs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip_address: Option<String>,

    /// Client user agent (for audit logs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
}

/// Login response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status")]
pub enum LoginResponse {
    /// Login successful, tokens issued.
    #[serde(rename = "success")]
    Success {
        /// Access token (short-lived).
        access_token: String,

        /// Refresh token (long-lived).
        refresh_token: String,

        /// Access token expiration (Unix timestamp).
        expires_at: i64,

        /// User information.
        user: UserInfo,

        /// Selected organization (if applicable).
        #[serde(skip_serializing_if = "Option::is_none")]
        organization: Option<OrganizationInfo>,
    },

    /// MFA required (second factor authentication needed).
    #[serde(rename = "mfa_required")]
    MfaRequired {
        /// Temporary MFA token (used for MFA verification).
        mfa_token: String,

        /// Available MFA methods.
        methods: Vec<String>,

        /// MFA token expiration (Unix timestamp).
        expires_at: i64,
    },

    /// Organization selection required (user belongs to multiple orgs).
    #[serde(rename = "org_selection_required")]
    OrgSelectionRequired {
        /// Temporary token for org selection.
        selection_token: String,

        /// Available organizations.
        organizations: Vec<OrganizationInfo>,

        /// Token expiration (Unix timestamp).
        expires_at: i64,
    },
}

/// User information returned in login response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub id: String,
    pub email: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

/// Organization information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationInfo {
    pub id: String,
    pub name: String,
    pub role: String,
}

impl From<&User> for UserInfo {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.clone(),
            email: user.email.clone(),
            display_name: user.display_name.clone(),
            avatar_url: user.avatar_url.clone(),
        }
    }
}

/// Login service configuration.
#[derive(Debug, Clone)]
pub struct LoginConfig {
    /// Maximum failed login attempts before account lockout.
    pub max_failed_attempts: u32,

    /// Account lockout duration after max failed attempts.
    pub lockout_duration: Duration,

    /// MFA token expiration duration.
    pub mfa_token_ttl: Duration,
}

impl Default for LoginConfig {
    fn default() -> Self {
        Self {
            max_failed_attempts: 5,
            lockout_duration: Duration::minutes(15),
            mfa_token_ttl: Duration::minutes(5),
        }
    }
}

/// Login service.
///
/// Handles email/password authentication with:
/// - Account status validation
/// - Password verification
/// - Failed attempt tracking
/// - MFA detection
/// - Session creation
pub struct LoginService<U: UserStore, S: SessionStore> {
    user_store: Arc<U>,
    session_service: Arc<SessionService<S>>,
    password_hasher: Arc<PasswordHasher>,
    jwt_service: Arc<JwtService>,
    config: LoginConfig,
}

impl<U: UserStore, S: SessionStore> LoginService<U, S> {
    /// Create a new login service.
    pub fn new(
        user_store: Arc<U>,
        session_service: Arc<SessionService<S>>,
        password_hasher: Arc<PasswordHasher>,
        jwt_service: Arc<JwtService>,
        config: LoginConfig,
    ) -> Self {
        Self {
            user_store,
            session_service,
            password_hasher,
            jwt_service,
            config,
        }
    }

    /// Authenticate user with email and password.
    ///
    /// Returns:
    /// - `Success` with tokens if login succeeds
    /// - `MfaRequired` if user has MFA enabled
    /// - `OrgSelectionRequired` if user belongs to multiple orgs
    /// - `Err` if authentication fails
    pub async fn login(&self, request: LoginRequest) -> Result<LoginResponse, AuthError> {
        // 1. Find user by email
        let user = self
            .user_store
            .get_by_email(&request.email)
            .await
            .map_err(|_| AuthError::InvalidCredentials)?
            .ok_or(AuthError::InvalidCredentials)?; // Don't leak user existence

        // 2. Check account status
        self.check_account_status(&user)?;

        // 3. Get password hash and verify
        let password_hash = self
            .user_store
            .get_password_hash(&user.id)
            .await
            .map_err(|_| AuthError::InvalidCredentials)?
            .ok_or(AuthError::InvalidCredentials)?; // User has no password set

        let password_valid = self
            .password_hasher
            .verify(&request.password, &password_hash)
            .map_err(|_| AuthError::InvalidCredentials)?;

        if !password_valid {
            // Increment failed login count
            return self.handle_failed_login(&user).await;
        }

        // 4. Reset failed login count on success and record login
        let ip = request.ip_address.as_deref().and_then(|s| s.parse().ok());
        self.user_store
            .record_successful_login(&user.id, ip)
            .await
            .map_err(|_| AuthError::Internal("Failed to record login".into()))?;

        // 5. Check MFA
        if user.mfa_enabled {
            return self.create_mfa_challenge(&user).await;
        }

        // 6. Create session and return tokens
        self.create_session_and_tokens(user, request.organization_id, request.ip_address, request.user_agent)
            .await
    }

    /// Check if account is in valid state for login.
    fn check_account_status(&self, user: &User) -> Result<(), AuthError> {
        // Check deleted
        if user.deleted_at.is_some() {
            return Err(AuthError::InvalidCredentials); // Don't leak user deletion
        }

        // Check status
        match user.status {
            UserStatus::Suspended => return Err(AuthError::AccountSuspended),
            UserStatus::Pending => {
                return Err(AuthError::AccountNotActivated(
                    "Email verification required".into(),
                ))
            }
            UserStatus::Active => {}
            UserStatus::Locked => {
                // Check if lock has expired
                if let Some(locked_until) = user.locked_until {
                    if Utc::now() < locked_until {
                        return Err(AuthError::AccountLocked(locked_until));
                    }
                }
            }
        }

        // Check temporary lock (from failed attempts)
        if let Some(locked_until) = user.locked_until {
            if Utc::now() < locked_until {
                return Err(AuthError::AccountLocked(locked_until));
            }
        }

        Ok(())
    }

    /// Handle failed login attempt.
    async fn handle_failed_login(&self, user: &User) -> Result<LoginResponse, AuthError> {
        // Increment failed login count
        let new_count = self
            .user_store
            .increment_failed_logins(&user.id)
            .await
            .map_err(|_| AuthError::Internal("Failed to update login count".into()))?;

        // Lock account if max attempts exceeded
        if new_count >= self.config.max_failed_attempts as i32 {
            let locked_until = Utc::now() + self.config.lockout_duration;

            // Update status to Locked
            self.user_store
                .update_status(&user.id, UserStatus::Locked)
                .await
                .map_err(|_| AuthError::Internal("Failed to lock account".into()))?;

            return Err(AuthError::AccountLocked(locked_until));
        }

        Err(AuthError::InvalidCredentials)
    }

    /// Create MFA challenge for user.
    async fn create_mfa_challenge(&self, user: &User) -> Result<LoginResponse, AuthError> {
        // Generate temporary MFA token
        let mfa_token = format!("mfa_{}", uuid::Uuid::new_v4());

        // Determine available MFA methods
        let mut methods = Vec::new();
        if user.mfa_enabled {
            methods.push("totp".to_string());
        }

        // TODO: Store MFA token temporarily (Redis or short-lived session)
        // For now, just return it

        Ok(LoginResponse::MfaRequired {
            mfa_token,
            methods,
            expires_at: (Utc::now() + self.config.mfa_token_ttl).timestamp(),
        })
    }

    /// Create session and generate tokens.
    async fn create_session_and_tokens(
        &self,
        user: User,
        organization_id: Option<String>,
        ip_address: Option<String>,
        user_agent: Option<String>,
    ) -> Result<LoginResponse, AuthError> {
        // TODO: Handle organization selection if user belongs to multiple orgs
        // For now, use provided org_id or None

        // Create session
        let (_session, token_pair) = self
            .session_service
            .create_session(
                &user.id,
                &user.email,
                organization_id.as_deref(),
                vec![], // TODO: Load user roles
                AuthMethod::Password,
                ip_address.as_deref().and_then(|ip| ip.parse().ok()),
                user_agent,
            )
            .await?;

        Ok(LoginResponse::Success {
            access_token: token_pair.access_token.token,
            refresh_token: token_pair.refresh_token.token,
            expires_at: token_pair.access_token.expires_at,
            user: UserInfo::from(&user),
            organization: None, // TODO: Load organization info
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::UserStatus;

    #[test]
    fn test_login_config_default() {
        let config = LoginConfig::default();
        assert_eq!(config.max_failed_attempts, 5);
        assert_eq!(config.lockout_duration.num_minutes(), 15);
        assert_eq!(config.mfa_token_ttl.num_minutes(), 5);
    }

    #[test]
    fn test_user_info_from_user() {
        let user = User {
            id: "usr_123".to_string(),
            email: "test@example.com".to_string(),
            email_verified: true,
            display_name: Some("Test User".to_string()),
            avatar_url: Some("https://example.com/avatar.jpg".to_string()),
            locale: "en-US".to_string(),
            phone: None,
            phone_verified: false,
            mfa_enabled: false,
            status: UserStatus::Active,
            failed_login_count: 0,
            locked_until: None,
            last_login_at: None,
            last_login_ip: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            deleted_at: None,
        };

        let info = UserInfo::from(&user);
        assert_eq!(info.id, "usr_123");
        assert_eq!(info.email, "test@example.com");
        assert_eq!(info.display_name, Some("Test User".to_string()));
        assert_eq!(info.avatar_url, Some("https://example.com/avatar.jpg".to_string()));
    }

    #[test]
    fn test_login_request_serialization() {
        let request = LoginRequest {
            email: "user@example.com".to_string(),
            password: "password123".to_string(),
            organization_id: Some("org_123".to_string()),
            ip_address: Some("192.168.1.1".to_string()),
            user_agent: Some("Mozilla/5.0".to_string()),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("user@example.com"));
        assert!(json.contains("password123"));
    }

    // TODO: Add integration tests with MockUserStore
}
