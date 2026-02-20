//! Integration tests for AuditService and AdminService.

use orthic_user::auth::{AdminService, AuditConfig, AuditContext, AuditService};
use orthic_user::error::AuthError;
use orthic_user::store::{
    AuthAuditStore, CreateAuditLog, ListAuditLogsOptions, SessionStore, UserStore,
};
use orthic_user::types::{
    AuthAuditEvent, AuthAuditLog, AuthMethod, Session, UpdateUser, User, UserStatus,
};

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

// ============================================================
// Mock AuthAuditStore
// ============================================================

#[derive(Clone)]
struct MockAuthAuditStore {
    logs: Arc<Mutex<Vec<AuthAuditLog>>>,
}

impl MockAuthAuditStore {
    fn new() -> Self {
        Self {
            logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn get_logs(&self) -> Vec<AuthAuditLog> {
        self.logs.lock().unwrap().clone()
    }
}

#[async_trait]
impl AuthAuditStore for MockAuthAuditStore {
    async fn create(&self, log: CreateAuditLog) -> Result<AuthAuditLog, AuthError> {
        let id = format!("aal_{}", uuid::Uuid::new_v4());
        let audit_log = AuthAuditLog {
            id: id.clone(),
            event_type: log.event_type,
            user_id: log.user_id,
            organization_id: log.organization_id,
            details: log.details,
            ip_address: log.ip_address,
            user_agent: log.user_agent,
            created_at: Utc::now(),
        };
        self.logs.lock().unwrap().push(audit_log.clone());
        Ok(audit_log)
    }

    async fn get_by_id(&self, id: &str) -> Result<Option<AuthAuditLog>, AuthError> {
        Ok(self
            .logs
            .lock()
            .unwrap()
            .iter()
            .find(|l| l.id == id)
            .cloned())
    }

    async fn list(&self, options: ListAuditLogsOptions) -> Result<Vec<AuthAuditLog>, AuthError> {
        let logs = self.logs.lock().unwrap();
        let mut result: Vec<_> = logs
            .iter()
            .filter(|l| {
                if let Some(ref uid) = options.user_id {
                    if l.user_id.as_ref() != Some(uid) {
                        return false;
                    }
                }
                if let Some(ref event) = options.event_type {
                    if &l.event_type != event {
                        return false;
                    }
                }
                if let Some(ref ip) = options.ip_address {
                    if l.ip_address.as_ref() != Some(ip) {
                        return false;
                    }
                }
                if let Some(ref ua) = options.user_agent {
                    if l.user_agent.as_ref() != Some(ua) {
                        return false;
                    }
                }
                if let Some(ref start) = options.start_time {
                    if l.created_at < *start {
                        return false;
                    }
                }
                if let Some(ref end) = options.end_time {
                    if l.created_at >= *end {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        result.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        let offset = options.offset as usize;
        let limit = options.limit as usize;

        Ok(result.into_iter().skip(offset).take(limit).collect())
    }

    async fn count(&self, options: ListAuditLogsOptions) -> Result<i64, AuthError> {
        let logs = self.list(options).await?;
        Ok(logs.len() as i64)
    }

    async fn count_recent_failed_logins(
        &self,
        user_id: &str,
        since: DateTime<Utc>,
    ) -> Result<i64, AuthError> {
        let logs = self.logs.lock().unwrap();
        let count = logs
            .iter()
            .filter(|l| {
                l.user_id.as_ref() == Some(&user_id.to_string())
                    && l.event_type == AuthAuditEvent::LoginFailed
                    && l.created_at >= since
            })
            .count();
        Ok(count as i64)
    }

    async fn count_recent_failed_logins_by_ip(
        &self,
        ip_address: IpAddr,
        since: DateTime<Utc>,
    ) -> Result<i64, AuthError> {
        let logs = self.logs.lock().unwrap();
        let count = logs
            .iter()
            .filter(|l| {
                l.ip_address == Some(ip_address)
                    && l.event_type == AuthAuditEvent::LoginFailed
                    && l.created_at >= since
            })
            .count();
        Ok(count as i64)
    }

    async fn delete_older_than(&self, before: DateTime<Utc>) -> Result<i64, AuthError> {
        let mut logs = self.logs.lock().unwrap();
        let before_len = logs.len();
        logs.retain(|l| l.created_at >= before);
        Ok((before_len - logs.len()) as i64)
    }
}

// ============================================================
// Mock UserStore
// ============================================================

#[derive(Clone)]
struct MockUserStore {
    users: Arc<Mutex<HashMap<String, User>>>,
}

impl MockUserStore {
    fn new() -> Self {
        Self {
            users: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn add_user(&self, user: User) {
        self.users.lock().unwrap().insert(user.id.clone(), user);
    }

    fn get_user(&self, id: &str) -> Option<User> {
        self.users.lock().unwrap().get(id).cloned()
    }
}

#[async_trait]
impl UserStore for MockUserStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, orthic_user::error::UserError> {
        Ok(self.users.lock().unwrap().get(id).cloned())
    }

    async fn get_by_email(
        &self,
        _email: &str,
    ) -> Result<Option<User>, orthic_user::error::UserError> {
        Ok(None)
    }

    async fn get_by_phone(
        &self,
        _phone: &str,
    ) -> Result<Option<User>, orthic_user::error::UserError> {
        Ok(None)
    }

    async fn create(
        &self,
        _user: orthic_user::types::CreateUser,
    ) -> Result<User, orthic_user::error::UserError> {
        unimplemented!()
    }

    async fn update(
        &self,
        _id: &str,
        _update: UpdateUser,
    ) -> Result<User, orthic_user::error::UserError> {
        unimplemented!()
    }

    async fn delete(&self, _id: &str) -> Result<(), orthic_user::error::UserError> {
        unimplemented!()
    }

    async fn list(
        &self,
        _options: orthic_user::store::ListUsersOptions,
    ) -> Result<Vec<User>, orthic_user::error::UserError> {
        unimplemented!()
    }

    async fn count(
        &self,
        _options: orthic_user::store::ListUsersOptions,
    ) -> Result<i64, orthic_user::error::UserError> {
        unimplemented!()
    }

    async fn get_password_hash(
        &self,
        _id: &str,
    ) -> Result<Option<String>, orthic_user::error::UserError> {
        Ok(None)
    }

    async fn update_password(
        &self,
        _id: &str,
        _password_hash: &str,
    ) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }

    async fn update_status(
        &self,
        id: &str,
        status: UserStatus,
    ) -> Result<(), orthic_user::error::UserError> {
        let mut users = self.users.lock().unwrap();
        if let Some(user) = users.get_mut(id) {
            user.status = status.to_string();
            Ok(())
        } else {
            Err(orthic_user::error::UserError::NotFound(id.to_string()))
        }
    }

    async fn increment_failed_logins(
        &self,
        _id: &str,
    ) -> Result<i32, orthic_user::error::UserError> {
        Ok(1)
    }

    async fn record_successful_login(
        &self,
        _id: &str,
        _ip: Option<IpAddr>,
    ) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }

    async fn lock_until(
        &self,
        id: &str,
        until: DateTime<Utc>,
    ) -> Result<(), orthic_user::error::UserError> {
        let mut users = self.users.lock().unwrap();
        if let Some(user) = users.get_mut(id) {
            user.locked_until = Some(until);
            user.status = UserStatus::Locked.to_string();
            Ok(())
        } else {
            Err(orthic_user::error::UserError::NotFound(id.to_string()))
        }
    }

    async fn unlock(&self, id: &str) -> Result<(), orthic_user::error::UserError> {
        let mut users = self.users.lock().unwrap();
        if let Some(user) = users.get_mut(id) {
            user.locked_until = None;
            user.status = UserStatus::Active.to_string();
            Ok(())
        } else {
            Err(orthic_user::error::UserError::NotFound(id.to_string()))
        }
    }

    async fn verify_email(&self, _id: &str) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }

    async fn verify_phone(&self, _id: &str) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }

    async fn enable_mfa(
        &self,
        _id: &str,
        _secret: &str,
        _recovery_code_hashes: &[String],
    ) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }

    async fn get_mfa_secret(
        &self,
        _id: &str,
    ) -> Result<Option<String>, orthic_user::error::UserError> {
        Ok(None)
    }

    async fn disable_mfa(&self, _id: &str) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }

    async fn use_recovery_code(
        &self,
        _user_id: &str,
        _code_hash: &str,
    ) -> Result<bool, orthic_user::error::UserError> {
        Ok(false)
    }

    async fn count_recovery_codes(
        &self,
        _user_id: &str,
    ) -> Result<usize, orthic_user::error::UserError> {
        Ok(0)
    }

    async fn replace_recovery_codes(
        &self,
        _user_id: &str,
        _code_hashes: &[String],
    ) -> Result<(), orthic_user::error::UserError> {
        Ok(())
    }
}

// ============================================================
// Mock SessionStore
// ============================================================

#[derive(Clone)]
struct MockSessionStore {
    sessions: Arc<Mutex<HashMap<String, Session>>>,
}

impl MockSessionStore {
    fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn add_session(&self, session: Session) {
        self.sessions
            .lock()
            .unwrap()
            .insert(session.id.clone(), session);
    }
}

#[async_trait]
impl SessionStore for MockSessionStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Session>, AuthError> {
        Ok(self.sessions.lock().unwrap().get(id).cloned())
    }

    async fn get_by_token_hash(&self, _hash: &str) -> Result<Option<Session>, AuthError> {
        Ok(None)
    }

    async fn create(
        &self,
        _session: orthic_user::store::CreateSession,
    ) -> Result<Session, AuthError> {
        unimplemented!()
    }

    async fn touch(&self, _id: &str) -> Result<(), AuthError> {
        Ok(())
    }

    async fn update_token(
        &self,
        _id: &str,
        _new_hash: &str,
        _new_family: &str,
        _new_expires_at: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        Ok(())
    }

    async fn revoke(&self, id: &str) -> Result<(), AuthError> {
        let mut sessions = self.sessions.lock().unwrap();
        if let Some(session) = sessions.get_mut(id) {
            session.revoked_at = Some(Utc::now());
        }
        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
        let mut sessions = self.sessions.lock().unwrap();
        let mut count = 0i64;
        for session in sessions.values_mut() {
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
        let mut sessions = self.sessions.lock().unwrap();
        let mut count = 0i64;
        for session in sessions.values_mut() {
            if session.user_id == user_id
                && session.id != keep_session_id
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
        _options: orthic_user::store::ListSessionsOptions,
    ) -> Result<Vec<Session>, AuthError> {
        Ok(self.sessions.lock().unwrap().values().cloned().collect())
    }

    async fn count_active_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
        let sessions = self.sessions.lock().unwrap();
        let count = sessions
            .values()
            .filter(|s| s.user_id == user_id && s.revoked_at.is_none())
            .count();
        Ok(count as i64)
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

// ============================================================
// Helper Functions
// ============================================================

fn create_test_user(id: &str, email: &str) -> User {
    User {
        id: id.to_string(),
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

fn create_test_session(id: &str, user_id: &str) -> Session {
    Session {
        id: id.to_string(),
        user_id: user_id.to_string(),
        token_hash: "hash".to_string(),
        token_family: "family".to_string(),
        auth_method: AuthMethod::Password.to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
        last_active_at: Utc::now(),
        expires_at: Utc::now() + Duration::hours(1),
        revoked_at: None,
        created_at: Utc::now(),
    }
}

// ============================================================
// AuditService Tests
// ============================================================

#[tokio::test]
async fn test_audit_service_log_login_success() {
    let store = Arc::new(MockAuthAuditStore::new());
    let service = AuditService::with_defaults(store.clone());

    let ctx = AuditContext::new()
        .with_ip_str(Some("192.168.1.1"))
        .with_user_agent(Some("Mozilla/5.0".to_string()));

    let details = serde_json::json!({"method": "password"});

    let log = service
        .log_login_success("usr_123", &ctx, details)
        .await
        .unwrap();

    assert_eq!(log.event_type, AuthAuditEvent::LoginSuccess);
    assert_eq!(log.user_id, Some("usr_123".to_string()));
    assert_eq!(log.ip_address, Some("192.168.1.1".parse().unwrap()));

    // Verify it was stored
    let logs = store.get_logs();
    assert_eq!(logs.len(), 1);
}

#[tokio::test]
async fn test_audit_service_log_login_failed() {
    let store = Arc::new(MockAuthAuditStore::new());
    let service = AuditService::with_defaults(store.clone());

    let ctx = AuditContext::new().with_ip_str(Some("10.0.0.1"));
    let details = serde_json::json!({"reason": "invalid_password"});

    // Log failed attempt with user ID
    let _ = service
        .log_login_failed(Some("usr_456"), &ctx, details.clone())
        .await;

    // Log failed attempt without user ID (unknown user)
    let _ = service.log_login_failed(None, &ctx, details).await;

    let logs = store.get_logs();
    assert_eq!(logs.len(), 2);
    assert!(logs
        .iter()
        .all(|l| l.event_type == AuthAuditEvent::LoginFailed));
}

#[tokio::test]
async fn test_audit_service_brute_force_detection_user() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 3,
        max_failed_per_ip: 10,
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false,
    };
    let service = AuditService::new(store.clone(), config);

    let ctx = AuditContext::new().with_ip_str(Some("192.168.1.1"));
    let details = serde_json::json!({"reason": "invalid_password"});

    // Log 2 failed attempts - should not trigger brute force
    for _ in 0..2 {
        let _ = service
            .log_login_failed(Some("usr_target"), &ctx, details.clone())
            .await;
    }

    let status = service.check_brute_force_user("usr_target").await.unwrap();
    assert!(!status.detected);
    assert_eq!(status.attempt_count, 2);

    // Log 1 more - should trigger brute force
    let _ = service
        .log_login_failed(Some("usr_target"), &ctx, details)
        .await;

    let status = service.check_brute_force_user("usr_target").await.unwrap();
    assert!(status.detected);
    assert_eq!(status.attempt_count, 3);
}

#[tokio::test]
async fn test_audit_service_brute_force_detection_ip() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 3, // Lower threshold for IP
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false,
    };
    let service = AuditService::new(store.clone(), config);

    let ip: IpAddr = "10.0.0.100".parse().unwrap();
    let ctx = AuditContext::new().with_ip(Some(ip));
    let details = serde_json::json!({"reason": "invalid_password"});

    // Log 3 failed attempts from same IP with different users
    for i in 0..3 {
        let _ = service
            .log_login_failed(Some(&format!("usr_{}", i)), &ctx, details.clone())
            .await;
    }

    let status = service.check_brute_force_ip(ip).await.unwrap();
    assert!(status.detected);
    assert_eq!(status.attempt_count, 3);
    assert!(status.is_ip_based);
}

#[tokio::test]
async fn test_audit_service_list_user_logs() {
    let store = Arc::new(MockAuthAuditStore::new());
    let service = AuditService::with_defaults(store.clone());

    let ctx = AuditContext::new();

    // Log events for different users
    let _ = service
        .log_login_success("usr_1", &ctx, serde_json::json!({}))
        .await;
    let _ = service
        .log_login_success("usr_1", &ctx, serde_json::json!({}))
        .await;
    let _ = service
        .log_login_success("usr_2", &ctx, serde_json::json!({}))
        .await;

    // Get logs for usr_1
    let logs = service.get_user_logs("usr_1", 10).await.unwrap();
    assert_eq!(logs.len(), 2);
    assert!(logs.iter().all(|l| l.user_id == Some("usr_1".to_string())));
}

// ============================================================
// AdminService Tests
// ============================================================

#[tokio::test]
async fn test_admin_service_revoke_session() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let user = create_test_user("usr_1", "user1@example.com");
    user_store.add_user(user);

    let session = create_test_session("sess_1", "usr_1");
    session_store.add_session(session);

    let admin_service = AdminService::with_audit(user_store, session_store.clone(), audit_service);

    let ctx = AuditContext::new().with_ip_str(Some("192.168.1.100"));

    // Revoke the session
    admin_service
        .revoke_session("sess_1", "admin_1", &ctx)
        .await
        .unwrap();

    // Verify session is revoked
    let session = session_store
        .sessions
        .lock()
        .unwrap()
        .get("sess_1")
        .cloned();
    assert!(session.unwrap().revoked_at.is_some());

    // Verify audit log was created
    let logs = audit_store.get_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].event_type, AuthAuditEvent::SessionRevoked);
}

#[tokio::test]
async fn test_admin_service_revoke_all_user_sessions() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let user = create_test_user("usr_1", "user1@example.com");
    user_store.add_user(user);

    // Add multiple sessions
    session_store.add_session(create_test_session("sess_1", "usr_1"));
    session_store.add_session(create_test_session("sess_2", "usr_1"));
    session_store.add_session(create_test_session("sess_3", "usr_2")); // Different user

    let admin_service = AdminService::with_audit(user_store, session_store.clone(), audit_service);

    let ctx = AuditContext::new();

    // Revoke all sessions for usr_1
    let count = admin_service
        .revoke_all_user_sessions("usr_1", "admin_1", &ctx)
        .await
        .unwrap();

    assert_eq!(count, 2);

    // Verify only usr_1's sessions are revoked
    let sessions = session_store.sessions.lock().unwrap();
    assert!(sessions.get("sess_1").unwrap().revoked_at.is_some());
    assert!(sessions.get("sess_2").unwrap().revoked_at.is_some());
    assert!(sessions.get("sess_3").unwrap().revoked_at.is_none()); // usr_2's session
}

#[tokio::test]
async fn test_admin_service_emergency_disable_user() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let user = create_test_user("usr_1", "user1@example.com");
    user_store.add_user(user);

    session_store.add_session(create_test_session("sess_1", "usr_1"));
    session_store.add_session(create_test_session("sess_2", "usr_1"));

    let admin_service =
        AdminService::with_audit(user_store.clone(), session_store.clone(), audit_service);

    let ctx = AuditContext::new().with_ip_str(Some("10.0.0.1"));

    // Emergency disable
    admin_service
        .emergency_disable_user("usr_1", "Security incident", "admin_1", &ctx)
        .await
        .unwrap();

    // Verify user is suspended
    let user = user_store.get_user("usr_1").unwrap();
    assert_eq!(user.status, UserStatus::Suspended.as_str());

    // Verify all sessions are revoked
    let sessions = session_store.sessions.lock().unwrap();
    assert!(sessions
        .values()
        .all(|s| s.user_id != "usr_1" || s.revoked_at.is_some()));

    // Verify audit log
    let logs = audit_store.get_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].event_type, AuthAuditEvent::UserLocked);
}

#[tokio::test]
async fn test_admin_service_enable_user() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let mut user = create_test_user("usr_1", "user1@example.com");
    user.status = UserStatus::Suspended.to_string();
    user_store.add_user(user);

    let admin_service = AdminService::with_audit(user_store.clone(), session_store, audit_service);

    let ctx = AuditContext::new();

    // Enable user
    admin_service
        .enable_user("usr_1", "admin_1", &ctx)
        .await
        .unwrap();

    // Verify user is active
    let user = user_store.get_user("usr_1").unwrap();
    assert_eq!(user.status, UserStatus::Active.as_str());

    // Verify audit log
    let logs = audit_store.get_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].event_type, AuthAuditEvent::UserUnlocked);
}

#[tokio::test]
async fn test_admin_service_unlock_user() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let mut user = create_test_user("usr_1", "user1@example.com");
    user.status = UserStatus::Locked.to_string();
    user.locked_until = Some(Utc::now() + Duration::hours(1));
    user_store.add_user(user);

    let admin_service = AdminService::with_audit(user_store.clone(), session_store, audit_service);

    let ctx = AuditContext::new();

    // Unlock user
    admin_service
        .unlock_user("usr_1", "admin_1", &ctx)
        .await
        .unwrap();

    // Verify user is unlocked
    let user = user_store.get_user("usr_1").unwrap();
    assert_eq!(user.status, UserStatus::Active.as_str());
    assert!(user.locked_until.is_none());
}

#[tokio::test]
async fn test_admin_service_lock_user_until() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let user = create_test_user("usr_1", "user1@example.com");
    user_store.add_user(user);

    let admin_service = AdminService::with_audit(user_store.clone(), session_store, audit_service);

    let ctx = AuditContext::new();
    let lock_until = Utc::now() + Duration::hours(24);

    // Lock user until specific time
    admin_service
        .lock_user_until("usr_1", lock_until, "Policy violation", "admin_1", &ctx)
        .await
        .unwrap();

    // Verify user is locked
    let user = user_store.get_user("usr_1").unwrap();
    assert_eq!(user.status, UserStatus::Locked.as_str());
    assert!(user.locked_until.is_some());

    // Verify audit log
    let logs = audit_store.get_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].event_type, AuthAuditEvent::UserLocked);
}

#[tokio::test]
async fn test_admin_service_user_not_found() {
    let user_store = Arc::new(MockUserStore::new());
    let session_store = Arc::new(MockSessionStore::new());
    let audit_store = Arc::new(MockAuthAuditStore::new());
    let audit_service = Arc::new(AuditService::with_defaults(audit_store.clone()));

    let admin_service = AdminService::with_audit(user_store, session_store, audit_service);

    let ctx = AuditContext::new();

    // Try to disable non-existent user
    let result = admin_service
        .emergency_disable_user("nonexistent", "Test", "admin_1", &ctx)
        .await;

    assert!(matches!(result, Err(AuthError::UserNotFound(_))));
}

// ============================================================
// Suspicious Activity Detection Tests
// ============================================================

#[tokio::test]
async fn test_audit_service_is_known_ip() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false,
    };
    let service = AuditService::new(store.clone(), config);

    let known_ip: IpAddr = "192.168.1.100".parse().unwrap();
    let unknown_ip: IpAddr = "10.0.0.50".parse().unwrap();

    // Log a successful login from known_ip
    let ctx = AuditContext::new()
        .with_ip(Some(known_ip))
        .with_user_agent(Some("Chrome/120".to_string()));
    let _ = service
        .log_login_success("usr_1", &ctx, serde_json::json!({}))
        .await;

    // known_ip should be recognized
    assert!(service.is_known_ip("usr_1", known_ip).await.unwrap());

    // unknown_ip should not be recognized
    assert!(!service.is_known_ip("usr_1", unknown_ip).await.unwrap());

    // Different user should not have known_ip
    assert!(!service.is_known_ip("usr_2", known_ip).await.unwrap());
}

#[tokio::test]
async fn test_audit_service_is_known_device() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false,
    };
    let service = AuditService::new(store.clone(), config);

    let known_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/120.0.0.0";
    let unknown_ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X) Safari/17.0";

    // Log a successful login with known_ua
    let ctx = AuditContext::new()
        .with_ip_str(Some("192.168.1.1"))
        .with_user_agent(Some(known_ua.to_string()));
    let _ = service
        .log_login_success("usr_1", &ctx, serde_json::json!({}))
        .await;

    // known_ua should be recognized
    assert!(service.is_known_device("usr_1", known_ua).await.unwrap());

    // unknown_ua should not be recognized
    assert!(!service.is_known_device("usr_1", unknown_ua).await.unwrap());

    // Different user should not have known_ua
    assert!(!service.is_known_device("usr_2", known_ua).await.unwrap());
}

#[tokio::test]
async fn test_audit_service_analyze_login_new_ip() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: true,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: true,
    };
    let service = AuditService::new(store.clone(), config);

    // First login (new IP)
    let ctx = AuditContext::new()
        .with_ip_str(Some("192.168.1.1"))
        .with_user_agent(Some("Chrome/120".to_string()));

    let alerts = service.analyze_login("usr_1", &ctx).await.unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(
        alerts[0].alert_type,
        orthic_user::auth::AlertType::NewIpLogin
    );
    assert_eq!(alerts[0].severity, orthic_user::auth::AlertSeverity::Medium);
}

#[tokio::test]
async fn test_audit_service_analyze_login_alerts_disabled() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: true,
        alert_on_new_device: true,
        known_ip_window_days: 30,
        alerts_enabled: false, // Disabled
    };
    let service = AuditService::new(store.clone(), config);

    let ctx = AuditContext::new()
        .with_ip_str(Some("192.168.1.1"))
        .with_user_agent(Some("Chrome/120".to_string()));

    // Should return empty alerts when disabled
    let alerts = service.analyze_login("usr_1", &ctx).await.unwrap();
    assert!(alerts.is_empty());
}

#[tokio::test]
async fn test_audit_service_should_block_login() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 2,
        max_failed_per_ip: 3,
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false,
    };
    let service = AuditService::new(store.clone(), config);

    let ip: IpAddr = "10.0.0.1".parse().unwrap();
    let ctx = AuditContext::new().with_ip(Some(ip));
    let details = serde_json::json!({"reason": "invalid_password"});

    // Initially should not block
    let block = service
        .should_block_login(Some("usr_1"), Some(ip))
        .await
        .unwrap();
    assert!(block.is_none());

    // Add 2 failed attempts for user (reaches threshold)
    for _ in 0..2 {
        let _ = service
            .log_login_failed(Some("usr_1"), &ctx, details.clone())
            .await;
    }

    // Should block due to user threshold
    let block = service
        .should_block_login(Some("usr_1"), Some(ip))
        .await
        .unwrap();
    assert!(block.is_some());
    assert!(!block.unwrap().is_ip_based);

    // Add more failed attempts from same IP but different user
    for _ in 0..1 {
        let _ = service
            .log_login_failed(Some("usr_2"), &ctx, details.clone())
            .await;
    }

    // Should block due to IP threshold (3 total from same IP)
    let block = service
        .should_block_login(Some("usr_3"), Some(ip))
        .await
        .unwrap();
    assert!(block.is_some());
    assert!(block.unwrap().is_ip_based);
}

#[tokio::test]
async fn test_audit_service_get_login_history() {
    let store = Arc::new(MockAuthAuditStore::new());
    let service = AuditService::with_defaults(store.clone());

    let ip1: IpAddr = "192.168.1.1".parse().unwrap();
    let ip2: IpAddr = "192.168.1.2".parse().unwrap();

    // Log successful logins
    let ctx1 = AuditContext::new()
        .with_ip(Some(ip1))
        .with_user_agent(Some("Chrome/120".to_string()));
    let ctx2 = AuditContext::new()
        .with_ip(Some(ip2))
        .with_user_agent(Some("Firefox/120".to_string()));

    let _ = service
        .log_login_success("usr_1", &ctx1, serde_json::json!({}))
        .await;
    let _ = service
        .log_login_success("usr_1", &ctx2, serde_json::json!({}))
        .await;
    let _ = service
        .log_login_success("usr_2", &ctx1, serde_json::json!({}))
        .await;

    // Get login history for usr_1
    let history = service.get_login_history("usr_1", 10).await.unwrap();
    assert_eq!(history.len(), 2);

    // Get login history for usr_2
    let history = service.get_login_history("usr_2", 10).await.unwrap();
    assert_eq!(history.len(), 1);
}

#[tokio::test]
async fn test_audit_service_get_user_known_ips() {
    let store = Arc::new(MockAuthAuditStore::new());
    let service = AuditService::with_defaults(store.clone());

    let ip1: IpAddr = "192.168.1.1".parse().unwrap();
    let ip2: IpAddr = "192.168.1.2".parse().unwrap();

    // Log successful logins from different IPs
    let ctx1 = AuditContext::new().with_ip(Some(ip1));
    let ctx2 = AuditContext::new().with_ip(Some(ip2));

    let _ = service
        .log_login_success("usr_1", &ctx1, serde_json::json!({}))
        .await;
    let _ = service
        .log_login_success("usr_1", &ctx1, serde_json::json!({}))
        .await; // Duplicate IP
    let _ = service
        .log_login_success("usr_1", &ctx2, serde_json::json!({}))
        .await;

    // Get known IPs (should be deduplicated)
    let ips = service.get_user_known_ips("usr_1", 30).await.unwrap();
    assert_eq!(ips.len(), 2);
    assert!(ips.contains(&ip1));
    assert!(ips.contains(&ip2));
}

#[tokio::test]
async fn test_audit_service_cleanup_old_logs() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 1, // 1 day retention
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false,
    };
    let service = AuditService::new(store.clone(), config);

    let ctx = AuditContext::new();

    // Log some events
    let _ = service
        .log_login_success("usr_1", &ctx, serde_json::json!({}))
        .await;
    let _ = service
        .log_login_success("usr_2", &ctx, serde_json::json!({}))
        .await;

    // Verify logs exist
    assert_eq!(store.get_logs().len(), 2);

    // Cleanup should not delete anything (logs are fresh)
    let deleted = service.cleanup_old_logs().await.unwrap();
    assert_eq!(deleted, 0);
    assert_eq!(store.get_logs().len(), 2);
}

#[tokio::test]
async fn test_audit_service_analyze_login_new_ip_and_device() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: true,
        alert_on_new_device: true, // Both enabled
        known_ip_window_days: 30,
        alerts_enabled: true,
    };
    let service = AuditService::new(store.clone(), config);

    // First login with new IP and new device
    let ctx = AuditContext::new()
        .with_ip_str(Some("192.168.1.1"))
        .with_user_agent(Some("Chrome/120".to_string()));

    let alerts = service.analyze_login("usr_1", &ctx).await.unwrap();

    // Should generate 2 alerts: one for new IP, one for new device
    assert_eq!(alerts.len(), 2);

    let alert_types: Vec<_> = alerts.iter().map(|a| &a.alert_type).collect();
    assert!(alert_types.contains(&&orthic_user::auth::AlertType::NewIpLogin));
    assert!(alert_types.contains(&&orthic_user::auth::AlertType::NewDeviceLogin));
}

#[tokio::test]
async fn test_audit_service_analyze_login_known_ip_new_device() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: true,
        alert_on_new_device: true,
        known_ip_window_days: 30,
        alerts_enabled: true,
    };
    let service = AuditService::new(store.clone(), config);

    // First, log a successful login to establish known IP
    let ctx1 = AuditContext::new()
        .with_ip_str(Some("192.168.1.1"))
        .with_user_agent(Some("Chrome/120".to_string()));
    let _ = service
        .log_login_success("usr_1", &ctx1, serde_json::json!({}))
        .await;

    // Now login from same IP but different device
    let ctx2 = AuditContext::new()
        .with_ip_str(Some("192.168.1.1")) // Same IP
        .with_user_agent(Some("Firefox/120".to_string())); // Different device

    let alerts = service.analyze_login("usr_1", &ctx2).await.unwrap();

    // Should only generate 1 alert for new device (IP is now known)
    assert_eq!(alerts.len(), 1);
    assert_eq!(
        alerts[0].alert_type,
        orthic_user::auth::AlertType::NewDeviceLogin
    );
}

#[tokio::test]
async fn test_audit_service_send_brute_force_alert() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: true,
    };
    let service = AuditService::new(store.clone(), config);

    let status = orthic_user::auth::BruteForceStatus {
        detected: true,
        attempt_count: 10,
        threshold: 5,
        is_ip_based: false,
    };
    let ctx = AuditContext::new().with_ip_str(Some("10.0.0.1"));

    // Should not panic, returns () (best-effort)
    service.send_brute_force_alert("usr_1", &status, &ctx).await;
}

#[tokio::test]
async fn test_audit_service_send_alerts_disabled() {
    let store = Arc::new(MockAuthAuditStore::new());
    let config = AuditConfig {
        failed_login_window: Duration::minutes(15),
        max_failed_per_user: 5,
        max_failed_per_ip: 20,
        retention_days: 90,
        alert_on_new_ip: false,
        alert_on_new_device: false,
        known_ip_window_days: 30,
        alerts_enabled: false, // Disabled
    };
    let service = AuditService::new(store.clone(), config);

    let ctx = AuditContext::new().with_ip_str(Some("10.0.0.1"));

    // All these should return early when alerts are disabled
    service
        .send_brute_force_alert(
            "usr_1",
            &orthic_user::auth::BruteForceStatus {
                detected: true,
                attempt_count: 10,
                threshold: 5,
                is_ip_based: false,
            },
            &ctx,
        )
        .await;

    service
        .send_account_locked_alert("usr_1", "test reason", &ctx)
        .await;
    service.send_password_changed_alert("usr_1", &ctx).await;
    service.send_mfa_disabled_alert("usr_1", &ctx).await;
}

#[tokio::test]
async fn test_audit_service_get_login_history_filters_no_ip() {
    let store = Arc::new(MockAuthAuditStore::new());
    let service = AuditService::with_defaults(store.clone());

    let ip: IpAddr = "192.168.1.1".parse().unwrap();

    // Log with IP
    let ctx_with_ip = AuditContext::new()
        .with_ip(Some(ip))
        .with_user_agent(Some("Chrome/120".to_string()));
    let _ = service
        .log_login_success("usr_1", &ctx_with_ip, serde_json::json!({}))
        .await;

    // Log without IP
    let ctx_no_ip = AuditContext::new().with_user_agent(Some("Firefox/120".to_string()));
    let _ = service
        .log_login_success("usr_1", &ctx_no_ip, serde_json::json!({}))
        .await;

    // Get login history - should only have 1 entry (the one with IP)
    let history = service.get_login_history("usr_1", 10).await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].ip_address, ip);
}
