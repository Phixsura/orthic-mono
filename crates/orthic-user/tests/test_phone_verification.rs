//! Integration tests for PhoneVerificationService.

use orthic_user::auth::{
    PhoneCode, PhoneVerificationConfig, PhoneVerificationService, SendCodeRequest,
    VerifyCodeRequest,
};
use orthic_user::error::{AuthError, UserError};
use orthic_user::notify::MockSmsSender;
use orthic_user::store::{CreatePhoneCode, ListUsersOptions, PhoneCodeStore, UserStore};
use orthic_user::types::{UpdateUser, User, UserStatus};

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

// ============================================================
// Mock UserStore
// ============================================================

#[derive(Clone)]
struct MockUserStore {
    users: Arc<Mutex<HashMap<String, User>>>,
    phone_verified: Arc<Mutex<HashMap<String, bool>>>,
}

impl MockUserStore {
    fn new() -> Self {
        Self {
            users: Arc::new(Mutex::new(HashMap::new())),
            phone_verified: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn add_user(&self, user: User) {
        if let Some(ref phone) = user.phone {
            self.users.lock().unwrap().insert(phone.clone(), user);
        }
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

    async fn get_by_email(&self, _email: &str) -> Result<Option<User>, UserError> {
        Ok(None)
    }

    async fn get_by_phone(&self, phone: &str) -> Result<Option<User>, UserError> {
        Ok(self.users.lock().unwrap().get(phone).cloned())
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

    async fn get_password_hash(&self, _id: &str) -> Result<Option<String>, UserError> {
        Ok(None)
    }

    async fn update_password(&self, _id: &str, _password_hash: &str) -> Result<(), UserError> {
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

    async fn verify_phone(&self, id: &str) -> Result<(), UserError> {
        self.phone_verified
            .lock()
            .unwrap()
            .insert(id.to_string(), true);
        Ok(())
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

// ============================================================
// Mock PhoneCodeStore
// ============================================================

#[derive(Clone)]
struct MockPhoneCodeStore {
    codes: Arc<Mutex<HashMap<String, PhoneCode>>>,
}

impl MockPhoneCodeStore {
    fn new() -> Self {
        Self {
            codes: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[async_trait]
impl PhoneCodeStore for MockPhoneCodeStore {
    async fn create(&self, code: CreatePhoneCode) -> Result<String, AuthError> {
        let id = format!("pvc_{}", uuid::Uuid::new_v4());
        let phone_code = PhoneCode {
            id: id.clone(),
            phone: code.phone.clone(),
            code_hash: code.code_hash,
            expires_at: code.expires_at,
            verified_at: None,
            attempts: 0,
            created_at: Utc::now(),
        };
        self.codes.lock().unwrap().insert(code.phone, phone_code);
        Ok(id)
    }

    async fn find_recent(&self, phone: &str) -> Result<Option<PhoneCode>, AuthError> {
        Ok(self.codes.lock().unwrap().get(phone).cloned())
    }

    async fn increment_attempts(&self, id: &str) -> Result<(), AuthError> {
        let mut codes = self.codes.lock().unwrap();
        for code in codes.values_mut() {
            if code.id == id {
                code.attempts += 1;
                return Ok(());
            }
        }
        Err(AuthError::PhoneCodeInvalid)
    }

    async fn mark_as_verified(&self, id: &str) -> Result<(), AuthError> {
        let mut codes = self.codes.lock().unwrap();
        for code in codes.values_mut() {
            if code.id == id {
                if code.verified_at.is_some() {
                    return Err(AuthError::PhoneCodeAlreadyUsed);
                }
                code.verified_at = Some(Utc::now());
                return Ok(());
            }
        }
        Err(AuthError::PhoneCodeInvalid)
    }

    async fn cleanup_expired(&self) -> Result<i64, AuthError> {
        let mut codes = self.codes.lock().unwrap();
        let before = codes.len();
        codes.retain(|_, c| c.expires_at > Utc::now() && c.verified_at.is_none());
        Ok((before - codes.len()) as i64)
    }
}

// ============================================================
// Test Helpers
// ============================================================

fn create_test_user(phone: &str) -> User {
    User {
        id: format!("usr_{}", uuid::Uuid::new_v4()),
        email: "test@example.com".to_string(),
        email_verified: true,
        display_name: Some("Test User".to_string()),
        avatar_url: None,
        locale: "en-US".to_string(),
        phone: Some(phone.to_string()),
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

fn create_service() -> (
    PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>,
    MockUserStore,
    MockPhoneCodeStore,
    MockSmsSender,
) {
    let user_store = MockUserStore::new();
    let code_store = MockPhoneCodeStore::new();
    let sms_sender = MockSmsSender::new();
    let config = PhoneVerificationConfig::default();
    let service = PhoneVerificationService::new(
        Arc::new(user_store.clone()),
        Arc::new(code_store.clone()),
        Arc::new(sms_sender.clone()),
        config,
    );
    (service, user_store, code_store, sms_sender)
}

// ============================================================
// Tests
// ============================================================

#[tokio::test]
async fn test_send_code_success() {
    let (service, _, _, sms_sender) = create_service();

    let request = SendCodeRequest {
        phone: "+1234567890".to_string(),
    };

    let result = service.send_code(request).await;
    assert!(result.is_ok());

    // Verify SMS was sent
    assert_eq!(sms_sender.count(), 1);
    let last_msg = sms_sender.get_last_message().unwrap();
    assert_eq!(last_msg.to, "+1234567890");
    assert!(last_msg.content.contains("verification code"));
}

#[tokio::test]
async fn test_send_code_invalid_phone_format() {
    let (service, _, _, _) = create_service();

    // Missing + prefix
    let request = SendCodeRequest {
        phone: "1234567890".to_string(),
    };

    let result = service.send_code(request).await;
    assert!(matches!(result, Err(AuthError::InvalidPhoneFormat)));
}

#[tokio::test]
async fn test_send_code_phone_too_short() {
    let (service, _, _, _) = create_service();

    let request = SendCodeRequest {
        phone: "+12345".to_string(),
    };

    let result = service.send_code(request).await;
    assert!(matches!(result, Err(AuthError::InvalidPhoneFormat)));
}

#[tokio::test]
async fn test_send_code_rate_limited() {
    let (service, _, _, _) = create_service();
    let phone = "+1234567890".to_string();

    // First request should succeed
    let request1 = SendCodeRequest {
        phone: phone.clone(),
    };
    let result1 = service.send_code(request1).await;
    assert!(result1.is_ok());

    // Second request immediately should be rate limited
    let request2 = SendCodeRequest { phone };
    let result2 = service.send_code(request2).await;
    assert!(matches!(result2, Err(AuthError::PhoneCodeRateLimited)));
}

#[tokio::test]
async fn test_verify_code_success() {
    let (_, user_store, code_store, sms_sender) = create_service();
    let phone = "+1234567890".to_string();

    // Add user with this phone
    let user = create_test_user(&phone);
    user_store.add_user(user);

    // Create service and send code
    let config = PhoneVerificationConfig::default();
    let service = PhoneVerificationService::new(
        Arc::new(user_store),
        Arc::new(code_store),
        Arc::new(sms_sender.clone()),
        config,
    );

    let send_request = SendCodeRequest {
        phone: phone.clone(),
    };
    service.send_code(send_request).await.unwrap();

    // Get the code from SMS sender
    let last_msg = sms_sender.get_last_message().unwrap();
    // Extract the 6-digit code from the message
    let code: String = last_msg
        .content
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(6)
        .collect();

    // Verify code
    let verify_request = VerifyCodeRequest { phone, code };

    let result = service.verify_code(verify_request).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_verify_code_invalid() {
    let (service, _, _, _) = create_service();
    let phone = "+1234567890".to_string();

    // Send code
    let send_request = SendCodeRequest {
        phone: phone.clone(),
    };
    service.send_code(send_request).await.unwrap();

    // Verify with wrong code
    let verify_request = VerifyCodeRequest {
        phone,
        code: "000000".to_string(),
    };

    let result = service.verify_code(verify_request).await;
    assert!(matches!(result, Err(AuthError::PhoneCodeInvalid)));
}

#[tokio::test]
async fn test_verify_code_no_code_sent() {
    let (service, _, _, _) = create_service();

    let verify_request = VerifyCodeRequest {
        phone: "+1234567890".to_string(),
        code: "123456".to_string(),
    };

    let result = service.verify_code(verify_request).await;
    assert!(matches!(result, Err(AuthError::PhoneCodeInvalid)));
}

#[tokio::test]
async fn test_verify_code_expired() {
    let (_, user_store, code_store, sms_sender) = create_service();
    let phone = "+1234567890".to_string();

    type TestService = PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>;

    // Manually create an expired code
    let code_hash = TestService::hash_code("123456");
    let expired_code = PhoneCode {
        id: "pvc_expired".to_string(),
        phone: phone.clone(),
        code_hash,
        expires_at: Utc::now() - Duration::minutes(10), // Expired
        verified_at: None,
        attempts: 0,
        created_at: Utc::now() - Duration::minutes(15),
    };
    code_store
        .codes
        .lock()
        .unwrap()
        .insert(phone.clone(), expired_code);

    // Create service with custom stores
    let config = PhoneVerificationConfig::default();
    let service = PhoneVerificationService::new(
        Arc::new(user_store),
        Arc::new(code_store),
        Arc::new(sms_sender),
        config,
    );

    let verify_request = VerifyCodeRequest {
        phone,
        code: "123456".to_string(),
    };

    let result = service.verify_code(verify_request).await;
    assert!(matches!(result, Err(AuthError::PhoneCodeExpired)));
}

#[tokio::test]
async fn test_verify_code_already_used() {
    let (_, user_store, code_store, sms_sender) = create_service();
    let phone = "+1234567890".to_string();

    type TestService = PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>;

    // Manually create a used code
    let code_hash = TestService::hash_code("123456");
    let used_code = PhoneCode {
        id: "pvc_used".to_string(),
        phone: phone.clone(),
        code_hash,
        expires_at: Utc::now() + Duration::minutes(5),
        verified_at: Some(Utc::now()), // Already verified
        attempts: 0,
        created_at: Utc::now(),
    };
    code_store
        .codes
        .lock()
        .unwrap()
        .insert(phone.clone(), used_code);

    let config = PhoneVerificationConfig::default();
    let service = PhoneVerificationService::new(
        Arc::new(user_store),
        Arc::new(code_store),
        Arc::new(sms_sender),
        config,
    );

    let verify_request = VerifyCodeRequest {
        phone,
        code: "123456".to_string(),
    };

    let result = service.verify_code(verify_request).await;
    assert!(matches!(result, Err(AuthError::PhoneCodeAlreadyUsed)));
}

#[tokio::test]
async fn test_verify_code_max_attempts() {
    let (_, user_store, code_store, sms_sender) = create_service();
    let phone = "+1234567890".to_string();

    type TestService = PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>;

    // Manually create a code with max attempts reached
    let code_hash = TestService::hash_code("123456");
    let maxed_code = PhoneCode {
        id: "pvc_maxed".to_string(),
        phone: phone.clone(),
        code_hash,
        expires_at: Utc::now() + Duration::minutes(5),
        verified_at: None,
        attempts: 3, // Max attempts = 3 by default
        created_at: Utc::now(),
    };
    code_store
        .codes
        .lock()
        .unwrap()
        .insert(phone.clone(), maxed_code);

    let config = PhoneVerificationConfig::default();
    let service = PhoneVerificationService::new(
        Arc::new(user_store),
        Arc::new(code_store),
        Arc::new(sms_sender),
        config,
    );

    let verify_request = VerifyCodeRequest {
        phone,
        code: "123456".to_string(),
    };

    let result = service.verify_code(verify_request).await;
    assert!(matches!(
        result,
        Err(AuthError::PhoneCodeMaxAttemptsExceeded)
    ));
}

#[tokio::test]
async fn test_code_generation_unique() {
    type TestService = PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>;

    let code1 = TestService::generate_code();
    let code2 = TestService::generate_code();

    // Codes should be different (with very high probability)
    // Note: there's a 1/1000000 chance they're the same
    assert_ne!(code1, code2);
}

#[tokio::test]
async fn test_code_hash_deterministic() {
    type TestService = PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>;

    let hash1 = TestService::hash_code("123456");
    let hash2 = TestService::hash_code("123456");
    let hash3 = TestService::hash_code("654321");

    assert_eq!(hash1, hash2);
    assert_ne!(hash1, hash3);
}

#[tokio::test]
async fn test_send_code_phone_with_spaces() {
    let (service, _, _, _) = create_service();

    // Phone with spaces should be rejected
    let request = SendCodeRequest {
        phone: "+1 234 567 890".to_string(),
    };

    let result = service.send_code(request).await;
    assert!(matches!(result, Err(AuthError::InvalidPhoneFormat)));
}

#[tokio::test]
async fn test_send_code_phone_with_dashes() {
    let (service, _, _, _) = create_service();

    // Phone with dashes should be rejected
    let request = SendCodeRequest {
        phone: "+1-234-567-890".to_string(),
    };

    let result = service.send_code(request).await;
    assert!(matches!(result, Err(AuthError::InvalidPhoneFormat)));
}

#[tokio::test]
async fn test_send_code_phone_with_letters() {
    let (service, _, _, _) = create_service();

    // Phone with letters should be rejected
    let request = SendCodeRequest {
        phone: "+1234567890a".to_string(),
    };

    let result = service.send_code(request).await;
    assert!(matches!(result, Err(AuthError::InvalidPhoneFormat)));
}

#[tokio::test]
async fn test_verify_code_after_max_attempts() {
    let (_, user_store, code_store, sms_sender) = create_service();
    let phone = "+1234567890".to_string();

    type TestService = PhoneVerificationService<MockUserStore, MockPhoneCodeStore, MockSmsSender>;

    // Manually create a code with attempts just below max
    let code_hash = TestService::hash_code("123456");
    let code = PhoneCode {
        id: "pvc_test".to_string(),
        phone: phone.clone(),
        code_hash,
        expires_at: Utc::now() + Duration::minutes(5),
        verified_at: None,
        attempts: 2, // One below max (3)
        created_at: Utc::now(),
    };
    code_store.codes.lock().unwrap().insert(phone.clone(), code);

    let config = PhoneVerificationConfig::default();
    let service = PhoneVerificationService::new(
        Arc::new(user_store),
        Arc::new(code_store.clone()),
        Arc::new(sms_sender),
        config,
    );

    // First wrong attempt should increment to 3
    let verify_request = VerifyCodeRequest {
        phone: phone.clone(),
        code: "000000".to_string(),
    };
    let result = service.verify_code(verify_request).await;
    assert!(matches!(result, Err(AuthError::PhoneCodeInvalid)));

    // Now attempts should be at max (3)
    // Next attempt should fail with max attempts exceeded
    let verify_request2 = VerifyCodeRequest {
        phone,
        code: "123456".to_string(), // Even correct code should fail
    };
    let result2 = service.verify_code(verify_request2).await;
    assert!(matches!(
        result2,
        Err(AuthError::PhoneCodeMaxAttemptsExceeded)
    ));
}
