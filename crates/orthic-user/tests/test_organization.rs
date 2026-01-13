//! Organization management integration tests.

use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use orthic_user::error::UserError;
use orthic_user::org::{
    AcceptInvitationRequest, AddMemberRequest, CreateInvitationRequest, CreateOrganizationRequest,
    OrganizationHandler, OrganizationService, OrganizationServiceConfig,
};
use orthic_user::store::{
    CreateOrganization, ListOrgsOptions, ListUsersOptions, OrganizationStore, UpdateOrganization,
    UserStore,
};
use orthic_user::types::{
    CreateUser, Organization, OrganizationInvitation, OrganizationInvitationExt,
    OrganizationMember, OrganizationType, UpdateUser, User, UserStatus,
};

// ============================================================
// Mock OrganizationStore
// ============================================================

#[derive(Clone)]
struct MockOrganizationStore {
    organizations: Arc<Mutex<HashMap<String, Organization>>>,
    members: Arc<Mutex<Vec<OrganizationMember>>>,
    invitations: Arc<Mutex<HashMap<String, OrganizationInvitation>>>,
    next_id: Arc<Mutex<u32>>,
}

impl MockOrganizationStore {
    fn new() -> Self {
        Self {
            organizations: Arc::new(Mutex::new(HashMap::new())),
            members: Arc::new(Mutex::new(Vec::new())),
            invitations: Arc::new(Mutex::new(HashMap::new())),
            next_id: Arc::new(Mutex::new(1)),
        }
    }

    fn generate_id(&self, prefix: &str) -> String {
        let mut id = self.next_id.lock().unwrap();
        let result = format!("{}_{:03}", prefix, *id);
        *id += 1;
        result
    }
}

#[async_trait]
impl OrganizationStore for MockOrganizationStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<Organization>, UserError> {
        Ok(self.organizations.lock().unwrap().get(id).cloned())
    }

    async fn create(&self, data: CreateOrganization) -> Result<Organization, UserError> {
        let id = self.generate_id("org");
        let now = Utc::now();
        let org = Organization {
            id: id.clone(),
            name: data.name.clone(),
            slug: id.clone(),
            owner_user_id: data.owner_user_id.clone(),
            org_type: data.org_type.to_string(),
            description: data.description,
            logo_url: None,
            website: None,
            settings: None,
            max_members: Some(100),
            max_routes: Some(50),
            max_api_keys: Some(100),
            allowed_email_domains: None,
            security_policy: Some(serde_json::json!({})),
            sso_required: false,
            status: "active".to_string(),
            deleted_at: None,
            created_at: now,
            updated_at: now,
        };
        self.organizations
            .lock()
            .unwrap()
            .insert(id.clone(), org.clone());

        // Add owner as member
        let member = OrganizationMember {
            id: self.generate_id("om"),
            organization_id: id.clone(),
            user_id: data.owner_user_id.clone(),
            role_id: "owner".to_string(), // Using role name as role_id for test simplicity
            invited_by: None,
            joined_at: now,
            created_at: now,
            updated_at: now,
        };
        self.members.lock().unwrap().push(member);

        Ok(org)
    }

    async fn update(&self, id: &str, data: UpdateOrganization) -> Result<Organization, UserError> {
        let mut orgs = self.organizations.lock().unwrap();
        let org = orgs
            .get_mut(id)
            .ok_or_else(|| UserError::OrganizationNotFound(id.to_string()))?;

        if let Some(name) = data.name {
            org.name = name;
        }
        if let Some(desc) = data.description {
            org.description = Some(desc);
        }
        if let Some(sso) = data.sso_required {
            org.sso_required = sso;
        }
        if let Some(domains) = data.allowed_email_domains {
            org.allowed_email_domains = Some(domains);
        }
        org.updated_at = Utc::now();

        Ok(org.clone())
    }

    async fn delete(&self, id: &str) -> Result<(), UserError> {
        self.organizations.lock().unwrap().remove(id);
        self.members
            .lock()
            .unwrap()
            .retain(|m| m.organization_id != id);
        Ok(())
    }

    async fn list(&self, options: ListOrgsOptions) -> Result<Vec<Organization>, UserError> {
        let orgs = self.organizations.lock().unwrap();
        let members = self.members.lock().unwrap();

        if let Some(user_id) = options.user_id {
            let user_org_ids: Vec<_> = members
                .iter()
                .filter(|m| m.user_id == user_id)
                .map(|m| m.organization_id.clone())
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
        user_id: &str,
    ) -> Result<Option<Organization>, UserError> {
        let orgs = self.organizations.lock().unwrap();
        let members = self.members.lock().unwrap();

        for member in members.iter() {
            if member.user_id == user_id && member.role_id == "owner" {
                if let Some(org) = orgs.get(&member.organization_id) {
                    if org.org_type == OrganizationType::Personal.as_str() {
                        return Ok(Some(org.clone()));
                    }
                }
            }
        }
        Ok(None)
    }

    async fn get_platform_organization(&self) -> Result<Option<Organization>, UserError> {
        let orgs = self.organizations.lock().unwrap();
        Ok(orgs
            .values()
            .find(|o| o.org_type == "platform")
            .cloned())
    }

    async fn get_members(&self, org_id: &str) -> Result<Vec<OrganizationMember>, UserError> {
        Ok(self
            .members
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.organization_id == org_id)
            .cloned()
            .collect())
    }

    async fn add_member(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
        invited_by: Option<&str>,
    ) -> Result<OrganizationMember, UserError> {
        let now = Utc::now();
        let member = OrganizationMember {
            id: self.generate_id("om"),
            organization_id: org_id.to_string(),
            user_id: user_id.to_string(),
            role_id: role.to_string(), // Using role name as role_id for test simplicity
            invited_by: invited_by.map(|s| s.to_string()),
            joined_at: now,
            created_at: now,
            updated_at: now,
        };
        self.members.lock().unwrap().push(member.clone());
        Ok(member)
    }

    async fn remove_member(&self, org_id: &str, user_id: &str) -> Result<(), UserError> {
        self.members
            .lock()
            .unwrap()
            .retain(|m| !(m.organization_id == org_id && m.user_id == user_id));
        Ok(())
    }

    async fn update_member_role(
        &self,
        org_id: &str,
        user_id: &str,
        role: &str,
    ) -> Result<(), UserError> {
        let mut members = self.members.lock().unwrap();
        for m in members.iter_mut() {
            if m.organization_id == org_id && m.user_id == user_id {
                m.role_id = role.to_string();
                break;
            }
        }
        Ok(())
    }

    async fn is_member(&self, org_id: &str, user_id: &str) -> Result<bool, UserError> {
        Ok(self
            .members
            .lock()
            .unwrap()
            .iter()
            .any(|m| m.organization_id == org_id && m.user_id == user_id))
    }

    async fn get_member_role(
        &self,
        org_id: &str,
        user_id: &str,
    ) -> Result<Option<String>, UserError> {
        Ok(self
            .members
            .lock()
            .unwrap()
            .iter()
            .find(|m| m.organization_id == org_id && m.user_id == user_id)
            .map(|m| m.role_id.clone()))
    }

    async fn create_invitation(
        &self,
        org_id: &str,
        role: &str,
        email: Option<&str>,
        max_uses: Option<i32>,
        expires_at: Option<chrono::DateTime<Utc>>,
        created_by: &str,
    ) -> Result<OrganizationInvitation, UserError> {
        let id = self.generate_id("inv");
        let code = format!("invite_{}", id);
        let invitation = OrganizationInvitation {
            id: id.clone(),
            organization_id: org_id.to_string(),
            code: code.clone(),
            role: role.to_string(),
            email: email.map(|s| s.to_string()),
            max_uses,
            use_count: 0,
            expires_at,
            created_by: created_by.to_string(),
            created_at: Utc::now(),
        };
        self.invitations
            .lock()
            .unwrap()
            .insert(code, invitation.clone());
        Ok(invitation)
    }

    async fn get_invitation_by_code(
        &self,
        code: &str,
    ) -> Result<Option<OrganizationInvitation>, UserError> {
        Ok(self.invitations.lock().unwrap().get(code).cloned())
    }

    async fn use_invitation(&self, id: &str) -> Result<(), UserError> {
        let mut invitations = self.invitations.lock().unwrap();
        for inv in invitations.values_mut() {
            if inv.id == id {
                inv.use_count += 1;
                break;
            }
        }
        Ok(())
    }

    async fn delete_invitation(&self, id: &str) -> Result<(), UserError> {
        let mut invitations = self.invitations.lock().unwrap();
        invitations.retain(|_, v| v.id != id);
        Ok(())
    }

    async fn list_invitations(
        &self,
        org_id: &str,
    ) -> Result<Vec<OrganizationInvitation>, UserError> {
        let invitations = self.invitations.lock().unwrap();
        let now = Utc::now();
        Ok(invitations
            .values()
            .filter(|inv| {
                inv.organization_id == org_id
                    && inv.expires_at.map(|e| e > now).unwrap_or(true)
                    && inv.max_uses.map(|m| inv.use_count < m).unwrap_or(true)
            })
            .cloned()
            .collect())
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
}

#[async_trait]
impl UserStore for MockUserStore {
    async fn get_by_id(&self, id: &str) -> Result<Option<User>, UserError> {
        Ok(self.users.lock().unwrap().get(id).cloned())
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, UserError> {
        Ok(self
            .users
            .lock()
            .unwrap()
            .values()
            .find(|u| u.email == email)
            .cloned())
    }

    async fn get_by_phone(&self, _phone: &str) -> Result<Option<User>, UserError> {
        Ok(None)
    }

    async fn create(&self, _user: CreateUser) -> Result<User, UserError> {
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

    async fn count(&self, _options: ListUsersOptions) -> Result<u64, UserError> {
        unimplemented!()
    }

    async fn get_password_hash(&self, _id: &str) -> Result<Option<String>, UserError> {
        unimplemented!()
    }

    async fn update_password(&self, _id: &str, _password_hash: &str) -> Result<(), UserError> {
        unimplemented!()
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

    async fn lock_until(
        &self,
        _id: &str,
        _until: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), UserError> {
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
        _recovery_codes: &[String],
    ) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn get_mfa_secret(&self, _id: &str) -> Result<Option<String>, UserError> {
        unimplemented!()
    }

    async fn disable_mfa(&self, _id: &str) -> Result<(), UserError> {
        unimplemented!()
    }

    async fn use_recovery_code(&self, _user_id: &str, _code_hash: &str) -> Result<bool, UserError> {
        unimplemented!()
    }

    async fn count_recovery_codes(&self, _user_id: &str) -> Result<usize, UserError> {
        unimplemented!()
    }

    async fn replace_recovery_codes(
        &self,
        _user_id: &str,
        _codes: &[String],
    ) -> Result<(), UserError> {
        unimplemented!()
    }
}

// ============================================================
// Helper Functions
// ============================================================

fn create_test_user(id: &str, email: &str) -> User {
    let now = Utc::now();
    User {
        id: id.to_string(),
        email: email.to_string(),
        email_verified: true,
        display_name: Some(format!("User {}", id)),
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
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

fn create_service() -> (OrganizationService, MockUserStore) {
    let org_store: Arc<dyn OrganizationStore> = Arc::new(MockOrganizationStore::new());
    let mock_user_store = Arc::new(MockUserStore::new());
    let user_store: Arc<dyn UserStore> = mock_user_store.clone();

    let service = OrganizationService::new(org_store, user_store);

    (service, (*mock_user_store).clone())
}

fn create_service_with_config(
    config: OrganizationServiceConfig,
) -> (OrganizationService, MockUserStore) {
    let org_store: Arc<dyn OrganizationStore> = Arc::new(MockOrganizationStore::new());
    let mock_user_store = Arc::new(MockUserStore::new());
    let user_store: Arc<dyn UserStore> = mock_user_store.clone();

    let service = OrganizationService::new(org_store, user_store).with_config(config);

    (service, (*mock_user_store).clone())
}

// ============================================================
// Personal Workspace Tests
// ============================================================

#[tokio::test]
async fn test_create_personal_workspace() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let workspace = service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();

    assert!(workspace.name.contains("alice"));
    assert_eq!(workspace.org_type, OrganizationType::Personal.as_str());
}

#[tokio::test]
async fn test_personal_workspace_idempotent() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let ws1 = service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();
    let ws2 = service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();

    assert_eq!(ws1.id, ws2.id);
}

#[tokio::test]
async fn test_get_personal_workspace() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    // No workspace initially
    let result = service.get_personal_workspace("usr_001").await.unwrap();
    assert!(result.is_none());

    // Create workspace
    service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();

    // Now should exist
    let result = service.get_personal_workspace("usr_001").await.unwrap();
    assert!(result.is_some());
}

// ============================================================
// Organization CRUD Tests
// ============================================================

#[tokio::test]
async fn test_create_organization() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let org = service
        .create_organization("usr_001", "My Team", Some("A great team"))
        .await
        .unwrap();

    assert_eq!(org.name, "My Team");
    assert_eq!(org.description, Some("A great team".to_string()));
    assert_eq!(org.org_type, OrganizationType::Team.as_str());
}

#[tokio::test]
async fn test_create_organization_owner_not_found() {
    let (service, _) = create_service();

    let result = service
        .create_organization("usr_999", "My Team", None)
        .await;

    assert!(matches!(result, Err(UserError::NotFound(_))));
}

#[tokio::test]
async fn test_get_organization() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let created = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    let found = service.get_organization(&created.id).await.unwrap();
    assert!(found.is_some());
    assert_eq!(found.unwrap().name, "Test Org");
}

#[tokio::test]
async fn test_update_organization() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let org = service
        .create_organization("usr_001", "Old Name", None)
        .await
        .unwrap();

    let updated = service
        .update_organization(&org.id, Some("New Name"), Some("New desc"), "usr_001")
        .await
        .unwrap();

    assert_eq!(updated.name, "New Name");
    assert_eq!(updated.description, Some("New desc".to_string()));
}

#[tokio::test]
async fn test_delete_organization() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    service
        .delete_organization(&org.id, "usr_001")
        .await
        .unwrap();

    let found = service.get_organization(&org.id).await.unwrap();
    assert!(found.is_none());
}

#[tokio::test]
async fn test_cannot_delete_personal_workspace() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let workspace = service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();

    let result = service.delete_organization(&workspace.id, "usr_001").await;

    assert!(matches!(
        result,
        Err(UserError::CannotDeletePersonalWorkspace)
    ));
}

#[tokio::test]
async fn test_list_user_organizations() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    service
        .create_organization("usr_001", "Org 1", None)
        .await
        .unwrap();
    service
        .create_organization("usr_001", "Org 2", None)
        .await
        .unwrap();

    let orgs = service.list_user_organizations("usr_001").await.unwrap();

    assert_eq!(orgs.len(), 2);
}

// ============================================================
// Member Management Tests
// ============================================================

#[tokio::test]
async fn test_add_member() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    let added = service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    assert_eq!(added.user_id, "usr_002");
    assert_eq!(added.role_id, "member");
}

#[tokio::test]
async fn test_add_member_already_member() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    let result = service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await;

    assert!(matches!(result, Err(UserError::AlreadyMember { .. })));
}

#[tokio::test]
async fn test_remove_member() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    service
        .remove_member(&org.id, "usr_002", "usr_001")
        .await
        .unwrap();

    let is_member = service.is_member(&org.id, "usr_002").await.unwrap();
    assert!(!is_member);
}

#[tokio::test]
async fn test_cannot_remove_owner() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let admin = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(admin.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();

    let result = service.remove_member(&org.id, "usr_001", "usr_002").await;

    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_update_member_role() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    service
        .update_member_role(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();

    let role = service.get_member_role(&org.id, "usr_002").await.unwrap();
    assert_eq!(role, Some("admin".to_string()));
}

#[tokio::test]
async fn test_get_members() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let m1 = create_test_user("usr_002", "bob@example.com");
    let m2 = create_test_user("usr_003", "charlie@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(m1.clone());
    user_store.add_user(m2.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_003", "admin", "usr_001")
        .await
        .unwrap();

    let members = service.get_members(&org.id).await.unwrap();

    // owner + 2 members
    assert_eq!(members.len(), 3);
}

// ============================================================
// Invitation Tests
// ============================================================

#[tokio::test]
async fn test_create_invitation() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    let invitation = service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();

    assert_eq!(invitation.role, "member");
    assert!(invitation.is_valid());
}

#[tokio::test]
async fn test_accept_invitation() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let invitee = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(invitee.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    let invitation = service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();

    let member = service
        .accept_invitation(&invitation.code, "usr_002")
        .await
        .unwrap();

    assert_eq!(member.user_id, "usr_002");
    assert_eq!(member.role_id, "member");
}

#[tokio::test]
async fn test_invitation_email_restriction() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let wrong_user = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(wrong_user.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    let invitation = service
        .create_invitation(
            &org.id,
            "member",
            Some("charlie@example.com"),
            None,
            "usr_001",
        )
        .await
        .unwrap();

    let result = service.accept_invitation(&invitation.code, "usr_002").await;

    assert!(matches!(
        result,
        Err(UserError::InvitationEmailMismatch { .. })
    ));
}

#[tokio::test]
async fn test_revoke_invitation() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    let invitation = service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();

    service
        .revoke_invitation(&invitation.code, "usr_001")
        .await
        .unwrap();

    let found = service.get_invitation(&invitation.code).await.unwrap();
    assert!(found.is_none());
}

// ============================================================
// Permission Control Tests
// ============================================================

#[tokio::test]
async fn test_delete_organization_not_owner() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();

    // Admin cannot delete organization
    let result = service.delete_organization(&org.id, "usr_002").await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_update_role_not_owner() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let admin = create_test_user("usr_002", "bob@example.com");
    let member = create_test_user("usr_003", "charlie@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(admin.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_003", "member", "usr_001")
        .await
        .unwrap();

    // Admin cannot change roles
    let result = service
        .update_member_role(&org.id, "usr_003", "admin", "usr_002")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_cannot_change_owner_role() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Owner cannot change their own role
    let result = service
        .update_member_role(&org.id, "usr_001", "admin", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_update_role_invalid_role() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    let result = service
        .update_member_role(&org.id, "usr_002", "invalid_role", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::InvalidData(_))));
}

#[tokio::test]
async fn test_create_invitation_no_permission() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    // Regular member cannot create invitation
    let result = service
        .create_invitation(&org.id, "member", None, None, "usr_002")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_create_invitation_invalid_role() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    let result = service
        .create_invitation(&org.id, "superuser", None, None, "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::InvalidData(_))));
}

#[tokio::test]
async fn test_revoke_invitation_no_permission() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    let invitation = service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();

    // Regular member cannot revoke invitation
    let result = service.revoke_invitation(&invitation.code, "usr_002").await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_member_leave_organization() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    // Member can leave the organization
    service
        .remove_member(&org.id, "usr_002", "usr_002")
        .await
        .unwrap();

    let is_member = service.is_member(&org.id, "usr_002").await.unwrap();
    assert!(!is_member);
}

#[tokio::test]
async fn test_remove_member_from_personal_workspace() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let workspace = service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();

    let result = service
        .remove_member(&workspace.id, "usr_001", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_remove_member_no_permission() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let m1 = create_test_user("usr_002", "bob@example.com");
    let m2 = create_test_user("usr_003", "charlie@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(m1.clone());
    user_store.add_user(m2.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_003", "member", "usr_001")
        .await
        .unwrap();

    // Regular member cannot remove other members
    let result = service.remove_member(&org.id, "usr_003", "usr_002").await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

// ============================================================
// Boundary Condition Tests
// ============================================================

#[tokio::test]
async fn test_add_member_limit_exceeded() {
    let org_store: Arc<dyn OrganizationStore> = Arc::new(MockOrganizationStore::new());
    let mock_user_store = Arc::new(MockUserStore::new());
    let user_store: Arc<dyn UserStore> = mock_user_store.clone();

    // Configure with very low limit
    let config = OrganizationServiceConfig {
        max_members_per_org: 2,
        ..Default::default()
    };
    let service = OrganizationService::new(org_store, user_store).with_config(config);

    let owner = create_test_user("usr_001", "alice@example.com");
    let m1 = create_test_user("usr_002", "bob@example.com");
    let m2 = create_test_user("usr_003", "charlie@example.com");
    mock_user_store.add_user(owner.clone());
    mock_user_store.add_user(m1.clone());
    mock_user_store.add_user(m2.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Owner counts as 1, add one more
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    // Third member should fail
    let result = service
        .add_member(&org.id, "usr_003", "member", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::LimitExceeded(_))));
}

#[tokio::test]
async fn test_accept_invitation_not_found() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let result = service
        .accept_invitation("nonexistent_code", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::InvitationNotFound(_))));
}

#[tokio::test]
async fn test_switch_organization_not_member() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let other = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(other.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Non-member cannot switch to this org
    let result = service.switch_organization("usr_002", &org.id).await;
    assert!(matches!(result, Err(UserError::MemberNotFound { .. })));
}

#[tokio::test]
async fn test_switch_organization_no_jwt_service() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Without JWT service configured, switch should fail
    let result = service.switch_organization("usr_001", &org.id).await;
    assert!(matches!(result, Err(UserError::Internal(_))));
}

#[tokio::test]
async fn test_get_organization_not_found() {
    let (service, _) = create_service();

    let result = service.get_organization_or_error("nonexistent_org").await;
    assert!(matches!(result, Err(UserError::OrganizationNotFound(_))));
}

#[tokio::test]
async fn test_admin_can_remove_member() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let admin = create_test_user("usr_002", "bob@example.com");
    let member = create_test_user("usr_003", "charlie@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(admin.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_003", "member", "usr_001")
        .await
        .unwrap();

    // Admin can remove regular members
    service
        .remove_member(&org.id, "usr_003", "usr_002")
        .await
        .unwrap();

    let is_member = service.is_member(&org.id, "usr_003").await.unwrap();
    assert!(!is_member);
}

#[tokio::test]
async fn test_admin_can_create_invitation() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let admin = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(admin.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();
    service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();

    // Admin can create invitation
    let invitation = service
        .create_invitation(&org.id, "member", None, None, "usr_002")
        .await
        .unwrap();

    assert_eq!(invitation.role, "member");
}

// ============================================================
// Handler Tests
// ============================================================

#[tokio::test]
async fn test_handler_create_organization() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let handler = OrganizationHandler::new(Arc::new(service));

    let response = handler
        .create_organization(
            "usr_001",
            CreateOrganizationRequest {
                name: "Handler Org".to_string(),
                description: Some("Created via handler".to_string()),
            },
        )
        .await
        .unwrap();

    assert_eq!(response.organization.name, "Handler Org");
}

#[tokio::test]
async fn test_handler_list_organizations() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    let handler = OrganizationHandler::new(Arc::new(service));

    handler
        .create_organization(
            "usr_001",
            CreateOrganizationRequest {
                name: "Org 1".to_string(),
                description: None,
            },
        )
        .await
        .unwrap();

    handler
        .create_organization(
            "usr_001",
            CreateOrganizationRequest {
                name: "Org 2".to_string(),
                description: None,
            },
        )
        .await
        .unwrap();

    let response = handler.list_organizations("usr_001").await.unwrap();

    assert_eq!(response.organizations.len(), 2);
}

#[tokio::test]
async fn test_handler_add_member() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let handler = OrganizationHandler::new(Arc::new(service));

    let org_resp = handler
        .create_organization(
            "usr_001",
            CreateOrganizationRequest {
                name: "Test Org".to_string(),
                description: None,
            },
        )
        .await
        .unwrap();

    let response = handler
        .add_member(
            "usr_001",
            AddMemberRequest {
                organization_id: org_resp.organization.id,
                user_id: "usr_002".to_string(),
                role: "member".to_string(),
            },
        )
        .await
        .unwrap();

    assert_eq!(response.member.user_id, "usr_002");
}

#[tokio::test]
async fn test_handler_accept_invitation() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let invitee = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(invitee.clone());

    let handler = OrganizationHandler::new(Arc::new(service));

    let org_resp = handler
        .create_organization(
            "usr_001",
            CreateOrganizationRequest {
                name: "Test Org".to_string(),
                description: None,
            },
        )
        .await
        .unwrap();

    let inv_resp = handler
        .create_invitation(
            "usr_001",
            CreateInvitationRequest {
                organization_id: org_resp.organization.id.clone(),
                role: "member".to_string(),
                email: None,
                max_uses: None,
            },
        )
        .await
        .unwrap();

    let response = handler
        .accept_invitation(
            "usr_002",
            AcceptInvitationRequest {
                invitation_code: inv_resp.invitation_code,
            },
        )
        .await
        .unwrap();

    assert_eq!(response.member.user_id, "usr_002");
    assert_eq!(response.organization.id, org_resp.organization.id);
}

// ============================================================
// New Permission Control Tests
// ============================================================

#[tokio::test]
async fn test_update_organization_permission() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Add member with member role
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    // Member should not be able to update
    let result = service
        .update_organization(&org.id, Some("New Name"), None, "usr_002")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));

    // Owner should be able to update
    let updated = service
        .update_organization(&org.id, Some("New Name"), None, "usr_001")
        .await
        .unwrap();
    assert_eq!(updated.name, "New Name");
}

#[tokio::test]
async fn test_update_organization_admin_can_update() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let admin = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(admin.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Add admin
    service
        .add_member(&org.id, "usr_002", "admin", "usr_001")
        .await
        .unwrap();

    // Admin should be able to update
    let updated = service
        .update_organization(&org.id, Some("Admin Updated"), None, "usr_002")
        .await
        .unwrap();
    assert_eq!(updated.name, "Admin Updated");
}

#[tokio::test]
async fn test_add_member_permission() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    let new_user = create_test_user("usr_003", "charlie@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());
    user_store.add_user(new_user.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Add member with member role
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    // Member should not be able to add new member
    let result = service
        .add_member(&org.id, "usr_003", "member", "usr_002")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}

#[tokio::test]
async fn test_list_invitations() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Create some invitations
    service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();
    service
        .create_invitation(&org.id, "admin", Some("test@example.com"), None, "usr_001")
        .await
        .unwrap();

    // List invitations
    let invitations = service.list_invitations(&org.id, "usr_001").await.unwrap();

    assert_eq!(invitations.len(), 2);
}

#[tokio::test]
async fn test_list_invitations_permission() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Add member
    service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await
        .unwrap();

    // Create invitation
    service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();

    // Member should not be able to list invitations
    let result = service.list_invitations(&org.id, "usr_002").await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));

    // Owner should be able to list
    let invitations = service.list_invitations(&org.id, "usr_001").await.unwrap();
    assert_eq!(invitations.len(), 1);
}

#[tokio::test]
async fn test_invitation_limit() {
    let (service, user_store) = create_service_with_config(OrganizationServiceConfig {
        max_invitations_per_org: 2,
        ..Default::default()
    });
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Create 2 invitations (should succeed)
    service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();
    service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await
        .unwrap();

    // Third invitation should fail
    let result = service
        .create_invitation(&org.id, "member", None, None, "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::LimitExceeded(_))));
}

#[tokio::test]
async fn test_add_member_invalid_role() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    let member = create_test_user("usr_002", "bob@example.com");
    user_store.add_user(owner.clone());
    user_store.add_user(member.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Invalid role should fail
    let result = service
        .add_member(&org.id, "usr_002", "superadmin", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::InvalidData(_))));

    // Valid role should succeed
    let result = service
        .add_member(&org.id, "usr_002", "member", "usr_001")
        .await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_add_member_user_not_found() {
    let (service, user_store) = create_service();
    let owner = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(owner.clone());

    let org = service
        .create_organization("usr_001", "Test Org", None)
        .await
        .unwrap();

    // Non-existent user should fail
    let result = service
        .add_member(&org.id, "usr_nonexistent", "member", "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::NotFound(_))));
}

#[tokio::test]
async fn test_cannot_update_personal_workspace() {
    let (service, user_store) = create_service();
    let user = create_test_user("usr_001", "alice@example.com");
    user_store.add_user(user.clone());

    // Create personal workspace
    let workspace = service
        .create_personal_workspace("usr_001", "alice")
        .await
        .unwrap();

    // Trying to update personal workspace should fail
    let result = service
        .update_organization(&workspace.id, Some("New Name"), None, "usr_001")
        .await;
    assert!(matches!(result, Err(UserError::NotAuthorized(_))));
}
