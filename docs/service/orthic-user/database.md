# orthic-user 数据库设计

## 概述

orthic-user 使用 PostgreSQL 作为主数据库，通过 sqlx 进行异步数据库操作。数据库 schema 由迁移脚本管理，存放在 `crates/orthic-storage/migrations/` 目录。

## ER 图

```
┌────────────────┐       ┌───────────────────────┐       ┌─────────────────────┐
│     users      │───────│   organization_members │───────│    organizations    │
└────────────────┘       └───────────────────────┘       └─────────────────────┘
        │                                                          │
        │                                                          │
        ▼                                                          ▼
┌────────────────┐       ┌───────────────────────┐       ┌─────────────────────┐
│ user_passwords │       │         teams         │───────│    team_members     │
└────────────────┘       └───────────────────────┘       └─────────────────────┘
        │
        ▼
┌────────────────┐       ┌───────────────────────┐       ┌─────────────────────┐
│ user_sessions  │       │         roles         │───────│   role_permissions  │
└────────────────┘       └───────────────────────┘       └─────────────────────┘
        │                          │
        │                          ▼
        │                ┌───────────────────────┐       ┌─────────────────────┐
        │                │   role_assignments    │       │     permissions     │
        │                └───────────────────────┘       └─────────────────────┘
        │
        ▼
┌────────────────┐       ┌───────────────────────┐       ┌─────────────────────┐
│social_accounts │       │  identity_providers   │───────│   user_identities   │
└────────────────┘       └───────────────────────┘       └─────────────────────┘
        │
        ▼
┌────────────────┐       ┌───────────────────────┐       ┌─────────────────────┐
│mfa_recovery_   │       │password_reset_tokens  │       │  phone_verifications│
│    codes       │       └───────────────────────┘       └─────────────────────┘
└────────────────┘
        │
        ▼
┌────────────────┐
│auth_audit_logs │
└────────────────┘
```

## 核心表结构

### 用户相关

#### users - 用户表

```sql
CREATE TABLE users (
    id              VARCHAR(64) PRIMARY KEY,          -- 用户 ID (usr_ 前缀)
    email           VARCHAR(255) NOT NULL UNIQUE,     -- 邮箱地址
    email_verified  BOOLEAN NOT NULL DEFAULT FALSE,   -- 邮箱是否已验证
    phone           VARCHAR(32),                      -- 手机号 (可选)
    phone_verified  BOOLEAN NOT NULL DEFAULT FALSE,   -- 手机是否已验证
    display_name    VARCHAR(128),                     -- 显示名称
    avatar_url      VARCHAR(512),                     -- 头像 URL
    locale          VARCHAR(16) DEFAULT 'zh-CN',      -- 语言偏好
    timezone        VARCHAR(64) DEFAULT 'Asia/Shanghai', -- 时区
    status          VARCHAR(32) NOT NULL DEFAULT 'active', -- 状态
    mfa_enabled     BOOLEAN NOT NULL DEFAULT FALSE,   -- 是否启用 MFA
    mfa_secret      VARCHAR(128),                     -- TOTP 密钥 (加密存储)
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ                       -- 软删除标记
);
```

**用户状态 (status)**:
| 状态 | 说明 |
|------|------|
| `pending` | 待验证，等待邮箱确认 |
| `active` | 正常活跃状态 |
| `suspended` | 已暂停，管理员操作 |
| `locked` | 已锁定，登录失败过多 |
| `deleted` | 已删除 (软删除) |

**索引**:
- `idx_users_email` - 邮箱唯一索引，用于登录查找
- `idx_users_phone` - 手机号索引 (部分索引，仅非空)
- `idx_users_status` - 状态索引，用于过滤
- `idx_users_deleted` - 软删除索引

#### user_passwords - 用户密码表

```sql
CREATE TABLE user_passwords (
    user_id         VARCHAR(64) PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    password_hash   VARCHAR(255) NOT NULL,            -- Argon2id 哈希
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

> **设计说明**: 密码与用户表分离，支持无密码登录 (社交/SSO) 用户。

#### user_sessions - 会话表

```sql
CREATE TABLE user_sessions (
    id              VARCHAR(64) PRIMARY KEY,          -- 会话 ID (ses_ 前缀)
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      VARCHAR(128) NOT NULL,            -- 刷新令牌哈希 (SHA-256)
    token_family    VARCHAR(64) NOT NULL,             -- 令牌家族 (用于轮换追踪)
    ip_address      VARCHAR(64),                      -- 客户端 IP
    user_agent      TEXT,                             -- User-Agent 字符串
    device_info     JSONB,                            -- 设备信息
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_active_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at      TIMESTAMPTZ NOT NULL,             -- 会话过期时间
    revoked_at      TIMESTAMPTZ                       -- 撤销时间
);
```

**令牌家族机制**:
- 每个刷新令牌属于一个"家族"
- 令牌刷新时创建新令牌，保持相同家族
- 检测到令牌重放时，撤销整个家族

**索引**:
- `idx_sessions_user` - 按用户查找会话
- `idx_sessions_token_hash` - 令牌验证
- `idx_sessions_family` - 家族查找
- `idx_sessions_active` - 活跃会话 (部分索引)

---

### 组织与团队

#### organizations - 组织表

```sql
CREATE TABLE organizations (
    id              VARCHAR(32) PRIMARY KEY,          -- 组织 ID (org_ 前缀)
    name            VARCHAR(128) NOT NULL,            -- 组织名称
    slug            VARCHAR(64) NOT NULL UNIQUE,      -- URL 友好标识
    description     TEXT,                             -- 描述
    logo_url        VARCHAR(512),                     -- Logo URL
    owner_user_id   VARCHAR(64),                      -- 所有者用户 ID
    settings        JSONB NOT NULL DEFAULT '{}',      -- 组织设置
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ                       -- 软删除
);
```

**组织设置 (settings JSONB)**:
```json
{
  "sso_required": false,
  "allowed_email_domains": ["example.com"],
  "max_members": 100,
  "features": ["mfa_required", "audit_log"]
}
```

#### organization_members - 组织成员表

```sql
CREATE TABLE organization_members (
    id              VARCHAR(32) PRIMARY KEY,
    organization_id VARCHAR(64) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id         VARCHAR(64) NOT NULL,
    role            VARCHAR(32) NOT NULL DEFAULT 'member', -- owner/admin/member/viewer
    joined_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, user_id)
);
```

#### teams - 团队表

```sql
CREATE TABLE teams (
    id              VARCHAR(32) PRIMARY KEY,          -- 团队 ID (team_ 前缀)
    organization_id VARCHAR(64) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(128) NOT NULL,            -- 团队名称
    description     TEXT,                             -- 描述
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### team_members - 团队成员表

```sql
CREATE TABLE team_members (
    id              VARCHAR(32) PRIMARY KEY,
    team_id         VARCHAR(32) NOT NULL REFERENCES teams(id) ON DELETE CASCADE,
    user_id         VARCHAR(64) NOT NULL,
    role            VARCHAR(32) NOT NULL DEFAULT 'member',
    joined_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

### 认证与安全

#### mfa_recovery_codes - MFA 恢复码表

```sql
CREATE TABLE mfa_recovery_codes (
    id              VARCHAR(64) PRIMARY KEY,
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_hash       VARCHAR(128) NOT NULL,            -- SHA-256 哈希
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    used_at         TIMESTAMPTZ                       -- 使用时间
);
```

> **安全说明**: 恢复码以哈希形式存储，仅可使用一次。每个用户生成 10 个恢复码。

**索引**:
- `idx_mfa_recovery_codes_user_id` - 按用户查找 (部分索引，未使用的)
- `idx_mfa_recovery_codes_hash` - 哈希查找 (部分索引，未使用的)

#### password_reset_tokens - 密码重置令牌表

```sql
CREATE TABLE password_reset_tokens (
    id              VARCHAR(64) PRIMARY KEY,
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      VARCHAR(128) NOT NULL,            -- SHA-256 哈希
    expires_at      TIMESTAMPTZ NOT NULL,             -- 过期时间 (默认 1 小时)
    used_at         TIMESTAMPTZ,                      -- 使用时间
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

#### phone_verifications - 手机验证码表

```sql
CREATE TABLE phone_verifications (
    id              VARCHAR(64) PRIMARY KEY,
    phone           VARCHAR(32) NOT NULL,             -- 手机号
    code_hash       VARCHAR(128) NOT NULL,            -- 验证码哈希
    purpose         VARCHAR(32) NOT NULL,             -- login/register/bind
    attempts        INT NOT NULL DEFAULT 0,           -- 尝试次数
    max_attempts    INT NOT NULL DEFAULT 5,           -- 最大尝试次数
    expires_at      TIMESTAMPTZ NOT NULL,             -- 过期时间 (默认 5 分钟)
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

### 社交登录与 SSO

#### social_accounts - 社交账号表

```sql
CREATE TABLE social_accounts (
    id              VARCHAR(64) PRIMARY KEY,          -- 记录 ID
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider        VARCHAR(32) NOT NULL,             -- google/github/wechat/apple
    provider_user_id VARCHAR(255) NOT NULL,           -- 第三方用户 ID
    email           VARCHAR(255),                     -- 第三方邮箱
    display_name    VARCHAR(128),                     -- 第三方显示名
    avatar_url      VARCHAR(512),                     -- 第三方头像
    access_token    TEXT,                             -- OAuth Access Token (加密)
    refresh_token   TEXT,                             -- OAuth Refresh Token (加密)
    wechat_union_id VARCHAR(64),                      -- 微信 UnionID
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider, provider_user_id)
);
```

**支持的 Provider**:
| Provider | 说明 | 特殊字段 |
|----------|------|----------|
| `google` | Google OAuth 2.0 | - |
| `github` | GitHub OAuth | - |
| `wechat` | 微信开放平台 | wechat_union_id |
| `apple` | Apple Sign In | - |

#### identity_providers - 身份提供商表 (企业 SSO)

```sql
CREATE TABLE identity_providers (
    id              VARCHAR(64) PRIMARY KEY,          -- IdP ID (idp_ 前缀)
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(128) NOT NULL,            -- 显示名称
    provider_type   VARCHAR(32) NOT NULL,             -- oidc/saml
    status          VARCHAR(32) NOT NULL DEFAULT 'draft', -- draft/active/disabled

    -- OIDC 配置
    oidc_issuer         VARCHAR(512),                 -- Issuer URL
    oidc_client_id      VARCHAR(255),                 -- Client ID
    oidc_client_secret  TEXT,                         -- Client Secret (加密)
    oidc_discovery_url  VARCHAR(512),                 -- Discovery Endpoint

    -- SAML 配置
    saml_entity_id      VARCHAR(512),                 -- Entity ID
    saml_sso_url        VARCHAR(512),                 -- SSO URL
    saml_certificate    TEXT,                         -- X.509 证书 (PEM)
    saml_sign_requests  BOOLEAN DEFAULT FALSE,        -- 是否签名请求
    saml_name_id_format VARCHAR(128),                 -- NameID 格式

    -- 属性映射
    attribute_mapping   JSONB NOT NULL DEFAULT '{}',  -- 属性映射配置

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

**属性映射示例**:
```json
{
  "email": "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress",
  "display_name": "http://schemas.xmlsoap.org/ws/2005/05/identity/claims/name",
  "groups": "http://schemas.microsoft.com/ws/2008/06/identity/claims/groups"
}
```

#### user_identities - 用户身份关联表

```sql
CREATE TABLE user_identities (
    id              VARCHAR(64) PRIMARY KEY,
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider_id     VARCHAR(64) NOT NULL REFERENCES identity_providers(id) ON DELETE CASCADE,
    external_id     VARCHAR(255) NOT NULL,            -- IdP 中的用户标识
    attributes      JSONB NOT NULL DEFAULT '{}',      -- IdP 返回的属性
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(provider_id, external_id)
);
```

---

### RBAC (基于角色的访问控制)

#### roles - 角色表

```sql
CREATE TABLE roles (
    id              VARCHAR(64) PRIMARY KEY,          -- 角色 ID
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE CASCADE, -- NULL = 系统角色
    name            VARCHAR(64) NOT NULL,             -- 角色名称
    display_name    VARCHAR(128),                     -- 显示名称
    description     TEXT,                             -- 描述
    role_type       VARCHAR(32) NOT NULL DEFAULT 'custom', -- system/builtin/custom
    is_default      BOOLEAN NOT NULL DEFAULT FALSE,   -- 是否默认角色
    priority        INT NOT NULL DEFAULT 0,           -- 优先级 (越高越优先)
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

**内置角色**:
| 角色 | role_type | 说明 |
|------|-----------|------|
| `super_admin` | system | 超级管理员，全部权限 |
| `owner` | builtin | 组织所有者 |
| `admin` | builtin | 组织管理员 |
| `member` | builtin | 普通成员 |
| `viewer` | builtin | 只读成员 |

#### permissions - 权限表

```sql
CREATE TABLE permissions (
    id              VARCHAR(64) PRIMARY KEY,          -- 权限 ID
    name            VARCHAR(64) NOT NULL UNIQUE,      -- 权限标识 (如 users:read)
    display_name    VARCHAR(128),                     -- 显示名称
    description     TEXT,                             -- 描述
    resource_type   VARCHAR(64) NOT NULL,             -- 资源类型
    action          VARCHAR(32) NOT NULL,             -- 操作 (create/read/update/delete)
    category        VARCHAR(64),                      -- 分类
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

**权限命名规范**: `{resource}:{action}`

示例:
- `users:read` - 读取用户
- `users:write` - 创建/更新用户
- `organizations:manage` - 管理组织
- `api_keys:create` - 创建 API Key
- `endpoints:delete` - 删除端点

#### role_permissions - 角色权限关联表

```sql
CREATE TABLE role_permissions (
    role_id         VARCHAR(64) NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id   VARCHAR(64) NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);
```

#### role_assignments - 角色分配表

```sql
CREATE TABLE role_assignments (
    id              VARCHAR(64) PRIMARY KEY,
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id         VARCHAR(64) NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    scope_type      VARCHAR(32) NOT NULL,             -- global/organization/team/project
    scope_id        VARCHAR(64),                      -- 作用域 ID (组织/团队/项目 ID)
    assigned_by     VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    assigned_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at      TIMESTAMPTZ,                      -- 过期时间 (可选)
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE(user_id, role_id, scope_type, scope_id)
);
```

**作用域类型**:
| scope_type | 说明 |
|------------|------|
| `global` | 全局作用域 (系统角色) |
| `organization` | 组织级别 |
| `team` | 团队级别 |
| `project` | 项目级别 |

#### resource_permissions - 资源级权限表

```sql
CREATE TABLE resource_permissions (
    id              VARCHAR(64) PRIMARY KEY,
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    resource_type   VARCHAR(64) NOT NULL,             -- 资源类型
    resource_id     VARCHAR(64) NOT NULL,             -- 资源 ID
    permission      VARCHAR(32) NOT NULL,             -- read/write/admin
    granted_by      VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    granted_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

### 审计日志

#### auth_audit_logs - 认证审计日志表

```sql
CREATE TABLE auth_audit_logs (
    id              VARCHAR(64) PRIMARY KEY,
    event_type      VARCHAR(64) NOT NULL,             -- 事件类型
    user_id         VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE SET NULL,
    ip_address      VARCHAR(64),                      -- 客户端 IP
    user_agent      TEXT,                             -- User-Agent
    metadata        JSONB NOT NULL DEFAULT '{}',      -- 额外元数据
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

**事件类型**:
| 事件类型 | 说明 |
|----------|------|
| `login.password` | 密码登录 |
| `login.social` | 社交登录 |
| `login.sso` | SSO 登录 |
| `login.mfa` | MFA 验证 |
| `login.failed` | 登录失败 |
| `logout` | 用户登出 |
| `password.change` | 密码修改 |
| `password.reset.request` | 请求重置密码 |
| `password.reset.complete` | 完成重置密码 |
| `mfa.enable` | 启用 MFA |
| `mfa.disable` | 禁用 MFA |
| `mfa.recovery_used` | 使用恢复码 |
| `session.revoke` | 撤销会话 |
| `token.refresh` | 刷新令牌 |
| `account.lock` | 账号锁定 |
| `account.unlock` | 账号解锁 |

---

### 项目管理

#### projects - 项目表

```sql
CREATE TABLE projects (
    id              VARCHAR(64) PRIMARY KEY,          -- 项目 ID (prj_ 前缀)
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(128) NOT NULL,            -- 项目名称
    description     TEXT,                             -- 描述
    owner_user_id   VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    settings        JSONB NOT NULL DEFAULT '{}',      -- 项目设置
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ
);
```

#### project_members - 项目成员表

```sql
CREATE TABLE project_members (
    id              VARCHAR(64) PRIMARY KEY,
    project_id      VARCHAR(64) NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    user_id         VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            VARCHAR(32) NOT NULL DEFAULT 'member',
    invited_by      VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    joined_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(project_id, user_id)
);
```

---

### 邀请管理

#### organization_invitations - 组织邀请表

```sql
CREATE TABLE organization_invitations (
    id              VARCHAR(64) PRIMARY KEY,
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    email           VARCHAR(255),                     -- 被邀请人邮箱 (可选)
    code            VARCHAR(32) NOT NULL UNIQUE,      -- 邀请码
    role            VARCHAR(32) NOT NULL DEFAULT 'member', -- 邀请角色
    expires_at      TIMESTAMPTZ NOT NULL,             -- 过期时间
    created_by      VARCHAR(64) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    used_by         VARCHAR(64),                      -- 使用者用户 ID
    used_at         TIMESTAMPTZ,                      -- 使用时间
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

## ID 生成规则

| 实体 | 前缀 | 格式 | 示例 |
|------|------|------|------|
| User | `usr_` | uuid v4 | `usr_57b9ae08-cfe7-4181-ab2d-0860323eac70` |
| Organization | `org_` | nanoid(16) | `org_Xk9mN2pQr4sT` |
| Team | `team_` | nanoid(16) | `team_Ab3cD4eF` |
| Project | `prj_` | nanoid(16) | `prj_Gh5iJ6kL` |
| Session | `ses_` | nanoid(24) | `ses_7a9358f54db34a2bb854bc45` |
| Identity Provider | `idp_` | nanoid(16) | `idp_Mn7oP8qR` |

---

## 迁移脚本

迁移脚本位于 `crates/orthic-storage/migrations/`:

| 文件 | 说明 |
|------|------|
| `001_init.sql` | 初始化：providers, endpoints, api_keys, organizations |
| `002_encryption.sql` | 加密密钥表 |
| `005_settings.sql` | 设置系统表 |
| `007_users.sql` | 用户与 RBAC 核心表 |
| `008_password_reset_tokens.sql` | 密码重置令牌 |
| `009_phone_verification_codes.sql` | 手机验证码 |
| `010_mfa_recovery_codes.sql` | MFA 恢复码 |
| `011_social_accounts.sql` | 社交账号与合并令牌 |
| `012_identity_provider_nonce.sql` | IdP Nonce 表 |
| `013_rls_policies.sql` | 行级安全策略 |
| `014_org_user_fields.sql` | 组织用户扩展字段 |

### 运行迁移

```bash
# 设置数据库 URL
export DATABASE_URL="postgres://user:pass@localhost:5432/orthic_user"

# 运行迁移
sqlx migrate run --source crates/orthic-storage/migrations
```

---

## 性能优化

### 索引策略

1. **主键索引**: 所有表使用 VARCHAR 主键，自动创建索引
2. **外键索引**: 所有外键字段创建索引，优化 JOIN 查询
3. **部分索引**: 使用 WHERE 条件创建部分索引，减少索引大小

```sql
-- 仅索引活跃会话
CREATE INDEX idx_sessions_active ON user_sessions(user_id, revoked_at)
WHERE revoked_at IS NULL;

-- 仅索引未使用的恢复码
CREATE INDEX idx_mfa_recovery_codes_user_id ON mfa_recovery_codes(user_id)
WHERE used_at IS NULL;
```

### 查询优化建议

1. **用户登录查询**: 使用 `idx_users_email` 索引
2. **会话验证**: 使用 `idx_sessions_token_hash` 索引
3. **权限检查**: 使用 `idx_role_assign_active` 部分索引
4. **审计日志**: 按时间分区或定期归档

---

## 数据安全

### 敏感数据存储

| 字段 | 存储方式 | 说明 |
|------|----------|------|
| `user_passwords.password_hash` | Argon2id 哈希 | 不可逆 |
| `users.mfa_secret` | AES-256-GCM 加密 | 可解密用于验证 |
| `social_accounts.access_token` | AES-256-GCM 加密 | OAuth 令牌 |
| `social_accounts.refresh_token` | AES-256-GCM 加密 | OAuth 令牌 |
| `identity_providers.oidc_client_secret` | AES-256-GCM 加密 | OIDC 密钥 |
| `user_sessions.token_hash` | SHA-256 哈希 | 不可逆 |
| `mfa_recovery_codes.code_hash` | SHA-256 哈希 | 不可逆 |
| `password_reset_tokens.token_hash` | SHA-256 哈希 | 不可逆 |

### 行级安全 (RLS)

迁移 `013_rls_policies.sql` 定义了 PostgreSQL RLS 策略，确保多租户数据隔离。

```sql
-- 启用 RLS
ALTER TABLE users ENABLE ROW LEVEL SECURITY;

-- 用户只能访问自己的数据
CREATE POLICY users_own_data ON users
    USING (id = current_setting('app.current_user_id'));
```

---

## 备份与恢复

### 备份策略

```bash
# 全量备份
pg_dump -Fc orthic_user > orthic_user_$(date +%Y%m%d).dump

# 仅备份 schema
pg_dump -Fc --schema-only orthic_user > orthic_user_schema.dump

# 增量备份 (WAL 归档)
# 配置 postgresql.conf:
# archive_mode = on
# archive_command = 'cp %p /backup/wal/%f'
```

### 恢复

```bash
# 恢复全量备份
pg_restore -d orthic_user orthic_user_20241227.dump
```

---

## 相关文档

- [架构文档](./architecture.md) - 系统架构设计
- [API 文档](./api.md) - RESTful API 接口
- [安全文档](./security.md) - 安全设计详情
- [部署文档](./deployment.md) - 部署与运维
