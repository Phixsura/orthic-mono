//! Social login HTTP handlers.
//!
//! Framework-agnostic handlers for social login endpoints.
//! These can be integrated into any web framework (axum, actix, etc.).

use std::sync::Arc;
use std::time::{Duration, Instant};

use orthic_telemetry::{debug_, info_, warn_};
use serde::{Deserialize, Serialize};

use super::{AccountLinkResult, OAuthTokens, SocialLoginProvider, SocialProfile};
use crate::auth::{JwtService, TokenPair};
use crate::error::AuthError;
use crate::store::{
    OAuthStateData, OAuthStateStore, SessionStore, SocialAccountStore, SocialMergeTokenStore,
    UserStore,
};
use crate::types::{AuthMethod, SocialProvider};

// ============================================================
// Configuration
// ============================================================

/// Social login handler configuration.
#[derive(Debug, Clone)]
pub struct SocialHandlerConfig {
    /// OAuth state TTL (default: 10 minutes).
    pub state_ttl: Duration,

    /// Frontend callback URL template.
    /// Use `{provider}` as placeholder for provider name.
    /// Example: `https://example.com/auth/social/{provider}/complete`
    pub frontend_callback_url: String,

    /// Whether to return tokens in URL fragment (for SPAs).
    pub use_fragment_tokens: bool,
}

impl Default for SocialHandlerConfig {
    fn default() -> Self {
        Self {
            state_ttl: Duration::from_secs(600), // 10 minutes
            frontend_callback_url: "/auth/social/{provider}/complete".to_string(),
            use_fragment_tokens: true,
        }
    }
}

// ============================================================
// Request/Response Types
// ============================================================

/// Request to initiate social login.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitiateLoginRequest {
    /// URL to redirect to after successful login.
    pub redirect_url: Option<String>,
}

/// Response from initiating social login.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitiateLoginResponse {
    /// Authorization URL to redirect user to.
    pub authorization_url: String,

    /// State token (for verification).
    pub state: String,
}

/// OAuth callback parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallbackParams {
    /// Authorization code from provider.
    pub code: String,

    /// State token for CSRF verification.
    pub state: String,

    /// Error from provider (if any).
    pub error: Option<String>,

    /// Error description from provider.
    pub error_description: Option<String>,
}

/// Response from OAuth callback.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum CallbackResponse {
    /// Login successful.
    Success {
        /// JWT access token.
        access_token: String,

        /// JWT refresh token.
        refresh_token: String,

        /// Token expiration in seconds.
        expires_in: u64,

        /// Whether this is a new user.
        is_new_user: bool,

        /// URL to redirect to.
        redirect_url: Option<String>,
    },

    /// Account merge required.
    MergeRequired {
        /// Merge token.
        merge_token: String,

        /// Existing user's email.
        existing_email: String,

        /// Provider name.
        provider: String,
    },

    /// Login failed.
    Error {
        /// Error code.
        code: String,

        /// Error message.
        message: String,
    },
}

/// Request to confirm account merge.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmMergeRequest {
    /// Merge token received from the MergeRequired callback response.
    pub merge_token: String,
}

/// Response from confirming account merge.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ConfirmMergeResponse {
    /// Merge successful.
    Success {
        access_token: String,
        refresh_token: String,
        expires_in: u64,
    },

    /// Merge failed.
    Error { code: String, message: String },
}

/// Request to unlink a social account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlinkRequest {
    /// Provider to unlink.
    pub provider: SocialProvider,

    /// Password for identity verification (required if user has a password).
    #[serde(default)]
    pub password: Option<String>,
}

/// Response from unlinking a social account.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UnlinkResponse {
    /// Unlink successful.
    Success,

    /// Unlink failed.
    Error { code: String, message: String },
}

/// Linked social account info (for display).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkedAccountInfo {
    /// Provider name.
    pub provider: SocialProvider,

    /// Display name from provider.
    pub display_name: Option<String>,

    /// Avatar URL from provider.
    pub avatar_url: Option<String>,

    /// Email from provider.
    pub email: Option<String>,

    /// When the account was linked.
    pub linked_at: String,

    /// Last login via this provider.
    pub last_login_at: Option<String>,
}

// ============================================================
// Social Login Handler
// ============================================================

/// Social login HTTP handler.
///
/// Provides framework-agnostic methods for handling social login HTTP requests.
pub struct SocialLoginHandler<U, S, M, O>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
    O: OAuthStateStore,
{
    service: super::SocialLoginService<U, S, M>,
    state_store: Arc<O>,
    jwt_service: Arc<JwtService>,
    config: SocialHandlerConfig,
    providers: std::collections::HashMap<SocialProvider, Arc<dyn SocialLoginProvider>>,
}

impl<U, S, M, O> SocialLoginHandler<U, S, M, O>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
    O: OAuthStateStore,
{
    /// Create a new social login handler.
    pub fn new(
        service: super::SocialLoginService<U, S, M>,
        state_store: Arc<O>,
        jwt_service: Arc<JwtService>,
        config: SocialHandlerConfig,
    ) -> Self {
        Self {
            service,
            state_store,
            jwt_service,
            config,
            providers: std::collections::HashMap::new(),
        }
    }

    /// Register a social login provider.
    pub fn register_provider(&mut self, provider: Arc<dyn SocialLoginProvider>) {
        self.providers.insert(provider.provider(), provider);
    }

    /// Get a registered provider.
    fn get_provider(
        &self,
        provider: SocialProvider,
    ) -> Result<&Arc<dyn SocialLoginProvider>, AuthError> {
        self.providers.get(&provider).ok_or_else(|| {
            AuthError::SocialLoginFailed(format!("Provider {:?} not configured", provider))
        })
    }

    /// Initiate social login.
    ///
    /// Returns an authorization URL to redirect the user to.
    pub async fn initiate_login(
        &self,
        provider: SocialProvider,
        request: InitiateLoginRequest,
    ) -> Result<InitiateLoginResponse, AuthError> {
        debug_!(provider = %provider.as_str(), redirect_url = ?request.redirect_url, "Initiating social login");
        let oauth_provider = self.get_provider(provider)?;

        // Generate state and nonce
        let state = generate_random_string(32);
        let nonce = generate_random_string(32);

        // Store state for verification
        let state_data = OAuthStateData {
            provider,
            nonce: Some(nonce.clone()),
            redirect_url: request.redirect_url,
            created_at: Instant::now(),
            ttl: self.config.state_ttl,
        };

        self.state_store.store(&state, state_data).await?;

        // Generate authorization URL
        let authorization_url = oauth_provider.authorization_url(&state, Some(&nonce));

        info_!(provider = %provider.as_str(), "Social login initiated, redirecting to provider");
        Ok(InitiateLoginResponse {
            authorization_url,
            state,
        })
    }

    /// Handle OAuth callback.
    ///
    /// This is called when the OAuth provider redirects back to our callback URL.
    pub async fn handle_callback(
        &self,
        provider: SocialProvider,
        params: CallbackParams,
        session_store: &Arc<impl SessionStore>,
        ip_address: Option<std::net::IpAddr>,
        user_agent: Option<String>,
    ) -> Result<CallbackResponse, AuthError> {
        debug_!(provider = %provider.as_str(), "Processing social login callback");

        // Check for OAuth errors
        if let Some(error) = params.error.clone() {
            let message = params
                .error_description
                .clone()
                .unwrap_or_else(|| error.clone());
            warn_!(provider = %provider.as_str(), error = %error, "OAuth callback error from provider");
            return Ok(CallbackResponse::Error {
                code: error,
                message,
            });
        }

        // Verify state
        let state_data = self
            .state_store
            .get_and_remove(&params.state)
            .await?
            .ok_or_else(|| {
                warn_!(provider = %provider.as_str(), "Invalid or expired OAuth state token");
                AuthError::SocialLoginFailed("Invalid or expired state token".into())
            })?;

        // Verify provider matches
        if state_data.provider != provider {
            warn_!(expected = %state_data.provider.as_str(), actual = %provider.as_str(), "OAuth provider mismatch");
            return Err(AuthError::SocialLoginFailed("Provider mismatch".into()));
        }

        // Get provider
        let oauth_provider = self.get_provider(provider)?;

        // Exchange code for tokens
        let tokens = oauth_provider.exchange_code(&params.code).await?;

        // Get user profile (with nonce verification for OIDC providers)
        let profile = self
            .get_profile(
                oauth_provider.as_ref(),
                &tokens,
                state_data.nonce.as_deref(),
            )
            .await?;

        // Process the login
        let result = self.service.process_callback(&profile).await?;

        // Handle result
        match result {
            AccountLinkResult::LoggedIn {
                user_id,
                is_new_user,
            } => {
                // Create session and tokens
                let token_pair = self
                    .create_session_and_tokens(
                        &user_id,
                        &profile.email.clone().unwrap_or_default(),
                        session_store,
                        ip_address,
                        user_agent,
                    )
                    .await?;

                // Calculate expires_in from expires_at
                let now = chrono::Utc::now().timestamp();
                let expires_in = (token_pair.access_token.expires_at - now).max(0) as u64;

                info_!(user_id = %user_id, provider = %provider.as_str(), is_new_user = is_new_user, "Social login successful");
                Ok(CallbackResponse::Success {
                    access_token: token_pair.access_token.token,
                    refresh_token: token_pair.refresh_token.token,
                    expires_in,
                    is_new_user,
                    redirect_url: state_data.redirect_url,
                })
            }

            AccountLinkResult::Created { user_id } => {
                // Create session and tokens
                let token_pair = self
                    .create_session_and_tokens(
                        &user_id,
                        &profile.email.clone().unwrap_or_default(),
                        session_store,
                        ip_address,
                        user_agent,
                    )
                    .await?;

                // Calculate expires_in from expires_at
                let now = chrono::Utc::now().timestamp();
                let expires_in = (token_pair.access_token.expires_at - now).max(0) as u64;

                info_!(user_id = %user_id, provider = %provider.as_str(), "New user created via social login");
                Ok(CallbackResponse::Success {
                    access_token: token_pair.access_token.token,
                    refresh_token: token_pair.refresh_token.token,
                    expires_in,
                    is_new_user: true,
                    redirect_url: state_data.redirect_url,
                })
            }

            AccountLinkResult::MergeRequired {
                existing_email,
                merge_token,
                ..
            } => {
                debug_!(provider = %provider.as_str(), existing_email = %existing_email, "Merge required for social login");
                Ok(CallbackResponse::MergeRequired {
                    merge_token,
                    existing_email,
                    provider: provider.to_string(),
                })
            }

            AccountLinkResult::AlreadyLinked { .. } => {
                warn_!(provider = %provider.as_str(), "Social login failed: account already linked to another user");
                Ok(CallbackResponse::Error {
                    code: "already_linked".to_string(),
                    message: format!(
                        "This {} account is already linked to another user",
                        provider
                    ),
                })
            }

            AccountLinkResult::EmailConflict { existing_email } => {
                warn_!(provider = %provider.as_str(), existing_email = %existing_email, "Social login failed: email conflict");
                Ok(CallbackResponse::Error {
                    code: "email_conflict".to_string(),
                    message: format!("An account with email {} already exists", existing_email),
                })
            }

            AccountLinkResult::RegistrationDisabled => {
                warn_!(provider = %provider.as_str(), "Social login failed: registration disabled");
                Ok(CallbackResponse::Error {
                    code: "registration_disabled".to_string(),
                    message: "New user registration is currently disabled".to_string(),
                })
            }
        }
    }

    /// Get user profile from provider.
    ///
    /// For OIDC providers, this verifies the nonce in the ID token matches
    /// the expected nonce stored in the OAuth state.
    async fn get_profile(
        &self,
        provider: &dyn SocialLoginProvider,
        tokens: &OAuthTokens,
        expected_nonce: Option<&str>,
    ) -> Result<SocialProfile, AuthError> {
        // Try ID token first (for OIDC providers)
        if let Some(id_token) = &tokens.id_token {
            if let Some(profile) = provider.decode_id_token(id_token, expected_nonce).await? {
                return Ok(profile);
            }
        }

        // Fall back to profile API
        provider.get_profile(tokens).await
    }

    /// Create session and JWT tokens.
    async fn create_session_and_tokens(
        &self,
        user_id: &str,
        email: &str,
        session_store: &Arc<impl SessionStore>,
        ip_address: Option<std::net::IpAddr>,
        user_agent: Option<String>,
    ) -> Result<TokenPair, AuthError> {
        use crate::auth::hash_token;
        use crate::store::CreateSession;
        use chrono::{Duration, Utc};

        // Generate session ID first
        let session_id = format!("sess_{}", uuid::Uuid::new_v4());

        // Generate token pair
        // Design decision: workspace_id is not set during OAuth social login because
        // the user may belong to multiple workspaces. The workspace is selected
        // post-login via the workspace selector in the dashboard header.
        let token_pair = self.jwt_service.generate_token_pair(
            user_id,
            email,
            None,   // org_id
            None,   // workspace_id
            vec![], // roles
            &session_id,
        )?;

        // Create session
        let session = CreateSession {
            id: session_id.clone(),
            user_id: user_id.to_string(),
            token_hash: hash_token(&token_pair.refresh_token.token),
            token_family: token_pair.refresh_token.family.clone(),
            auth_method: AuthMethod::Social,
            organization_id: None,
            ip_address,
            user_agent,
            expires_at: Utc::now() + Duration::days(30),
        };

        session_store.create(session).await?;

        Ok(token_pair)
    }

    /// Confirm account merge after user approval.
    ///
    /// This method is called when the user confirms they want to link their
    /// social account to an existing account with the same email.
    pub async fn confirm_merge(
        &self,
        request: ConfirmMergeRequest,
        session_store: &Arc<impl SessionStore>,
        ip_address: Option<std::net::IpAddr>,
        user_agent: Option<String>,
    ) -> Result<ConfirmMergeResponse, AuthError> {
        debug_!("Processing merge confirmation");
        // Confirm the merge using the cached profile
        let result = self.service.confirm_merge(&request.merge_token).await;

        match result {
            Ok(AccountLinkResult::LoggedIn { user_id, .. }) => {
                // Create session and tokens
                // We need to get the user's email for the token
                // Since we just linked the account, we can get it from the service
                let linked_accounts = self.service.get_linked_accounts(&user_id).await?;
                let email = linked_accounts
                    .first()
                    .and_then(|a| a.email.clone())
                    .unwrap_or_default();

                let token_pair = self
                    .create_session_and_tokens(
                        &user_id,
                        &email,
                        session_store,
                        ip_address,
                        user_agent,
                    )
                    .await?;

                let now = chrono::Utc::now().timestamp();
                let expires_in = (token_pair.access_token.expires_at - now).max(0) as u64;

                info_!(user_id = %user_id, "Merge confirmation successful");
                Ok(ConfirmMergeResponse::Success {
                    access_token: token_pair.access_token.token,
                    refresh_token: token_pair.refresh_token.token,
                    expires_in,
                })
            }
            Ok(_) => {
                warn_!("Unexpected result from merge confirmation");
                Ok(ConfirmMergeResponse::Error {
                    code: "unexpected_result".to_string(),
                    message: "Unexpected result from merge confirmation".to_string(),
                })
            }
            Err(e) => {
                warn_!(error = %e, "Merge confirmation failed");
                Ok(ConfirmMergeResponse::Error {
                    code: "merge_failed".to_string(),
                    message: e.to_string(),
                })
            }
        }
    }

    /// Get linked accounts for a user.
    pub async fn get_linked_accounts(
        &self,
        user_id: &str,
    ) -> Result<Vec<LinkedAccountInfo>, AuthError> {
        debug_!(user_id = %user_id, "Fetching linked social accounts");
        let accounts = self.service.get_linked_accounts(user_id).await?;

        Ok(accounts
            .into_iter()
            .filter_map(|a| {
                let provider = a.provider.parse::<SocialProvider>().ok()?;
                Some(LinkedAccountInfo {
                    provider,
                    display_name: a.display_name,
                    avatar_url: a.avatar_url,
                    email: a.email,
                    linked_at: a.created_at.to_rfc3339(),
                    last_login_at: a.last_login_at.map(|t| t.to_rfc3339()),
                })
            })
            .collect())
    }

    /// Unlink a social account.
    ///
    /// Requires password verification if the user has a password set.
    pub async fn unlink_account(
        &self,
        user_id: &str,
        request: UnlinkRequest,
    ) -> Result<UnlinkResponse, AuthError> {
        debug_!(user_id = %user_id, provider = %request.provider.as_str(), "Unlinking social account");
        match self
            .service
            .unlink_account(user_id, request.provider, request.password.as_deref())
            .await
        {
            Ok(()) => {
                info_!(user_id = %user_id, provider = %request.provider.as_str(), "Social account unlinked");
                Ok(UnlinkResponse::Success)
            }
            Err(AuthError::InvalidCredentials) => {
                warn_!(user_id = %user_id, "Unlink failed: invalid password");
                Ok(UnlinkResponse::Error {
                    code: "invalid_password".to_string(),
                    message: "Invalid password".to_string(),
                })
            }
            Err(e) => {
                warn_!(user_id = %user_id, error = %e, "Unlink failed");
                Ok(UnlinkResponse::Error {
                    code: "unlink_failed".to_string(),
                    message: e.to_string(),
                })
            }
        }
    }
}

// ============================================================
// Helper Functions
// ============================================================

/// Generate a random alphanumeric string.
///
/// SECURITY (LOW-001 fix): Uses CSPRNG (OsRng) for security-sensitive random values.
/// Used for OAuth state generation.
/// Required for SOC2, GDPR, and 等保 compliance.
fn generate_random_string(len: usize) -> String {
    use rand::rngs::OsRng;
    use rand::Rng;

    let mut rng = OsRng;
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..36);
            if idx < 10 {
                (b'0' + idx) as char
            } else {
                (b'a' + idx - 10) as char
            }
        })
        .collect()
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_social_handler_config_default() {
        let config = SocialHandlerConfig::default();

        assert_eq!(config.state_ttl, Duration::from_secs(600));
        assert!(config.use_fragment_tokens);
    }

    #[test]
    fn test_initiate_login_request_serialization() {
        let request = InitiateLoginRequest {
            redirect_url: Some("/dashboard".to_string()),
        };

        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("redirect_url"));
        assert!(json.contains("/dashboard"));

        let deserialized: InitiateLoginRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.redirect_url, Some("/dashboard".to_string()));
    }

    #[test]
    fn test_callback_response_success_serialization() {
        let response = CallbackResponse::Success {
            access_token: "access123".to_string(),
            refresh_token: "refresh456".to_string(),
            expires_in: 3600,
            is_new_user: true,
            redirect_url: Some("/dashboard".to_string()),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("success"));
        assert!(json.contains("access_token"));
        assert!(json.contains("is_new_user"));
    }

    #[test]
    fn test_callback_response_merge_required_serialization() {
        let response = CallbackResponse::MergeRequired {
            merge_token: "merge123".to_string(),
            existing_email: "user@example.com".to_string(),
            provider: "google".to_string(),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("merge_required"));
        assert!(json.contains("merge_token"));
        assert!(json.contains("existing_email"));
    }

    #[test]
    fn test_callback_response_error_serialization() {
        let response = CallbackResponse::Error {
            code: "access_denied".to_string(),
            message: "User denied access".to_string(),
        };

        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("error"));
        assert!(json.contains("access_denied"));
    }

    #[test]
    fn test_generate_random_string() {
        let s1 = generate_random_string(32);
        let s2 = generate_random_string(32);

        assert_eq!(s1.len(), 32);
        assert_eq!(s2.len(), 32);
        assert_ne!(s1, s2);

        // Check all characters are alphanumeric
        assert!(s1.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_linked_account_info_serialization() {
        let info = LinkedAccountInfo {
            provider: SocialProvider::Google,
            display_name: Some("Test User".to_string()),
            avatar_url: Some("https://example.com/avatar.jpg".to_string()),
            email: Some("test@example.com".to_string()),
            linked_at: "2025-01-01T00:00:00Z".to_string(),
            last_login_at: Some("2025-01-02T00:00:00Z".to_string()),
        };

        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("google"));
        assert!(json.contains("Test User"));
        assert!(json.contains("linked_at"));
    }
}
