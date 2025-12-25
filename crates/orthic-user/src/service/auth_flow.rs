//! Authentication flow service.
//!
//! Handles authentication flows: logout, token refresh, MFA verification.

use std::sync::Arc;

use crate::auth::{JwtService, MfaService, MfaVerifyRequest, SessionService};
use crate::dto::{TokenPairDto, UserInfoDto};
use crate::error::AuthError;
use crate::store::{MfaTokenStore, SessionStore, UserStore};
use crate::types::AuthMethod;

/// Logout request DTO.
#[derive(Debug, Clone)]
pub struct LogoutRequest {
    /// User ID.
    pub user_id: String,

    /// Current session ID.
    pub session_id: Option<String>,

    /// Logout from all devices.
    pub all_devices: bool,
}

/// Refresh token request DTO.
#[derive(Debug, Clone)]
pub struct RefreshRequest {
    /// Refresh token.
    pub refresh_token: String,
}

/// MFA verify request DTO.
#[derive(Debug, Clone)]
pub struct MfaVerifyFlowRequest {
    /// MFA token from login.
    pub mfa_token: String,

    /// TOTP code.
    pub code: String,
}

/// MFA verify result.
#[derive(Debug, Clone)]
pub struct MfaVerifyResult {
    /// Token pair.
    pub tokens: TokenPairDto,

    /// User information.
    pub user: UserInfoDto,
}

/// Authentication flow service.
pub struct AuthFlowService<U, S, MT>
where
    U: UserStore,
    S: SessionStore,
    MT: MfaTokenStore,
{
    jwt_service: Arc<JwtService>,
    user_store: Arc<U>,
    session_store: Arc<S>,
    session_service: Arc<SessionService<S>>,
    mfa_service: Arc<MfaService<U>>,
    mfa_token_store: Arc<MT>,
}

impl<U, S, MT> AuthFlowService<U, S, MT>
where
    U: UserStore + Clone + Send + Sync + 'static,
    S: SessionStore + Clone + Send + Sync + 'static,
    MT: MfaTokenStore + Clone + Send + Sync + 'static,
{
    /// Create a new auth flow service.
    pub fn new(
        jwt_service: Arc<JwtService>,
        user_store: Arc<U>,
        session_store: Arc<S>,
        session_service: Arc<SessionService<S>>,
        mfa_service: Arc<MfaService<U>>,
        mfa_token_store: Arc<MT>,
    ) -> Self {
        Self {
            jwt_service,
            user_store,
            session_store,
            session_service,
            mfa_service,
            mfa_token_store,
        }
    }

    /// Logout user.
    pub async fn logout(&self, req: LogoutRequest) -> Result<(), AuthError> {
        if req.all_devices {
            self.session_service
                .revoke_all_sessions(&req.user_id)
                .await?;
        } else {
            let session_id = req
                .session_id
                .as_deref()
                .ok_or_else(|| AuthError::TokenInvalid("Missing session ID".into()))?;

            if session_id.is_empty() {
                return Err(AuthError::TokenInvalid("Missing session ID in token".into()));
            }

            self.session_service.revoke_session(session_id).await?;
        }

        Ok(())
    }

    /// Refresh token.
    pub async fn refresh_token(&self, req: RefreshRequest) -> Result<TokenPairDto, AuthError> {
        // Verify refresh token
        let token_info = self.jwt_service.verify_refresh_token(&req.refresh_token)?;

        // Get user
        let user = self
            .user_store
            .get_by_id(&token_info.user_id)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .ok_or_else(|| AuthError::UserNotFound(token_info.user_id.clone()))?;

        // Get session
        let session = self
            .session_store
            .get_by_id(&token_info.session_id)
            .await?
            .ok_or_else(|| AuthError::SessionNotFound(token_info.session_id.clone()))?;

        // Refresh session
        let token_pair = self
            .session_service
            .refresh_session(
                &req.refresh_token,
                &user.id,
                &user.email,
                session.organization_id.as_deref(),
                vec![],
            )
            .await?;

        Ok(TokenPairDto {
            access_token: token_pair.access_token.token,
            access_token_expires_at: token_pair.access_token.expires_at,
            refresh_token: token_pair.refresh_token.token,
            refresh_token_expires_at: token_pair.refresh_token.expires_at,
        })
    }

    /// Verify MFA and complete login.
    pub async fn verify_mfa(&self, req: MfaVerifyFlowRequest) -> Result<MfaVerifyResult, AuthError> {
        // Get MFA token data
        let token_data = self
            .mfa_token_store
            .get(&req.mfa_token)
            .await?
            .ok_or_else(|| AuthError::TokenInvalid("Invalid or expired MFA token".into()))?;

        // Verify TOTP code
        let verify_req = MfaVerifyRequest {
            user_id: token_data.user_id.clone(),
            code: req.code,
        };

        let verified = self.mfa_service.verify(verify_req).await?;

        if !verified {
            return Err(AuthError::MfaInvalidCode);
        }

        // Remove MFA token (one-time use)
        let _ = self.mfa_token_store.remove(&req.mfa_token).await;

        // Get user
        let user = self
            .user_store
            .get_by_id(&token_data.user_id)
            .await
            .map_err(|_| AuthError::Internal("Failed to load user".into()))?
            .ok_or_else(|| AuthError::Internal("User not found".into()))?;

        // Create session and tokens
        let (_, token_pair) = self
            .session_service
            .create_session(
                &user.id,
                &user.email,
                None,
                vec![],
                AuthMethod::Password,
                None,
                None,
            )
            .await?;

        Ok(MfaVerifyResult {
            tokens: TokenPairDto {
                access_token: token_pair.access_token.token,
                access_token_expires_at: token_pair.access_token.expires_at,
                refresh_token: token_pair.refresh_token.token,
                refresh_token_expires_at: token_pair.refresh_token.expires_at,
            },
            user: UserInfoDto::from(user),
        })
    }
}

impl<U, S, MT> Clone for AuthFlowService<U, S, MT>
where
    U: UserStore + Clone,
    S: SessionStore + Clone,
    MT: MfaTokenStore + Clone,
{
    fn clone(&self) -> Self {
        Self {
            jwt_service: self.jwt_service.clone(),
            user_store: self.user_store.clone(),
            session_store: self.session_store.clone(),
            session_service: self.session_service.clone(),
            mfa_service: self.mfa_service.clone(),
            mfa_token_store: self.mfa_token_store.clone(),
        }
    }
}
