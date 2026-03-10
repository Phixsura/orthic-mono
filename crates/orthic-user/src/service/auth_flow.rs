//! Authentication flow service.
//!
//! Handles authentication flows: logout, token refresh, MFA verification.

use std::sync::Arc;

use orthic_telemetry::{debug_, info_, warn_};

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
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct AuthFlowService {
    jwt_service: Arc<JwtService>,
    user_store: Arc<dyn UserStore>,
    session_store: Arc<dyn SessionStore>,
    session_service: Arc<SessionService>,
    mfa_service: Arc<MfaService>,
    mfa_token_store: Arc<dyn MfaTokenStore>,
}

impl AuthFlowService {
    /// Create a new auth flow service.
    pub fn new(
        jwt_service: Arc<JwtService>,
        user_store: Arc<dyn UserStore>,
        session_store: Arc<dyn SessionStore>,
        session_service: Arc<SessionService>,
        mfa_service: Arc<MfaService>,
        mfa_token_store: Arc<dyn MfaTokenStore>,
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
        debug_!(user_id = %req.user_id, all_devices = req.all_devices, "Processing logout");

        if req.all_devices {
            self.session_service
                .revoke_all_sessions(&req.user_id)
                .await?;
            info_!(user_id = %req.user_id, "All sessions revoked");
        } else {
            let session_id = req
                .session_id
                .as_deref()
                .ok_or_else(|| AuthError::TokenInvalid("Missing session ID".into()))?;

            if session_id.is_empty() {
                warn_!(user_id = %req.user_id, "Logout failed: missing session ID");
                return Err(AuthError::TokenInvalid(
                    "Missing session ID in token".into(),
                ));
            }

            self.session_service.revoke_session(session_id).await?;
            info_!(user_id = %req.user_id, session_id = %session_id, "Session revoked");
        }

        Ok(())
    }

    /// Refresh token.
    pub async fn refresh_token(&self, req: RefreshRequest) -> Result<TokenPairDto, AuthError> {
        debug_!("Processing token refresh");

        // Verify refresh token
        let token_info = self.jwt_service.verify_refresh_token(&req.refresh_token)?;
        debug_!(user_id = %token_info.user_id, session_id = %token_info.session_id, "Refresh token verified");

        // Get user
        let user = self
            .user_store
            .get_by_id(&token_info.user_id)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?
            .ok_or_else(|| {
                warn_!(user_id = %token_info.user_id, "Token refresh failed: user not found");
                AuthError::UserNotFound(token_info.user_id.clone())
            })?;

        // Get session
        let session = self
            .session_store
            .get_by_id(&token_info.session_id)
            .await?
            .ok_or_else(|| {
                warn_!(session_id = %token_info.session_id, "Token refresh failed: session not found");
                AuthError::SessionNotFound(token_info.session_id.clone())
            })?;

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

        info_!(user_id = %user.id, "Token refreshed successfully");
        Ok(TokenPairDto {
            access_token: token_pair.access_token.token,
            access_token_expires_at: token_pair.access_token.expires_at,
            refresh_token: token_pair.refresh_token.token,
            refresh_token_expires_at: token_pair.refresh_token.expires_at,
        })
    }

    /// Verify MFA and complete login.
    pub async fn verify_mfa(
        &self,
        req: MfaVerifyFlowRequest,
    ) -> Result<MfaVerifyResult, AuthError> {
        debug_!("Processing MFA verification");

        // Get MFA token data
        let token_data = self
            .mfa_token_store
            .get(&req.mfa_token)
            .await?
            .ok_or_else(|| {
                warn_!("MFA verification failed: invalid or expired token");
                AuthError::TokenInvalid("Invalid or expired MFA token".into())
            })?;

        debug_!(user_id = %token_data.user_id, "MFA token validated");

        // Verify TOTP code
        let verify_req = MfaVerifyRequest {
            user_id: token_data.user_id.clone(),
            code: req.code,
        };

        let verified = self.mfa_service.verify(verify_req).await?;

        if !verified {
            warn_!(user_id = %token_data.user_id, "MFA verification failed: invalid code");
            return Err(AuthError::MfaInvalidCode);
        }

        info_!(user_id = %token_data.user_id, "MFA code verified");

        // Remove MFA token (one-time use)
        if let Err(e) = self.mfa_token_store.remove(&req.mfa_token).await {
            warn_!(user_id = %token_data.user_id, error = %e, "failed to remove MFA token after verification");
        }

        // Get user
        let user = self
            .user_store
            .get_by_id(&token_data.user_id)
            .await
            .map_err(|_| AuthError::Internal("Failed to load user".into()))?
            .ok_or_else(|| AuthError::Internal("User not found".into()))?;

        // Create session and tokens
        let (session, token_pair) = self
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

        info_!(user_id = %user.id, session_id = %session.id, "MFA login completed");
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

impl Clone for AuthFlowService {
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
