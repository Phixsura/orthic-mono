//! JWT token generation and validation.
//!
//! Uses RS256 (RSA with SHA-256) for signing. Access tokens are short-lived
//! and contain user claims. Refresh tokens are long-lived and used to obtain
//! new access tokens.

use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{
    decode, encode, Algorithm, DecodingKey, EncodingKey, Header, TokenData, Validation,
};
use orthic_telemetry::{debug_, warn_};
use serde::{Deserialize, Serialize};

use crate::error::AuthError;

/// JWT configuration.
#[derive(Debug, Clone)]
pub struct JwtConfig {
    /// Access token TTL (default: 5 minutes).
    pub access_token_ttl: Duration,

    /// Refresh token TTL (default: 7 days).
    pub refresh_token_ttl: Duration,

    /// Issuer claim (iss).
    pub issuer: String,

    /// Audience claim (aud).
    pub audience: Option<String>,
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            access_token_ttl: Duration::minutes(5),
            refresh_token_ttl: Duration::days(7),
            issuer: "orthic-user".into(),
            audience: None,
        }
    }
}

/// JWT claims for access tokens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject (user ID).
    pub sub: String,

    /// Issuer.
    pub iss: String,

    /// Audience (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aud: Option<String>,

    /// Expiration time (Unix timestamp).
    pub exp: i64,

    /// Issued at (Unix timestamp).
    pub iat: i64,

    /// Not before (Unix timestamp).
    pub nbf: i64,

    /// JWT ID (for blacklist support).
    pub jti: String,

    /// User email.
    pub email: String,

    /// Current organization ID (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub org_id: Option<String>,

    /// Current workspace ID (for resource scoping).
    /// If not set, defaults to user's personal workspace (same as user_id).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,

    /// User roles in current organization.
    #[serde(default)]
    pub roles: Vec<String>,

    /// Session ID (links to user_sessions table).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sid: Option<String>,

    /// Claims version for staleness detection (HIGH-002 fix).
    /// Tokens with version lower than current user version are rejected.
    /// This enables immediate invalidation without short token lifetimes.
    #[serde(default)]
    pub claims_version: i64,
}

impl Claims {
    /// Create new claims for a user.
    pub fn new(
        user_id: &str,
        email: &str,
        config: &JwtConfig,
        org_id: Option<&str>,
        workspace_id: Option<&str>,
        roles: Vec<String>,
        session_id: Option<&str>,
    ) -> Self {
        Self::new_with_version(
            user_id,
            email,
            config,
            org_id,
            workspace_id,
            roles,
            session_id,
            0, // Default version for backward compatibility
        )
    }

    /// Create new claims for a user with explicit claims version.
    ///
    /// The `claims_version` should be fetched from Redis via `ClaimsRefreshService`
    /// to ensure the token reflects the current permission state.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_version(
        user_id: &str,
        email: &str,
        config: &JwtConfig,
        org_id: Option<&str>,
        workspace_id: Option<&str>,
        roles: Vec<String>,
        session_id: Option<&str>,
        claims_version: i64,
    ) -> Self {
        let now = Utc::now();
        let exp = now + config.access_token_ttl;
        let jti = format!("jti_{}", uuid::Uuid::new_v4());

        Self {
            sub: user_id.into(),
            iss: config.issuer.clone(),
            aud: config.audience.clone(),
            exp: exp.timestamp(),
            iat: now.timestamp(),
            nbf: now.timestamp(),
            jti,
            email: email.into(),
            org_id: org_id.map(Into::into),
            workspace_id: workspace_id.map(Into::into),
            roles,
            sid: session_id.map(Into::into),
            claims_version,
        }
    }

    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        Utc::now().timestamp() > self.exp
    }

    /// Get expiration as DateTime.
    pub fn expires_at(&self) -> DateTime<Utc> {
        DateTime::from_timestamp(self.exp, 0).unwrap_or_else(Utc::now)
    }
}

/// Encoded access token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessToken {
    /// The encoded JWT string.
    pub token: String,

    /// Expiration timestamp (Unix).
    pub expires_at: i64,
}

/// Encoded refresh token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshToken {
    /// The encoded JWT string.
    pub token: String,

    /// Expiration timestamp (Unix).
    pub expires_at: i64,

    /// Token family for rotation detection.
    pub family: String,
}

/// A pair of access and refresh tokens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenPair {
    /// Access token (short-lived).
    pub access_token: AccessToken,

    /// Refresh token (long-lived).
    pub refresh_token: RefreshToken,
}

/// JWT service for token operations.
pub struct JwtService {
    config: JwtConfig,
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    validation: Validation,
    algorithm: Algorithm,
}

impl JwtService {
    /// Create a new JWT service with RSA keys.
    ///
    /// # Arguments
    /// * `private_key_pem` - RSA private key in PEM format
    /// * `public_key_pem` - RSA public key in PEM format
    /// * `config` - JWT configuration
    pub fn new(
        private_key_pem: &[u8],
        public_key_pem: &[u8],
        config: JwtConfig,
    ) -> Result<Self, AuthError> {
        let encoding_key = EncodingKey::from_rsa_pem(private_key_pem)
            .map_err(|e| AuthError::Internal(format!("invalid private key: {}", e)))?;

        let decoding_key = DecodingKey::from_rsa_pem(public_key_pem)
            .map_err(|e| AuthError::Internal(format!("invalid public key: {}", e)))?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&config.issuer]);
        if let Some(ref aud) = config.audience {
            validation.set_audience(&[aud]);
        }

        Ok(Self {
            config,
            encoding_key,
            decoding_key,
            validation,
            algorithm: Algorithm::RS256,
        })
    }

    /// Create a new JWT service with HMAC secret.
    ///
    /// This is suitable for development and testing. For production,
    /// use `new()` with RSA keys for better security.
    pub fn new_hs256(secret: &[u8], config: JwtConfig) -> Self {
        let encoding_key = EncodingKey::from_secret(secret);
        let decoding_key = DecodingKey::from_secret(secret);

        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[&config.issuer]);
        if let Some(ref aud) = config.audience {
            validation.set_audience(&[aud]);
        }

        Self {
            config,
            encoding_key,
            decoding_key,
            validation,
            algorithm: Algorithm::HS256,
        }
    }

    /// Generate a token pair for a user.
    pub fn generate_token_pair(
        &self,
        user_id: &str,
        email: &str,
        org_id: Option<&str>,
        workspace_id: Option<&str>,
        roles: Vec<String>,
        session_id: &str,
    ) -> Result<TokenPair, AuthError> {
        debug_!(user_id = %user_id, org_id = ?org_id, session_id = %session_id, "Generating token pair");

        // Generate access token
        let claims = Claims::new(
            user_id,
            email,
            &self.config,
            org_id,
            workspace_id,
            roles,
            Some(session_id),
        );
        let access_token = self.encode_access_token(&claims)?;

        // Generate refresh token
        let refresh_token = self.generate_refresh_token(user_id, session_id)?;

        Ok(TokenPair {
            access_token,
            refresh_token,
        })
    }

    /// Issue an access token with organization context.
    ///
    /// Used for organization switching. Returns just an access token, not a full token pair.
    pub fn issue_token_with_org(
        &self,
        user_id: &str,
        email: Option<&str>,
        org_id: &str,
        workspace_id: Option<&str>,
        role: Option<&str>,
        session_id: Option<&str>,
    ) -> Result<String, AuthError> {
        let roles = role.map(|r| vec![r.to_string()]).unwrap_or_default();
        let claims = Claims::new(
            user_id,
            email.unwrap_or(""),
            &self.config,
            Some(org_id),
            workspace_id,
            roles,
            session_id,
        );
        let access_token = self.encode_access_token(&claims)?;
        Ok(access_token.token)
    }

    /// Encode claims into an access token.
    fn encode_access_token(&self, claims: &Claims) -> Result<AccessToken, AuthError> {
        let header = Header::new(self.algorithm);
        let token = encode(&header, claims, &self.encoding_key)
            .map_err(|e| AuthError::Internal(format!("failed to encode token: {}", e)))?;

        Ok(AccessToken {
            token,
            expires_at: claims.exp,
        })
    }

    /// Generate a refresh token.
    fn generate_refresh_token(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<RefreshToken, AuthError> {
        let now = Utc::now();
        let exp = now + self.config.refresh_token_ttl;
        let family = format!("fam_{}", uuid::Uuid::new_v4());

        // Refresh token has minimal claims
        let claims = serde_json::json!({
            "sub": user_id,
            "iss": self.config.issuer,
            "exp": exp.timestamp(),
            "iat": now.timestamp(),
            "jti": format!("rtk_{}", uuid::Uuid::new_v4()),
            "sid": session_id,
            "fam": family.clone(),
            "typ": "refresh",
        });

        let header = Header::new(self.algorithm);
        let token = encode(&header, &claims, &self.encoding_key)
            .map_err(|e| AuthError::Internal(format!("failed to encode refresh token: {}", e)))?;

        Ok(RefreshToken {
            token,
            expires_at: exp.timestamp(),
            family,
        })
    }

    /// Verify and decode an access token.
    pub fn verify_access_token(&self, token: &str) -> Result<Claims, AuthError> {
        let token_data: TokenData<Claims> = decode(token, &self.decoding_key, &self.validation)
            .map_err(|e| {
                warn_!(error = %e, "Access token verification failed");
                match e.kind() {
                    jsonwebtoken::errors::ErrorKind::ExpiredSignature => AuthError::TokenExpired,
                    jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                        AuthError::TokenInvalid("invalid signature".into())
                    }
                    _ => AuthError::TokenInvalid(e.to_string()),
                }
            })?;

        debug_!(user_id = %token_data.claims.sub, "Access token verified");
        Ok(token_data.claims)
    }

    /// Verify a refresh token and extract session info.
    pub fn verify_refresh_token(&self, token: &str) -> Result<RefreshTokenInfo, AuthError> {
        // Refresh tokens use minimal claims (no aud/nbf), but we still validate
        // exp, signature, and issuer. We must keep exp validation to reject
        // expired refresh tokens at the JWT layer (defense-in-depth alongside
        // session expiry checks in the database).
        let mut validation = self.validation.clone();
        validation.required_spec_claims = ["exp", "sub"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        validation.validate_exp = true;

        let token_data: TokenData<serde_json::Value> =
            decode(token, &self.decoding_key, &validation).map_err(|e| {
                warn_!(error = %e, "Refresh token verification failed");
                match e.kind() {
                    jsonwebtoken::errors::ErrorKind::ExpiredSignature => AuthError::TokenExpired,
                    jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                        AuthError::TokenInvalid("invalid signature".into())
                    }
                    _ => AuthError::TokenInvalid(e.to_string()),
                }
            })?;

        let claims = token_data.claims;

        // Verify it's a refresh token
        if claims.get("typ").and_then(|v| v.as_str()) != Some("refresh") {
            return Err(AuthError::TokenInvalid("not a refresh token".into()));
        }

        let user_id = claims
            .get("sub")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AuthError::TokenInvalid("missing sub".into()))?;

        let session_id = claims
            .get("sid")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AuthError::TokenInvalid("missing sid".into()))?;

        let family = claims
            .get("fam")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AuthError::TokenInvalid("missing fam".into()))?;

        let jti = claims
            .get("jti")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AuthError::TokenInvalid("missing jti".into()))?;

        Ok(RefreshTokenInfo {
            user_id: user_id.into(),
            session_id: session_id.into(),
            family: family.into(),
            jti: jti.into(),
        })
    }

    /// Get the current configuration.
    pub fn config(&self) -> &JwtConfig {
        &self.config
    }
}

/// Information extracted from a refresh token.
#[derive(Debug, Clone)]
pub struct RefreshTokenInfo {
    pub user_id: String,
    pub session_id: String,
    pub family: String,
    pub jti: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> JwtConfig {
        JwtConfig {
            access_token_ttl: Duration::minutes(5),
            refresh_token_ttl: Duration::days(7),
            issuer: "test".into(),
            audience: None,
        }
    }

    fn test_service() -> JwtService {
        JwtService::new_hs256(b"test-secret-key-at-least-32-bytes", test_config())
    }

    #[test]
    fn test_generate_and_verify_access_token() {
        let service = test_service();
        let pair = service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                Some("org_456"),
                Some("ws_123"),
                vec!["member".into()],
                "sess_789",
            )
            .unwrap();

        let claims = service
            .verify_access_token(&pair.access_token.token)
            .unwrap();
        assert_eq!(claims.sub, "usr_123");
        assert_eq!(claims.email, "test@example.com");
        assert_eq!(claims.org_id, Some("org_456".into()));
        assert_eq!(claims.roles, vec!["member"]);
    }

    #[test]
    fn test_claims_expiration() {
        let config = test_config();
        let claims = Claims::new(
            "usr_123",
            "test@example.com",
            &config,
            None,
            None,
            vec![],
            Some("sess_123"),
        );

        assert!(!claims.is_expired());
    }

    #[test]
    fn test_refresh_token_generation() {
        let service = test_service();
        let pair = service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                None,
                None,
                vec![],
                "sess_789",
            )
            .unwrap();

        // Refresh token should have a family
        assert!(!pair.refresh_token.family.is_empty());
        assert!(pair.refresh_token.family.starts_with("fam_"));

        // Expiration should be set
        assert!(pair.refresh_token.expires_at > 0);
    }

    #[test]
    fn test_verify_refresh_token() {
        let service = test_service();
        let pair = service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                Some("org_456"),
                Some("ws_456"),
                vec!["admin".into()],
                "sess_789",
            )
            .unwrap();

        // Verify refresh token
        let token_info = service
            .verify_refresh_token(&pair.refresh_token.token)
            .unwrap();
        assert_eq!(token_info.user_id, "usr_123");
        assert_eq!(token_info.session_id, "sess_789");
        assert_eq!(token_info.family, pair.refresh_token.family);
    }

    #[test]
    fn test_multiple_token_pairs_have_different_families() {
        let service = test_service();

        let pair1 = service
            .generate_token_pair("usr_123", "test@example.com", None, None, vec![], "sess_1")
            .unwrap();

        let pair2 = service
            .generate_token_pair("usr_123", "test@example.com", None, None, vec![], "sess_2")
            .unwrap();

        // Each token pair should have unique family
        assert_ne!(pair1.refresh_token.family, pair2.refresh_token.family);

        // But both should be for same user
        let info1 = service
            .verify_refresh_token(&pair1.refresh_token.token)
            .unwrap();
        let info2 = service
            .verify_refresh_token(&pair2.refresh_token.token)
            .unwrap();
        assert_eq!(info1.user_id, info2.user_id);
    }

    #[test]
    fn test_access_token_contains_all_claims() {
        let service = test_service();
        let roles = vec!["owner".to_string(), "admin".to_string()];
        let pair = service
            .generate_token_pair(
                "usr_456",
                "admin@example.com",
                Some("org_789"),
                Some("ws_789"),
                roles.clone(),
                "sess_abc",
            )
            .unwrap();

        let claims = service
            .verify_access_token(&pair.access_token.token)
            .unwrap();

        // Verify all claims are present
        assert_eq!(claims.sub, "usr_456");
        assert_eq!(claims.email, "admin@example.com");
        assert_eq!(claims.org_id, Some("org_789".to_string()));
        assert_eq!(claims.roles, roles);
        assert_eq!(claims.sid, Some("sess_abc".to_string()));
        assert_eq!(claims.iss, "test");

        // JTI should be set
        assert!(claims.jti.starts_with("jti_"));

        // Timestamps should be reasonable
        assert!(claims.iat > 0);
        assert!(claims.exp > claims.iat);
        assert_eq!(claims.nbf, claims.iat);
    }

    #[test]
    fn test_token_with_no_organization() {
        let service = test_service();
        let pair = service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                None,
                None,
                vec![],
                "sess_789",
            )
            .unwrap();

        let claims = service
            .verify_access_token(&pair.access_token.token)
            .unwrap();
        assert!(claims.org_id.is_none());
        assert!(claims.roles.is_empty());
    }

    #[test]
    fn test_claims_expiration_time() {
        let config = JwtConfig {
            access_token_ttl: chrono::Duration::minutes(15),
            refresh_token_ttl: chrono::Duration::days(30),
            issuer: "test".into(),
            audience: None,
        };

        let claims = Claims::new(
            "usr_123",
            "test@example.com",
            &config,
            None,
            None,
            vec![],
            Some("sess_123"),
        );

        let now = chrono::Utc::now().timestamp();
        let expected_exp = now + 15 * 60; // 15 minutes

        // Allow 2 second tolerance for test execution time
        assert!((claims.exp - expected_exp).abs() <= 2);
    }

    #[test]
    fn test_claims_jti_uniqueness() {
        let config = test_config();
        let mut jtis = std::collections::HashSet::new();

        // Generate 100 tokens and verify JTIs are unique
        for i in 0..100 {
            let claims = Claims::new(
                &format!("usr_{}", i),
                "test@example.com",
                &config,
                None,
                None,
                vec![],
                Some("sess_123"),
            );

            assert!(
                jtis.insert(claims.jti.clone()),
                "Duplicate JTI generated: {}",
                claims.jti
            );
        }

        assert_eq!(jtis.len(), 100);
    }

    #[test]
    fn test_invalid_token_signature() {
        let service = test_service();
        let pair = service
            .generate_token_pair(
                "usr_123",
                "test@example.com",
                None,
                None,
                vec![],
                "sess_789",
            )
            .unwrap();

        // Modify the token (corrupting signature)
        let mut token = pair.access_token.token.clone();
        token.push_str("corrupted");

        // Verification should fail
        let result = service.verify_access_token(&token);
        assert!(result.is_err());
        match result.unwrap_err() {
            AuthError::TokenInvalid(_) => {} // Expected
            _ => panic!("Expected TokenInvalid error"),
        }
    }
}
