//! Email and password login service.
//!
//! Handles user authentication via email and password, including:
//! - Account status checks (locked, suspended, deleted)
//! - Password verification with Argon2id
//! - Failed login attempt tracking and account locking
//! - MFA detection and challenge flow
//! - Session creation and JWT generation

use chrono::{Duration, Utc};
use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;

use crate::auth::audit::{AuditContext, AuditService};
use crate::auth::jwt::{JwtService, TokenPair};
use crate::auth::password::PasswordHasher;
use crate::auth::session::SessionService;
use crate::dto::UserInfoDto;
use crate::error::AuthError;
use crate::store::{ListOrgsOptions, MfaTokenData, MfaTokenStore, OrganizationStore, UserStore};
use crate::types::{AuthMethod, User, UserStatus};
use orthic_storage::WorkspaceStore;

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
#[allow(clippy::large_enum_variant)]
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

        /// Refresh token expiration (Unix timestamp).
        refresh_expires_at: i64,

        /// User information.
        user: UserInfoDto,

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

/// Organization information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationInfo {
    pub id: String,
    pub name: String,
    pub role: String,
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

/// API-only login request (no session creation).
///
/// Used for service-to-service authentication or API clients
/// that only need JWT tokens without session tracking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiLoginRequest {
    /// User email address.
    pub email: String,

    /// User password.
    pub password: String,

    /// Optional organization ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
}

/// API-only login response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiLoginResponse {
    /// Access token (short-lived).
    pub access_token: String,

    /// Refresh token (long-lived).
    pub refresh_token: String,

    /// Access token expiration (Unix timestamp).
    pub expires_at: i64,

    /// Refresh token expiration (Unix timestamp).
    pub refresh_expires_at: i64,

    /// Token type (always "Bearer").
    pub token_type: String,

    /// User ID.
    pub user_id: String,

    /// Organization ID (if applicable).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_id: Option<String>,
}

/// Login service.
///
/// Handles email/password authentication with:
/// - Account status validation
/// - Password verification
/// - Failed attempt tracking
/// - MFA detection
/// - Organization selection
/// - Session creation
/// - Audit logging (optional)
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct LoginService {
    user_store: Arc<dyn UserStore>,
    session_service: Arc<SessionService>,
    org_store: Arc<dyn OrganizationStore>,
    mfa_token_store: Arc<dyn MfaTokenStore>,
    password_hasher: Arc<PasswordHasher>,
    /// JWT service for direct token generation (API-only authentication).
    jwt_service: Arc<JwtService>,
    /// workspace store for resolving workspace_id from org_id.
    workspace_store: Arc<WorkspaceStore>,
    /// audit service for logging authentication events.
    audit_service: Arc<AuditService>,
    config: LoginConfig,
}

impl LoginService {
    /// Create a new login service.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        user_store: Arc<dyn UserStore>,
        session_service: Arc<SessionService>,
        org_store: Arc<dyn OrganizationStore>,
        mfa_token_store: Arc<dyn MfaTokenStore>,
        password_hasher: Arc<PasswordHasher>,
        jwt_service: Arc<JwtService>,
        workspace_store: Arc<WorkspaceStore>,
        audit_service: Arc<AuditService>,
        config: LoginConfig,
    ) -> Self {
        Self {
            user_store,
            session_service,
            org_store,
            mfa_token_store,
            password_hasher,
            jwt_service,
            workspace_store,
            audit_service,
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
    ///
    /// # Security
    /// This method is designed to resist timing attacks by always performing
    /// password hashing even when the user doesn't exist.
    pub async fn login(&self, request: LoginRequest) -> Result<LoginResponse, AuthError> {
        debug_!(email = %request.email, "Processing login request");

        // 1. Find user by email
        let user_result = self.user_store.get_by_email(&request.email).await;

        // 2. Get password hash (or use dummy hash for timing attack resistance)
        // We always perform password verification to prevent timing-based user enumeration
        let (user, password_hash) = match user_result {
            Ok(Some(u)) => {
                let hash = self
                    .user_store
                    .get_password_hash(&u.id)
                    .await
                    .ok()
                    .flatten();
                (Some(u), hash)
            }
            Ok(None) | Err(_) => (None, None),
        };

        // Always verify password to make timing consistent, even for non-existent users
        // Use a dummy hash if user doesn't exist or has no password
        // This prevents timing attacks that could reveal whether an email is registered
        let dummy_hash = "$argon2id$v=19$m=19456,t=2,p=1$dummysalt1234567$dummyhashvalue1234567890123456789012345";
        let hash_to_verify = password_hash.as_deref().unwrap_or(dummy_hash);
        let password_valid = self
            .password_hasher
            .verify(&request.password, hash_to_verify)
            .unwrap_or(false);

        // Now handle the user not found case after password verification
        let user = match user {
            Some(u) => u,
            None => {
                // Log failed login for non-existent user
                warn_!(email = %request.email, "Login failed: user not found");
                self.log_login_failed(
                    None,
                    &request.email,
                    &request.ip_address,
                    &request.user_agent,
                    "user_not_found",
                )
                .await;
                return Err(AuthError::InvalidCredentials);
            }
        };

        // 3. Check if password was set (user registered via SSO may not have password)
        if password_hash.is_none() {
            warn_!(user_id = %user.id, email = %user.email, "Login failed: no password set (SSO user)");
            self.log_login_failed(
                Some(&user.id),
                &request.email,
                &request.ip_address,
                &request.user_agent,
                "no_password_set",
            )
            .await;
            return Err(AuthError::InvalidCredentials);
        }

        // 4. Check account status
        if let Err(e) = self.check_account_status(&user) {
            warn_!(user_id = %user.id, status = %user.status, error = ?e, "Login failed: invalid account status");
            self.log_login_failed(
                Some(&user.id),
                &request.email,
                &request.ip_address,
                &request.user_agent,
                &format!("account_status: {:?}", e),
            )
            .await;
            return Err(e);
        }

        // 5. Handle invalid password
        if !password_valid {
            // Increment failed login count and log
            return self
                .handle_failed_login(&user, &request.ip_address, &request.user_agent)
                .await;
        }

        // 6. Reset failed login count on success and record login
        let ip = request.ip_address.as_deref().and_then(|s| s.parse().ok());
        self.user_store
            .record_successful_login(&user.id, ip)
            .await
            .map_err(|_| AuthError::Internal("Failed to record login".into()))?;

        // 7. Check MFA
        if user.mfa_enabled {
            debug_!(user_id = %user.id, "MFA required, creating challenge");
            return self.create_mfa_challenge(&user).await;
        }

        // 8. Create session and return tokens
        self.create_session_and_tokens(
            user,
            request.organization_id,
            request.ip_address,
            request.user_agent,
        )
        .await
    }

    /// API-only authentication (direct JWT issuance without session).
    ///
    /// This method issues JWT tokens directly without creating a session.
    /// Use cases:
    /// - Service-to-service authentication
    /// - API clients that manage their own token lifecycle
    /// - Lightweight authentication without session tracking
    ///
    /// Note: MFA is NOT supported for API login. Users with MFA enabled
    /// must use the regular `login` method.
    ///
    /// # Returns
    /// - `Ok(ApiLoginResponse)` with tokens on success
    /// - `Err(AuthError::MfaRequired)` if user has MFA enabled
    /// - `Err(AuthError::InvalidCredentials)` on authentication failure
    pub async fn api_login(&self, request: ApiLoginRequest) -> Result<ApiLoginResponse, AuthError> {
        debug_!(email = %request.email, "Processing API login request");

        // 1. Find user by email
        let user = self
            .user_store
            .get_by_email(&request.email)
            .await
            .map_err(|_| AuthError::InvalidCredentials)?
            .ok_or(AuthError::InvalidCredentials)?;

        // 2. Check account status
        self.check_account_status(&user)?;

        // 3. Reject if MFA is enabled (API login doesn't support MFA)
        if user.mfa_enabled {
            // API login cannot handle MFA - users must use the standard login flow
            warn_!(user_id = %user.id, "API login rejected: MFA enabled");
            return Err(AuthError::MfaRequired);
        }

        // 4. Verify password
        let password_hash = self
            .user_store
            .get_password_hash(&user.id)
            .await
            .map_err(|_| AuthError::InvalidCredentials)?
            .ok_or(AuthError::InvalidCredentials)?;

        let password_valid = self
            .password_hasher
            .verify(&request.password, &password_hash)
            .map_err(|_| AuthError::InvalidCredentials)?;

        if !password_valid {
            // Increment failed login count but return generic error
            warn_!(user_id = %user.id, "API login failed: invalid password");
            if let Err(e) = self.user_store.increment_failed_logins(&user.id).await {
                warn_!(user_id = %user.id, error = %e, "Failed to increment failed login counter");
            }
            return Err(AuthError::InvalidCredentials);
        }

        // 5. Record successful login
        self.user_store
            .record_successful_login(&user.id, None)
            .await
            .map_err(|_| AuthError::Internal("Failed to record login".into()))?;

        // 6. Determine organization and roles
        let (org_id, roles) = if let Some(ref org_id) = request.organization_id {
            // Verify user is member of the organization
            let members = self
                .org_store
                .get_members(org_id)
                .await
                .map_err(|_| AuthError::Internal("Failed to load members".into()))?;

            let member = members
                .iter()
                .find(|m| m.user_id == user.id)
                .ok_or_else(|| AuthError::Internal("User not member of organization".into()))?;

            (Some(org_id.clone()), vec![member.role_id.clone()])
        } else {
            // Check if user has exactly one organization
            let user_orgs = self
                .org_store
                .list(ListOrgsOptions {
                    user_id: Some(user.id.clone()),
                    limit: 2,
                    ..Default::default()
                })
                .await
                .unwrap_or_default();

            if user_orgs.len() == 1 {
                let org = &user_orgs[0];
                let members = self
                    .org_store
                    .get_members(&org.id)
                    .await
                    .unwrap_or_default();
                let role = members
                    .iter()
                    .find(|m| m.user_id == user.id)
                    .map(|m| m.role_id.clone())
                    .unwrap_or_else(|| "member".to_string());
                (Some(org.id.clone()), vec![role])
            } else {
                (None, vec![])
            }
        };

        // 7. Generate tokens directly (no session)
        // Use a synthetic session ID for token generation
        // Get the default workspace for the organization
        let workspace_id = if let (Some(org), ws_store) = (&org_id, &self.workspace_store) {
            ws_store
                .get_default_workspace(org, &user.id)
                .await
                .ok()
                .flatten()
                .map(|ws| ws.id)
        } else {
            None
        };
        let synthetic_session_id = format!("api_{}", uuid::Uuid::new_v4());
        let token_pair: TokenPair = self
            .jwt_service
            .generate_token_pair(
                &user.id,
                &user.email,
                org_id.as_deref(),
                workspace_id.as_deref(),
                roles,
                &synthetic_session_id,
            )
            .map_err(|e| AuthError::Internal(format!("Token generation failed: {}", e)))?;

        info_!(user_id = %user.id, org_id = ?org_id, "API login successful");
        Ok(ApiLoginResponse {
            access_token: token_pair.access_token.token,
            refresh_token: token_pair.refresh_token.token,
            expires_at: token_pair.access_token.expires_at,
            refresh_expires_at: token_pair.refresh_token.expires_at,
            token_type: "Bearer".to_string(),
            user_id: user.id,
            organization_id: org_id,
        })
    }

    /// Check if account is in valid state for login.
    fn check_account_status(&self, user: &User) -> Result<(), AuthError> {
        // Check deleted
        if user.deleted_at.is_some() {
            return Err(AuthError::InvalidCredentials); // Don't leak user deletion
        }

        // Check temporary lock first (from failed attempts or manual lock)
        // This applies regardless of status
        if let Some(locked_until) = user.locked_until {
            if Utc::now() < locked_until {
                return Err(AuthError::AccountLocked(locked_until));
            }
        }

        // Check user status
        match user.status.as_str() {
            s if s == UserStatus::Suspended.as_str() => return Err(AuthError::AccountSuspended),
            s if s == UserStatus::Pending.as_str() => {
                return Err(AuthError::AccountNotActivated(
                    "Email verification required".into(),
                ))
            }
            s if s == UserStatus::Locked.as_str() => {
                // Permanently locked (no expiration time)
                // If locked_until was set, it would have been caught above
                return Err(AuthError::AccountLocked(Utc::now()));
            }
            _ => {} // Active or unknown status - allow
        }

        Ok(())
    }

    /// Handle failed login attempt.
    async fn handle_failed_login(
        &self,
        user: &User,
        ip_address: &Option<String>,
        user_agent: &Option<String>,
    ) -> Result<LoginResponse, AuthError> {
        warn_!(user_id = %user.id, "Login failed: invalid password");

        // Log failed login attempt
        self.log_login_failed(
            Some(&user.id),
            &user.email,
            ip_address,
            user_agent,
            "invalid_password",
        )
        .await;

        // Increment failed login count
        let new_count = self
            .user_store
            .increment_failed_logins(&user.id)
            .await
            .map_err(|_| AuthError::Internal("Failed to update login count".into()))?;

        // Lock account if max attempts exceeded
        if new_count >= self.config.max_failed_attempts as i32 {
            let locked_until = Utc::now() + self.config.lockout_duration;

            warn_!(user_id = %user.id, failed_attempts = new_count, locked_until = %locked_until, "Account locked due to max failed attempts");

            // Lock account until the specified time
            // This sets both locked_until and status=Locked
            self.user_store
                .lock_until(&user.id, locked_until)
                .await
                .map_err(|_| AuthError::Internal("Failed to lock account".into()))?;

            // Log account locked event
            self.log_account_locked(&user.id, ip_address, user_agent)
                .await;

            return Err(AuthError::AccountLocked(locked_until));
        }

        Err(AuthError::InvalidCredentials)
    }

    /// Create MFA challenge for user.
    async fn create_mfa_challenge(&self, user: &User) -> Result<LoginResponse, AuthError> {
        debug_!(user_id = %user.id, "Creating MFA challenge");

        // Generate temporary MFA token
        let mfa_token = format!("mfa_{}", uuid::Uuid::new_v4());

        // Determine available MFA methods
        let mut methods = Vec::new();
        if user.mfa_enabled {
            methods.push("totp".to_string());
        }

        // Store MFA token temporarily
        let ttl = std::time::Duration::from_secs(self.config.mfa_token_ttl.num_seconds() as u64);
        let token_data = MfaTokenData {
            user_id: user.id.clone(),
            email: user.email.clone(),
            methods: methods.clone(),
            created_at: Instant::now(),
            ttl,
        };
        self.mfa_token_store.store(&mfa_token, token_data).await?;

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
        debug_!(user_id = %user.id, org_id = ?organization_id, "Creating session and tokens");

        // Get user's organizations
        let user_orgs = self
            .org_store
            .list(ListOrgsOptions {
                user_id: Some(user.id.clone()),
                limit: 100,
                ..Default::default()
            })
            .await
            .map_err(|_| AuthError::Internal("Failed to load organizations".into()))?;

        // Determine which organization to use
        let (selected_org_id, org_info) = if let Some(ref org_id) = organization_id {
            // User specified an organization
            let org = user_orgs
                .iter()
                .find(|o| o.id == *org_id)
                .ok_or_else(|| AuthError::Internal("Organization not found".into()))?;

            // Get user's role in this organization
            let members = self
                .org_store
                .get_members(&org.id)
                .await
                .map_err(|_| AuthError::Internal("Failed to load members".into()))?;
            let member = members
                .iter()
                .find(|m| m.user_id == user.id)
                .ok_or_else(|| AuthError::Internal("User not member of org".into()))?;

            (
                Some(org.id.clone()),
                Some(OrganizationInfo {
                    id: org.id.clone(),
                    name: org.name.clone(),
                    role: member.role_id.clone(),
                }),
            )
        } else if user_orgs.len() == 1 {
            // User belongs to exactly one organization - use it automatically
            let org = &user_orgs[0];
            let members = self
                .org_store
                .get_members(&org.id)
                .await
                .map_err(|_| AuthError::Internal("Failed to load members".into()))?;
            let member = members
                .iter()
                .find(|m| m.user_id == user.id)
                .ok_or_else(|| AuthError::Internal("User not member of org".into()))?;

            (
                Some(org.id.clone()),
                Some(OrganizationInfo {
                    id: org.id.clone(),
                    name: org.name.clone(),
                    role: member.role_id.clone(),
                }),
            )
        } else if user_orgs.len() > 1 {
            // User belongs to multiple organizations - require selection
            let org_infos: Vec<OrganizationInfo> = {
                let mut infos = Vec::new();
                for org in &user_orgs {
                    let members = self
                        .org_store
                        .get_members(&org.id)
                        .await
                        .unwrap_or_default();
                    let role = members
                        .iter()
                        .find(|m| m.user_id == user.id)
                        .map(|m| m.role_id.clone())
                        .unwrap_or_else(|| "member".to_string());
                    infos.push(OrganizationInfo {
                        id: org.id.clone(),
                        name: org.name.clone(),
                        role,
                    });
                }
                infos
            };

            // Generate selection token and return
            debug_!(user_id = %user.id, org_count = org_infos.len(), "Multiple organizations, requiring selection");
            let selection_token = format!("sel_{}", uuid::Uuid::new_v4());
            return Ok(LoginResponse::OrgSelectionRequired {
                selection_token,
                organizations: org_infos,
                expires_at: (Utc::now() + self.config.mfa_token_ttl).timestamp(),
            });
        } else {
            // User has no organizations
            (None, None)
        };

        // Get user roles for the selected organization
        let roles = if let Some(ref org_id) = selected_org_id {
            let members = self.org_store.get_members(org_id).await.unwrap_or_default();
            members
                .iter()
                .find(|m| m.user_id == user.id)
                .map(|m| vec![m.role_id.clone()])
                .unwrap_or_default()
        } else {
            vec![]
        };

        // Create session
        let (_session, token_pair) = self
            .session_service
            .create_session(
                &user.id,
                &user.email,
                selected_org_id.as_deref(),
                roles,
                AuthMethod::Password,
                ip_address.as_deref().and_then(|ip| ip.parse().ok()),
                user_agent.clone(),
            )
            .await?;

        // Log successful login (best effort, don't fail on audit error)
        self.log_login_success(&user.id, &ip_address, &user_agent, &org_info)
            .await;

        info_!(user_id = %user.id, org_id = ?selected_org_id, "Login successful");
        Ok(LoginResponse::Success {
            access_token: token_pair.access_token.token,
            refresh_token: token_pair.refresh_token.token,
            expires_at: token_pair.access_token.expires_at,
            refresh_expires_at: token_pair.refresh_token.expires_at,
            user: UserInfoDto::from(&user),
            organization: org_info,
        })
    }

    // =========================================================================
    // Audit Logging Helpers
    // =========================================================================

    /// Log a successful login event (best effort).
    async fn log_login_success(
        &self,
        user_id: &str,
        ip_address: &Option<String>,
        user_agent: &Option<String>,
        organization: &Option<OrganizationInfo>,
    ) {
        let ctx = AuditContext::new()
            .with_ip_str(ip_address.as_deref())
            .with_user_agent(user_agent.clone())
            .with_org(organization.as_ref().map(|o| o.id.clone()));

        let details = serde_json::json!({
            "method": "password",
            "organization_id": organization.as_ref().map(|o| &o.id),
        });

        if let Err(e) = self
            .audit_service
            .log_login_success(user_id, &ctx, details)
            .await
        {
            warn_!(user_id = %user_id, error = %e, "failed to write login success audit log");
        }
    }

    /// Log a failed login event (best effort).
    async fn log_login_failed(
        &self,
        user_id: Option<&str>,
        email: &str,
        ip_address: &Option<String>,
        user_agent: &Option<String>,
        reason: &str,
    ) {
        let ctx = AuditContext::new()
            .with_ip_str(ip_address.as_deref())
            .with_user_agent(user_agent.clone());

        let details = serde_json::json!({
            "method": "password",
            "email": email,
            "reason": reason,
        });

        if let Err(e) = self
            .audit_service
            .log_login_failed(user_id, &ctx, details)
            .await
        {
            warn_!(email = %email, error = %e, "failed to write login failed audit log");
        }
    }

    /// Log account locked event (best effort).
    async fn log_account_locked(
        &self,
        user_id: &str,
        ip_address: &Option<String>,
        user_agent: &Option<String>,
    ) {
        let ctx = AuditContext::new()
            .with_ip_str(ip_address.as_deref())
            .with_user_agent(user_agent.clone());

        if let Err(e) = self
            .audit_service
            .log_user_locked(user_id, &ctx, "max_failed_attempts", None)
            .await
        {
            warn_!(user_id = %user_id, error = %e, "failed to write account locked audit log");
        }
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
            mfa_secret: None,
            status: UserStatus::Active.to_string(),
            failed_login_count: 0,
            locked_until: None,
            last_login_at: None,
            last_login_ip: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            deleted_at: None,
        };

        let info = UserInfoDto::from(&user);
        assert_eq!(info.id, "usr_123");
        assert_eq!(info.email, "test@example.com");
        assert_eq!(info.display_name, Some("Test User".to_string()));
        assert_eq!(
            info.avatar_url,
            Some("https://example.com/avatar.jpg".to_string())
        );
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

    // Integration tests are in tests/test_login_service.rs
}
