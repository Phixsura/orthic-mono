//! GitHub OAuth 2.0 provider.
//!
//! GitHub uses standard OAuth 2.0 (not OIDC), so we need to make an
//! additional API call to get user information.
//!
//! # Endpoints
//!
//! - Authorization: `https://github.com/login/oauth/authorize`
//! - Token: `https://github.com/login/oauth/access_token`
//! - User API: `https://api.github.com/user`
//! - Emails API: `https://api.github.com/user/emails`
//!
//! # Scopes
//!
//! - `read:user` - Read user profile
//! - `user:email` - Read user email addresses (needed for private emails)

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

use super::{OAuthConfig, OAuthTokens, SocialLoginProvider, SocialProfile};
use crate::error::AuthError;
use crate::types::SocialProvider;

const AUTHORIZATION_URL: &str = "https://github.com/login/oauth/authorize";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const USER_API_URL: &str = "https://api.github.com/user";
const EMAILS_API_URL: &str = "https://api.github.com/user/emails";

/// GitHub OAuth provider.
pub struct GitHubProvider {
    config: OAuthConfig,
    client: Client,
}

impl GitHubProvider {
    /// Create a new GitHub OAuth provider.
    pub fn new(config: OAuthConfig) -> Self {
        Self {
            config,
            client: Client::builder()
                .user_agent("orthic-user")
                .build()
                .expect("Failed to build HTTP client"),
        }
    }

    /// Create with default scopes for login.
    pub fn with_credentials(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
    ) -> Self {
        Self::new(OAuthConfig {
            client_id,
            client_secret,
            redirect_uri,
            scopes: vec!["read:user".to_string(), "user:email".to_string()],
        })
    }

    /// Fetch user's primary verified email.
    async fn fetch_primary_email(
        &self,
        access_token: &str,
    ) -> Result<Option<(String, bool)>, AuthError> {
        let response = self
            .client
            .get(EMAILS_API_URL)
            .bearer_auth(access_token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Emails request failed: {}", e)))?;

        if !response.status().is_success() {
            // User might not have granted email scope
            return Ok(None);
        }

        #[derive(Deserialize)]
        struct GitHubEmail {
            email: String,
            verified: bool,
            primary: bool,
        }

        let emails: Vec<GitHubEmail> = response
            .json()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Failed to parse emails: {}", e)))?;

        // Find primary verified email, or any verified email
        let primary_email = emails
            .iter()
            .find(|e| e.primary && e.verified)
            .or_else(|| emails.iter().find(|e| e.verified))
            .map(|e| (e.email.clone(), e.verified));

        Ok(primary_email)
    }
}

#[derive(Debug, Deserialize)]
struct GitHubTokenResponse {
    access_token: String,
    token_type: String,
    scope: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubUser {
    id: i64,
    login: String,
    name: Option<String>,
    email: Option<String>,
    avatar_url: Option<String>,
    html_url: Option<String>,
    bio: Option<String>,
    company: Option<String>,
    location: Option<String>,
}

#[async_trait]
impl SocialLoginProvider for GitHubProvider {
    fn provider(&self) -> SocialProvider {
        SocialProvider::GitHub
    }

    fn authorization_url(&self, state: &str, _nonce: Option<&str>) -> String {
        let scopes = self.config.scopes.join(" ");
        format!(
            "{}?client_id={}&redirect_uri={}&scope={}&state={}&allow_signup=true",
            AUTHORIZATION_URL,
            urlencoding::encode(&self.config.client_id),
            urlencoding::encode(&self.config.redirect_uri),
            urlencoding::encode(&scopes),
            urlencoding::encode(state),
        )
    }

    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError> {
        let params = [
            ("code", code),
            ("client_id", &self.config.client_id),
            ("client_secret", &self.config.client_secret),
            ("redirect_uri", &self.config.redirect_uri),
        ];

        let response = self
            .client
            .post(TOKEN_URL)
            .header("Accept", "application/json")
            .form(&params)
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Token request failed: {}", e)))?;

        if !response.status().is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AuthError::SocialLoginFailed(format!(
                "Token exchange failed: {}",
                error_body
            )));
        }

        let token_response: GitHubTokenResponse = response
            .json()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("Failed to parse token: {}", e)))?;

        if let Some(error) = token_response.error {
            let description = token_response.error_description.unwrap_or_default();
            return Err(AuthError::SocialLoginFailed(format!(
                "GitHub OAuth error: {} - {}",
                error, description
            )));
        }

        Ok(OAuthTokens {
            access_token: token_response.access_token,
            refresh_token: None, // GitHub doesn't provide refresh tokens
            expires_in: None,    // GitHub tokens don't expire
            token_type: token_response.token_type,
            id_token: None, // GitHub doesn't use OIDC
            scopes: token_response
                .scope
                .map(|s| s.split(',').map(String::from).collect())
                .unwrap_or_default(),
        })
    }

    async fn get_profile(&self, tokens: &OAuthTokens) -> Result<SocialProfile, AuthError> {
        let response = self
            .client
            .get(USER_API_URL)
            .bearer_auth(&tokens.access_token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| AuthError::SocialLoginFailed(format!("User request failed: {}", e)))?;

        if !response.status().is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AuthError::SocialLoginFailed(format!(
                "Failed to get user info: {}",
                error_body
            )));
        }

        let user: GitHubUser = response.json().await.map_err(|e| {
            AuthError::SocialLoginFailed(format!("Failed to parse user info: {}", e))
        })?;

        // GitHub's public profile might not include email, try to fetch it
        let (email, email_verified) = if user.email.is_some() {
            (user.email.clone(), true) // Public email is considered verified
        } else {
            // Fetch from emails API
            match self.fetch_primary_email(&tokens.access_token).await? {
                Some((email, verified)) => (Some(email), verified),
                None => (None, false),
            }
        };

        // Build raw profile first to avoid borrow-after-move
        let raw_profile = serde_json::json!({
            "id": user.id,
            "login": &user.login,
            "name": &user.name,
            "avatar_url": &user.avatar_url,
            "html_url": &user.html_url,
            "bio": &user.bio,
            "company": &user.company,
            "location": &user.location,
        });

        let display_name = user.name.or(Some(user.login.clone()));

        Ok(SocialProfile {
            provider: SocialProvider::GitHub,
            provider_user_id: user.id.to_string(),
            email,
            email_verified,
            display_name,
            avatar_url: user.avatar_url,
            wechat_union_id: None,
            raw_profile,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_github_provider_creation() {
        let provider = GitHubProvider::with_credentials(
            "client_id".to_string(),
            "client_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        assert_eq!(provider.provider(), SocialProvider::GitHub);
        assert_eq!(provider.config.scopes.len(), 2);
        assert!(provider.config.scopes.contains(&"read:user".to_string()));
        assert!(provider.config.scopes.contains(&"user:email".to_string()));
    }

    #[test]
    fn test_authorization_url() {
        let provider = GitHubProvider::with_credentials(
            "test_client_id".to_string(),
            "test_secret".to_string(),
            "http://localhost:3000/callback".to_string(),
        );

        let url = provider.authorization_url("state123", None);

        assert!(url.starts_with(AUTHORIZATION_URL));
        assert!(url.contains("client_id=test_client_id"));
        assert!(url.contains("state=state123"));
        assert!(url.contains("scope="));
        assert!(url.contains("allow_signup=true"));
    }

    #[test]
    fn test_github_user_deserialization() {
        let json = r#"{
            "id": 12345,
            "login": "octocat",
            "name": "The Octocat",
            "email": "octocat@github.com",
            "avatar_url": "https://avatars.githubusercontent.com/u/12345",
            "html_url": "https://github.com/octocat",
            "bio": "Hello!",
            "company": "GitHub",
            "location": "San Francisco"
        }"#;

        let user: GitHubUser = serde_json::from_str(json).unwrap();
        assert_eq!(user.id, 12345);
        assert_eq!(user.login, "octocat");
        assert_eq!(user.name, Some("The Octocat".to_string()));
    }
}
