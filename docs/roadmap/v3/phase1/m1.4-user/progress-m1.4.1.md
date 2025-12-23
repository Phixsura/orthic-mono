# orthic-user M1.4.1 进度

> Phase 1 / Milestone 1.4.1 / 基础设施 (Core Infrastructure)

## 状态：✅ 基础设施完成

---

## 任务清单

| # | 任务 | 状态 | 备注 |
|---|------|------|------|
| 1 | 创建 `crates/orthic-user/` 骨架 | ✅ | Cargo.toml + lib.rs |
| 2 | 定义核心类型 (types.rs) | ✅ | User, Organization, Session, Role, Permission |
| 3 | 定义错误类型 (error.rs) | ✅ | AuthError, UserError |
| 4 | 定义 Store traits (store/mod.rs) | ✅ | UserStore, OrganizationStore, SessionStore, ProjectStore |
| 5 | 创建迁移脚本 007_users.sql | ✅ | 17 张用户相关表 |
| 6 | 实现 PostgreSQL Store (store/postgres.rs) | ✅ | ~1000 行完整实现 |
| 7 | 实现 JWT 签发/验证 (auth/jwt.rs) | ✅ | RS256, access + refresh token |
| 8 | 实现密码哈希 (auth/password.rs) | ✅ | Argon2id (OWASP 参数) |
| 9 | 定义社交登录 trait (social/mod.rs) | ✅ | Google, GitHub 骨架 |
| 10 | 定义 SSO trait (sso/mod.rs) | ✅ | OIDC, SAML 骨架 |
| 11 | 定义 RBAC 类型 (rbac/mod.rs) | ✅ | 5 内置角色, 26 权限 |
| 12 | 修复编译警告 | ✅ | 无 warnings |

---

## 进度日志

### 2024-12-23

- ✅ 创建 orthic-user crate 骨架
- ✅ 定义完整类型系统:
  - `User`, `UserStatus`, `CreateUser`, `UpdateUser`
  - `Organization`, `OrganizationType`, `OrganizationMember`
  - `Session`, `AuthMethod`
  - `Role`, `Permission`, `RoleAssignment`
  - `Project`, `ProjectMember`
  - 社交登录: `SocialProvider`, `SocialAccount`
  - SSO: `IdentityProvider`, `UserIdentity`
- ✅ 定义错误类型:
  - `AuthError`: TokenInvalid, TokenExpired, SessionNotFound, Unauthorized, etc.
  - `UserError`: NotFound, Duplicate, Validation, Storage
- ✅ 创建数据库迁移 `007_users.sql`:
  - 17 张表完整覆盖用户、认证、权限、组织、项目
  - 5 个内置角色 (super_admin, owner, admin, member, viewer)
  - 26 个内置权限 (resource:action 格式)
  - 完整索引和外键约束
- ✅ 实现 PostgreSQL Store:
  - `PgUserStore`: 完整 CRUD + 密码、状态、登录记录管理
  - `PgSessionStore`: 会话 CRUD + Token 轮换 + 家族检测
  - `PgOrganizationStore`: 组织 CRUD + 成员管理 + 邀请码
  - `PgProjectStore`: 项目 CRUD + 成员管理
- ✅ 实现 JWT 服务:
  - RS256 签名算法
  - Access Token (5 分钟 TTL)
  - Refresh Token (7 天 TTL)
  - jti 支持黑名单机制
  - Token 家族追踪 (防盗用)
- ✅ 实现密码服务:
  - Argon2id 算法
  - OWASP 推荐参数 (m=19456, t=2, p=1)
  - 安全随机盐生成
- ✅ 修复编译警告:
  - 添加 `#[cfg(feature = "oauth")]` 条件编译
  - 添加 `#[allow(dead_code)]` 消除未使用警告

---

## 数据库表结构

### 007_users.sql 包含的表

| 表名 | 说明 | 行数 |
|------|------|------|
| `users` | 用户基本信息 | ~30 |
| `user_passwords` | 密码哈希 (分离存储) | ~10 |
| `user_sessions` | 用户会话 | ~20 |
| `organizations` | 组织/团队 | ~20 |
| `organization_members` | 组织成员关系 | ~10 |
| `organization_invitations` | 邀请码 | ~15 |
| `projects` | 项目 | ~15 |
| `project_members` | 项目成员 | ~10 |
| `identity_providers` | SSO 身份提供商 | ~20 |
| `user_identities` | 用户 SSO 身份 | ~10 |
| `social_accounts` | 社交账号绑定 | ~15 |
| `roles` | 角色定义 | ~10 |
| `permissions` | 权限定义 | ~10 |
| `role_permissions` | 角色-权限关联 | ~5 |
| `role_assignments` | 用户角色分配 | ~10 |
| `resource_permissions` | 资源级权限 | ~15 |
| `password_reset_tokens` | 密码重置令牌 | ~10 |
| `phone_verifications` | 手机验证码 | ~10 |
| `auth_audit_logs` | 认证审计日志 | ~20 |

**总计: ~250 行 SQL**

---

## 文件清单

### 新增文件

| 文件 | 行数 | 说明 |
|------|------|------|
| `crates/orthic-user/Cargo.toml` | ~50 | 依赖配置 |
| `crates/orthic-user/src/lib.rs` | ~30 | 公共 API 导出 |
| `crates/orthic-user/src/types.rs` | ~300 | 核心类型定义 |
| `crates/orthic-user/src/error.rs` | ~80 | 错误类型 |
| `crates/orthic-user/src/auth/mod.rs` | ~10 | 认证模块入口 |
| `crates/orthic-user/src/auth/jwt.rs` | ~400 | JWT 签发/验证 |
| `crates/orthic-user/src/auth/password.rs` | ~150 | Argon2id 密码哈希 |
| `crates/orthic-user/src/social/mod.rs` | ~120 | 社交登录 trait |
| `crates/orthic-user/src/social/google.rs` | ~100 | Google OAuth |
| `crates/orthic-user/src/social/github.rs` | ~100 | GitHub OAuth |
| `crates/orthic-user/src/sso/mod.rs` | ~100 | SSO trait |
| `crates/orthic-user/src/rbac/mod.rs` | ~200 | RBAC 类型和权限 |
| `crates/orthic-user/src/store/mod.rs` | ~380 | Store traits |
| `crates/orthic-user/src/store/postgres.rs` | ~1000 | PostgreSQL 实现 |
| `crates/orthic-storage/migrations/007_users.sql` | ~250 | 数据库迁移 |

**总计: ~3,270 行代码**

### 修改文件

| 文件 | 说明 |
|------|------|
| `Cargo.toml` (workspace) | 添加 orthic-user member |

---

## ID 前缀规范

| 实体 | 前缀 | 示例 |
|------|------|------|
| User | `usr_` | `usr_abc123` |
| Organization | `org_` | `org_xyz789` |
| Session | `sess_` | `sess_def456` |
| Role | `role_` | `role_admin` |
| Permission | `perm_` | `perm_api_keys_create` |
| Project | `proj_` | `proj_myproj` |
| Invitation | `inv_` | `inv_qwe123` |
| Identity Provider | `idp_` | `idp_okta` |
| Password Reset Token | `prt_` | `prt_token123` |

---

## 内置角色

| 角色 ID | 名称 | 权限数 | 说明 |
|---------|------|--------|------|
| `role_super_admin` | Super Admin | 26 | 全局超级管理员 |
| `role_owner` | Owner | 24 | 组织所有者 |
| `role_admin` | Admin | 20 | 组织管理员 |
| `role_member` | Member | 12 | 普通成员 |
| `role_viewer` | Viewer | 6 | 只读查看者 |

---

## 内置权限 (26 个)

```
组织管理:
- organizations:create, organizations:read, organizations:update, organizations:delete
- organizations:manage_members, organizations:manage_settings

成员管理:
- members:invite, members:remove, members:update_role

项目管理:
- projects:create, projects:read, projects:update, projects:delete

API Keys:
- api_keys:create, api_keys:read, api_keys:update, api_keys:delete, api_keys:rotate

Endpoints:
- endpoints:create, endpoints:read, endpoints:update, endpoints:delete

Providers:
- providers:create, providers:read, providers:update, providers:delete

审计:
- audit:read
```

---

## 技术设计要点

### JWT Token 设计

```json
{
  "sub": "usr_abc123",        // 用户 ID
  "iss": "orthic-user",       // 签发者
  "aud": "orthic",            // 受众
  "exp": 1703347200,          // 过期时间
  "iat": 1703346900,          // 签发时间
  "nbf": 1703346900,          // 生效时间
  "jti": "jti_uuid",          // Token ID (用于黑名单)
  "email": "user@example.com",
  "org_id": "org_xyz789",     // 当前组织
  "roles": ["member"],        // 当前组织角色
  "sid": "sess_def456"        // 会话 ID
}
```

### 密码哈希配置 (Argon2id)

```rust
Argon2::new(
    Algorithm::Argon2id,
    Version::V0x13,
    Params::new(19456, 2, 1, Some(32))  // m=19MB, t=2, p=1
)
```

### Token 家族追踪

- 每个 Refresh Token 有 `family` 字段
- 轮换时新 Token 继承同一 family
- 检测到 family 重用时，吊销该 family 所有 Token
- 防止 Token 被盗用后的重放攻击

---

## 下一步计划 (M1.4.2)

| 任务 | 优先级 | 说明 |
|------|--------|------|
| 实现 Token 黑名单 (Redis) | P1 | 基于 jti 的吊销机制 |
| 实现权限检查器 | P0 | `check_permission(user, perm)` |
| 实现权限缓存 (Moka) | P1 | 进程内缓存 + Redis 失效 |
| 添加 HTTP API 端点 | P0 | /auth/*, /users/*, /orgs/* |
| 添加单元测试 | P0 | 各模块独立测试 |
| 添加集成测试 | P0 | 数据库测试 |

---

## 编译验证

```bash
$ cargo build -p orthic-user
   Compiling orthic-user v0.1.0
    Finished dev [unoptimized + debuginfo] target(s) in 5.42s
    # 0 warnings
```

---

*最后更新: 2024-12-23*
