//! WeChat OAuth 2.0 provider.
//!
//! WeChat has unique characteristics:
//! - Uses `appid` and `secret` instead of standard OAuth naming
//! - Returns `openid` (app-specific) and `unionid` (cross-app)
//! - Requires enterprise qualification for web login
//! - Different endpoints for web vs mobile
//!
//! # Endpoints (Web - QR Code Login)
//!
//! - Authorization: `https://open.weixin.qq.com/connect/qrconnect`
//! - Token: `https://api.weixin.qq.com/sns/oauth2/access_token`
//! - UserInfo: `https://api.weixin.qq.com/sns/userinfo`
//!
//! # Response Fields
//!
//! - `openid` - User ID within this app
//! - `unionid` - User ID across all apps under same enterprise account

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use super::{OAuthConfig, OAuthTokens, SocialLoginProvider, SocialProfile};
use crate::error::AuthError;
use crate::types::SocialProvider;

const AUTHORIZATION_URL: &str = "https://open.weixin.qq.com/connect/qrconnect";
const TOKEN_URL: &str = "https://api.weixin.qq.com/sns/oauth2/access_token";
const USERINFO_URL: &str = "https://api.weixin.qq.com/sns/userinfo";

/// WeChat OAuth provider.
///
/// Note: WeChat web login requires enterprise qualification.
/// For development, you may need to use a test account.
pub struct WeChatProvider {
    config: OAuthConfig,
    client: Client,
}

impl WeChatProvider {
    /// Create a new WeChat OAuth provider.
    pub fn new(config: OAuthConfig) -> Self {
        Self {
            config,
            client: Client::new(),
        }
    }

    /// Create with credentials.
    ///
    /// WeChat calls these `appid` and `secret`, but we normalize to OAuth terminology.
    pub fn with_credentials(app_id: String, app_secret: String, redirect_uri: String) -> Self {
        Self::new(OAuthConfig {
            client_id: app_id,
            client_secret: app_secret,
            redirect_uri,
            scopes: vec!["snsapi_login".to_string()],
        })
    }
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct WeChatTokenResponse {
    access_token: Option<String>,
    expires_in: Option<u64>,
    refresh_token: Option<String>,
    openid: Option<String>,
    scope: Option<String>,
    unionid: Option<String>,
    errcode: Option<i32>,
    errmsg: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct WeChatUserInfo {
    openid: String,
    nickname: Option<String>,
    sex: Option<i32>,
    province: Option<String>,
    city: Option<String>,
    country: Option<String>,
    headimgurl: Option<String>,
    privilege: Option<Vec<String>>,
    unionid: Option<String>,
    errcode: Option<i32>,
    errmsg: Option<String>,
}

#[async_trait]
impl SocialLoginProvider for WeChatProvider {
    fn provider(&self) -> SocialProvider {
        SocialProvider::WeChat
    }

    fn authorization_url(&self, state: &str, _nonce: Option<&str>) -> String {
        format!(
            "{}?appid={}&redirect_uri={}&response_type=code&scope=snsapi_login&state={}#wechat_redirect",
            AUTHORIZATION_URL,
            urlencoding::encode(&self.config.client_id),
            urlencoding::encode(&self.config.redirect_uri),
            urlencoding::encode(state),
        )
    }

    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError> {
        let url = format!(
            "{}?appid={}&secret={}&code={}&grant_type=authorization_code",
            TOKEN_URL,
            urlencoding::encode(&self.config.client_id),
            urlencoding::encode(&self.config.client_secret),
            urlencoding::encode(code),
        );

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Token request failed: {}", e)))?;

        let token_response: WeChatTokenResponse = response
            .json()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Failed to parse token: {}", e)))?;

        if let Some(errcode) = token_response.errcode {
            if errcode != 0 {
                let errmsg = token_response.errmsg.unwrap_or_default();
                return Err(AuthError::SocialLoginFailed(format!(
                    "WeChat error {}: {}",
                    errcode, errmsg
                )));
            }
        }

        let access_token = token_response.access_token.ok_or_else(|| {
            AuthError::SocialLoginFailed("WeChat did not return access token".to_string())
        })?;

        Ok(OAuthTokens {
            access_token,
            refresh_token: token_response.refresh_token,
            expires_in: token_response.expires_in,
            token_type: "Bearer".to_string(),
            id_token: None,
            scopes: token_response
                .scope
                .map(|s| s.split(',').map(String::from).collect())
                .unwrap_or_default(),
        })
    }

    async fn get_profile(&self, _tokens: &OAuthTokens) -> Result<SocialProfile, AuthError> {
        // WeChat requires openid to fetch user info
        // We need to get it from the token response, but it's passed via tokens
        // In practice, you'd store openid alongside the tokens

        // For now, we'll make the userinfo call and extract openid from there
        // This requires the token exchange to have returned openid in a header or similar

        // WeChat's userinfo endpoint needs openid, which we don't have in OAuthTokens
        // This is a design limitation - in practice you'd extend OAuthTokens or use a different approach

        // For now, return an error indicating this needs the openid
        Err(AuthError::SocialLoginFailed(
            "WeChat requires openid from token response. Use WeChatProvider::get_profile_with_openid instead.".to_string()
        ))
    }
}

impl WeChatProvider {
    /// Get user profile with openid (WeChat-specific).
    ///
    /// WeChat requires the openid to fetch user info, which is returned
    /// during the token exchange.
    pub async fn get_profile_with_openid(
        &self,
        access_token: &str,
        openid: &str,
    ) -> Result<SocialProfile, AuthError> {
        let url = format!(
            "{}?access_token={}&openid={}&lang=zh_CN",
            USERINFO_URL,
            urlencoding::encode(access_token),
            urlencoding::encode(openid),
        );

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("UserInfo request failed: {}", e)))?;

        let user_info: WeChatUserInfo = response
            .json()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Failed to parse user info: {}", e)))?;

        if let Some(errcode) = user_info.errcode {
            if errcode != 0 {
                let errmsg = user_info.errmsg.clone().unwrap_or_default();
                return Err(AuthError::SocialLoginFailed(format!(
                    "WeChat error {}: {}",
                    errcode, errmsg
                )));
            }
        }

        // Build raw profile first to avoid borrow-after-move
        let raw_profile = serde_json::json!({
            "openid": &user_info.openid,
            "nickname": &user_info.nickname,
            "sex": user_info.sex,
            "province": &user_info.province,
            "city": &user_info.city,
            "country": &user_info.country,
            "unionid": &user_info.unionid,
        });

        Ok(SocialProfile {
            provider: SocialProvider::WeChat,
            provider_user_id: user_info.openid,
            email: None, // WeChat doesn't provide email
            email_verified: false,
            display_name: user_info.nickname,
            avatar_url: user_info.headimgurl,
            wechat_union_id: user_info.unionid,
            raw_profile,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wechat_provider_creation() {
        let provider = WeChatProvider::with_credentials(
            "wx_app_id".to_string(),
            "wx_app_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        assert_eq!(provider.provider(), SocialProvider::WeChat);
        assert_eq!(provider.config.client_id, "wx_app_id");
    }

    #[test]
    fn test_authorization_url() {
        let provider = WeChatProvider::with_credentials(
            "wx_test_appid".to_string(),
            "wx_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        let url = provider.authorization_url("state123", None);

        assert!(url.starts_with(AUTHORIZATION_URL));
        assert!(url.contains("appid=wx_test_appid"));
        assert!(url.contains("state=state123"));
        assert!(url.contains("scope=snsapi_login"));
        assert!(url.ends_with("#wechat_redirect"));
    }
}
