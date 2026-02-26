use orthic_user::auth::{JwtConfig, JwtService, SessionConfig, SessionService};
use orthic_user::auth::{LoginConfig, LoginRequest, LoginResponse, LoginService, PasswordHasher};
use orthic_user::error::{AuthError, UserError};
use orthic_user::store::{
    AuthAuditStore, CreateAuditLog, CreateOrganization, CreateSession, InMemoryMfaTokenStore,
    ListAuditLogsOptions, ListOrgsOptions, ListUsersOptions, OrganizationStore, SessionStore,
    UserStore,
};
use orthic_user::types::{
    AuthAuditLog, Organization, OrganizationInvitation, OrganizationMember, Session, UpdateUser,
    User, UserStatus,
};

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
    passwords: Arc<Mutex<HashMap<String, String>>>,
    failed_login_counts: Arc<Mutex<HashMap<String, i32>>>,
}

impl MockUserStore {
    fn new() -> Self {
        Self {
            users: Arc::new(Mutex::new(HashMap::new())),
            passwords: Arc::new(Mutex::new(HashMap::new())),
            failed_login_counts: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn add_user(&self, user: User, password_hash: Option<String>) {
        let user_id = user.id.clone();
        self.users.lock().unwrap().insert(user.email.clone(), user);
        if let Some(hash) = password_hash {
            self.passwords.lock().unwrap().insert(user_id, hash);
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

    async fn update_status(&self, id: &str, status: UserStatus) -> Result<(), UserError> {
        if let Some(user) = self.users.lock().unwrap().values_mut().find(|u| u.id == id) {
            user.status = status.to_string();
            Ok(())
        } else {
            Err(UserError::NotFound(id.to_string()))
        }
    }

    async fn increment_failed_logins(&self, id: &str) -> Result<i32, UserError> {
        let mut counts = self.failed_login_counts.lock().unwrap();
        let count = counts.entry(id.to_string()).or_insert(0);
        *count += 1;
        Ok(*count)
    }

    async fn record_successful_login(
        &self,
        id: &str,
        _ip: Option<IpAddr>,
    ) -> Result<(), UserError> {
        self.failed_login_counts
            .lock()
            .unwrap()
            .insert(id.to_string(), 0);
        Ok(())
    }

    async fn lock_until(&self, id: &str, until: DateTime<Utc>) -> Result<(), UserError> {
        if let Some(user) = self.users.lock().unwrap().values_mut().find(|u| u.id == id) {
            user.locked_until = Some(until);
            Ok(())
        } else {
            Err(UserError::NotFound(id.to_string()))
        }
    }

    async fn unlock(&self, id: &str) -> Result<(), UserError> {
        if let Some(user) = self.users.lock().unwrap().values_mut().find(|u| u.id == id) {
            user.locked_until = None;
            user.status = UserStatus::Active.to_string();
            Ok(())
        } else {
            Err(UserError::NotFound(id.to_string()))
        }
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
}

#[async_trait]
impl SessionStore for MockSessionStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Session>, AuthError> {
        Ok(self.sessions.lock().unwrap().get(id).cloned())
    }

    async fn get_by_token_hash(&self, _hash: &str) -> Result<Option<Session>, AuthError> {
        unimplemented!()
    }

    async fn create(&self, session: CreateSession) -> Result<Session, AuthError> {
        let s = Session {
            id: format!("sess_{}", uuid::Uuid::new_v4()),
            user_id: session.user_id.clone(),
            token_hash: session.token_hash,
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
        self.sessions
            .lock()
            .unwrap()
            .insert(s.id.clone(), s.clone());
        Ok(s)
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

    async fn revoke(&self, id: &str) -> Result<(), AuthError> {
        if let Some(session) = self.sessions.lock().unwrap().get_mut(id) {
            session.revoked_at = Some(Utc::now());
        }
        Ok(())
    }

    async fn revoke_all_for_user(&self, user_id: &str) -> Result<i64, AuthError> {
        let mut sessions = self.sessions.lock().unwrap();
        let mut count = 0;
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
        session: CreateSession,
        _max_sessions: i64,
    ) -> Result<orthic_user::store::AtomicCreateResult, AuthError> {
        let s = self.create(session).await?;
        Ok(orthic_user::store::AtomicCreateResult::Success(s))
    }

    async fn atomic_refresh(
        &self,
        _token_hash: &str,
        _expected_family: &str,
        _new_hash: &str,
        _new_family: &str,
        _new_expires_at: DateTime<Utc>,
    ) -> Result<orthic_user::store::AtomicRefreshResult, AuthError> {
        Ok(orthic_user::store::AtomicRefreshResult::NotFound)
    }
}

// ============================================================
// Mock OrganizationStore
// ============================================================

#[derive(Clone)]
struct MockOrganizationStore {
    orgs: Arc<Mutex<HashMap<String, Organization>>>,
    members: Arc<Mutex<HashMap<String, Vec<OrganizationMember>>>>,
}

impl MockOrganizationStore {
    fn new() -> Self {
        Self {
            orgs: Arc::new(Mutex::new(HashMap::new())),
            members: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[allow(dead_code)]
    fn add_org_with_member(&self, org: Organization, user_id: &str, role: &str) {
        let org_id = org.id.clone();
        self.orgs.lock().unwrap().insert(org_id.clone(), org);
        let member = OrganizationMember {
            id: format!("mem_{}", uuid::Uuid::new_v4()),
            organization_id: org_id.clone(),
            user_id: user_id.to_string(),
            role_id: role.to_string(), // Using role name as role_id for test simplicity
            invited_by: None,
            joined_at: Utc::now(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        self.members
            .lock()
            .unwrap()
            .entry(org_id)
            .or_default()
            .push(member);
    }
}

#[async_trait]
impl OrganizationStore for MockOrganizationStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Organization>, UserError> {
        Ok(self.orgs.lock().unwrap().get(id).cloned())
    }

    async fn create(&self, _org: CreateOrganization) -> Result<Organization, UserError> {
        unimplemented!()
    }

    async fn update(
        &self,
        _id: &str,
        _update: orthic_user::store::UpdateOrganization,
    ) -> Result<Organization, UserError> {
        unimplemented!()
    }

    async fn delete(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn list(&self, options: ListOrgsOptions) -> Result<Vec<Organization>, UserError> {
        let orgs = self.orgs.lock().unwrap();
        let members = self.members.lock().unwrap();

        if let Some(ref user_id) = options.user_id {
            // Filter by user membership
            let user_org_ids: Vec<String> = members
                .iter()
                .filter_map(|(org_id, mems)| {
                    if mems.iter().any(|m| m.user_id == *user_id) {
                        Some(org_id.clone())
                    } else {
                        None
                    }
                })
                .collect();

            Ok(orgs
                .values()
                .filter(|o| user_org_ids.contains(&o.id))
                .cloned()
                .collect())
        } else {
            Ok(orgs.values().cloned().collect())
        }
    }

    async fn get_personal_workspace(
        &self,
        _user_id: &str,
    ) -> Result<Option<Organization>, UserError> {
        Ok(None)
    }

    async fn get_platform_organization(&self) -> Result<Option<Organization>, UserError> {
        let orgs = self.orgs.lock().unwrap();
        Ok(orgs.values().find(|o| o.org_type == "platform").cloned())
    }

    async fn get_members(&self, org_id: &str) -> Result<Vec<OrganizationMember>, UserError> {
        Ok(self
            .members
            .lock()
            .unwrap()
            .get(org_id)
            .cloned()
            .unwrap_or_default())
    }

    async fn add_member(
        &self,
        _org_id: &str,
        _user_id: &str,
        _role: &str,
        _invited_by: Option<&str>,
    ) -> Result<OrganizationMember, UserError> {
        unimplemented!()
    }

    async fn remove_member(&self, _org_id: &str, _user_id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn update_member_role(
        &self,
        _org_id: &str,
        _user_id: &str,
        _role: &str,
    ) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn is_member(&self, org_id: &str, user_id: &str) -> Result<bool, UserError> {
        let members = self.members.lock().unwrap();
        Ok(members
            .get(org_id)
            .map(|mems| mems.iter().any(|m| m.user_id == user_id))
            .unwrap_or(false))
    }

    async fn get_member_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, UserError> {
        let members = self.members.lock().unwrap();
        Ok(members
            .get(org_id)
            .and_then(|mems| mems.iter().find(|m| m.user_id == user_id))
            .map(|m| m.role_id.clone()))
    }

    async fn create_invitation(
        &self,
        _org_id: &str,
        _role: &str,
        _email: Option<&str>,
        _max_uses: Option<i32>,
        _expires_at: Option<DateTime<Utc>>,
        _created_by: &str,
    ) -> Result<orthic_user::types::OrganizationInvitation, UserError> {
        unimplemented!()
    }

    async fn get_invitation_by_code(
        &self,
        _code: &str,
    ) -> Result<Option<orthic_user::types::OrganizationInvitation>, UserError> {
        Ok(None)
    }

    async fn use_invitation(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn delete_invitation(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn list_invitations(
        &self,
        _org_id: &str,
    ) -> Result<Vec<OrganizationInvitation>, UserError> {
        Ok(vec![])
    }
}

// ============================================================
// Mock AuthAuditStore
// ============================================================

#[allow(dead_code)]
#[derive(Clone)]
struct MockAuthAuditStore;

#[async_trait]
impl AuthAuditStore for MockAuthAuditStore {
    async fn create(&self, log: CreateAuditLog) -> Result<AuthAuditLog, AuthError> {
        Ok(AuthAuditLog {
            id: format!("aal_{}", uuid::Uuid::new_v4()),
            event_type: log.event_type,
            user_id: log.user_id,
            organization_id: log.organization_id,
            details: log.details,
            ip_address: log.ip_address,
            user_agent: log.user_agent,
            created_at: Utc::now(),
        })
    }

    async fn get_by_id(&self, _id: &str) -> Result<Option<AuthAuditLog>, AuthError> {
        Ok(None)
    }

    async fn list(&self, _options: ListAuditLogsOptions) -> Result<Vec<AuthAuditLog>, AuthError> {
        Ok(vec![])
    }

    async fn count(&self, _options: ListAuditLogsOptions) -> Result<i64, AuthError> {
        Ok(0)
    }

    async fn count_recent_failed_logins(
        &self,
        _user_id: &str,
        _since: DateTime<Utc>,
    ) -> Result<i64, AuthError> {
        Ok(0)
    }

    async fn count_recent_failed_logins_by_ip(
        &self,
        _ip_address: std::net::IpAddr,
        _since: DateTime<Utc>,
    ) -> Result<i64, AuthError> {
        Ok(0)
    }

    async fn delete_older_than(&self, _before: DateTime<Utc>) -> Result<i64, AuthError> {
        Ok(0)
    }
}

// ============================================================
// Helper functions
// ============================================================

fn create_test_user(email: &str, status: UserStatus) -> User {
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
        status: status.to_string(),
        failed_login_count: 0,
        locked_until: None,
        last_login_at: None,
        last_login_ip: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
        deleted_at: None,
    }
}

async fn create_test_login_service(
) -> Option<(LoginService, Arc<MockUserStore>, Arc<PasswordHasher>)> {
    // This test requires database for WorkspaceStore and AuditService
    let db_url = match std::env::var("DATABASE_URL") {
        Ok(url) => url,
        Err(_) => return None, // Skip test if no database
    };

    let pool = match orthic_storage::create_pool(Some(&db_url)).await {
        Ok(p) => p,
        Err(_) => return None, // Skip test if database connection fails
    };

    let mock_user_store = Arc::new(MockUserStore::new());
    let mock_session_store = Arc::new(MockSessionStore::new());
    let mock_org_store = Arc::new(MockOrganizationStore::new());
    let mock_mfa_token_store = Arc::new(InMemoryMfaTokenStore::new());

    // Cast to trait objects
    let user_store: Arc<dyn UserStore> = mock_user_store.clone();
    let session_store: Arc<dyn SessionStore> = mock_session_store.clone();
    let org_store: Arc<dyn OrganizationStore> = mock_org_store.clone();
    let mfa_token_store: Arc<dyn orthic_user::store::MfaTokenStore> = mock_mfa_token_store.clone();

    // Load test RSA keys
    let private_key = include_bytes!("../tests/test_rsa_private.pem");
    let public_key = include_bytes!("../tests/test_rsa_public.pem");

    // Create JWT service
    let jwt_config = JwtConfig {
        access_token_ttl: Duration::minutes(15),
        refresh_token_ttl: Duration::days(7),
        issuer: "test".to_string(),
        audience: None,
    };
    let jwt_service = Arc::new(JwtService::new(private_key, public_key, jwt_config).unwrap());

    // Create session service
    let session_config = SessionConfig {
        max_sessions_per_user: 10,
        refresh_token_ttl: Duration::days(7),
        revoke_oldest_on_limit: true,
    };
    let session_service = Arc::new(SessionService::new(
        session_store.clone(),
        jwt_service.clone(),
        session_config,
    ));

    // Create password hasher with relaxed policy for testing
    use orthic_user::auth::PasswordPolicy;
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

    // Create workspace store (requires database)
    use orthic_storage::WorkspaceStore;
    let workspace_store = Arc::new(WorkspaceStore::new(pool.clone()));

    // Create audit service with mock store for testing
    use orthic_user::auth::AuditService;
    let audit_store: Arc<dyn AuthAuditStore> = Arc::new(MockAuthAuditStore);
    let audit_service = Arc::new(AuditService::with_defaults(audit_store));

    let login_service = LoginService::new(
        user_store.clone(),
        session_service,
        org_store,
        mfa_token_store,
        password_hasher.clone(),
        jwt_service,
        workspace_store,
        audit_service,
        LoginConfig::default(),
    );

    Some((login_service, mock_user_store, password_hasher))
}

// ============================================================
// Tests
// ============================================================

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_success() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        eprintln!("Skipping test: DATABASE_URL not set");
        return;
    };

    // Create test user
    let user = create_test_user("test@example.com", UserStatus::Active);
    let password = "password123";
    let password_hash = password_hasher.hash(password).unwrap();
    user_store.add_user(user.clone(), Some(password_hash));

    // Attempt login
    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: password.to_string(),
        organization_id: None,
        ip_address: Some("127.0.0.1".to_string()),
        user_agent: Some("test-agent".to_string()),
    };

    let result = service.login(request).await;
    assert!(result.is_ok());

    match result.unwrap() {
        LoginResponse::Success {
            access_token,
            refresh_token,
            ..
        } => {
            assert!(!access_token.is_empty());
            assert!(!refresh_token.is_empty());
        }
        _ => panic!("Expected Success response"),
    }
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_invalid_email() {
    let Some((service, _user_store, _password_hasher)) = create_test_login_service().await else {
        return;
    };

    let request = LoginRequest {
        email: "nonexistent@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(matches!(result, Err(AuthError::InvalidCredentials)));
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_invalid_password() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        return;
    };

    let user = create_test_user("test@example.com", UserStatus::Active);
    let password_hash = password_hasher.hash("correct_password").unwrap();
    user_store.add_user(user, Some(password_hash));

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "wrong_password".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(matches!(result, Err(AuthError::InvalidCredentials)));
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_suspended_account() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        return;
    };

    let user = create_test_user("test@example.com", UserStatus::Suspended);
    let password_hash = password_hasher.hash("password123").unwrap();
    user_store.add_user(user, Some(password_hash));

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(matches!(result, Err(AuthError::AccountSuspended)));
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_pending_account() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        return;
    };

    let user = create_test_user("test@example.com", UserStatus::Pending);
    let password_hash = password_hasher.hash("password123").unwrap();
    user_store.add_user(user, Some(password_hash));

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(matches!(result, Err(AuthError::AccountNotActivated(_))));
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_locked_account() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        return;
    };

    let mut user = create_test_user("test@example.com", UserStatus::Active);
    user.locked_until = Some(Utc::now() + Duration::minutes(15));
    let password_hash = password_hasher.hash("password123").unwrap();
    user_store.add_user(user, Some(password_hash));

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(matches!(result, Err(AuthError::AccountLocked(_))));
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_deleted_account() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        return;
    };

    let mut user = create_test_user("test@example.com", UserStatus::Active);
    user.deleted_at = Some(Utc::now());
    let password_hash = password_hasher.hash("password123").unwrap();
    user_store.add_user(user, Some(password_hash));

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    // Should not leak that account is deleted
    assert!(matches!(result, Err(AuthError::InvalidCredentials)));
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_mfa_enabled() {
    let Some((service, user_store, password_hasher)) = create_test_login_service().await else {
        return;
    };

    let mut user = create_test_user("test@example.com", UserStatus::Active);
    user.mfa_enabled = true;
    let password_hash = password_hasher.hash("password123").unwrap();
    user_store.add_user(user, Some(password_hash));

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(result.is_ok());

    match result.unwrap() {
        LoginResponse::MfaRequired {
            mfa_token, methods, ..
        } => {
            assert!(!mfa_token.is_empty());
            assert!(!methods.is_empty());
        }
        _ => panic!("Expected MfaRequired response"),
    }
}

#[tokio::test]
#[ignore = "requires database"]
async fn test_login_no_password_set() {
    let Some((service, user_store, _password_hasher)) = create_test_login_service().await else {
        return;
    };

    let user = create_test_user("test@example.com", UserStatus::Active);
    user_store.add_user(user, None); // No password set

    let request = LoginRequest {
        email: "test@example.com".to_string(),
        password: "password123".to_string(),
        organization_id: None,
        ip_address: None,
        user_agent: None,
    };

    let result = service.login(request).await;
    assert!(matches!(result, Err(AuthError::InvalidCredentials)));
}
