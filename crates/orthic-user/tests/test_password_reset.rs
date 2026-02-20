use orthic_user::auth::{
    PasswordHasher, PasswordPolicy, PasswordResetConfig, PasswordResetConfirmRequest,
    PasswordResetRequest, PasswordResetService, ResetToken,
};
use orthic_user::error::{AuthError, UserError};
use orthic_user::store::{
    CreateResetToken, ListUsersOptions, ResetTokenStore, SessionStore, UserStore,
};
use orthic_user::types::{Session, UpdateUser, User, UserStatus};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

// Reuse MockUserStore and MockSessionStore from test_login_service
#[derive(Clone)]
struct MockUserStore {
    users: Arc<Mutex<HashMap<String, User>>>,
    passwords: Arc<Mutex<HashMap<String, String>>>,
}

impl MockUserStore {
    fn new() -> Self {
        Self {
            users: Arc::new(Mutex::new(HashMap::new())),
            passwords: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn add_user(&self, user: User) {
        self.users.lock().unwrap().insert(user.email.clone(), user);
    }
}

#[async_trait]
impl UserStore for MockUserStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, UserError> {
        Ok(self
            .users
            .lock()
            .unwrap()
            .values()
            .find(|u| u.id == id)
            .cloned())
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, UserError> {
        Ok(self.users.lock().unwrap().get(email).cloned())
    }

    async fn get_by_phone(&self, _phone: &str) -> Result<Option<User>, UserError> {
        Ok(None)
    }

    async fn create(&self, _user: orthic_user::types::CreateUser) -> Result<User, UserError> {
        unimplemented!()
    }

    async fn update(&self, _id: &str, _update: UpdateUser) -> Result<User, UserError> {
        unimplemented!()
    }

    async fn delete(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn list(&self, _options: ListUsersOptions) -> Result<Vec<User>, UserError> {
        unimplemented!()
    }

    async fn count(&self, _options: ListUsersOptions) -> Result<i64, UserError> {
        unimplemented!()
    }

    async fn get_password_hash(&self, id: &str) -> Result<Option<String>, UserError> {
        Ok(self.passwords.lock().unwrap().get(id).cloned())
    }

    async fn update_password(&self, id: &str, password_hash: &str) -> Result<(), UserError> {
        self.passwords
            .lock()
            .unwrap()
            .insert(id.to_string(), password_hash.to_string());
        Ok(())
    }

    async fn update_status(&self, _id: &str, _status: UserStatus) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn increment_failed_logins(&self, _id: &str) -> Result<i32, UserError> {
        unimplemented!()
    }

    async fn record_successful_login(
        &self,
        _id: &str,
        _ip: Option<IpAddr>,
    ) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn lock_until(&self, _id: &str, _until: DateTime<Utc>) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn unlock(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn verify_email(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn verify_phone(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn enable_mfa(
        &self,
        _id: &str,
        _secret: &str,
        _recovery_code_hashes: &[String],
    ) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn get_mfa_secret(&self, _id: &str) -> Result<Option<String>, UserError> {
        Ok(None)
    }

    async fn disable_mfa(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn use_recovery_code(&self, _user_id: &str, _code_hash: &str) -> Result<bool, UserError> {
        Ok(false)
    }

    async fn count_recovery_codes(&self, _user_id: &str) -> Result<usize, UserError> {
        Ok(0)
    }

    async fn replace_recovery_codes(
        &self,
        _user_id: &str,
        _code_hashes: &[String],
    ) -> Result<(), UserError> {
        unimplemented!()
    }
}

#[derive(Clone)]
struct MockSessionStore {
    revoked_users: Arc<Mutex<Vec<String>>>,
}

impl MockSessionStore {
    fn new() -> Self {
        Self {
            revoked_users: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

#[async_trait]
impl SessionStore for MockSessionStore {
    async fn get_by_id(&self, _id: &str) -> Result<Option<Session>, AuthError> {
        unimplemented!()
    }

    async fn get_by_token_hash(&self, _hash: &str) -> Result<Option<Session>, AuthError> {
        unimplemented!()
    }

    async fn create(
        &self,
        _session: orthic_user::store::CreateSession,
    ) -> Result<Session, AuthError> {
        unimplemented!()
    }

    async fn touch(&self, _id: &str) -> Result<(), AuthError> {
        unimplemented!()
    }

    async fn update_token(
        &self,
        _id: &str,
        _new_hash: &str,
        _new_family: &str,
        _new_expires_at: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        unimplemented!()
    }

    async fn revoke(&self, _id: &str) -> Result<(), AuthError> {
        unimplemented!()
    }

    async fn revoke_all_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
        self.revoked_users.lock().unwrap().push(user_id.to_string());
        Ok(1)
    }

    async fn revoke_all_except(
        &self,
        _user_id: &str,
        _keep_session_id: &str,
    ) -> Result<i64, AuthError> {
        unimplemented!()
    }

    async fn list(
        &self,
        _options: orthic_user::store::ListSessionsOptions,
    ) -> Result<Vec<Session>, AuthError> {
        unimplemented!()
    }

    async fn count_active_for_user(&self, _user_id: &str) -> Result<i64, AuthError> {
        Ok(0)
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        Ok(0)
    }

    async fn check_family_reuse(
        &self,
        _family: &str,
        _current_session_id: &str,
    ) -> Result<bool, AuthError> {
        Ok(false)
    }

    async fn atomic_create_if_under_limit(
        &self,
        _session: orthic_user::store::CreateSession,
        _max_sessions: i64,
    ) -> Result<orthic_user::store::AtomicCreateResult, AuthError> {
        unimplemented!()
    }

    async fn atomic_refresh(
        &self,
        _token_hash: &str,
        _expected_family: &str,
        _new_hash: &str,
        _new_family: &str,
        _new_expires_at: DateTime<Utc>,
    ) -> Result<orthic_user::store::AtomicRefreshResult, AuthError> {
        unimplemented!()
    }
}

#[derive(Clone)]
struct MockResetTokenStore {
    tokens: Arc<Mutex<HashMap<String, ResetToken>>>,
}

impl MockResetTokenStore {
    fn new() -> Self {
        Self {
            tokens: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl ResetTokenStore for MockResetTokenStore {
    async fn create(&self, token: CreateResetToken) -> Result<String, AuthError> {
        let id = format!("prt_{}", uuid::Uuid::new_v4());
        let reset_token = ResetToken {
            id: id.clone(),
            user_id: token.user_id,
            token_hash: token.token_hash,
            expires_at: token.expires_at,
            used_at: None,
            created_at: Utc::now(),
        };
        self.tokens
            .lock()
            .unwrap()
            .insert(reset_token.token_hash.clone(), reset_token);
        Ok(id)
    }

    async fn find_by_hash(&self, hash: &str) -> Result<Option<ResetToken>, AuthError> {
        Ok(self.tokens.lock().unwrap().get(hash).cloned())
    }

    async fn mark_as_used(&self, id: &str) -> Result<(), AuthError> {
        let mut tokens = self.tokens.lock().unwrap();
        for token in tokens.values_mut() {
            if token.id == id && token.used_at.is_none() {
                token.used_at = Some(Utc::now());
                return Ok(());
            }
        }
        Err(AuthError::InvalidResetToken)
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let mut tokens = self.tokens.lock().unwrap();
        let before_count = tokens.len();
        tokens.retain(|_, t| t.used_at.is_none() && Utc::now() <= t.expires_at);
        Ok((before_count - tokens.len()) as i64)
    }
}

fn create_test_user(email: &str) -> User {
    User {
        id: format!("usr_{}", uuid::Uuid::new_v4()),
        email: email.to_string(),
        email_verified: true,
        display_name: Some("Test User".to_string()),
        avatar_url: None,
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
    }
}

fn create_test_reset_service() -> (
    PasswordResetService,
    Arc<MockUserStore>,
    Arc<MockSessionStore>,
    Arc<MockResetTokenStore>,
    Arc<PasswordHasher>,
) {
    let mock_user_store = Arc::new(MockUserStore::new());
    let mock_session_store = Arc::new(MockSessionStore::new());
    let mock_reset_token_store = Arc::new(MockResetTokenStore::new());

    // Cast to trait objects
    let user_store: Arc<dyn UserStore> = mock_user_store.clone();
    let session_store: Arc<dyn SessionStore> = mock_session_store.clone();
    let reset_token_store: Arc<dyn ResetTokenStore> = mock_reset_token_store.clone();

    let policy = PasswordPolicy {
        min_length: 6,
        max_length: 128,
        require_uppercase: false,
        require_lowercase: false,
        require_digit: false,
        require_special: false,
        min_strength: orthic_user::auth::PasswordStrength::VeryWeak,
    };
    let password_hasher = Arc::new(PasswordHasher::with_policy(policy));

    let config = PasswordResetConfig::default();

    let service = PasswordResetService::new(
        user_store.clone(),
        session_store.clone(),
        reset_token_store.clone(),
        password_hasher.clone(),
        config,
    );

    (
        service,
        mock_user_store,
        mock_session_store,
        mock_reset_token_store,
        password_hasher,
    )
}

#[tokio::test]
async fn test_request_reset_success() {
    let (service, user_store, _, _, _) = create_test_reset_service();

    let user = create_test_user("test@example.com");
    user_store.add_user(user);

    let request = PasswordResetRequest {
        email: "test@example.com".to_string(),
    };

    let result = service.request_reset(request).await;
    assert!(result.is_ok());
    let token = result.unwrap();
    assert!(token.is_some());
    assert!(!token.unwrap().is_empty());
}

#[tokio::test]
async fn test_request_reset_nonexistent_user() {
    let (service, _, _, _, _) = create_test_reset_service();

    let request = PasswordResetRequest {
        email: "nonexistent@example.com".to_string(),
    };

    // Should return None but no error (don't leak user existence)
    let result = service.request_reset(request).await;
    assert!(result.is_ok());
    assert!(result.unwrap().is_none());
}

#[tokio::test]
async fn test_request_reset_deleted_user() {
    let (service, user_store, _, _, _) = create_test_reset_service();

    let mut user = create_test_user("deleted@example.com");
    user.deleted_at = Some(Utc::now());
    user_store.add_user(user);

    let request = PasswordResetRequest {
        email: "deleted@example.com".to_string(),
    };

    // Should return None (don't leak deletion)
    let result = service.request_reset(request).await;
    assert!(result.is_ok());
    assert!(result.unwrap().is_none());
}

#[tokio::test]
async fn test_confirm_reset_success() {
    let (service, user_store, session_store, _, password_hasher) = create_test_reset_service();

    let user = create_test_user("test@example.com");
    user_store.add_user(user.clone());

    // Request reset
    let request = PasswordResetRequest {
        email: "test@example.com".to_string(),
    };
    let token = service.request_reset(request).await.unwrap().unwrap();

    // Confirm reset
    let confirm = PasswordResetConfirmRequest {
        token,
        new_password: "NewPass123!".to_string(),
    };

    let result = service.confirm_reset(confirm).await;
    assert!(result.is_ok());

    // Verify password was updated
    let new_hash = user_store
        .get_password_hash(&user.id)
        .await
        .unwrap()
        .unwrap();
    assert!(password_hasher.verify("NewPass123!", &new_hash).unwrap());

    // Verify sessions were revoked
    let revoked = session_store.revoked_users.lock().unwrap();
    assert!(revoked.contains(&user.id));
}

#[tokio::test]
async fn test_confirm_reset_invalid_token() {
    let (service, _, _, _, _) = create_test_reset_service();

    let confirm = PasswordResetConfirmRequest {
        token: "invalid_token".to_string(),
        new_password: "NewPass123!".to_string(),
    };

    let result = service.confirm_reset(confirm).await;
    assert!(matches!(result, Err(AuthError::InvalidResetToken)));
}

#[tokio::test]
async fn test_confirm_reset_token_already_used() {
    let (service, user_store, _, _reset_token_store, _) = create_test_reset_service();

    let user = create_test_user("test@example.com");
    user_store.add_user(user);

    // Request reset
    let request = PasswordResetRequest {
        email: "test@example.com".to_string(),
    };
    let token = service.request_reset(request).await.unwrap().unwrap();

    // Use token once
    let confirm = PasswordResetConfirmRequest {
        token: token.clone(),
        new_password: "NewPass123!".to_string(),
    };
    service.confirm_reset(confirm).await.unwrap();

    // Try to use again
    let confirm2 = PasswordResetConfirmRequest {
        token,
        new_password: "AnotherPass456!".to_string(),
    };

    let result = service.confirm_reset(confirm2).await;
    assert!(matches!(result, Err(AuthError::ResetTokenUsed)));
}

#[tokio::test]
async fn test_verify_token_valid() {
    let (service, user_store, _, _, _) = create_test_reset_service();

    let user = create_test_user("test@example.com");
    user_store.add_user(user);

    let request = PasswordResetRequest {
        email: "test@example.com".to_string(),
    };
    let token = service.request_reset(request).await.unwrap().unwrap();

    let is_valid = service.verify_token(&token).await.unwrap();
    assert!(is_valid);
}

#[tokio::test]
async fn test_verify_token_invalid() {
    let (service, _, _, _, _) = create_test_reset_service();

    let is_valid = service.verify_token("invalid_token").await.unwrap();
    assert!(!is_valid);
}

#[tokio::test]
async fn test_token_generation_unique() {
    let token1 = PasswordResetService::generate_token();
    let token2 = PasswordResetService::generate_token();
    assert_ne!(token1, token2);
}

#[tokio::test]
async fn test_token_hash_deterministic() {
    let token = "test_token_123";
    let hash1 = PasswordResetService::hash_token(token);
    let hash2 = PasswordResetService::hash_token(token);
    assert_eq!(hash1, hash2);
}
