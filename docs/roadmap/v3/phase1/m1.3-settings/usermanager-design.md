# 用户权限管理设计

> Phase 1 / Milestone 1.3 / 用户权限与资源归属管理

## 问题背景

### 当前数据模型

```
┌─────────────────────────────────────────────────────────────────┐
│                       organizations                              │
│  id, name, slug, owner_user_id, status                          │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                    organization_members                          │
│  organization_id, user_id, role (owner/admin/member/viewer)     │
└─────────────────────────────────────────────────────────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
┌─────────────┐       ┌─────────────┐       ┌─────────────┐
│  endpoints  │       │  api_keys   │       │  providers  │
│ owner_id    │       │ owner_id    │       │ owner_id    │
│ org_id?     │       │ org_id?     │       │ org_id?     │
└─────────────┘       └─────────────┘       └─────────────┘
```

### 核心问题

| 场景 | organization_id | owner_id 含义 | 问题 |
|------|-----------------|---------------|------|
| 个人用户 | NULL | 资源所有者 | 清晰 |
| 组织用户 | org_xxx | 创建者？所有者？ | **语义混乱** |

**当组织用户创建 endpoint 时**：
- `owner_id = user_A`（创建者）
- `organization_id = org_xxx`

**问题**：
1. 这个 endpoint 归 user_A 还是归 org_xxx？
2. org 的其他 admin 能管理吗？
3. user_A 离职后，endpoint 怎么办？

---

## 设计方案

### 语义明确化

```
owner_id 字段语义：
├── 有 organization_id → owner_id 是 "创建者" (created_by)，仅作审计
└── 无 organization_id → owner_id 是 "所有者" (owner)，真正的资源归属

资源归属规则：
├── organization_id IS NOT NULL → 资源归属组织
└── organization_id IS NULL     → 资源归属个人 (owner_id)
```

### 权限模型

#### 角色定义

| 角色 | 说明 | 权限 |
|------|------|------|
| `owner` | 组织创建者/所有者 | 全部权限 + 转移所有权 |
| `admin` | 组织管理员 | 管理资源、成员、设置 |
| `member` | 普通成员 | 使用资源、创建 API Key |
| `viewer` | 只读成员 | 查看资源、监控数据 |

#### 权限矩阵

| 操作 | owner | admin | member | viewer |
|------|-------|-------|--------|--------|
| 查看资源 | ✅ | ✅ | ✅ | ✅ |
| 使用 API | ✅ | ✅ | ✅ | ❌ |
| 创建资源 | ✅ | ✅ | ✅ | ❌ |
| 编辑资源 | ✅ | ✅ | 仅自己创建 | ❌ |
| 删除资源 | ✅ | ✅ | ❌ | ❌ |
| 管理成员 | ✅ | ✅ | ❌ | ❌ |
| 管理设置 | ✅ | ✅ | ❌ | ❌ |
| 转移所有权 | ✅ | ❌ | ❌ | ❌ |
| 删除组织 | ✅ | ❌ | ❌ | ❌ |

---

## 权限检查实现

### 核心逻辑

```rust
/// 权限检查器
pub struct PermissionChecker {
    store: Arc<Store>,
}

impl PermissionChecker {
    /// 检查用户是否有权限管理资源
    pub async fn can_manage(&self, user_id: &str, resource: &Resource) -> bool {
        match &resource.organization_id {
            // 组织资源：检查用户是否为 org admin/owner
            Some(org_id) => self.is_org_admin(user_id, org_id).await,
            // 个人资源：检查是否为 owner
            None => resource.owner_id == user_id,
        }
    }

    /// 检查用户是否为组织管理员
    pub async fn is_org_admin(&self, user_id: &str, org_id: &str) -> bool {
        // SELECT 1 FROM organization_members
        // WHERE organization_id = $1 AND user_id = $2
        //   AND role IN ('owner', 'admin')
        self.store.check_org_role(org_id, user_id, &["owner", "admin"]).await
    }

    /// 检查用户是否为组织成员
    pub async fn is_org_member(&self, user_id: &str, org_id: &str) -> bool {
        self.store.check_org_membership(org_id, user_id).await
    }

    /// 检查用户是否可以查看资源
    pub async fn can_view(&self, user_id: &str, resource: &Resource) -> bool {
        match &resource.organization_id {
            Some(org_id) => self.is_org_member(user_id, org_id).await,
            None => resource.owner_id == user_id,
        }
    }
}
```

### Endpoint 权限检查

```rust
impl PermissionChecker {
    pub async fn can_manage_endpoint(&self, user_id: &str, endpoint: &Endpoint) -> bool {
        match &endpoint.organization_id {
            // 组织资源
            Some(org_id) => {
                // admin/owner 可以管理所有组织资源
                if self.is_org_admin(user_id, org_id).await {
                    return true;
                }
                // member 只能管理自己创建的资源
                if self.is_org_member(user_id, org_id).await {
                    return endpoint.owner_id == user_id;
                }
                false
            }
            // 个人资源
            None => endpoint.owner_id == user_id,
        }
    }
}
```

---

## 离职处理

### 场景分析

| 场景 | 处理方式 |
|------|----------|
| 成员离开组织 | 资源不变（归组织），删除 org_members 记录 |
| 管理员离开组织 | 同上，其他 admin 接管管理 |
| 组织 owner 离开 | **必须先转移 owner 给其他 admin** |
| 个人用户注销 | 删除所有资源，或提供迁移 API |

### 离职流程

```
成员离职流程：
┌─────────────────┐
│ 1. 触发离职事件 │
└────────┬────────┘
         ▼
┌─────────────────┐
│ 2. 检查是否为   │
│   组织 owner    │
└────────┬────────┘
         │
    ┌────┴────┐
    ▼ 是      ▼ 否
┌───────┐  ┌───────────────┐
│ 阻止  │  │ 删除 org_members │
│ 删除  │  │ 记录            │
└───────┘  └───────────────┘
              │
              ▼
         ┌───────────────┐
         │ 资源保留在组织 │
         │ 其他 admin 管理│
         └───────────────┘
```

### 组织 Owner 转移

```rust
/// 转移组织所有权
pub async fn transfer_org_ownership(
    &self,
    org_id: &str,
    current_owner_id: &str,
    new_owner_id: &str,
) -> Result<(), Error> {
    // 1. 验证当前用户是 owner
    let org = self.store.get_organization(org_id).await?;
    if org.owner_user_id != current_owner_id {
        return Err(Error::Forbidden("Only owner can transfer ownership"));
    }

    // 2. 验证新 owner 是组织成员
    if !self.is_org_member(new_owner_id, org_id).await {
        return Err(Error::BadRequest("New owner must be an org member"));
    }

    // 3. 更新组织 owner
    self.store.update_org_owner(org_id, new_owner_id).await?;

    // 4. 更新成员角色
    self.store.update_member_role(org_id, new_owner_id, "owner").await?;
    self.store.update_member_role(org_id, current_owner_id, "admin").await?;

    // 5. 记录审计日志
    self.audit_log("org.ownership_transferred", org_id, new_owner_id).await;

    Ok(())
}
```

---

## API 设计

### 组织管理 API

```
# 创建组织
POST /api/v1/organizations
{ "name": "Acme Corp", "slug": "acme" }

# 获取组织信息
GET /api/v1/organizations/{org_id}

# 更新组织设置
PUT /api/v1/organizations/{org_id}
{ "name": "Acme Corporation", "settings": {...} }

# 转移组织所有权
POST /api/v1/organizations/{org_id}/transfer-ownership
{ "new_owner_id": "user_xxx" }

# 删除组织
DELETE /api/v1/organizations/{org_id}
```

### 成员管理 API

```
# 列出成员
GET /api/v1/organizations/{org_id}/members

# 添加成员
POST /api/v1/organizations/{org_id}/members
{ "user_id": "user_xxx", "role": "member" }

# 更新成员角色
PUT /api/v1/organizations/{org_id}/members/{user_id}
{ "role": "admin" }

# 移除成员
DELETE /api/v1/organizations/{org_id}/members/{user_id}
```

### 资源转移 API（个人用户）

```
# 转移 endpoint 所有权
POST /api/v1/endpoints/{endpoint_id}/transfer
{ "new_owner_id": "user_xxx" }

# 转移 API key 所有权
POST /api/v1/api-keys/{key_id}/transfer
{ "new_owner_id": "user_xxx" }
```

---

## 数据库改动

### 方案 A：重命名字段（更清晰，改动大）

```sql
-- 重命名 owner_id 为 created_by_user_id
ALTER TABLE endpoints RENAME COLUMN owner_id TO created_by_user_id;
ALTER TABLE api_keys  RENAME COLUMN owner_id TO created_by_user_id;
ALTER TABLE providers RENAME COLUMN owner_id TO created_by_user_id;

-- 添加注释说明
COMMENT ON COLUMN endpoints.created_by_user_id IS
  'User who created this resource. For org resources, this is just audit info.';
```

### 方案 B：保持字段名，添加注释（改动小）

```sql
-- 添加注释说明语义
COMMENT ON COLUMN endpoints.owner_id IS
  'For personal resources: the owner. For org resources: the creator (audit only).';
COMMENT ON COLUMN api_keys.owner_id IS
  'For personal resources: the owner. For org resources: the creator (audit only).';
COMMENT ON COLUMN providers.owner_id IS
  'For personal resources: the owner. For org resources: the creator (audit only).';
```

**推荐方案 B**：保持字段名，在代码和文档中明确语义。

---

## Settings 集成

### Tenant 标识确定

```rust
/// 确定 Settings 的 tenant 标识
fn resolve_tenant_id(api_key: &ApiKey) -> String {
    // 优先使用 organization_id（组织级设置）
    // 否则使用 owner_id（个人设置）
    api_key.organization_id
        .as_ref()
        .unwrap_or(&api_key.owner_id)
        .clone()
}
```

### 使用场景

| 场景 | tenant_id | 说明 |
|------|-----------|------|
| 个人用户请求 | owner_id | 用户级 PII 设置 |
| 组织用户请求 | organization_id | 组织级 PII 设置 |
| 管理员设置 | organization_id | 对整个组织生效 |

---

## 实现优先级

### Phase 1（必须）

1. ✅ 权限检查逻辑 `PermissionChecker`
2. ✅ Settings tenant_id 使用 organization_id 优先
3. ⬜ Management API 添加权限检查

### Phase 2（推荐）

4. ⬜ 组织 owner 转移 API
5. ⬜ 成员管理 API
6. ⬜ 离职流程自动化

### Phase 3（可选）

7. ⬜ 资源转移 API（个人用户）
8. ⬜ 审计日志增强
9. ⬜ 字段重命名迁移

---

*最后更新: 2025-12-23*
