//! SSO service for enterprise authentication.
//!
//! Orchestrates the complete SSO login flow including:
//! - IdP discovery and provider initialization
//! - Authorization URL generation with state/PKCE
//! - Callback handling and token exchange
//! - Just-in-Time (JIT) user provisioning
//! - Session creation

use std::sync::Arc;
use std::time::Duration;

use orthic_telemetry::{debug_, info_, warn_};

use crate::error::AuthError;
use crate::store::{
    CreateUserIdentity, IdentityProviderStore, SsoStateData, SsoStateStore, UserIdentityStore,
    UserStore,
};
use crate::types::{CreateUser, IdentityProvider, IdpStatus, SsoProtocol, User};

use super::{CallbackParams, JitProvisioningOptions, SsoAuthResult, SsoProvider, SsoUserInfo};

// ============================================================
// SSO Service Configuration
// ============================================================

/// SSO service configuration.
#[derive(Debug, Clone)]
pub struct SsoServiceConfig {
    /// Base URL for callback (e.g., `https://app.example.com/auth/sso`)
    pub callback_base_url: String,

    /// State token TTL.
    pub state_ttl: Duration,

    /// JIT provisioning options.
    pub jit_options: JitProvisioningOptions,

    /// Whether to allow SSO login without prior user account.
    pub allow_new_users: bool,

    /// Default locale for new users.
    pub default_locale: String,
}

impl Default for SsoServiceConfig {
    fn default() -> Self {
        Self {
            callback_base_url: "http://localhost:3000/auth/sso".to_string(),
            state_ttl: Duration::from_secs(600), // 10 minutes
            jit_options: JitProvisioningOptions {
                create_user: true,
                update_profile: true,
                default_role: None,
                sync_groups: false,
                group_role_mapping: Default::default(),
            },
            allow_new_users: true,
            default_locale: "en-US".to_string(),
        }
    }
}

// ============================================================
// SSO Service
// ============================================================

/// Enterprise SSO authentication service.
///
/// Handles the complete SSO flow for OIDC and SAML providers.
pub struct SsoService<I, U, UI, S>
where
    I: IdentityProviderStore,
    U: UserStore,
    UI: UserIdentityStore,
    S: SsoStateStore,
{
    idp_store: Arc<I>,
    user_store: Arc<U>,
    identity_store: Arc<UI>,
    state_store: Arc<S>,
    config: SsoServiceConfig,

    /// Encryption key for client secrets (32 bytes, AES-256-GCM).
    encryption_key: [u8; 32],
}

impl<I, U, UI, S> SsoService<I, U, UI, S>
where
    I: IdentityProviderStore,
    U: UserStore,
    UI: UserIdentityStore,
    S: SsoStateStore,
{
    /// Create a new SSO service.
    pub fn new(
        idp_store: Arc<I>,
        user_store: Arc<U>,
        identity_store: Arc<UI>,
        state_store: Arc<S>,
        config: SsoServiceConfig,
        encryption_key: [u8; 32],
    ) -> Self {
        Self {
            idp_store,
            user_store,
            identity_store,
            state_store,
            config,
            encryption_key,
        }
    }

    /// Get available identity providers for an organization.
    pub async fn get_providers(
        &self,
        organization_id: &str,
    ) -> Result<Vec<IdentityProvider>, AuthError> {
        debug_!(org_id = %organization_id, "Fetching active identity providers");
        let providers = self.idp_store
            .get_active_by_organization(organization_id)
            .await?;
        debug_!(org_id = %organization_id, count = providers.len(), "Found identity providers");
        Ok(providers)
    }

    /// Get an identity provider by ID.
    pub async fn get_provider(&self, idp_id: &str) -> Result<Option<IdentityProvider>, AuthError> {
        debug_!(idp_id = %idp_id, "Fetching identity provider");
        self.idp_store.get_by_id(idp_id).await
    }

    /// Initiate SSO login.
    ///
    /// Returns the authorization URL to redirect the user to.
    pub async fn initiate_login(
        &self,
        idp_id: &str,
        redirect_url: Option<String>,
    ) -> Result<InitiateLoginResult, AuthError> {
        debug_!(idp_id = %idp_id, redirect_url = ?redirect_url, "Initiating SSO login");

        // Get IdP configuration
        let idp = self
            .idp_store
            .get_by_id(idp_id)
            .await?
            .ok_or_else(|| {
                warn_!(idp_id = %idp_id, "SSO login failed: identity provider not found");
                AuthError::SsoFailed("Identity provider not found".to_string())
            })?;

        // Verify IdP is active
        if idp.status != IdpStatus::Active.as_str() {
            warn_!(idp_id = %idp_id, status = %idp.status, "SSO login failed: identity provider not active");
            return Err(AuthError::SsoFailed(
                "Identity provider is not active".to_string(),
            ));
        }

        // Generate state token
        let state = generate_random_string(32);

        // Generate PKCE verifier and nonce for OIDC
        let (pkce_verifier, nonce) = if idp.protocol == SsoProtocol::Oidc.as_str() {
            (
                Some(generate_random_string(43)), // 43 chars for S256
                Some(generate_random_string(32)),
            )
        } else {
            (None, None)
        };

        // Store state
        let state_data = SsoStateData {
            idp_id: idp.id.clone(),
            organization_id: idp.organization_id.clone(),
            pkce_verifier: pkce_verifier.clone(),
            nonce: nonce.clone(),
            redirect_url,
            created_at: std::time::Instant::now(),
            ttl: self.config.state_ttl,
        };
        self.state_store.store(&state, state_data).await?;

        // Build authorization URL
        let auth_url = self.build_auth_url(&idp, &state, nonce.as_deref()).await?;

        info_!(idp_id = %idp_id, protocol = %idp.protocol, "SSO login initiated");
        Ok(InitiateLoginResult {
            authorization_url: auth_url,
            state,
        })
    }

    /// Handle SSO callback.
    ///
    /// Validates the callback, exchanges code for tokens, and creates/updates the user.
    pub async fn handle_callback(
        &self,
        params: &CallbackParams,
    ) -> Result<SsoLoginResult, AuthError> {
        debug_!("Processing SSO callback");

        // Get and validate state
        let state_token = params
            .state
            .as_ref()
            .or(params.relay_state.as_ref())
            .ok_or_else(|| {
                warn_!("SSO callback failed: missing state parameter");
                AuthError::SsoFailed("Missing state parameter".to_string())
            })?;

        let state_data = self
            .state_store
            .get_and_remove(state_token)
            .await?
            .ok_or_else(|| {
                warn_!("SSO callback failed: invalid or expired state");
                AuthError::SsoFailed("Invalid or expired state".to_string())
            })?;

        debug_!(idp_id = %state_data.idp_id, "SSO state validated");

        // Get IdP
        let idp = self
            .idp_store
            .get_by_id(&state_data.idp_id)
            .await?
            .ok_or_else(|| {
                warn_!(idp_id = %state_data.idp_id, "SSO callback failed: identity provider not found");
                AuthError::SsoFailed("Identity provider not found".to_string())
            })?;

        // Populate PKCE verifier and nonce from state
        let mut params_with_state = params.clone();
        params_with_state.pkce_verifier = state_data.pkce_verifier;
        params_with_state.nonce = state_data.nonce;

        // Create provider and authenticate
        let provider = self.create_provider(&idp).await?;
        let auth_result = provider.authenticate(&params_with_state).await?;

        // Find or create user
        let (user, is_new_user) = self
            .find_or_create_user(&idp, &auth_result.user_info)
            .await?;

        // Create or update user identity
        self.upsert_user_identity(&idp, &user, &auth_result.user_info)
            .await?;

        info_!(user_id = %user.id, idp_id = %idp.id, is_new_user = is_new_user, "SSO login completed");
        Ok(SsoLoginResult {
            user,
            is_new_user,
            organization_id: idp.organization_id,
            redirect_url: state_data.redirect_url,
            auth_result,
        })
    }

    /// Build authorization URL for the IdP.
    async fn build_auth_url(
        &self,
        idp: &IdentityProvider,
        state: &str,
        _nonce: Option<&str>,
    ) -> Result<String, AuthError> {
        let callback_url = format!("{}/callback", self.config.callback_base_url);

        match idp.protocol.as_str() {
            s if s == SsoProtocol::Oidc.as_str() => {
                // Build a simple OIDC authorization URL
                // In production, this would use the full OidcProvider with discovery
                let issuer_url = idp.oidc_issuer_url.as_ref().ok_or_else(|| {
                    AuthError::SsoFailed("OIDC issuer URL not configured".to_string())
                })?;

                let client_id = idp.oidc_client_id.as_ref().ok_or_else(|| {
                    AuthError::SsoFailed("OIDC client ID not configured".to_string())
                })?;

                let scopes = idp.oidc_scopes.clone().unwrap_or_default().join(" ");

                // Construct authorization URL (simplified)
                let auth_url = format!(
                    "{}/authorize?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}",
                    issuer_url.trim_end_matches('/'),
                    urlencoding::encode(client_id),
                    urlencoding::encode(&callback_url),
                    urlencoding::encode(&scopes),
                    urlencoding::encode(state),
                );

                Ok(auth_url)
            }
            s if s == SsoProtocol::Saml.as_str() => {
                // Use SamlProvider to generate the authorization URL
                let provider = self.create_saml_provider(idp)?;
                provider.login_url(state, &callback_url).await
            }
            _ => Err(AuthError::SsoFailed(format!(
                "Unsupported protocol: {}",
                idp.protocol
            ))),
        }
    }

    /// Create a SAML provider for the IdP.
    fn create_saml_provider(
        &self,
        idp: &IdentityProvider,
    ) -> Result<super::SamlProvider, AuthError> {
        // Validate SAML configuration
        if idp.saml_sso_url.is_none() {
            return Err(AuthError::SsoFailed(
                "SAML SSO URL not configured".to_string(),
            ));
        }

        let sp_entity_id = format!("{}/metadata", self.config.callback_base_url);
        let acs_url = format!("{}/acs", self.config.callback_base_url);

        Ok(super::SamlProvider::new(idp.clone(), sp_entity_id, acs_url))
    }

    /// Create an SSO provider for the IdP.
    async fn create_provider(
        &self,
        idp: &IdentityProvider,
    ) -> Result<Box<dyn SsoProvider>, AuthError> {
        match idp.protocol.as_str() {
            s if s == SsoProtocol::Oidc.as_str() => {
                #[cfg(feature = "oidc")]
                {
                    // Decrypt client secret
                    let client_secret = self.decrypt_client_secret(&idp.id).await?;
                    let redirect_uri = format!("{}/callback", self.config.callback_base_url);

                    let provider =
                        super::OidcProvider::new(idp.clone(), client_secret, redirect_uri);
                    Ok(Box::new(provider))
                }
                #[cfg(not(feature = "oidc"))]
                {
                    Err(AuthError::SsoFailed(
                        "OIDC callback handling requires the 'oidc' feature".to_string(),
                    ))
                }
            }
            s if s == SsoProtocol::Saml.as_str() => {
                let provider = self.create_saml_provider(idp)?;
                Ok(Box::new(provider))
            }
            _ => Err(AuthError::SsoFailed(format!(
                "Unsupported protocol: {}",
                idp.protocol
            ))),
        }
    }

    /// Encrypt and store a client secret for an IdP.
    ///
    /// Uses AES-256-GCM for encryption with a random nonce.
    /// Call this when creating or updating an IdP with a client secret.
    pub async fn encrypt_and_store_client_secret(
        &self,
        idp_id: &str,
        plaintext_secret: &str,
    ) -> Result<(), AuthError> {
        debug_!(idp_id = %idp_id, "Encrypting and storing client secret");
        use aes_gcm::{
            aead::{Aead, KeyInit, OsRng},
            AeadCore, Aes256Gcm,
        };

        let cipher = Aes256Gcm::new_from_slice(&self.encryption_key)
            .map_err(|e| AuthError::Internal(format!("Failed to create cipher: {}", e)))?;

        // Generate random nonce
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

        // Encrypt
        let ciphertext = cipher
            .encrypt(&nonce, plaintext_secret.as_bytes())
            .map_err(|e| AuthError::Internal(format!("Failed to encrypt secret: {}", e)))?;

        // Store encrypted secret and nonce
        self.idp_store
            .set_client_secret(idp_id, ciphertext, nonce.to_vec())
            .await?;

        info_!(idp_id = %idp_id, "Client secret encrypted and stored");
        Ok(())
    }

    /// Decrypt the client secret for an IdP.
    ///
    /// Used internally during OIDC token exchange.
    #[cfg(feature = "oidc")]
    async fn decrypt_client_secret(&self, idp_id: &str) -> Result<String, AuthError> {
        let (encrypted, nonce) = self
            .idp_store
            .get_client_secret(idp_id)
            .await?
            .ok_or_else(|| AuthError::SsoFailed("Client secret not configured".to_string()))?;

        // Decrypt using AES-256-GCM
        use aes_gcm::{
            aead::{Aead, KeyInit},
            Aes256Gcm, Nonce,
        };

        let cipher = Aes256Gcm::new_from_slice(&self.encryption_key)
            .map_err(|e| AuthError::Internal(format!("Failed to create cipher: {}", e)))?;

        let nonce_array: [u8; 12] = nonce
            .try_into()
            .map_err(|_| AuthError::Internal("Invalid nonce length".to_string()))?;

        let plaintext = cipher
            .decrypt(Nonce::from_slice(&nonce_array), encrypted.as_ref())
            .map_err(|e| AuthError::Internal(format!("Failed to decrypt secret: {}", e)))?;

        String::from_utf8(plaintext)
            .map_err(|e| AuthError::Internal(format!("Invalid UTF-8 in secret: {}", e)))
    }

    /// Find or create a user based on SSO user info.
    async fn find_or_create_user(
        &self,
        idp: &IdentityProvider,
        user_info: &SsoUserInfo,
    ) -> Result<(User, bool), AuthError> {
        debug_!(idp_id = %idp.id, subject = %user_info.subject, "Finding or creating user for SSO");

        // First, try to find existing identity
        if let Some(identity) = self
            .identity_store
            .find_by_provider_subject(&idp.id, &user_info.subject)
            .await?
        {
            // User already linked to this IdP
            debug_!(user_id = %identity.user_id, "Found existing identity link");
            let user = self
                .user_store
                .get_by_id(&identity.user_id)
                .await
                .map_err(|e| AuthError::Internal(e.to_string()))?
                .ok_or_else(|| {
                    warn_!(user_id = %identity.user_id, "Linked user not found");
                    AuthError::SsoFailed("Linked user not found".to_string())
                })?;

            return Ok((user, false));
        }

        // Try to find user by email
        if let Some(email) = &user_info.email {
            // Validate email domain if configured
            if let Some(ref domains) = idp.email_domains {
                let email_domain = email
                    .rsplit_once('@')
                    .map(|(_, d)| d.to_lowercase())
                    .unwrap_or_default();

                if !domains.iter().any(|d| d.to_lowercase() == email_domain) {
                    warn_!(email_domain = %email_domain, idp_id = %idp.id, "SSO failed: email domain not allowed");
                    return Err(AuthError::SsoFailed(format!(
                        "Email domain {} is not allowed",
                        email_domain
                    )));
                }
            }

            if let Some(user) = self
                .user_store
                .get_by_email(email)
                .await
                .map_err(|e| AuthError::Internal(e.to_string()))?
            {
                debug_!(user_id = %user.id, email = %email, "Found existing user by email");
                return Ok((user, false));
            }
        }

        // JIT Provisioning: Create new user
        if !self.config.jit_options.create_user || !self.config.allow_new_users {
            warn_!(idp_id = %idp.id, "SSO failed: user not found and auto-provisioning is disabled");
            return Err(AuthError::SsoFailed(
                "User not found and auto-provisioning is disabled".to_string(),
            ));
        }

        if !idp.auto_provision_users.unwrap_or(true) {
            warn_!(idp_id = %idp.id, "SSO failed: auto-provisioning is disabled for this IdP");
            return Err(AuthError::SsoFailed(
                "Auto-provisioning is disabled for this IdP".to_string(),
            ));
        }

        // Create new user
        let email = user_info.email.clone().ok_or_else(|| {
            warn_!(idp_id = %idp.id, "SSO failed: email is required for user provisioning");
            AuthError::SsoFailed("Email is required for user provisioning".to_string())
        })?;

        let user = self
            .user_store
            .create(CreateUser {
                email: email.clone(),
                password_hash: None, // SSO user, no password
                display_name: user_info.name.clone(),
                locale: Some(self.config.default_locale.clone()),
                phone: None,
            })
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        info_!(user_id = %user.id, email = %email, idp_id = %idp.id, "JIT provisioned new user via SSO");
        Ok((user, true))
    }

    /// Create or update user identity.
    async fn upsert_user_identity(
        &self,
        idp: &IdentityProvider,
        user: &User,
        user_info: &SsoUserInfo,
    ) -> Result<(), AuthError> {
        // Check if identity exists
        if let Some(existing) = self
            .identity_store
            .find_by_provider_subject(&idp.id, &user_info.subject)
            .await?
        {
            // Update last login
            debug_!(identity_id = %existing.id, user_id = %user.id, "Updating existing user identity");
            self.identity_store.update_last_login(&existing.id).await?;

            // Optionally update profile
            if self.config.jit_options.update_profile {
                self.identity_store
                    .update_profile(&existing.id, user_info.raw_claims.clone())
                    .await?;
            }
        } else {
            // Create new identity
            debug_!(user_id = %user.id, idp_id = %idp.id, subject = %user_info.subject, "Creating new user identity");
            self.identity_store
                .create(CreateUserIdentity {
                    user_id: user.id.clone(),
                    provider_id: idp.id.clone(),
                    subject: user_info.subject.clone(),
                    email: user_info.email.clone(),
                    raw_profile: user_info.raw_claims.clone(),
                })
                .await?;
            info_!(user_id = %user.id, idp_id = %idp.id, "User identity created");
        }

        Ok(())
    }
}

// ============================================================
// Result Types
// ============================================================

/// Result of initiating SSO login.
#[derive(Debug, Clone)]
pub struct InitiateLoginResult {
    /// Authorization URL to redirect the user to.
    pub authorization_url: String,

    /// State token (for reference).
    pub state: String,
}

/// Result of SSO login callback.
#[derive(Debug)]
pub struct SsoLoginResult {
    /// The authenticated user.
    pub user: User,

    /// Whether this is a newly created user.
    pub is_new_user: bool,

    /// Organization ID.
    pub organization_id: String,

    /// Original redirect URL (if provided).
    pub redirect_url: Option<String>,

    /// Raw authentication result from the IdP.
    pub auth_result: SsoAuthResult,
}

// ============================================================
// Helper Functions
// ============================================================

/// Generate a random alphanumeric string.
///
/// SECURITY (LOW-001 fix): Uses CSPRNG (OsRng) for security-sensitive random values.
/// Used for OAuth state, PKCE verifier, and OIDC nonce generation.
/// Required for SOC2, GDPR, and 等保 compliance.
fn generate_random_string(len: usize) -> String {
    use rand::rngs::OsRng;
    use rand::Rng;
    let mut rng = OsRng;
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..62);
            if idx < 10 {
                (b'0' + idx) as char
            } else if idx < 36 {
                (b'a' + idx - 10) as char
            } else {
                (b'A' + idx - 36) as char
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
    fn test_sso_service_config_default() {
        let config = SsoServiceConfig::default();
        assert_eq!(config.state_ttl, Duration::from_secs(600));
        assert!(config.jit_options.create_user);
        assert!(config.allow_new_users);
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
    fn test_jit_provisioning_options_default() {
        let options = JitProvisioningOptions::default();
        assert!(!options.create_user);
        assert!(!options.update_profile);
        assert!(!options.sync_groups);
        assert!(options.group_role_mapping.is_empty());
    }
}
