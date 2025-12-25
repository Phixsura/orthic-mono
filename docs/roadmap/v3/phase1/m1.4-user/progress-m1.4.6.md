# M1.4.6 权限系统 (RBAC) 详细进度

> Phase 1 / Milestone 1.4.6 / Role-Based Access Control

## 状态: ✅ P0 + P1 + P2 完成

---

## 架构概述

```
┌─────────────────────────────────────────────────────────────────────┐
│                         RBAC 架构                                    │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│   ┌──────────────┐    ┌──────────────┐    ┌──────────────┐         │
│   │ RbacHandler  │───>│ RbacService  │───>│ PgRoleStore  │         │
│   │ (HTTP 层)    │    │ (业务逻辑)   │    │ (PostgreSQL) │         │
│   └──────────────┘    └──────────────┘    └──────────────┘         │
│          │                    │                    │                │
│          ▼                    ▼                    ▼                │
│   ┌──────────────┐    ┌──────────────┐    ┌──────────────┐         │
│   │ Request/     │    │ Permission   │    │ roles        │         │
│   │ Response     │    │ Checker      │    │ permissions  │         │
│   │ Types        │    │ trait        │    │ role_perms   │         │
│   └──────────────┘    └──────────────┘    │ role_assign  │         │
│                                           └──────────────┘         │
└─────────────────────────────────────────────────────────────────────┘
```

---

## 完成项目

### 1. PgRoleStore (PostgreSQL 存储层)

**文件:** `crates/orthic-user/src/store/postgres.rs`

| 方法 | 说明 |
|------|------|
| `get_role_by_id` | 按 ID 获取角色 |
| `get_role_by_name` | 按名称获取角色 (支持组织作用域) |
| `list_roles` | 列出角色 (含系统角色) |
| `get_role_permissions` | 获取角色权限列表 |
| `get_user_roles` | 获取用户的角色分配 |
| `assign_role` | 分配角色给用户 |
| `revoke_role` | 撤销角色分配 |
| `has_permission` | 检查用户是否拥有权限 |

### 2. RbacService (核心服务层)

**文件:** `crates/orthic-user/src/rbac/service.rs`

```rust
pub struct RbacService<S: RoleStore> {
    store: Arc<S>,
}

impl<S: RoleStore> RbacService<S> {
    // Role Management
    pub async fn get_role(&self, role_id: &str) -> Result<Option<Role>, RbacError>;
    pub async fn get_role_by_name(&self, org_id: Option<&str>, name: &str) -> Result<Option<Role>, RbacError>;
    pub async fn list_roles(&self, org_id: Option<&str>) -> Result<Vec<Role>, RbacError>;
    pub async fn get_role_permissions(&self, role_id: &str) -> Result<Vec<Permission>, RbacError>;

    // Role Assignment
    pub async fn assign_role(...) -> Result<RoleAssignment, RbacError>;
    pub async fn revoke_role(&self, assignment_id: &str) -> Result<(), RbacError>;
    pub async fn get_user_roles(&self, user_id: &str, org_id: Option<&str>) -> Result<Vec<RoleAssignment>, RbacError>;

    // Permission Checking
    pub async fn has_permission(&self, user_id: &str, org_id: Option<&str>, permission: &str) -> Result<bool, RbacError>;
    pub async fn require_permission(&self, user_id: &str, org_id: Option<&str>, permission: &str) -> Result<(), RbacError>;
}

// PermissionChecker trait implementation
impl<S: RoleStore + 'static> PermissionChecker for RbacService<S> {
    async fn check(&self, ctx: &PermissionContext, permission: &str) -> Result<PermissionResult, RbacError>;
    async fn get_permissions(&self, ctx: &PermissionContext) -> Result<HashSet<String>, RbacError>;
    async fn get_roles(&self, ctx: &PermissionContext) -> Result<Vec<Role>, RbacError>;
}
```

### 3. RbacHandler (HTTP 处理器)

**文件:** `crates/orthic-user/src/rbac/handlers.rs`

| Request/Response | 说明 |
|------------------|------|
| `ListRolesRequest/Response` | 列出角色 |
| `GetRoleRequest/Response` | 获取角色详情 (含权限) |
| `AssignRoleRequest/Response` | 分配角色 |
| `RevokeRoleRequest/Response` | 撤销角色 |
| `GetUserRolesRequest/Response` | 获取用户角色 |
| `CheckPermissionRequest/Response` | 检查权限 |

### 4. scope_types 常量模块

**文件:** `crates/orthic-user/src/rbac/mod.rs`

```rust
pub mod scope_types {
    pub const SYSTEM: &str = "system";
    pub const ORGANIZATION: &str = "organization";
    pub const PROJECT: &str = "project";
    pub const RESOURCE: &str = "resource";
}
```

---

## 测试覆盖

**文件:** `crates/orthic-user/tests/test_rbac.rs` (40 个测试)

### P0 测试 (22 个)

| 测试 | 说明 |
|------|------|
| `test_list_roles` | 列出角色功能 |
| `test_get_role_with_permissions` | 获取角色及其权限 |
| `test_assign_and_revoke_role` | 分配和撤销角色 |
| `test_check_permission` | 权限检查 |
| `test_get_user_roles` | 获取用户角色列表 |
| `test_permission_checker_implementation` | PermissionChecker trait |
| `test_scope_validation` | 作用域验证 |
| `test_role_not_found` | 角色不存在错误 |
| `test_role_type_parsing` | RoleType 解析 |
| ... | (其余 13 个覆盖测试) |

### P2 测试 (18 个)

| 测试 | 说明 |
|------|------|
| `test_create_custom_role` | 创建自定义角色 |
| `test_create_duplicate_role_error` | 重复角色错误 |
| `test_update_custom_role` | 更新自定义角色 |
| `test_cannot_update_builtin_role` | 不能修改内置角色 |
| `test_delete_custom_role` | 删除自定义角色 |
| `test_cannot_delete_builtin_role` | 不能删除内置角色 |
| `test_cannot_delete_role_in_use` | 不能删除使用中的角色 |
| `test_add_permission_to_role` | 添加权限 |
| `test_cannot_add_permission_to_builtin_role` | 不能修改内置角色权限 |
| `test_remove_permission_from_role` | 移除权限 |
| `test_permission_inheritance_org_to_project` | 组织→项目继承 |
| `test_permission_inheritance_system_scope` | 系统作用域继承 |
| `test_permission_inheritance_project_only` | 仅项目作用域 |
| `test_require_permission_with_inheritance` | 要求权限 (含继承) |
| `test_handler_create_role` | Handler 创建角色 |
| `test_handler_update_role` | Handler 更新角色 |
| `test_handler_delete_role` | Handler 删除角色 |
| `test_handler_check_permission_with_inheritance` | Handler 继承检查 |

---

## P1 完成项目

### 5. 权限缓存 (CachedRbacService)

**文件:** `crates/orthic-user/src/rbac/cache.rs`

| 组件 | 说明 |
|------|------|
| `PermissionCacheConfig` | 缓存配置 (max_capacity, TTL, TTI) |
| `CachedRbacService<S>` | 包装 RbacService 的缓存层 |
| `CacheStats` | 缓存统计信息 |
| `redis_invalidation` | Redis pub/sub 缓存失效 (可选) |

```rust
// 使用示例
let cached = CachedRbacService::new(Arc::new(service));
let perms = cached.get_permissions(&ctx).await?;  // 自动缓存
cached.invalidate_user("usr_123").await;           // 手动失效
```

### 6. RLS 策略 (Row Level Security)

**迁移文件:** `crates/orthic-storage/migrations/013_rls_policies.sql`

| 函数 | 说明 |
|------|------|
| `set_current_user_context()` | 设置当前用户上下文 |
| `current_user_id()` | 获取当前用户 ID |
| `current_organization_id()` | 获取当前组织 ID |
| `is_super_admin()` | 检查是否超级管理员 |
| `has_org_access()` | 检查组织访问权限 |

**启用 RLS 的表:**
- users, organizations, organization_members
- projects, api_keys, sessions, role_assignments

**Rust 模块:** `crates/orthic-user/src/rbac/rls.rs`

```rust
// 使用示例
let ctx = RlsContext::new("usr_123").with_organization("org_456");
ctx.apply(&pool).await?;
// 后续查询自动应用 RLS 过滤
```

---

## P2 完成项目

### 7. 自定义角色 CRUD

**新增 RoleStore 方法:**

| 方法 | 说明 |
|------|------|
| `create_role` | 创建自定义角色 |
| `update_role` | 更新自定义角色 (display_name, description, is_enabled) |
| `delete_role` | 删除自定义角色 (需无活跃分配) |
| `add_permission_to_role` | 添加权限到角色 |
| `remove_permission_from_role` | 移除角色权限 |
| `get_permission_by_name` | 按名称获取权限 |

**新增 Handler 请求/响应:**

| 类型 | 说明 |
|------|------|
| `CreateRoleRequest/Response` | 创建角色 |
| `UpdateRoleRequest/Response` | 更新角色 |
| `DeleteRoleRequest/Response` | 删除角色 |
| `AddPermissionRequest/Response` | 添加权限 |
| `RemovePermissionRequest/Response` | 移除权限 |

**新增错误类型:**

| 错误 | 说明 |
|------|------|
| `RbacError::RoleDuplicate` | 角色名称重复 |
| `RbacError::RoleInUse` | 角色仍在使用中 |

### 8. 权限继承 (组织 → 项目)

**新增方法:**

| 方法 | 说明 |
|------|------|
| `has_permission_with_inheritance` | 检查权限 (含继承) |
| `require_permission_with_inheritance` | 要求权限 (含继承) |
| `CheckPermissionInheritanceRequest` | HTTP 请求类型 |

**继承规则:**
- `system` 作用域权限在所有上下文中生效
- `organization` 作用域权限在组织内所有项目中生效
- `project` 作用域权限仅在特定项目中生效

```rust
// 使用示例
// 用户在 org_123 有 admin 角色
// 检查 proj_456 (属于 org_123) 中的权限 - 自动继承
let has_perm = service
    .has_permission_with_inheritance(
        "usr_123",
        Some("org_123"),
        Some("proj_456"),
        "endpoint.create",
    )
    .await?;
```

---

## 更新日志

### 2025-12-25 (P2)
- ✅ 自定义角色 CRUD (create/update/delete)
- ✅ 角色权限管理 (add/remove permission)
- ✅ 权限继承 (system → organization → project)
- ✅ 新增 RoleDuplicate、RoleInUse 错误类型
- ✅ 新增 6 个 Handler 请求/响应类型
- ✅ 18 个 P2 测试全部通过 (总计 40 个 RBAC 测试)

### 2025-12-25 (P1)
- ✅ CachedRbacService 实现 (Moka 缓存)
- ✅ Redis pub/sub 缓存失效支持
- ✅ RLS 迁移 (013_rls_policies.sql)
- ✅ RlsContext 模块
- ✅ 4 个缓存测试通过
- ✅ 2 个 RLS 单元测试通过

### 2025-12-24 (P0)
- ✅ PgRoleStore 完整实现
- ✅ RbacService 完整实现
- ✅ RbacHandler 完整实现
- ✅ scope_types 常量模块
- ✅ 22 个集成测试全部通过
