//! Session management service.
//!
//! Handles user session lifecycle including creation, validation, rotation, and revocation.
//!
//! # Session Design
//!
//! - Each login creates a new session stored in `user_sessions` table
//! - Sessions are identified by a hashed refresh token
//! - Token rotation: each refresh generates new tokens and invalidates old ones
//! - Token family tracking: detects stolen refresh tokens
//!
//! # Security Features
//!
//! - **Token Rotation**: Every refresh invalidates the old token
//! - **Family Tracking**: If a rotated token is reused, all tokens in the family are revoked
//! - **Session Limits**: Configurable max sessions per user
//! - **Device Tracking**: Records IP, user agent for audit

use std::net::IpAddr;
use std::sync::Arc;

use chrono::{Duration, Utc};
use orthic_storage::WorkspaceStore;
use orthic_telemetry::{debug_, info_, warn_};

use crate::auth::{JwtService, TokenPair};
use crate::error::AuthError;
use crate::store::{CreateSession, SessionStore};
use crate::types::{AuthMethod, Session};

/// Session service configuration.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// Maximum sessions per user (0 = unlimited).
    pub max_sessions_per_user: i64,

    /// Refresh token TTL.
    pub refresh_token_ttl: Duration,

    /// Whether to revoke oldest session when limit is reached.
    pub revoke_oldest_on_limit: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            max_sessions_per_user: 10,
            refresh_token_ttl: Duration::days(30),
            revoke_oldest_on_limit: true,
        }
    }
}

/// Session management service.
///
/// Uses trait objects for flexibility and to avoid generic parameters in AppState.
pub struct SessionService {
    store: Arc<dyn SessionStore>,
    jwt_service: Arc<JwtService>,
    workspace_store: Option<Arc<WorkspaceStore>>,
    config: SessionConfig,
}

impl SessionService {
    /// Create a new session service.
    pub fn new(
        store: Arc<dyn SessionStore>,
        jwt_service: Arc<JwtService>,
        config: SessionConfig,
    ) -> Self {
        Self {
            store,
            jwt_service,
            workspace_store: None,
            config,
        }
    }

    /// Create a new session service with workspace store.
    pub fn with_workspace_store(
        store: Arc<dyn SessionStore>,
        jwt_service: Arc<JwtService>,
        workspace_store: Arc<WorkspaceStore>,
        config: SessionConfig,
    ) -> Self {
        Self {
            store,
            jwt_service,
            workspace_store: Some(workspace_store),
            config,
        }
    }

    /// Create a new session for a user after successful authentication.
    ///
    /// Returns a token pair (access + refresh tokens).
    ///
    /// SECURITY (MED-005 fix): Uses atomic check-and-create to prevent session
    /// limit bypass via race condition. If `revoke_oldest_on_limit` is false,
    /// the session creation is atomic with the limit check.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_session(
        &self,
        user_id: &str,
        email: &str,
        org_id: Option<&str>,
        roles: Vec<String>,
        auth_method: AuthMethod,
        ip_address: Option<IpAddr>,
        user_agent: Option<String>,
    ) -> Result<(Session, TokenPair), AuthError> {
        use crate::store::AtomicCreateResult;

        // Generate session ID
        let session_id = format!("sess_{}", uuid::Uuid::new_v4().simple());

        // Get the default workspace for the organization
        let workspace_id = if let (Some(org), Some(ws_store)) = (org_id, &self.workspace_store) {
            ws_store
                .get_default_workspace(org, user_id)
                .await
                .ok()
                .flatten()
                .map(|ws| ws.id)
        } else {
            None
        };

        // Generate token pair
        let token_pair = self.jwt_service.generate_token_pair(
            user_id,
            email,
            org_id,
            workspace_id.as_deref(),
            roles,
            &session_id,
        )?;

        // Hash the refresh token for storage
        let token_hash = hash_token(&token_pair.refresh_token.token);

        // Create session record
        let expires_at = Utc::now() + self.config.refresh_token_ttl;

        let create_session = CreateSession {
            id: session_id.clone(),
            user_id: user_id.to_string(),
            token_hash,
            token_family: token_pair.refresh_token.family.clone(),
            auth_method,
            organization_id: org_id.map(String::from),
            ip_address,
            user_agent,
            expires_at,
        };

        // Handle session limit
        if self.config.max_sessions_per_user > 0 {
            // SECURITY (MED-005 fix): Use atomic create to prevent race condition
            let result = self
                .store
                .atomic_create_if_under_limit(
                    create_session.clone(),
                    self.config.max_sessions_per_user,
                )
                .await?;

            match result {
                AtomicCreateResult::Success(session) => {
                    info_!(
                        session_id = %session.id,
                        user_id = %user_id,
                        auth_method = ?auth_method,
                        "Session created"
                    );
                    return Ok((session, token_pair));
                }
                AtomicCreateResult::LimitExceeded {
                    active_count,
                    limit,
                } => {
                    if self.config.revoke_oldest_on_limit {
                        // Revoke oldest session and retry
                        self.revoke_oldest_session(user_id).await?;
                        // Now create normally (limit should be satisfied)
                        let session = self.store.create(create_session).await?;
                        info_!(
                            session_id = %session.id,
                            user_id = %user_id,
                            auth_method = ?auth_method,
                            "Session created after revoking oldest"
                        );
                        return Ok((session, token_pair));
                    } else {
                        warn_!(
                            user_id = %user_id,
                            active_count = %active_count,
                            limit = %limit,
                            "Session limit exceeded"
                        );
                        return Err(AuthError::SessionLimitExceeded(limit));
                    }
                }
            }
        }

        // No session limit configured, create directly
        let session = self.store.create(create_session).await?;

        info_!(
            session_id = %session.id,
            user_id = %user_id,
            auth_method = ?auth_method,
            "Session created"
        );

        Ok((session, token_pair))
    }

    /// Refresh a session using a refresh token.
    ///
    /// This performs token rotation: the old token is invalidated and new tokens are issued.
    ///
    /// SECURITY: Uses atomic refresh with row locking to prevent double-spend attacks
    /// where a stolen refresh token could be used concurrently (CRIT-004 fix).
    pub async fn refresh_session(
        &self,
        refresh_token: &str,
        user_id: &str,
        email: &str,
        org_id: Option<&str>,
        roles: Vec<String>,
    ) -> Result<TokenPair, AuthError> {
        use crate::store::AtomicRefreshResult;

        // Verify the refresh token
        let token_info = self.jwt_service.verify_refresh_token(refresh_token)?;

        // Verify user matches
        if token_info.user_id != user_id {
            return Err(AuthError::TokenInvalid("user mismatch".into()));
        }

        // Get the default workspace for the organization
        let workspace_id = if let (Some(org), Some(ws_store)) = (org_id, &self.workspace_store) {
            ws_store
                .get_default_workspace(org, user_id)
                .await
                .ok()
                .flatten()
                .map(|ws| ws.id)
        } else {
            None
        };

        // Generate new token pair (we need this before atomic_refresh to get the new family)
        // Note: session_id comes from the token, will be validated in atomic_refresh
        let new_token_pair = self.jwt_service.generate_token_pair(
            user_id,
            email,
            org_id,
            workspace_id.as_deref(),
            roles.clone(),
            &token_info.session_id,
        )?;

        // Calculate new values
        let token_hash = hash_token(refresh_token);
        let new_hash = hash_token(&new_token_pair.refresh_token.token);
        let new_expires_at = Utc::now() + self.config.refresh_token_ttl;

        // SECURITY: Use atomic refresh with row locking to prevent TOCTOU race condition
        let result = self
            .store
            .atomic_refresh(
                &token_hash,
                &token_info.family,
                &new_hash,
                &new_token_pair.refresh_token.family,
                new_expires_at,
            )
            .await?;

        match result {
            AtomicRefreshResult::Success(session) => {
                debug_!(
                    session_id = %session.id,
                    user_id = %user_id,
                    "Session refreshed atomically"
                );
                Ok(new_token_pair)
            }
            AtomicRefreshResult::TokenReused(reused_user_id) => {
                // Token family reuse detected - revoke all sessions for this user
                warn_!(
                    user_id = %reused_user_id,
                    family = %token_info.family,
                    "Token family reuse detected, revoking all sessions"
                );
                self.store.revoke_all_for_user(&reused_user_id).await?;
                Err(AuthError::RefreshTokenReused)
            }
            AtomicRefreshResult::NotFound => {
                Err(AuthError::SessionNotFound(token_info.session_id.clone()))
            }
            AtomicRefreshResult::Expired => Err(AuthError::SessionExpired),
        }
    }

    /// Revoke a specific session.
    pub async fn revoke_session(&self, session_id: &str) -> Result<(), AuthError> {
        self.store.revoke(session_id).await?;
        info_!(session_id = %session_id, "Session revoked");
        Ok(())
    }

    /// Revoke all sessions for a user.
    pub async fn revoke_all_sessions(&self, user_id: &str) -> Result<i64, AuthError> {
        let count = self.store.revoke_all_for_user(user_id).await?;
        info_!(user_id = %user_id, count = %count, "All sessions revoked");
        Ok(count)
    }

    /// Revoke all sessions except the current one.
    pub async fn revoke_other_sessions(
        &self,
        user_id: &str,
        keep_session_id: &str,
    ) -> Result<i64, AuthError> {
        let count = self
            .store
            .revoke_all_except(user_id, keep_session_id)
            .await?;
        info_!(
            user_id = %user_id,
            keep_session_id = %keep_session_id,
            count = %count,
            "Other sessions revoked"
        );
        Ok(count)
    }

    /// List active sessions for a user.
    pub async fn list_user_sessions(&self, user_id: &str) -> Result<Vec<Session>, AuthError> {
        use crate::store::ListSessionsOptions;

        let options = ListSessionsOptions {
            user_id: Some(user_id.to_string()),
            include_revoked: false,
            include_expired: false,
        };

        self.store.list(options).await
    }

    /// Get a specific session.
    pub async fn get_session(&self, session_id: &str) -> Result<Option<Session>, AuthError> {
        self.store.get_by_id(session_id).await
    }

    /// Cleanup expired sessions.
    pub async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let count = self.store.cleanup_expired().await?;
        if count > 0 {
            info_!(count = %count, "Cleaned up expired sessions");
        }
        Ok(count)
    }

    /// Revoke the oldest session for a user.
    async fn revoke_oldest_session(&self, user_id: &str) -> Result<(), AuthError> {
        use crate::store::ListSessionsOptions;

        let options = ListSessionsOptions {
            user_id: Some(user_id.to_string()),
            include_revoked: false,
            include_expired: false,
        };

        let sessions = self.store.list(options).await?;

        // Find oldest session by created_at
        if let Some(oldest) = sessions.iter().min_by_key(|s| s.created_at) {
            self.store.revoke(&oldest.id).await?;
            debug_!(
                session_id = %oldest.id,
                user_id = %user_id,
                "Revoked oldest session to make room for new one"
            );
        }

        Ok(())
    }
}

/// Hash a token for secure storage.
///
/// Uses SHA-256 to create a one-way hash of the token.
pub fn hash_token(token: &str) -> String {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash_token() {
        let token = "test_token_123";
        let hash1 = hash_token(token);
        let hash2 = hash_token(token);

        // Same input should produce same hash
        assert_eq!(hash1, hash2);

        // Different input should produce different hash
        let hash3 = hash_token("different_token");
        assert_ne!(hash1, hash3);
    }

    #[test]
    fn test_hash_token_is_sha256() {
        let token = "test_token";
        let hash = hash_token(token);

        // SHA-256 produces 256 bits = 64 hex characters
        assert_eq!(
            hash.len(),
            64,
            "hash_token should produce SHA-256 (64 hex chars)"
        );

        // All characters should be valid hex
        assert!(
            hash.chars().all(|c| c.is_ascii_hexdigit()),
            "hash should contain only hex characters"
        );

        // Verify against known SHA-256 hash (computed externally)
        // echo -n "test_token" | sha256sum = 5d5a580d2f8c5b8deea7b9c5c3b36f2c1d93f3e7b5b0f6f5c5d5e5f5g5h5i5j5k
        // Actually let's compute it properly
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(b"test_token");
        let expected = format!("{:x}", hasher.finalize());
        assert_eq!(hash, expected, "hash_token should match SHA-256 output");
    }

    #[test]
    fn test_hash_token_different_inputs_produce_different_hashes() {
        // Security: similar inputs should produce completely different hashes
        let hash1 = hash_token("password1");
        let hash2 = hash_token("password2");
        let hash3 = hash_token("Password1");

        assert_ne!(hash1, hash2);
        assert_ne!(hash1, hash3);
        assert_ne!(hash2, hash3);

        // Hashes should not share common prefixes (avalanche effect)
        assert_ne!(&hash1[..8], &hash2[..8]);
    }

    #[test]
    fn test_session_config_default() {
        let config = SessionConfig::default();
        assert_eq!(config.max_sessions_per_user, 10);
        assert_eq!(config.refresh_token_ttl, Duration::days(30));
        assert!(config.revoke_oldest_on_limit);
    }

    #[test]
    fn test_session_config_custom() {
        let config = SessionConfig {
            max_sessions_per_user: 5,
            refresh_token_ttl: Duration::days(7),
            revoke_oldest_on_limit: false,
        };

        assert_eq!(config.max_sessions_per_user, 5);
        assert_eq!(config.refresh_token_ttl, Duration::days(7));
        assert!(!config.revoke_oldest_on_limit);
    }

    #[test]
    fn test_hash_token_deterministic() {
        // Same input always produces same output
        for _ in 0..100 {
            let hash1 = hash_token("consistent_token");
            let hash2 = hash_token("consistent_token");
            assert_eq!(hash1, hash2);
        }
    }

    #[test]
    fn test_hash_token_different_inputs() {
        let tokens = vec!["token1", "token2", "token3", "abc", "xyz"];
        let mut hashes = std::collections::HashSet::new();

        for token in &tokens {
            let hash = hash_token(token);
            // Each should produce unique hash
            assert!(
                hashes.insert(hash),
                "Hash collision detected for: {}",
                token
            );
        }

        assert_eq!(hashes.len(), tokens.len());
    }

    #[test]
    fn test_hash_token_empty_string() {
        let hash1 = hash_token("");
        let hash2 = hash_token("");
        assert_eq!(hash1, hash2);
        assert!(!hash1.is_empty());
    }

    #[test]
    fn test_hash_token_special_characters() {
        let special_tokens = vec![
            "token@#$%",
            "token\n\r\t",
            "token with spaces",
            "中文token",
            "émoji🎉",
        ];

        for token in special_tokens {
            let hash = hash_token(token);
            assert!(!hash.is_empty());
            // Hash should be hex string
            assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
        }
    }

    // Mock SessionStore for testing
    #[cfg(test)]
    mod mock_store {
        use super::*;
        use crate::types::UserSessionExt;
        use std::collections::HashMap;
        use std::sync::Mutex;

        pub struct MockSessionStore {
            sessions: Arc<Mutex<HashMap<String, Session>>>,
            sessions_by_hash: Arc<Mutex<HashMap<String, String>>>, // hash -> session_id
        }

        impl MockSessionStore {
            pub fn new() -> Self {
                Self {
                    sessions: Arc::new(Mutex::new(HashMap::new())),
                    sessions_by_hash: Arc::new(Mutex::new(HashMap::new())),
                }
            }
        }

        #[async_trait::async_trait]
        impl SessionStore for MockSessionStore {
            async fn get_by_id(&self, id: &str) -> Result<Option<Session>, AuthError> {
                Ok(self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(id)
                    .cloned())
            }

            async fn get_by_token_hash(&self, hash: &str) -> Result<Option<Session>, AuthError> {
                // Lock ordering: sessions first, then sessions_by_hash to prevent deadlock
                let sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let sessions_by_hash = self
                    .sessions_by_hash
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if let Some(id) = sessions_by_hash.get(hash) {
                    Ok(sessions.get(id).cloned())
                } else {
                    Ok(None)
                }
            }

            async fn create(&self, session: CreateSession) -> Result<Session, AuthError> {
                let id = format!("sess_{}", uuid::Uuid::new_v4().simple());
                let created = Session {
                    id: id.clone(),
                    user_id: session.user_id,
                    token_hash: session.token_hash.clone(),
                    token_family: session.token_family,
                    auth_method: session.auth_method.to_string(),
                    organization_id: session.organization_id,
                    ip_address: session.ip_address.map(|ip| ip.to_string()),
                    user_agent: session.user_agent,
                    expires_at: session.expires_at,
                    last_active_at: Utc::now(),
                    revoked_at: None,
                    created_at: Utc::now(),
                };

                // Lock ordering: sessions first, then sessions_by_hash to prevent deadlock
                let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let mut sessions_by_hash = self
                    .sessions_by_hash
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                sessions.insert(id.clone(), created.clone());
                sessions_by_hash.insert(session.token_hash, id);
                Ok(created)
            }

            async fn touch(&self, id: &str) -> Result<(), AuthError> {
                if let Some(session) = self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get_mut(id)
                {
                    session.last_active_at = Utc::now();
                    Ok(())
                } else {
                    Err(AuthError::SessionNotFound(id.to_string()))
                }
            }

            async fn update_token(
                &self,
                id: &str,
                new_hash: &str,
                new_family: &str,
                new_expires_at: chrono::DateTime<chrono::Utc>,
            ) -> Result<(), AuthError> {
                // Lock ordering: sessions first, then sessions_by_hash to prevent deadlock
                // Also recover from poisoned locks
                let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let mut sessions_by_hash = self
                    .sessions_by_hash
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());

                if let Some(session) = sessions.get_mut(id) {
                    // Remove old hash mapping
                    sessions_by_hash.remove(&session.token_hash);

                    // Update session
                    session.token_hash = new_hash.to_string();
                    session.token_family = new_family.to_string();
                    session.expires_at = new_expires_at;

                    // Add new hash mapping
                    sessions_by_hash.insert(new_hash.to_string(), id.to_string());
                    Ok(())
                } else {
                    Err(AuthError::SessionNotFound(id.to_string()))
                }
            }

            async fn revoke(&self, id: &str) -> Result<(), AuthError> {
                if let Some(session) = self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get_mut(id)
                {
                    session.revoked_at = Some(Utc::now());
                    Ok(())
                } else {
                    Err(AuthError::SessionNotFound(id.to_string()))
                }
            }

            async fn revoke_all_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
                let mut count = 0;
                for session in self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .values_mut()
                {
                    if session.user_id == user_id && session.revoked_at.is_none() {
                        session.revoked_at = Some(Utc::now());
                        count += 1;
                    }
                }
                Ok(count)
            }

            async fn revoke_all_except(
                &self,
                user_id: &str,
                keep_session_id: &str,
            ) -> Result<i64, AuthError> {
                let mut count = 0;
                for (id, session) in self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter_mut()
                {
                    if session.user_id == user_id
                        && id != keep_session_id
                        && session.revoked_at.is_none()
                    {
                        session.revoked_at = Some(Utc::now());
                        count += 1;
                    }
                }
                Ok(count)
            }

            async fn list(
                &self,
                options: crate::store::ListSessionsOptions,
            ) -> Result<Vec<Session>, AuthError> {
                let sessions: Vec<Session> = self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .values()
                    .filter(|s| {
                        if let Some(ref user_id) = options.user_id {
                            if s.user_id != *user_id {
                                return false;
                            }
                        }
                        if !options.include_revoked && s.revoked_at.is_some() {
                            return false;
                        }
                        if !options.include_expired && s.expires_at < Utc::now() {
                            return false;
                        }
                        true
                    })
                    .cloned()
                    .collect();
                Ok(sessions)
            }

            async fn count_active_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
                let count = self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .values()
                    .filter(|s| s.user_id == user_id && s.is_valid())
                    .count() as i64;
                Ok(count)
            }

            async fn cleanup_expired(&self) -> Result<i64, AuthError> {
                let now = Utc::now();
                let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let expired_ids: Vec<String> = sessions
                    .iter()
                    .filter(|(_, s)| s.expires_at < now)
                    .map(|(id, _)| id.clone())
                    .collect();

                let count = expired_ids.len() as i64;
                for id in expired_ids {
                    sessions.remove(&id);
                }
                Ok(count)
            }

            async fn check_family_reuse(
                &self,
                family: &str,
                current_session_id: &str,
            ) -> Result<bool, AuthError> {
                // Check if any other session with same family exists
                let has_reuse = self
                    .sessions
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .any(|(id, s)| s.token_family == family && id != current_session_id);
                Ok(has_reuse)
            }

            async fn atomic_refresh(
                &self,
                token_hash: &str,
                expected_family: &str,
                new_hash: &str,
                new_family: &str,
                new_expires_at: chrono::DateTime<chrono::Utc>,
            ) -> Result<crate::store::AtomicRefreshResult, AuthError> {
                use crate::store::AtomicRefreshResult;

                // Lock both maps to simulate transaction
                let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let mut sessions_by_hash = self
                    .sessions_by_hash
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());

                // Find session by token hash
                let session_id = match sessions_by_hash.get(token_hash) {
                    Some(id) => id.clone(),
                    None => return Ok(AtomicRefreshResult::NotFound),
                };

                let session = match sessions.get(&session_id) {
                    Some(s) => s.clone(),
                    None => return Ok(AtomicRefreshResult::NotFound),
                };

                // Check if session is revoked or expired
                if session.revoked_at.is_some() || session.expires_at < Utc::now() {
                    return Ok(AtomicRefreshResult::Expired);
                }

                // Check for family reuse
                let has_reuse = sessions
                    .iter()
                    .any(|(id, s)| s.token_family == expected_family && id != &session_id);

                if has_reuse {
                    return Ok(AtomicRefreshResult::TokenReused(session.user_id.clone()));
                }

                // Update session
                if let Some(s) = sessions.get_mut(&session_id) {
                    sessions_by_hash.remove(&s.token_hash);
                    s.token_hash = new_hash.to_string();
                    s.token_family = new_family.to_string();
                    s.expires_at = new_expires_at;
                    s.last_active_at = Utc::now();
                    sessions_by_hash.insert(new_hash.to_string(), session_id.clone());
                    Ok(AtomicRefreshResult::Success(s.clone()))
                } else {
                    Ok(AtomicRefreshResult::NotFound)
                }
            }

            async fn atomic_create_if_under_limit(
                &self,
                session: CreateSession,
                max_sessions: i64,
            ) -> Result<crate::store::AtomicCreateResult, AuthError> {
                use crate::store::AtomicCreateResult;

                // Lock both maps to simulate transaction
                let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
                let mut sessions_by_hash = self
                    .sessions_by_hash
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());

                // Count active sessions for user
                let active_count = sessions
                    .values()
                    .filter(|s| s.user_id == session.user_id && s.is_valid())
                    .count() as i64;

                if active_count >= max_sessions {
                    return Ok(AtomicCreateResult::LimitExceeded {
                        active_count,
                        limit: max_sessions,
                    });
                }

                // Create session
                let created = Session {
                    id: session.id.clone(),
                    user_id: session.user_id,
                    token_hash: session.token_hash.clone(),
                    token_family: session.token_family,
                    auth_method: session.auth_method.to_string(),
                    organization_id: session.organization_id,
                    ip_address: session.ip_address.map(|ip| ip.to_string()),
                    user_agent: session.user_agent,
                    expires_at: session.expires_at,
                    last_active_at: Utc::now(),
                    revoked_at: None,
                    created_at: Utc::now(),
                };

                sessions.insert(session.id.clone(), created.clone());
                sessions_by_hash.insert(session.token_hash, session.id);
                Ok(AtomicCreateResult::Success(created))
            }
        }
    }

    #[tokio::test]
    async fn test_session_service_create() {
        use crate::auth::JwtConfig;
        use mock_store::MockSessionStore;

        let store: Arc<dyn SessionStore> = Arc::new(MockSessionStore::new());
        let jwt_service = Arc::new(JwtService::new_hs256(
            b"test-secret-key-at-least-32-bytes",
            JwtConfig::default(),
        ));
        let config = SessionConfig {
            max_sessions_per_user: 10,
            refresh_token_ttl: Duration::days(7),
            revoke_oldest_on_limit: true,
        };

        let service = SessionService::new(store.clone(), jwt_service, config);

        let (session, token_pair) = service
            .create_session(
                "usr_123",
                "test@example.com",
                Some("org_456"),
                vec!["member".to_string()],
                crate::types::AuthMethod::Password,
                None,
                None,
            )
            .await
            .unwrap();

        assert_eq!(session.user_id, "usr_123");
        assert_eq!(
            session.auth_method,
            crate::types::AuthMethod::Password.as_str()
        );
        assert!(!token_pair.access_token.token.is_empty());
        assert!(!token_pair.refresh_token.token.is_empty());
    }

    #[tokio::test]
    async fn test_session_service_session_limit() {
        use crate::auth::JwtConfig;
        use mock_store::MockSessionStore;

        let store: Arc<dyn SessionStore> = Arc::new(MockSessionStore::new());
        let jwt_service = Arc::new(JwtService::new_hs256(
            b"test-secret-key-at-least-32-bytes",
            JwtConfig::default(),
        ));
        let config = SessionConfig {
            max_sessions_per_user: 2, // Only allow 2 sessions
            refresh_token_ttl: Duration::days(7),
            revoke_oldest_on_limit: false, // Don't auto-revoke
        };

        let service = SessionService::new(store.clone(), jwt_service, config);

        // Create 2 sessions - should succeed
        service
            .create_session(
                "usr_123",
                "test@example.com",
                None,
                vec![],
                crate::types::AuthMethod::Password,
                None,
                None,
            )
            .await
            .unwrap();

        service
            .create_session(
                "usr_123",
                "test@example.com",
                None,
                vec![],
                crate::types::AuthMethod::Password,
                None,
                None,
            )
            .await
            .unwrap();

        // Third session should fail
        let result = service
            .create_session(
                "usr_123",
                "test@example.com",
                None,
                vec![],
                crate::types::AuthMethod::Password,
                None,
                None,
            )
            .await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AuthError::SessionLimitExceeded(limit) => assert_eq!(limit, 2),
            _ => panic!("Expected SessionLimitExceeded error"),
        }
    }
}
