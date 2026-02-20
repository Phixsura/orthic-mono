//! Social login service.
//!
//! Handles the complete social login flow including:
//! - OAuth state management
//! - Account linking/creation
//! - Merge policy enforcement

use std::sync::Arc;

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use orthic_telemetry::{debug_, info_, warn_};

use super::{MergePolicy, SocialProfile};
use crate::error::AuthError;
use crate::store::{
    CreateSocialAccount, CreateSocialMergeToken, SocialAccountStore, SocialMergeTokenStore,
    UserStore,
};
use crate::types::{CreateUser, SocialProvider, User, UserExt};

// ============================================================
// Configuration
// ============================================================

/// Social login service configuration.
#[derive(Debug, Clone)]
pub struct SocialLoginConfig {
    /// Default merge policy when social account matches existing user.
    pub merge_policy: MergePolicy,

    /// Whether to automatically verify email from trusted providers.
    pub trust_provider_email: bool,

    /// List of trusted providers for email verification.
    pub trusted_email_providers: Vec<SocialProvider>,

    /// Whether to create new users on social login.
    pub allow_registration: bool,

    /// Default locale for new users.
    pub default_locale: String,

    /// Merge token expiration in minutes.
    pub merge_token_ttl_minutes: i64,
}

impl Default for SocialLoginConfig {
    fn default() -> Self {
        Self {
            merge_policy: MergePolicy::Prompt,
            trust_provider_email: true,
            trusted_email_providers: vec![SocialProvider::Google, SocialProvider::Apple],
            allow_registration: true,
            default_locale: "en-US".to_string(),
            merge_token_ttl_minutes: 15,
        }
    }
}

// ============================================================
// Account Link Result
// ============================================================

/// Result of a social login attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AccountLinkResult {
    /// Successfully logged in with existing linked account.
    LoggedIn { user_id: String, is_new_user: bool },

    /// New account created and social identity linked.
    Created { user_id: String },

    /// Existing account found with same email, merge required.
    MergeRequired {
        existing_user_id: String,
        existing_email: String,
        merge_token: String,
    },

    /// Social account is already linked to a different user.
    AlreadyLinked { linked_user_id: String },

    /// Email conflict and policy rejects merge.
    EmailConflict { existing_email: String },

    /// Registration is disabled.
    RegistrationDisabled,
}

// ============================================================
// Social Login Service
// ============================================================

/// Social login service.
///
/// Orchestrates the social login flow including:
/// - Generating authorization URLs
/// - Handling callbacks
/// - Linking/creating accounts
pub struct SocialLoginService<U, S, M>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
{
    user_store: Arc<U>,
    social_account_store: Arc<S>,
    merge_token_store: Arc<M>,
    config: SocialLoginConfig,
}

impl<U, S, M> SocialLoginService<U, S, M>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
{
    /// Create a new social login service.
    pub fn new(
        user_store: Arc<U>,
        social_account_store: Arc<S>,
        merge_token_store: Arc<M>,
        config: SocialLoginConfig,
    ) -> Self {
        Self {
            user_store,
            social_account_store,
            merge_token_store,
            config,
        }
    }

    /// Process a social login callback.
    ///
    /// This method:
    /// 1. Checks if social account is already linked
    /// 2. If not, checks for existing user with same email
    /// 3. Applies merge policy
    /// 4. Creates or links account as appropriate
    pub async fn process_callback(
        &self,
        profile: &SocialProfile,
    ) -> Result<AccountLinkResult, AuthError> {
        debug_!(provider = %profile.provider.as_str(), provider_user_id = %profile.provider_user_id, "Processing social login callback");

        // 1. Check if this social account is already linked
        if let Some(social_account) = self
            .social_account_store
            .find_by_provider_id(profile.provider, &profile.provider_user_id)
            .await?
        {
            debug_!(user_id = %social_account.user_id, "Found existing social account link");
            // Update last login time
            self.social_account_store
                .update_last_login(&social_account.id)
                .await?;

            // Update profile if changed
            self.social_account_store
                .update_profile(
                    &social_account.id,
                    profile.display_name.clone(),
                    profile.avatar_url.clone(),
                    Some(profile.raw_profile.clone()),
                )
                .await?;

            info_!(user_id = %social_account.user_id, provider = %profile.provider.as_str(), "Social login successful with existing link");
            return Ok(AccountLinkResult::LoggedIn {
                user_id: social_account.user_id,
                is_new_user: false,
            });
        }

        // 1b. For WeChat, also check by UnionID
        if profile.provider == SocialProvider::WeChat {
            if let Some(union_id) = &profile.wechat_union_id {
                if let Some(social_account) = self
                    .social_account_store
                    .find_by_wechat_union_id(union_id)
                    .await?
                {
                    debug_!(user_id = %social_account.user_id, union_id = %union_id, "Found user via WeChat UnionID");
                    // Found via UnionID - link this new app's openid to same user
                    let new_account = self
                        .link_social_account(&social_account.user_id, profile)
                        .await?;

                    info_!(user_id = %new_account.user_id, "WeChat login via UnionID successful");
                    return Ok(AccountLinkResult::LoggedIn {
                        user_id: new_account.user_id,
                        is_new_user: false,
                    });
                }
            }
        }

        // 2. Check for existing user with same email
        if let Some(email) = &profile.email {
            if let Some(existing_user) = self.user_store.get_by_email(email).await? {
                debug_!(email = %email, existing_user_id = %existing_user.id, "Found existing user with same email");
                return self.handle_existing_user(existing_user, profile).await;
            }
        }

        // 3. No existing user found - create new account if allowed
        if !self.config.allow_registration {
            warn_!(provider = %profile.provider.as_str(), "Social login failed: registration disabled");
            return Ok(AccountLinkResult::RegistrationDisabled);
        }

        let user = self.create_user_from_profile(profile).await?;

        // Link social account to newly created user
        self.link_social_account(&user.id, profile).await?;

        info_!(user_id = %user.id, provider = %profile.provider.as_str(), "New user created via social login");
        Ok(AccountLinkResult::Created { user_id: user.id })
    }

    /// Handle case where user with matching email exists.
    async fn handle_existing_user(
        &self,
        existing_user: User,
        profile: &SocialProfile,
    ) -> Result<AccountLinkResult, AuthError> {
        debug_!(user_id = %existing_user.id, provider = %profile.provider.as_str(), merge_policy = ?self.config.merge_policy, "Handling existing user merge");

        // Check if user is active
        if !existing_user.can_authenticate() {
            // Return appropriate error based on user status
            if let Some(locked_until) = existing_user.locked_until {
                warn_!(user_id = %existing_user.id, locked_until = ?locked_until, "Social login failed: account locked");
                return Err(AuthError::AccountLocked(locked_until));
            }
            warn_!(user_id = %existing_user.id, "Social login failed: account suspended");
            return Err(AuthError::AccountSuspended);
        }

        // Apply merge policy
        match self.config.merge_policy {
            MergePolicy::AutoLinkByEmail => {
                // Auto-link if email is verified by trusted provider
                let is_trusted = self
                    .config
                    .trusted_email_providers
                    .contains(&profile.provider);

                if is_trusted && profile.email_verified {
                    // Link social account to existing user
                    self.link_social_account(&existing_user.id, profile).await?;

                    info_!(user_id = %existing_user.id, provider = %profile.provider.as_str(), "Auto-linked social account to existing user");
                    return Ok(AccountLinkResult::LoggedIn {
                        user_id: existing_user.id,
                        is_new_user: false,
                    });
                }

                // Not trusted or email not verified - fall back to prompt
                debug_!(user_id = %existing_user.id, "Falling back to merge prompt");
                self.create_merge_token(&existing_user, profile).await
            }

            MergePolicy::Prompt => self.create_merge_token(&existing_user, profile).await,

            MergePolicy::CreateNew => {
                // Create new account even though email matches
                if !self.config.allow_registration {
                    return Ok(AccountLinkResult::RegistrationDisabled);
                }

                // Use plus addressing to create a unique email for the new account
                // e.g., user@example.com -> user+google_abc123@example.com
                let modified_profile = self.modify_email_for_create_new(profile);
                let user = self.create_user_from_profile(&modified_profile).await?;
                self.link_social_account(&user.id, profile).await?;

                info_!(user_id = %user.id, provider = %profile.provider.as_str(), "Created new account despite email match (CreateNew policy)");
                Ok(AccountLinkResult::Created { user_id: user.id })
            }

            MergePolicy::Reject => {
                warn_!(existing_email = %existing_user.email, provider = %profile.provider.as_str(), "Social login rejected due to email conflict");
                Ok(AccountLinkResult::EmailConflict {
                    existing_email: existing_user.email,
                })
            }
        }
    }

    /// Create a merge token for user to confirm account linking.
    async fn create_merge_token(
        &self,
        existing_user: &User,
        profile: &SocialProfile,
    ) -> Result<AccountLinkResult, AuthError> {
        debug_!(user_id = %existing_user.id, provider = %profile.provider.as_str(), "Creating merge token");
        // Generate a cryptographically secure token
        let token = generate_token();
        let token_hash = hash_token(&token);

        let expires_at = Utc::now() + Duration::minutes(self.config.merge_token_ttl_minutes);

        // Serialize profile to JSON for storage
        let profile_json = serde_json::to_value(profile)
            .map_err(|e| AuthError::Internal(format!("Failed to serialize profile: {}", e)))?;

        // Store merge token with cached profile
        self.merge_token_store
            .create(CreateSocialMergeToken {
                existing_user_id: existing_user.id.clone(),
                provider: profile.provider,
                provider_user_id: profile.provider_user_id.clone(),
                profile_json,
                token_hash,
                expires_at,
            })
            .await?;

        info_!(user_id = %existing_user.id, provider = %profile.provider.as_str(), "Merge token created");
        Ok(AccountLinkResult::MergeRequired {
            existing_user_id: existing_user.id.clone(),
            existing_email: existing_user.email.clone(),
            merge_token: token,
        })
    }

    /// Link a social account to a user.
    async fn link_social_account(
        &self,
        user_id: &str,
        profile: &SocialProfile,
    ) -> Result<crate::types::SocialAccount, AuthError> {
        self.social_account_store
            .link(CreateSocialAccount {
                user_id: user_id.to_string(),
                provider: profile.provider,
                provider_user_id: profile.provider_user_id.clone(),
                email: profile.email.clone(),
                display_name: profile.display_name.clone(),
                avatar_url: profile.avatar_url.clone(),
                raw_profile: Some(profile.raw_profile.clone()),
                wechat_union_id: profile.wechat_union_id.clone(),
            })
            .await
    }

    /// Modify profile email for CreateNew policy to avoid unique constraint conflicts.
    ///
    /// Uses email plus addressing: `user@example.com` becomes
    /// `user+{provider}_{short_id}@example.com`
    fn modify_email_for_create_new(&self, profile: &SocialProfile) -> SocialProfile {
        let mut modified = profile.clone();

        if let Some(ref email) = profile.email {
            // Split email into local and domain parts
            if let Some((local, domain)) = email.rsplit_once('@') {
                // Use first 8 chars of provider_user_id for uniqueness
                let short_id = &profile.provider_user_id[..profile.provider_user_id.len().min(8)];
                let provider_name = profile.provider.as_str();

                // Create plus-addressed email: user+google_abc12345@example.com
                modified.email = Some(format!(
                    "{}+{}_{}@{}",
                    local, provider_name, short_id, domain
                ));
            }
        }

        modified
    }

    /// Create a new user from social profile.
    ///
    /// For providers that don't return email (like WeChat), a placeholder email
    /// is generated using the provider user ID. Users can later bind a real email.
    async fn create_user_from_profile(&self, profile: &SocialProfile) -> Result<User, AuthError> {
        let email = match &profile.email {
            Some(email) => email.clone(),
            None => {
                // Generate placeholder email for providers without email (e.g., WeChat)
                // Format: {provider}_{provider_user_id}@placeholder.social
                // The user can later bind a real email address
                format!(
                    "{}_{}@placeholder.social",
                    profile.provider.as_str(),
                    &profile.provider_user_id[..profile.provider_user_id.len().min(20)]
                )
            }
        };

        // Note: email_verified status will be set by the user store based on
        // provider trust settings. For social login, we pass the profile info
        // and let the store handle the verification status.
        // Placeholder emails are never verified.

        let create_user = CreateUser {
            email,
            display_name: profile.display_name.clone(),
            password_hash: None, // Social login users don't have passwords initially
            locale: Some(self.config.default_locale.clone()),
            phone: None,
        };

        self.user_store
            .create(create_user)
            .await
            .map_err(|e| AuthError::Internal(format!("Failed to create user: {}", e)))
    }

    /// Confirm account merge after user approval.
    ///
    /// The profile is retrieved from the cached profile_json stored with the merge token,
    /// so the user doesn't need to re-authenticate with the social provider.
    pub async fn confirm_merge(&self, merge_token: &str) -> Result<AccountLinkResult, AuthError> {
        debug_!("Processing merge confirmation");
        let token_hash = hash_token(merge_token);

        // Find and validate merge token
        let stored_token = self
            .merge_token_store
            .find_by_hash(&token_hash)
            .await?
            .ok_or_else(|| {
                warn_!("Merge confirmation failed: invalid or expired token");
                AuthError::SocialLoginFailed("Invalid or expired merge token".into())
            })?;

        // Check expiration
        if stored_token.is_expired() {
            warn_!(user_id = %stored_token.existing_user_id, "Merge confirmation failed: token expired");
            return Err(AuthError::SocialLoginFailed("Merge token expired".into()));
        }

        // Deserialize the cached profile
        let profile: SocialProfile = serde_json::from_value(stored_token.profile_json.clone())
            .map_err(|e| AuthError::Internal(format!("Failed to deserialize profile: {}", e)))?;

        // Mark token as used
        self.merge_token_store
            .mark_as_used(&stored_token.id)
            .await?;

        // Link social account to existing user
        self.link_social_account(&stored_token.existing_user_id, &profile)
            .await?;

        info_!(user_id = %stored_token.existing_user_id, provider = %profile.provider.as_str(), "Account merge confirmed");
        Ok(AccountLinkResult::LoggedIn {
            user_id: stored_token.existing_user_id,
            is_new_user: false,
        })
    }

    /// Unlink a social account from the current user.
    ///
    /// For security, this operation requires identity verification:
    /// - If user has a password: password must be provided and verified
    /// - If user has no password but has other social accounts: allowed (they can still login)
    ///
    /// # Arguments
    /// * `user_id` - The user's ID
    /// * `provider` - The social provider to unlink
    /// * `password` - Password for verification (required if user has a password)
    pub async fn unlink_account(
        &self,
        user_id: &str,
        provider: SocialProvider,
        password: Option<&str>,
    ) -> Result<(), AuthError> {
        debug_!(user_id = %user_id, provider = %provider.as_str(), "Unlinking social account");

        // Check that user has at least one other login method
        let social_accounts = self.social_account_store.find_by_user_id(user_id).await?;

        // Get user to check if they have password
        let _user = self
            .user_store
            .get_by_id(user_id)
            .await?
            .ok_or_else(|| {
                warn_!(user_id = %user_id, "Unlink failed: user not found");
                AuthError::SocialLoginFailed("User not found".into())
            })?;

        let password_hash = self.user_store.get_password_hash(user_id).await?;
        let has_password = password_hash.is_some();
        let other_social_accounts = social_accounts
            .iter()
            .filter(|a| a.provider != provider.as_str())
            .count();

        if !has_password && other_social_accounts == 0 {
            warn_!(user_id = %user_id, provider = %provider.as_str(), "Unlink failed: would remove last login method");
            return Err(AuthError::SocialLoginFailed(
                "Cannot unlink last login method. Set a password first.".into(),
            ));
        }

        // Identity verification: require password if user has one
        if let Some(hash) = password_hash {
            match password {
                Some(pwd) => {
                    // Verify the password using PasswordHasher
                    use crate::auth::PasswordHasher;
                    let hasher = PasswordHasher::new();
                    if !hasher.verify(pwd, &hash)? {
                        warn_!(user_id = %user_id, "Unlink failed: invalid password");
                        return Err(AuthError::InvalidCredentials);
                    }
                }
                None => {
                    warn_!(user_id = %user_id, "Unlink failed: password required");
                    return Err(AuthError::SocialLoginFailed(
                        "Password required to unlink social account".into(),
                    ));
                }
            }
        }
        // If user has no password, they're authenticated via session which is sufficient

        self.social_account_store.unlink(user_id, provider).await?;
        info_!(user_id = %user_id, provider = %provider.as_str(), "Social account unlinked");
        Ok(())
    }

    /// Get all linked social accounts for a user.
    pub async fn get_linked_accounts(
        &self,
        user_id: &str,
    ) -> Result<Vec<crate::types::SocialAccount>, AuthError> {
        debug_!(user_id = %user_id, "Fetching linked social accounts");
        self.social_account_store.find_by_user_id(user_id).await
    }
}

// ============================================================
// Helper Functions
// ============================================================

/// Generate a cryptographically secure token.
fn generate_token() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let bytes: Vec<u8> = (0..32).map(|_| rng.gen()).collect();
    base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &bytes)
}

/// Hash a token using SHA256.
fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    let result = hasher.finalize();
    data_encoding::HEXLOWER.encode(&result)
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_social_login_config_default() {
        let config = SocialLoginConfig::default();

        assert_eq!(config.merge_policy, MergePolicy::Prompt);
        assert!(config.trust_provider_email);
        assert!(config.allow_registration);
        assert!(config
            .trusted_email_providers
            .contains(&SocialProvider::Google));
        assert_eq!(config.merge_token_ttl_minutes, 15);
    }

    #[test]
    fn test_account_link_result_serialization() {
        let result = AccountLinkResult::LoggedIn {
            user_id: "usr_123".to_string(),
            is_new_user: false,
        };

        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("logged_in"));
        assert!(json.contains("usr_123"));

        let result2 = AccountLinkResult::MergeRequired {
            existing_user_id: "usr_456".to_string(),
            existing_email: "user@example.com".to_string(),
            merge_token: "token123".to_string(),
        };

        let json2 = serde_json::to_string(&result2).unwrap();
        assert!(json2.contains("merge_required"));
        assert!(json2.contains("merge_token"));
    }

    #[test]
    fn test_account_link_result_deserialization() {
        let json = r#"{"status":"created","user_id":"usr_789"}"#;
        let result: AccountLinkResult = serde_json::from_str(json).unwrap();

        match result {
            AccountLinkResult::Created { user_id } => {
                assert_eq!(user_id, "usr_789");
            }
            _ => panic!("Expected Created variant"),
        }
    }

    #[test]
    fn test_token_generation() {
        let token1 = generate_token();
        let token2 = generate_token();

        // Tokens should be unique
        assert_ne!(token1, token2);

        // Tokens should be reasonable length (43 chars for 32 bytes base64)
        assert_eq!(token1.len(), 43);
    }

    #[test]
    fn test_token_hashing() {
        let token = "test_token_123";
        let hash1 = hash_token(token);
        let hash2 = hash_token(token);

        // Same input should produce same hash
        assert_eq!(hash1, hash2);

        // Hash should be 64 chars (SHA256 hex)
        assert_eq!(hash1.len(), 64);

        // Different input should produce different hash
        let hash3 = hash_token("different_token");
        assert_ne!(hash1, hash3);
    }
}
