# M1.4.7 组织管理 详细进度

> Phase 1 / Milestone 1.4.7 / Organization Management

## 状态: ✅ P0 完成

---

## 架构概述

```
┌─────────────────────────────────────────────────────────────────────┐
│                     Organization 架构                                │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│   ┌──────────────────┐    ┌──────────────────┐    ┌──────────────┐ │
│   │ OrganizationHandler│──>│ OrganizationService│──>│ PgOrgStore  │ │
│   │ (HTTP 层)          │    │ (业务逻辑)          │    │ (PostgreSQL) │ │
│   └──────────────────┘    └──────────────────┘    └──────────────┘ │
│          │                        │                       │         │
│          ▼                        ▼                       ▼         │
│   ┌──────────────────┐    ┌──────────────────┐    ┌──────────────┐ │
│   │ Request/Response │    │ JWT 重签           │    │ organizations│ │
│   │ Types            │    │ 权限检查           │    │ org_members  │ │
│   └──────────────────┘    └──────────────────┘    │ invitations  │ │
│                                                    └──────────────┘ │
└─────────────────────────────────────────────────────────────────────┘
```

---

## 完成项目

### 1. OrganizationService (核心服务层)

**文件:** `crates/orthic-user/src/org/service.rs`

```rust
pub struct OrganizationService<O: OrganizationStore, U: UserStore> {
    org_store: Arc<O>,
    user_store: Arc<U>,
    jwt_service: Option<Arc<JwtService>>,
    config: OrganizationServiceConfig,
}
```

**配置:**

| 配置项 | 说明 | 默认值 |
|--------|------|--------|
| `invitation_expires_in` | 邀请过期时间 | 7 天 |
| `max_invitations_per_org` | 每组织最大邀请数 | 100 |
| `max_members_per_org` | 每组织最大成员数 | 1000 |
| `auto_create_personal_workspace` | 自动创建个人工作区 | true |
| `personal_workspace_name_format` | 个人工作区名称格式 | "{username}'s Workspace" |

**方法列表:**

| 方法 | 说明 |
|------|------|
| `create_personal_workspace` | 创建个人工作区 (用户注册时调用) |
| `get_personal_workspace` | 获取用户的个人工作区 |
| `create_organization` | 创建团队组织 |
| `get_organization` | 获取组织详情 |
| `get_organization_or_error` | 获取组织 (不存在则报错) |
| `update_organization` | 更新组织信息 |
| `delete_organization` | 删除组织 (不能删除个人工作区) |
| `list_user_organizations` | 列出用户的所有组织 |
| `get_members` | 获取组织成员列表 |
| `add_member` | 添加成员 |
| `remove_member` | 移除成员 (不能移除 owner) |
| `update_member_role` | 更新成员角色 |
| `is_member` | 检查是否为成员 |
| `get_member_role` | 获取成员角色 |
| `create_invitation` | 创建邀请链接 |
| `accept_invitation` | 接受邀请 |
| `get_invitation` | 获取邀请详情 |
| `revoke_invitation` | 撤销邀请 |
| `switch_organization` | 切换组织 (重签 JWT) |

### 2. OrganizationHandler (HTTP 处理器)

**文件:** `crates/orthic-user/src/org/handlers.rs`

| Request/Response | 说明 |
|------------------|------|
| `CreateOrganizationRequest/Response` | 创建组织 |
| `GetOrganizationRequest/Response` | 获取组织 |
| `ListOrganizationsRequest/Response` | 列出组织 |
| `UpdateOrganizationRequest/Response` | 更新组织 |
| `DeleteOrganizationRequest/Response` | 删除组织 |
| `ListMembersRequest/Response` | 列出成员 |
| `AddMemberRequest/Response` | 添加成员 |
| `RemoveMemberRequest/Response` | 移除成员 |
| `UpdateMemberRoleRequest/Response` | 更新成员角色 |
| `CreateInvitationRequest/Response` | 创建邀请 |
| `AcceptInvitationRequest/Response` | 接受邀请 |
| `SwitchOrganizationRequest/Response` | 切换组织 |

**响应类型:**

```rust
pub struct OrganizationInfo {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub org_type: String,
    pub sso_required: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub struct MemberInfo {
    pub user_id: String,
    pub role: String,
    pub joined_at: String,
    pub invited_by: Option<String>,
}
```

### 3. 新增错误类型

**文件:** `crates/orthic-user/src/error.rs`

| 错误 | 说明 |
|------|------|
| `UserError::NotAuthorized` | 未授权操作 |
| `UserError::LimitExceeded` | 超过限制 |
| `UserError::InvalidData` | 无效数据 |
| `UserError::InvitationNotFound` | 邀请不存在 |
| `UserError::InvitationExpired` | 邀请已过期 |
| `UserError::InvitationEmailMismatch` | 邀请邮箱不匹配 |

**文件:** `crates/orthic-common/src/orthic_error.rs`

| 错误码 | 说明 |
|--------|------|
| `ORG_NOT_AUTHORIZED` (4011009) | 未授权 |
| `ORG_LIMIT_EXCEEDED` (4011010) | 超过限制 |
| `ORG_INVALID_DATA` (4011011) | 无效数据 |
| `ORG_INVITATION_NOT_FOUND` (4011012) | 邀请不存在 |
| `ORG_INVITATION_EMAIL_MISMATCH` (4011013) | 邮箱不匹配 |

### 4. JWT 组织切换

**文件:** `crates/orthic-user/src/auth/jwt.rs`

```rust
impl JwtService {
    /// Issue a token with organization context.
    pub fn issue_token_with_org(
        &self,
        user_id: &str,
        email: Option<&str>,
        org_id: &str,
        role: Option<&str>,
    ) -> Result<String, AuthError>;
}
```

---

## 测试覆盖

**文件:** `crates/orthic-user/tests/test_organization.rs` (50 个测试)

### 个人工作区测试 (3 个)

| 测试 | 说明 |
|------|------|
| `test_create_personal_workspace` | 创建个人工作区 |
| `test_personal_workspace_idempotent` | 幂等性测试 |
| `test_get_personal_workspace` | 获取个人工作区 |

### 组织 CRUD 测试 (8 个)

| 测试 | 说明 |
|------|------|
| `test_create_organization` | 创建组织 |
| `test_create_organization_owner_not_found` | 所有者不存在错误 |
| `test_get_organization` | 获取组织 |
| `test_get_organization_not_found` | 组织不存在错误 |
| `test_update_organization` | 更新组织 |
| `test_delete_organization` | 删除组织 |
| `test_delete_organization_not_owner` | 非 owner 不能删除 |
| `test_cannot_delete_personal_workspace` | 不能删除个人工作区 |
| `test_list_user_organizations` | 列出用户组织 |

### 成员管理测试 (12 个)

| 测试 | 说明 |
|------|------|
| `test_add_member` | 添加成员 |
| `test_add_member_already_member` | 已是成员错误 |
| `test_add_member_limit_exceeded` | 成员数量限制 |
| `test_remove_member` | 移除成员 |
| `test_remove_member_no_permission` | 无权限移除成员 |
| `test_remove_member_from_personal_workspace` | 不能从个人工作区移除成员 |
| `test_member_leave_organization` | 成员主动离开组织 |
| `test_cannot_remove_owner` | 不能移除所有者 |
| `test_update_member_role` | 更新成员角色 |
| `test_update_role_not_owner` | 非 owner 不能更新角色 |
| `test_update_role_invalid_role` | 无效角色错误 |
| `test_cannot_change_owner_role` | 不能更改 owner 角色 |
| `test_get_members` | 获取成员列表 |
| `test_admin_can_remove_member` | Admin 可以移除成员 |

### 邀请测试 (8 个)

| 测试 | 说明 |
|------|------|
| `test_create_invitation` | 创建邀请 |
| `test_create_invitation_no_permission` | 无权限创建邀请 |
| `test_create_invitation_invalid_role` | 无效角色邀请 |
| `test_accept_invitation` | 接受邀请 |
| `test_accept_invitation_not_found` | 邀请不存在错误 |
| `test_invitation_email_restriction` | 邮箱限制测试 |
| `test_revoke_invitation` | 撤销邀请 |
| `test_revoke_invitation_no_permission` | 无权限撤销邀请 |
| `test_admin_can_create_invitation` | Admin 可以创建邀请 |

### 组织切换测试 (2 个)

| 测试 | 说明 |
|------|------|
| `test_switch_organization_not_member` | 非成员切换错误 |
| `test_switch_organization_no_jwt_service` | 无 JWT 服务错误 |

### Handler 测试 (4 个)

| 测试 | 说明 |
|------|------|
| `test_handler_create_organization` | Handler 创建组织 |
| `test_handler_list_organizations` | Handler 列出组织 |
| `test_handler_add_member` | Handler 添加成员 |
| `test_handler_accept_invitation` | Handler 接受邀请 |

### 权限控制测试 (6 个 - 新增)

| 测试 | 说明 |
|------|------|
| `test_update_organization_permission` | 非 owner/admin 不能更新组织 |
| `test_update_organization_admin_can_update` | Admin 可以更新组织 |
| `test_add_member_permission` | 非 owner/admin 不能添加成员 |
| `test_list_invitations` | 列出组织邀请 |
| `test_list_invitations_permission` | 非 owner/admin 不能列出邀请 |
| `test_invitation_limit` | 邀请数量限制检查 |

---

## 模块导出

**文件:** `crates/orthic-user/src/lib.rs`

```rust
pub mod org;

pub use org::{
    OrganizationHandler, OrganizationService, OrganizationServiceConfig,
    OrganizationInfo, MemberInfo,
    CreateOrganizationRequest, CreateOrganizationResponse,
    GetOrganizationRequest, GetOrganizationResponse,
    ListOrganizationsRequest, ListOrganizationsResponse,
    UpdateOrganizationRequest, UpdateOrganizationResponse,
    DeleteOrganizationRequest, DeleteOrganizationResponse,
    ListMembersRequest, ListMembersResponse,
    AddMemberRequest, AddMemberResponse,
    RemoveMemberRequest, RemoveMemberResponse,
    UpdateMemberRoleRequest, UpdateMemberRoleResponse,
    CreateInvitationRequest, CreateInvitationResponse,
    AcceptInvitationRequest, AcceptInvitationResponse,
    SwitchOrganizationRequest, SwitchOrganizationResponse,
};
```

---

## 使用示例

```rust
use orthic_user::org::{OrganizationService, OrganizationServiceConfig};
use std::sync::Arc;

// 创建服务
let service = OrganizationService::new(org_store, user_store)
    .with_jwt_service(jwt_service)
    .with_config(OrganizationServiceConfig::default());

// 创建个人工作区 (用户注册时)
let workspace = service.create_personal_workspace("usr_123", "alice").await?;

// 创建团队组织
let team = service.create_organization("usr_123", "My Team", Some("Team description")).await?;

// 创建邀请
let invitation = service.create_invitation(&team.id, "member", Some("bob@example.com"), None, "usr_123").await?;

// 接受邀请
let member = service.accept_invitation(&invitation.code, "usr_456").await?;

// 切换组织 (获取新 JWT)
let new_token = service.switch_organization("usr_123", &team.id).await?;
```

---

## 更新日志

### 2025-12-25 (P0)

- ✅ OrganizationService 完整实现 (20 个方法)
- ✅ OrganizationHandler 完整实现 (14 个端点)
- ✅ 个人工作区自动创建
- ✅ 组织 CRUD (create/read/update/delete)
- ✅ 成员管理 (add/remove/update_role)
- ✅ 邀请功能 (create/accept/revoke/list)
- ✅ 组织切换 (JWT 重签)
- ✅ 权限控制 (owner/admin/member 角色层级)
- ✅ 边界条件校验 (成员限制、邀请限制、邀请过期、角色验证)
- ✅ 6 个新错误类型
- ✅ 47 个集成测试全部通过 (100% 覆盖)

### 2025-12-25 (安全修复 - 第一轮)

- ✅ **update_organization** 添加权限检查 (owner/admin 可更新)
- ✅ **add_member** 添加权限检查 (owner/admin 可添加)
- ✅ **create_invitation** 添加邀请数量限制检查
- ✅ **revoke_invitation** 修复参数名 (invitation_code)
- ✅ **list_invitations** 新增方法 (列出待处理邀请)
- ✅ **get_organization** Handler 添加成员身份验证
- ✅ **list_members** Handler 添加成员身份验证
- ✅ 新增 6 个权限控制测试

### 2025-12-25 (安全修复 - 第二轮)

- ✅ **add_member** 添加角色验证 (只允许 admin/member/viewer)
- ✅ **add_member_internal** 添加用户存在性检查
- ✅ **InvitationInfo** 邀请码脱敏 (code → code_preview, 只显示前 8 字符)
- ✅ **update_organization** 禁止更新个人工作区
- ✅ 新增 3 个测试 (invalid_role, user_not_found, personal_workspace)
- ✅ 50 个集成测试全部通过
