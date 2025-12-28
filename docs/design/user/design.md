# orthic-user 用户系统设计方案

> Phase 1 / Milestone 1.4 / 用户认证与权限管理

## 1. 需求概述

### 1.1 核心需求
- **认证方式**:
  - **SaaS 个人用户**: 手机验证码 + 邮箱密码 + 社交登录 (Google/微信/GitHub/Apple)
  - **企业租户 SSO**: OIDC + SAML (组织级配置)
- **权限模型**: RBAC + 资源级权限
- **组织层级**: 租户 → 项目/团队 → 用户 (灵活的扁平结构)
- **部署模式**: SaaS 多租户 + 私有化部署
- **服务架构**: 独立 HTTP 微服务，其他服务通过 RPC 交互

### 1.2 设计决策
| 决策项 | 选择 | 理由 |
|--------|------|------|
| 服务架构 | 独立 HTTP 服务 | 解耦认证/权限，便于横向扩展和独立部署 |
| 内部通信 | gRPC + HTTP REST | gRPC 高性能内部调用 + REST 便于调试 |
| 加密方案 | 复用 EncryptionService | 统一密钥管理，减少复杂度 |
| 团队模式 | 扩展 teams 表为 Projects | 用户自定义项目/团队，灵活选择成员 |
| 权限缓存 | 进程内 Moka + Redis Pub/Sub 失效 | 高性能 + 多实例一致性 |
| SSO 协议 | OIDC + SAML | 覆盖云原生和企业场景 |
| 社交登录 | Google/微信/GitHub/Apple | 覆盖国内外主流平台 |
| 短信服务 | 阿里云 SMS / Twilio | 国内外双通道 |

### 1.3 认证方式对比

| 场景 | 认证方式 | 协议 | 说明 |
|------|----------|------|------|
| **SaaS 个人用户** | 手机验证码 | 自定义 | 国内用户首选，快速注册 |
| | 邮箱+密码 | 自定义 | 国际用户、企业邮箱 |
| | Google OAuth | OAuth 2.0 | 海外用户首选 |
| | 微信扫码 | OAuth 2.0 | 国内 C 端用户 (需企业资质) |
| | GitHub OAuth | OAuth 2.0 | 开发者用户 |
| | Apple Sign In | OAuth 2.0 | iOS 用户 (App Store 要求) |
| **企业租户** | OIDC | OpenID Connect | 现代企业 IdP (Okta, Azure AD) |
| | SAML | SAML 2.0 | 传统企业 IdP (ADFS) |

### 1.4 核心认知：两条独立链路

**重要**: orthic-user 只服务 Dashboard 管理后台，**不参与 LLM 调用链路**。

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ 链路 1: LLM 调用 (核心路径，低延迟要求)                                       │
│                                                                             │
│   Client ──(API Key)──→ airlock-gateway ──→ Provider                        │
│            sk-air-xxx         │                                             │
│                               │                                             │
│                     ┌─────────┴─────────┐                                   │
│                     │ 本地处理 (无 RPC)  │                                   │
│                     │ - API Key 验证    │                                   │
│                     │ - Quota/Rate Limit│                                   │
│                     │ - Route to Model  │                                   │
│                     └───────────────────┘                                   │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│ 链路 2: Dashboard 管理 (后台操作)                                            │
│                                                                             │
│   Browser ──(JWT)──→ orthic-admin ──(gRPC)──→ orthic-user                   │
│                             │                      │                        │
│                             │                      ├── 用户登录/SSO         │
│                     ┌───────┴───────┐              ├── RBAC (谁能管什么)    │
│                     │ Dashboard API │              └── 组织/团队管理         │
│                     │ - API Key 管理 │                                      │
│                     │ - 查看用量     │                                      │
│                     │ - 配置 SSO    │                                       │
│                     └───────────────┘                                       │
└─────────────────────────────────────────────────────────────────────────────┘
```

**核心原则**:
- **API Key 是 Gateway 认证的唯一凭证**，权限直接存储在 API Key 上
- **JWT 只用于 Dashboard**，不用于 LLM 调用
- **RBAC 管理"谁能操作什么资源"**，不管 API Key 运行时能干嘛
- Gateway 本地验证 API Key，**零 RPC 开销**

### 1.5 部署模式功能矩阵

> **私有化 ≠ 单租户**: 私有化只是部署方式不同，功能上和 SaaS 完全一样。

| 功能 | SaaS 模式 | 私有化 (Enterprise) 模式 |
|------|-----------|------------------------|
| **部署位置** | Anthropic 云 | 客户机房/云 |
| **邮箱密码登录** | ✅ | ✅ |
| **手机验证码登录** | ✅ | ❌ (可选开启) |
| **社交登录** | ✅ (Google/微信/GitHub/Apple) | ❌ |
| **企业 SSO** | ✅ (按租户配置) | ✅ (通常必须) |
| **RBAC** | ✅ | ✅ |
| **多租户** | ✅ | ✅ |
| **个人空间** | ✅ | ✅ |
| **团队组织** | ✅ | ✅ |
| **组织切换 UI** | ✅ | ✅ |

**统一数据模型 (SaaS 和私有化相同):**

```
User (平台级)
  └── organization_members
        ├── Personal Workspace (注册时自动创建)
        ├── Team A (创建/被邀请)
        └── Team B (创建/被邀请)
```

- 用户注册时自动创建「个人工作区」(Personal Workspace)
- 可创建新组织或被邀请加入其他 Organization
- 属于多个 Organization 时，登录后需要选择当前工作组织
- 支持运行时切换 Organization（重新签发 JWT）

**私有化的真正区别只是认证入口:**
- 社交登录禁用，手机验证码可选
- 企业 SSO 通常是必须的认证方式
- 其他功能与 SaaS 完全一致

### 1.6 API Key 与 User 的关系

```
┌─────────────────────────────────────────────────────────────────────────────────┐
│                           API Key 创建与权限模型                                  │
│                                                                                 │
│   User (Dashboard 登录用户)                                                      │
│     │                                                                           │
│     ├── 拥有 RBAC 角色 (admin/member/viewer)                                     │
│     │       → 控制 Dashboard 操作权限 (创建 endpoint/API Key 等)                   │
│     │                                                                           │
│     └── 创建 API Key (运行时凭证)                                                │
│             │                                                                   │
│             ├── owner_id: 创建者 user_id (用于归属、计费)                         │
│             ├── organization_id: 所属租户                                        │
│             ├── allowed_endpoint_ids: 可访问的 endpoint 列表                      │
│             ├── quota_limits: RPM/TPM/RPD/TPD 限额                               │
│             └── expires_at: 可选过期时间                                         │
│                                                                                 │
│   运行时 (Gateway):                                                              │
│     - API Key 认证: sk-air-xxx → 查 api_keys 表                                  │
│     - 权限检查: allowed_endpoint_ids 包含目标 endpoint?                           │
│     - Quota 检查: 未超限?                                                        │
│     - 完全不涉及 User/RBAC (零 RPC)                                              │
└─────────────────────────────────────────────────────────────────────────────────┘
```

**关键点:**
- **API Key 是独立的运行时实体**，继承创建时的配置，运行时不查 User
- **RBAC 只管 Dashboard**：User A 有 `api_key:create` 权限才能创建 API Key
- **API Key 权限直接存储**：`allowed_endpoint_ids` 在 API Key 上，不是 User 上
- **owner_id 仅用于归属**：计费、审计用，不影响运行时权限

> **注意**: `api_keys` 表定义在 `orthic-storage` 模块中
> (见 `crates/orthic-storage/migrations/001_init.sql`)，由 airlock-gateway 直接使用。

---

## 2. 微服务架构

### 2.1 服务拓扑

```
┌─────────────────────────────────────────────────────────────────────────────────────────┐
│                                      LLM 调用链路                                        │
│                                  (API Key, 无 RPC 开销)                                  │
│                                                                                         │
│    Client ───(API Key)──→ airlock-gateway ───(HTTP)──→ LLM Provider                     │
│                                 │                                                       │
│                    ┌────────────┴────────────┐                                         │
│                    │ 本地处理 (PostgreSQL)    │                                         │
│                    │ - API Key 验证          │                                         │
│                    │ - Quota/Rate Limit      │  ← Redis                                │
│                    │ - Usage 记录            │                                         │
│                    └─────────────────────────┘                                         │
└─────────────────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────────────────┐
│                                    Dashboard 管理链路                                    │
│                                      (JWT, gRPC)                                        │
│                                                                                         │
│                                    ┌─────────────────────────────────────┐              │
│                                    │           orthic-user               │              │
│                                    │      (独立 HTTP/gRPC 服务)           │              │
│                                    │                                     │              │
│                                    │  :8081 - HTTP REST (管理 API)       │              │
│                                    │  :9081 - gRPC (内部 RPC)            │              │
│                                    │  :9181 - Health/Metrics             │              │
│                                    └─────────────────────────────────────┘              │
│                                                     ▲                                   │
│                                                     │ gRPC                              │
│                                    ┌────────────────┴────────────────┐                  │
│                                    │                                 │                  │
│                           ┌────────┴────────┐             ┌─────────┴────────┐          │
│   Browser ──(JWT)──→      │  orthic-admin   │             │ orthic-billing   │          │
│                           │  (管理后台 BFF)  │             │   (计费服务)     │          │
│                           └─────────────────┘             └──────────────────┘          │
└─────────────────────────────────────────────────────────────────────────────────────────┘

注意: airlock-gateway 与 orthic-user 无直接通信，两者完全解耦。
```

### 2.2 服务职责划分

| 服务 | 职责 | 与 orthic-user 交互 |
|------|------|---------------------|
| **orthic-user** | 用户登录、SSO、RBAC (Dashboard 权限) | - (中心服务) |
| **airlock-gateway** | LLM 请求转发、API Key 认证、Quota | **❌ 不交互** (本地 PostgreSQL/Redis) |
| **orthic-admin** | Dashboard 后台 API | gRPC: 登录、权限检查 |
| **orthic-billing** | 计费账单 | gRPC: 用户/组织信息查询 |
| **orthic-**(未来) | 其他服务 | 统一认证/授权 |

**关键设计原则:**
- `airlock-gateway` 零 RPC 开销，所有认证/授权数据本地缓存
- `orthic-user` 只服务 Dashboard 管理场景，不参与热路径
- JWT 使用 RS256/ES256，客户端可本地验签，无需 RPC

### 2.3 通信协议设计

```protobuf
// proto/user/v1/user.proto
syntax = "proto3";
package orthic.user.v1;

// ========== 认证服务 ==========
service AuthService {
  // Token 验证 (高频，airlock-gateway 调用)
  rpc VerifyToken(VerifyTokenRequest) returns (VerifyTokenResponse);

  // Token 刷新
  rpc RefreshToken(RefreshTokenRequest) returns (TokenPair);

  // 密码登录 (创建 session)
  rpc Login(LoginRequest) returns (TokenPair);

  // 登出 (撤销 session)
  rpc Logout(LogoutRequest) returns (LogoutResponse);

  // 内部: 为用户创建服务间 Token
  rpc CreateServiceToken(CreateServiceTokenRequest) returns (TokenPair);
}

message VerifyTokenRequest {
  string token = 1;
}

message VerifyTokenResponse {
  bool valid = 1;
  string user_id = 2;
  string email = 3;
  optional string organization_id = 4;
  repeated string roles = 5;
  repeated string permissions = 6;  // 扁平化权限列表
  int64 expires_at = 7;
}

message TokenPair {
  string access_token = 1;
  string refresh_token = 2;
  int64 access_expires_at = 3;
  int64 refresh_expires_at = 4;
}

// ========== 权限服务 ==========
service PermissionService {
  // 检查权限 (高频)
  rpc CheckPermission(CheckPermissionRequest) returns (CheckPermissionResponse);

  // 批量检查权限
  rpc BatchCheckPermission(BatchCheckPermissionRequest) returns (BatchCheckPermissionResponse);

  // 获取用户所有权限 (用于缓存)
  rpc GetUserPermissions(GetUserPermissionsRequest) returns (GetUserPermissionsResponse);
}

message CheckPermissionRequest {
  string user_id = 1;
  optional string organization_id = 2;
  string permission = 3;           // e.g., "endpoint:use"
  optional string resource_id = 4; // 资源级权限
}

message CheckPermissionResponse {
  bool allowed = 1;
  string reason = 2;  // 拒绝原因 (调试用)
}

// ========== 用户服务 ==========
service UserService {
  rpc GetUser(GetUserRequest) returns (User);
  rpc ListUsers(ListUsersRequest) returns (ListUsersResponse);
  rpc CreateUser(CreateUserRequest) returns (User);
  rpc UpdateUser(UpdateUserRequest) returns (User);
  rpc DeleteUser(DeleteUserRequest) returns (DeleteUserResponse);
}

// ========== 组织服务 ==========
service OrganizationService {
  rpc GetOrganization(GetOrganizationRequest) returns (Organization);
  rpc ListOrganizations(ListOrganizationsRequest) returns (ListOrganizationsResponse);
  // ... CRUD
}

// ========== 角色服务 ==========
service RoleService {
  rpc ListRoles(ListRolesRequest) returns (ListRolesResponse);
  rpc AssignRole(AssignRoleRequest) returns (RoleAssignment);
  rpc RevokeRole(RevokeRoleRequest) returns (RevokeRoleResponse);
  // ...
}
```

### 2.4 RPC 客户端库

```rust
// crates/orthic-user-client/src/lib.rs
// 供其他服务使用的 gRPC 客户端

use tonic::transport::Channel;

/// orthic-user gRPC 客户端
pub struct UserClient {
    auth: AuthServiceClient<Channel>,
    permission: PermissionServiceClient<Channel>,
    user: UserServiceClient<Channel>,
}

impl UserClient {
    /// 连接到 orthic-user 服务
    pub async fn connect(endpoint: &str) -> Result<Self, Error> {
        let channel = Channel::from_shared(endpoint.to_string())?
            .connect()
            .await?;

        Ok(Self {
            auth: AuthServiceClient::new(channel.clone()),
            permission: PermissionServiceClient::new(channel.clone()),
            user: UserServiceClient::new(channel),
        })
    }

    /// 验证 Token (带本地缓存)
    pub async fn verify_token(&self, token: &str) -> Result<TokenInfo, Error> {
        // 1. 检查本地缓存 (Moka)
        // 2. 缓存未命中时调用 gRPC
        // 3. 缓存结果
        self.auth.verify_token(VerifyTokenRequest { token: token.into() }).await
    }

    /// 检查权限 (带本地缓存)
    pub async fn check_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool, Error> {
        self.permission.check_permission(CheckPermissionRequest {
            user_id: user_id.into(),
            organization_id: org_id.map(Into::into),
            permission: permission.into(),
            resource_id: None,
        }).await
    }
}

/// 带缓存的客户端包装
pub struct CachedUserClient {
    inner: UserClient,
    token_cache: moka::future::Cache<String, TokenInfo>,
    permission_cache: moka::future::Cache<PermissionKey, bool>,
}

impl CachedUserClient {
    pub fn new(client: UserClient) -> Self {
        Self {
            inner: client,
            token_cache: moka::future::Cache::builder()
                .time_to_live(Duration::from_secs(60))  // 1 分钟 TTL
                .max_capacity(10_000)
                .build(),
            permission_cache: moka::future::Cache::builder()
                .time_to_live(Duration::from_secs(300))  // 5 分钟 TTL
                .max_capacity(50_000)
                .build(),
        }
    }
}
```

### 2.5 服务间安全

```rust
// 内部服务认证方式

// 方式 1: 预共享密钥 (简单场景)
// 服务启动时配置 ORTHIC_INTERNAL_SECRET
// 请求头: X-Internal-Token: <secret>

// 方式 2: mTLS (生产推荐)
// 服务间证书双向认证

// 方式 3: Service Account Token
// 为每个服务创建专用 service account
// 使用标准 JWT 认证
```

### 2.6 orthic-settings 集成

orthic-user 使用 `orthic-settings` 实现可配置的认证策略，支持按租户动态调整。

#### Scope 映射

```
orthic-settings Scope    →    orthic-user 概念
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Scope::Global            →    平台默认值
Scope::Tenant(org_id)    →    organization_id 级别配置
```

#### 认证相关配置项 (建议)

| 配置键 | 类型 | 默认值 | 说明 | 允许 Scope |
|--------|------|--------|------|------------|
| `auth.session_ttl_hours` | int | 168 | Session 有效期 (小时) | global, tenant |
| `auth.access_token_ttl_minutes` | int | 15 | Access Token 有效期 | global, tenant |
| `auth.refresh_token_ttl_days` | int | 30 | Refresh Token 有效期 | global, tenant |
| `auth.max_sessions_per_user` | int | 5 | 单用户最大 Session 数 | global, tenant |
| `auth.mfa_required` | bool | false | 强制 MFA | global, tenant |
| `auth.password_min_length` | int | 8 | 密码最小长度 | global, tenant |
| `auth.sso_only` | bool | false | 仅允许 SSO 登录 | tenant |
| `auth.social_login_enabled` | bool | true | 允许社交登录 | global, tenant |

#### 使用示例

```rust
use orthic_settings::{SettingsStoreExt, Scope};

impl AuthService {
    async fn get_session_config(&self, org_id: &str) -> SessionConfig {
        let scope = Scope::Tenant(org_id.into());

        SessionConfig {
            access_token_ttl: Duration::from_secs(
                self.settings.get_or("auth.access_token_ttl_minutes", &scope, 15).await * 60
            ),
            refresh_token_ttl: Duration::from_secs(
                self.settings.get_or("auth.refresh_token_ttl_days", &scope, 30).await * 86400
            ),
            max_sessions: self.settings.get_or("auth.max_sessions_per_user", &scope, 5).await,
            mfa_required: self.settings.get_or("auth.mfa_required", &scope, false).await,
        }
    }
}
```

> **注意**: 配置项定义在 `orthic-storage/migrations/005_settings.sql`，
> 需在 orthic-user 部署时添加上述 `auth.*` 配置定义。

---

## 3. 数据模型设计

### 3.1 核心表结构

```sql
-- ============================================================
-- 007_users.sql - 用户系统迁移
-- ============================================================

-- 1. Users 用户表
CREATE TABLE users (
    id              VARCHAR(32) PRIMARY KEY,    -- usr_xxx
    email           VARCHAR(320) NOT NULL,
    email_verified  BOOLEAN NOT NULL DEFAULT FALSE,
    display_name    VARCHAR(255),
    avatar_url      TEXT,
    locale          VARCHAR(16) DEFAULT 'zh-CN',

    -- 密码认证 (SSO 用户为 NULL)
    password_hash   TEXT,                       -- Argon2id (参数见下方)
    password_changed_at TIMESTAMPTZ,

    -- MFA
    mfa_enabled     BOOLEAN NOT NULL DEFAULT FALSE,
    mfa_secret_encrypted BYTEA,                 -- TOTP secret (RFC 6238)，使用 EncryptionService 加密
    mfa_secret_nonce BYTEA,

    -- 状态
    status          VARCHAR(32) NOT NULL DEFAULT 'pending',
    -- pending, active, suspended, locked
    failed_login_count INT NOT NULL DEFAULT 0,
    locked_until    TIMESTAMPTZ,
    last_login_at   TIMESTAMPTZ,
    last_login_ip   INET,

    -- 审计
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ,

    CONSTRAINT uq_users_email UNIQUE (email) WHERE deleted_at IS NULL
);

-- 2. 扩展 organizations 为租户
ALTER TABLE organizations ADD COLUMN IF NOT EXISTS
    org_type VARCHAR(32) NOT NULL DEFAULT 'team';
    -- 枚举值: personal(个人空间), team(团队), enterprise(企业)
ALTER TABLE organizations ADD COLUMN IF NOT EXISTS
    sso_required BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE organizations ADD COLUMN IF NOT EXISTS
    allowed_email_domains TEXT[];
ALTER TABLE organizations ADD COLUMN IF NOT EXISTS
    security_policy JSONB DEFAULT '{}';

-- 2b. Organization Members 组织成员表
-- 用户-组织多对多关系，支持用户属于多个组织
CREATE TABLE organization_members (
    id              VARCHAR(32) PRIMARY KEY,    -- om_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            VARCHAR(32) NOT NULL DEFAULT 'member',  -- owner, admin, member
    invited_by      VARCHAR(32) REFERENCES users(id),
    joined_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_org_member UNIQUE (organization_id, user_id)
);

CREATE INDEX idx_org_members_user ON organization_members(user_id);
CREATE INDEX idx_org_members_org ON organization_members(organization_id);
-- RLS 性能优化: 复合索引支持用户-组织-角色快速查询
CREATE INDEX idx_org_members_lookup ON organization_members(user_id, organization_id, role);

-- RLS 性能验证 (建议部署前执行)
-- 模拟 1000 个组织，每个组织 100 个成员的查询性能
--
-- EXPLAIN ANALYZE
-- SET app.current_tenant_id = 'org_test';
-- SET app.current_user_id = 'usr_admin';
-- SELECT * FROM users LIMIT 100;
--
-- 预期: 应该能在 10ms 内完成
-- 如果超过 50ms，考虑使用物化视图缓存用户-组织-角色关系

-- 2.1 组织邀请表
CREATE TABLE organization_invitations (
    id              VARCHAR(32) PRIMARY KEY,    -- inv_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code            VARCHAR(64) NOT NULL UNIQUE CHECK (length(code) >= 32), -- 邀请码 (32字节 base64url = 43字符)
    role            VARCHAR(32) NOT NULL DEFAULT 'member',  -- 被邀请人将获得的角色
    email           VARCHAR(255),               -- 可选: 限定接受邀请的邮箱
    max_uses        INT,                        -- 可选: 最大使用次数 (NULL = 无限)
    use_count       INT NOT NULL DEFAULT 0,    -- 已使用次数
    created_by      VARCHAR(32) NOT NULL REFERENCES users(id),
    expires_at      TIMESTAMPTZ,               -- 可选: 过期时间 (NULL = 不过期)
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT chk_uses CHECK (max_uses IS NULL OR use_count <= max_uses)
);

CREATE INDEX idx_org_invitations_code ON organization_invitations(code);
CREATE INDEX idx_org_invitations_org ON organization_invitations(organization_id);

-- 2.2 个人空间保护 (org_type='personal' 不可删除)
CREATE OR REPLACE FUNCTION prevent_personal_org_delete()
RETURNS TRIGGER AS $$
BEGIN
    IF OLD.org_type = 'personal' THEN
        RAISE EXCEPTION 'Cannot delete personal workspace (org_id=%)', OLD.id;
    END IF;
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_prevent_personal_org_delete
    BEFORE DELETE ON organizations
    FOR EACH ROW EXECUTE FUNCTION prevent_personal_org_delete();

-- 3. Projects 项目表 (独立新表，不复用 teams)
-- teams 表保留原有 Gateway 逻辑，Projects 用于 Dashboard 权限分组
CREATE TABLE projects (
    id              VARCHAR(32) PRIMARY KEY,    -- proj_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(255) NOT NULL,
    description     TEXT,
    owner_user_id   VARCHAR(32) REFERENCES users(id),
    is_default      BOOLEAN NOT NULL DEFAULT FALSE,  -- 每个 org 有一个默认项目
    metadata        JSONB DEFAULT '{}',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ,

    CONSTRAINT uq_project_org_name UNIQUE (organization_id, name) WHERE deleted_at IS NULL
);

-- Project 成员表
CREATE TABLE project_members (
    id              VARCHAR(32) PRIMARY KEY,    -- pm_xxx
    project_id      VARCHAR(32) NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            VARCHAR(32) NOT NULL DEFAULT 'member', -- owner, admin, member, viewer
    invited_by      VARCHAR(32) REFERENCES users(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_project_member UNIQUE (project_id, user_id)
);

CREATE INDEX idx_project_members_user ON project_members(user_id);
CREATE INDEX idx_project_members_project ON project_members(project_id);

-- 4. Identity Providers (SSO 配置)
CREATE TABLE identity_providers (
    id              VARCHAR(32) PRIMARY KEY,    -- idp_xxx
    organization_id VARCHAR(32) NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(255) NOT NULL,
    protocol        VARCHAR(32) NOT NULL,       -- oidc, saml
    status          VARCHAR(32) NOT NULL DEFAULT 'inactive',

    -- OIDC 配置
    oidc_issuer_url     TEXT,
    oidc_client_id      VARCHAR(255),
    oidc_client_secret_encrypted BYTEA,
    oidc_client_secret_nonce BYTEA,
    oidc_scopes         TEXT[] DEFAULT '{openid,email,profile}',

    -- SAML 配置
    saml_entity_id      TEXT,                   -- SP Entity ID
    saml_sso_url        TEXT,                   -- IdP SSO URL
    saml_certificate    TEXT,                   -- IdP 证书 (X.509 PEM)
    saml_nameid_format  VARCHAR(64) DEFAULT 'emailAddress', -- urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress
    saml_sign_requests  BOOLEAN DEFAULT FALSE,  -- 是否签名 AuthnRequest

    -- 自动配置
    auto_provision_users BOOLEAN NOT NULL DEFAULT TRUE,
    default_role_id     VARCHAR(32),
    email_domains       TEXT[],

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_idp_org_name UNIQUE (organization_id, name)
);

-- 5. User Identities (SSO 关联)
CREATE TABLE user_identities (
    id              VARCHAR(32) PRIMARY KEY,    -- uid_xxx
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider_id     VARCHAR(32) NOT NULL REFERENCES identity_providers(id) ON DELETE CASCADE,
    subject         VARCHAR(255) NOT NULL,
    email           VARCHAR(320),
    raw_profile     JSONB,
    last_login_at   TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_user_identity UNIQUE (provider_id, subject)
);

-- 6. Sessions 会话表
--
-- **用途说明:**
-- 1. **Refresh Token 验证** - Access Token 短期有效 (15min)，Refresh Token 存储在此表
-- 2. **强制下线** - 管理员设置 revoked_at 可踢用户下线
-- 3. **会话审计** - 记录登录 IP、设备、登录方式
--
-- **Token 撤销策略:**
-- - Access Token 短期有效，不做主动撤销 (15min 自动过期)
-- - Refresh Token 撤销: 设置 revoked_at，下次刷新时拒绝
-- - 全用户强制登出: DELETE FROM user_sessions WHERE user_id = ?
--
CREATE TABLE user_sessions (
    id              VARCHAR(64) PRIMARY KEY,    -- sess_xxx
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      VARCHAR(128) NOT NULL UNIQUE,  -- Refresh Token 的哈希值
    token_family    VARCHAR(64) NOT NULL,       -- 用于刷新令牌轮换检测
    auth_method     VARCHAR(32) NOT NULL,       -- password, sso, phone
    organization_id VARCHAR(32) REFERENCES organizations(id),
    ip_address      INET,
    user_agent      TEXT,
    expires_at      TIMESTAMPTZ NOT NULL,       -- Refresh Token 过期时间 (通常 7-30 天)
    last_active_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    revoked_at      TIMESTAMPTZ,                -- 非空表示已撤销
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 6b. Password Reset Tokens 密码重置令牌
-- 用于邮件密码重置流程 (PasswordResetService)
CREATE TABLE password_reset_tokens (
    id              VARCHAR(32) PRIMARY KEY,    -- prt_xxx
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      VARCHAR(128) NOT NULL UNIQUE,  -- SHA256(token)，仅存储哈希
    expires_at      TIMESTAMPTZ NOT NULL,       -- 通常 1 小时有效
    used_at         TIMESTAMPTZ,                -- 非空表示已使用
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_reset_token ON password_reset_tokens(token_hash) WHERE used_at IS NULL;

-- 7. Roles 角色表
CREATE TABLE roles (
    id              VARCHAR(32) PRIMARY KEY,    -- role_xxx
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE CASCADE,
    -- NULL = 系统角色 (全局), NOT NULL = 租户自定义角色
    name            VARCHAR(64) NOT NULL,
    display_name    VARCHAR(255),
    description     TEXT,
    role_type       VARCHAR(32) NOT NULL DEFAULT 'custom',
    -- builtin: 内置角色 (不可删除), custom: 自定义角色
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE NULLS NOT DISTINCT (organization_id, name)
);

-- 8. Permissions 权限表
CREATE TABLE permissions (
    id              VARCHAR(32) PRIMARY KEY,    -- perm_xxx
    resource_type   VARCHAR(64) NOT NULL,       -- endpoint, api_key, provider, user
    action          VARCHAR(32) NOT NULL,       -- create, read, update, delete, use
    name            VARCHAR(128) NOT NULL UNIQUE, -- endpoint.create
    display_name    VARCHAR(255),
    category        VARCHAR(64),                -- gateway, admin, billing
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 9. Role Permissions 角色权限关联
CREATE TABLE role_permissions (
    id              VARCHAR(32) PRIMARY KEY,
    role_id         VARCHAR(32) NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id   VARCHAR(32) NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    conditions      JSONB,                      -- 可选的 ABAC 条件
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (role_id, permission_id)
);

-- 10. Role Assignments 角色分配
CREATE TABLE role_assignments (
    id              VARCHAR(32) PRIMARY KEY,    -- ra_xxx
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id         VARCHAR(32) NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    scope_type      VARCHAR(32) NOT NULL DEFAULT 'organization',
    -- organization, project, resource
    scope_id        VARCHAR(64),                -- org_id, proj_id, resource_id
    assigned_by     VARCHAR(32) REFERENCES users(id),
    valid_from      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    valid_until     TIMESTAMPTZ,
    is_active       BOOLEAN NOT NULL DEFAULT TRUE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    UNIQUE (user_id, role_id, scope_type, scope_id)
);

-- 11. Resource Permissions 资源级权限 (细粒度控制)
-- 用于 Dashboard 管理场景: "用户 A 只能管理 endpoint E1, E2"
CREATE TABLE resource_permissions (
    id              VARCHAR(32) PRIMARY KEY,    -- rp_xxx
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    resource_type   VARCHAR(64) NOT NULL,       -- endpoint, api_key, provider, project
    resource_id     VARCHAR(64) NOT NULL,       -- ep_xxx, key_xxx, etc.
    action          VARCHAR(32) NOT NULL,       -- read, update, delete, use, manage
    granted_by      VARCHAR(32) REFERENCES users(id),
    valid_until     TIMESTAMPTZ,                -- 可选过期时间
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_resource_permission UNIQUE (user_id, resource_type, resource_id, action)
);

CREATE INDEX idx_resource_perm_user ON resource_permissions(user_id);
CREATE INDEX idx_resource_perm_resource ON resource_permissions(resource_type, resource_id);

-- 12. 内置角色
INSERT INTO roles (id, name, display_name, description, role_type) VALUES
    ('role_super_admin', 'super_admin', '超级管理员', '平台全权限', 'builtin'),
    ('role_owner', 'owner', '所有者', '租户所有权限', 'builtin'),
    ('role_admin', 'admin', '管理员', '租户管理权限', 'builtin'),
    ('role_member', 'member', '成员', '标准使用权限', 'builtin'),
    ('role_viewer', 'viewer', '只读', '只读权限', 'builtin');

-- 13. 内置权限
INSERT INTO permissions (id, resource_type, action, name, display_name, category) VALUES
    ('perm_user_create', 'user', 'create', 'user.create', '创建用户', 'admin'),
    ('perm_user_read', 'user', 'read', 'user.read', '查看用户', 'admin'),
    ('perm_user_update', 'user', 'update', 'user.update', '更新用户', 'admin'),
    ('perm_user_delete', 'user', 'delete', 'user.delete', '删除用户', 'admin'),
    ('perm_endpoint_create', 'endpoint', 'create', 'endpoint.create', '创建端点', 'gateway'),
    ('perm_endpoint_read', 'endpoint', 'read', 'endpoint.read', '查看端点', 'gateway'),
    ('perm_endpoint_update', 'endpoint', 'update', 'endpoint.update', '更新端点', 'gateway'),
    ('perm_endpoint_delete', 'endpoint', 'delete', 'endpoint.delete', '删除端点', 'gateway'),
    ('perm_endpoint_use', 'endpoint', 'use', 'endpoint.use', '使用端点', 'gateway'),
    ('perm_apikey_create', 'api_key', 'create', 'api_key.create', '创建API密钥', 'gateway'),
    ('perm_apikey_read', 'api_key', 'read', 'api_key.read', '查看API密钥', 'gateway'),
    ('perm_apikey_delete', 'api_key', 'delete', 'api_key.delete', '删除API密钥', 'gateway'),
    ('perm_provider_create', 'provider', 'create', 'provider.create', '创建供应商', 'gateway'),
    ('perm_provider_read', 'provider', 'read', 'provider.read', '查看供应商', 'gateway'),
    ('perm_team_manage', 'team', 'manage', 'team.manage', '管理项目/团队', 'admin'),
    ('perm_role_manage', 'role', 'manage', 'role.manage', '管理角色', 'admin'),
    ('perm_sso_manage', 'sso', 'manage', 'sso.manage', '管理SSO', 'admin'),
    ('perm_audit_read', 'audit', 'read', 'audit.read', '查看审计日志', 'admin'),
    ('perm_billing_read', 'billing', 'read', 'billing.read', '查看账单', 'billing'),
    ('perm_billing_manage', 'billing', 'manage', 'billing.manage', '管理账单', 'billing'),
    ('perm_settings_read', 'settings', 'read', 'settings.read', '查看设置', 'admin'),
    ('perm_settings_update', 'settings', 'update', 'settings.update', '更新设置', 'admin');

-- 14. 内置角色权限关联
-- ID 格式: rp_{role_code}_{action} (e.g., rp_sa_user_c, rp_own_user_r)
-- role_code: sa=super_admin, own=owner, adm=admin, mem=member, viw=viewer
-- action: 使用短名称 (user_c=user:create, user_r=user:read, etc.)

-- super_admin: 所有权限
INSERT INTO role_permissions (id, role_id, permission_id)
SELECT 'rp_sa_' || REPLACE(p.id, 'perm_', ''), 'role_super_admin', p.id FROM permissions p;

-- owner: 租户内所有权限 (除 SSO 管理)
INSERT INTO role_permissions (id, role_id, permission_id)
SELECT 'rp_own_' || REPLACE(p.id, 'perm_', ''), 'role_owner', p.id
FROM permissions p WHERE p.name != 'sso.manage';

-- admin: 用户管理 + 资源管理
INSERT INTO role_permissions (id, role_id, permission_id) VALUES
    ('rp_adm_user_create', 'role_admin', 'perm_user_create'),
    ('rp_adm_user_read', 'role_admin', 'perm_user_read'),
    ('rp_adm_user_update', 'role_admin', 'perm_user_update'),
    ('rp_adm_endpoint_create', 'role_admin', 'perm_endpoint_create'),
    ('rp_adm_endpoint_read', 'role_admin', 'perm_endpoint_read'),
    ('rp_adm_endpoint_update', 'role_admin', 'perm_endpoint_update'),
    ('rp_adm_endpoint_delete', 'role_admin', 'perm_endpoint_delete'),
    ('rp_adm_apikey_create', 'role_admin', 'perm_apikey_create'),
    ('rp_adm_apikey_read', 'role_admin', 'perm_apikey_read'),
    ('rp_adm_apikey_delete', 'role_admin', 'perm_apikey_delete'),
    ('rp_adm_provider_read', 'role_admin', 'perm_provider_read'),
    ('rp_adm_team_manage', 'role_admin', 'perm_team_manage'),
    ('rp_adm_audit_read', 'role_admin', 'perm_audit_read'),
    ('rp_adm_settings_read', 'role_admin', 'perm_settings_read');

-- member: 标准使用权限
INSERT INTO role_permissions (id, role_id, permission_id) VALUES
    ('rp_mem_user_read', 'role_member', 'perm_user_read'),
    ('rp_mem_endpoint_read', 'role_member', 'perm_endpoint_read'),
    ('rp_mem_endpoint_use', 'role_member', 'perm_endpoint_use'),
    ('rp_mem_apikey_create', 'role_member', 'perm_apikey_create'),
    ('rp_mem_apikey_read', 'role_member', 'perm_apikey_read'),
    ('rp_mem_provider_read', 'role_member', 'perm_provider_read');

-- viewer: 只读权限
INSERT INTO role_permissions (id, role_id, permission_id) VALUES
    ('rp_viw_user_read', 'role_viewer', 'perm_user_read'),
    ('rp_viw_endpoint_read', 'role_viewer', 'perm_endpoint_read'),
    ('rp_viw_provider_read', 'role_viewer', 'perm_provider_read'),
    ('rp_viw_billing_read', 'role_viewer', 'perm_billing_read');

-- ============================================================
-- SaaS 个人用户认证扩展
-- ============================================================

-- 14. 手机号扩展
-- 存储格式: E.164 国际格式 (e.g., +8613800138000, +14155552671)
ALTER TABLE users ADD COLUMN IF NOT EXISTS phone VARCHAR(32);  -- E.164 格式，含国家码
ALTER TABLE users ADD COLUMN IF NOT EXISTS phone_verified BOOLEAN NOT NULL DEFAULT FALSE;
-- phone_country_code 使用生成列，避免数据不一致
ALTER TABLE users ADD COLUMN IF NOT EXISTS phone_country_code VARCHAR(8)
    GENERATED ALWAYS AS (
        CASE WHEN phone IS NOT NULL
        THEN regexp_replace(phone, '^(\+\d{1,3}).*', '\1')
        ELSE NULL END
    ) STORED;

CREATE UNIQUE INDEX uq_users_phone ON users(phone) WHERE deleted_at IS NULL AND phone IS NOT NULL;

-- 15. 手机验证码表
CREATE TABLE phone_verification_codes (
    id              VARCHAR(32) PRIMARY KEY,    -- pvc_xxx
    phone           VARCHAR(32) NOT NULL,
    country_code    VARCHAR(8) NOT NULL,        -- +86
    code            VARCHAR(8) NOT NULL,        -- 6 位验证码
    purpose         VARCHAR(32) NOT NULL,       -- login, register, reset_password, bind_phone
    channel         VARCHAR(32) NOT NULL,       -- aliyun, twilio
    verified        BOOLEAN NOT NULL DEFAULT FALSE,
    attempts        INT NOT NULL DEFAULT 0,     -- 验证尝试次数
    max_attempts    INT NOT NULL DEFAULT 5,
    expires_at      TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    verified_at     TIMESTAMPTZ,
    ip_address      INET
);

CREATE INDEX idx_pvc_phone ON phone_verification_codes(phone, purpose) WHERE verified = FALSE;
CREATE INDEX idx_pvc_expires ON phone_verification_codes(expires_at) WHERE verified = FALSE;

-- 16. 社交账号关联表 (个人用户社交登录，区别于企业 SSO)
CREATE TABLE social_accounts (
    id              VARCHAR(32) PRIMARY KEY,    -- sa_xxx
    user_id         VARCHAR(32) NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider        VARCHAR(32) NOT NULL,       -- google, wechat, github, apple
    provider_user_id VARCHAR(255) NOT NULL,     -- 第三方用户 ID
    email           VARCHAR(320),               -- 第三方返回的邮箱 (可能为空)
    display_name    VARCHAR(255),
    avatar_url      TEXT,
    access_token_encrypted BYTEA,               -- 加密存储 (可选，用于后续 API 调用)
    access_token_nonce BYTEA,
    refresh_token_encrypted BYTEA,
    refresh_token_nonce BYTEA,
    token_expires_at TIMESTAMPTZ,
    raw_profile     JSONB,                      -- 原始返回数据
    last_login_at   TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_social_account UNIQUE (provider, provider_user_id)
);

CREATE INDEX idx_social_accounts_user ON social_accounts(user_id);
CREATE INDEX idx_social_accounts_provider ON social_accounts(provider, provider_user_id);

-- 17. 社交登录提供商配置 (平台级，非租户级)
CREATE TABLE social_providers (
    id              VARCHAR(32) PRIMARY KEY,    -- sp_xxx
    provider        VARCHAR(32) NOT NULL UNIQUE, -- google, wechat, github, apple
    display_name    VARCHAR(255) NOT NULL,
    enabled         BOOLEAN NOT NULL DEFAULT TRUE,
    priority        INT NOT NULL DEFAULT 0,     -- 显示顺序

    -- OAuth 2.0 配置
    client_id       VARCHAR(255) NOT NULL,
    client_secret_encrypted BYTEA NOT NULL,
    client_secret_nonce BYTEA NOT NULL,
    authorization_url TEXT NOT NULL,            -- OAuth 授权 URL
    token_url       TEXT NOT NULL,              -- Token 交换 URL
    userinfo_url    TEXT,                       -- 用户信息 URL (可选)
    scopes          TEXT[] NOT NULL,            -- 请求的权限范围

    -- Apple Sign In 特殊字段
    team_id         VARCHAR(32),                -- Apple Developer Team ID
    key_id          VARCHAR(32),                -- Apple Sign In Key ID
    private_key_encrypted BYTEA,                -- Apple Sign In 私钥
    private_key_nonce BYTEA,

    -- 微信特殊字段
    wechat_app_type VARCHAR(16),                -- 'open' (开放平台) 或 'mp' (公众号)

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 索引
CREATE INDEX idx_users_email ON users(email) WHERE deleted_at IS NULL;
CREATE INDEX idx_users_status ON users(status) WHERE status = 'active';
CREATE INDEX idx_users_phone ON users(phone) WHERE deleted_at IS NULL AND phone IS NOT NULL;
CREATE INDEX idx_sessions_user ON user_sessions(user_id);
CREATE INDEX idx_sessions_token ON user_sessions(token_hash);
CREATE INDEX idx_sessions_expires ON user_sessions(expires_at) WHERE revoked_at IS NULL;
CREATE INDEX idx_role_assignments_user ON role_assignments(user_id) WHERE is_active = TRUE;
CREATE INDEX idx_idp_org ON identity_providers(organization_id);
```

### 3.2 ID 前缀扩展

在 `orthic-storage/src/id.rs` 添加:

```rust
pub enum IdPrefix {
    // 现有...
    User,               // usr_
    IdentityProvider,   // idp_
    UserIdentity,       // uid_
    UserSession,        // sess_
    Role,               // role_
    Permission,         // perm_
    RoleAssignment,     // ra_
    PhoneVerification,  // pvc_
    SocialAccount,      // sa_
    SocialProvider,     // sp_
    Project,            // proj_
    ProjectMember,      // pm_
    ResourcePermission, // rp_
    OrganizationMember, // om_
    OrganizationInvitation, // inv_
    PasswordResetToken, // prt_
    AuthAuditLog,       // aal_
}
```

### 3.3 认证审计日志表

记录所有认证相关事件，用于安全审计和异常检测：

```sql
-- 认证审计日志
-- 与 Phase 1 的 AuthAuditEvent 枚举对应
CREATE TABLE auth_audit_logs (
    id              VARCHAR(32) PRIMARY KEY,  -- aal_xxx
    event_type      VARCHAR(64) NOT NULL,     -- login_success, login_failed, logout, etc.
    user_id         VARCHAR(32) REFERENCES users(id),  -- 可能为空 (如登录失败)
    organization_id VARCHAR(32) REFERENCES organizations(id),

    -- 事件详情 (JSON)
    details         JSONB NOT NULL DEFAULT '{}',
    -- 示例:
    -- login_success:  {"method": "password", "mfa_used": true}
    -- login_failed:   {"method": "password", "reason": "invalid_password", "attempts": 3}
    -- session_revoked: {"reason": "user_request", "count": 5}
    -- mfa_enabled:    {"method": "totp"}
    -- sso_linked:     {"provider": "google", "provider_user_id": "123"}

    -- 客户端信息
    ip_address      INET,
    user_agent      TEXT,

    -- 时间戳 (不可变)
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 索引: 按用户查询审计日志
CREATE INDEX idx_auth_audit_user ON auth_audit_logs(user_id, created_at DESC)
    WHERE user_id IS NOT NULL;

-- 索引: 按事件类型查询 (安全分析)
CREATE INDEX idx_auth_audit_type ON auth_audit_logs(event_type, created_at DESC);

-- 索引: 按 IP 查询 (异常检测)
CREATE INDEX idx_auth_audit_ip ON auth_audit_logs(ip_address, created_at DESC)
    WHERE ip_address IS NOT NULL;

-- 索引: 按组织查询
CREATE INDEX idx_auth_audit_org ON auth_audit_logs(organization_id, created_at DESC)
    WHERE organization_id IS NOT NULL;

-- 分区建议 (生产环境):
-- 按月分区，便于数据归档和清理
-- CREATE TABLE auth_audit_logs (...) PARTITION BY RANGE (created_at);
```

**支持的 event_type 值:**

| event_type | 说明 | details 示例 |
|------------|------|-------------|
| `login_success` | 登录成功 | `{"method": "password", "mfa_used": true}` |
| `login_failed` | 登录失败 | `{"method": "password", "reason": "invalid_password"}` |
| `logout` | 登出 | `{}` |
| `password_changed` | 密码变更 | `{"via_reset": false}` |
| `mfa_enabled` | 启用 MFA | `{"method": "totp"}` |
| `mfa_disabled` | 禁用 MFA | `{}` |
| `sso_linked` | 绑定 SSO | `{"provider": "google"}` |
| `sso_unlinked` | 解绑 SSO | `{"provider": "google"}` |
| `session_revoked` | 会话撤销 | `{"reason": "user_request", "count": 5}` |
| `token_revoked` | Token 吊销 | `{"jti": "xxx", "reason": "emergency"}` |
| `suspicious_activity` | 可疑活动 | `{"type": "brute_force", "attempts": 10}` |

**数据保留策略:**
- 默认保留 90 天
- 可通过 `auth.audit_retention_days` 设置配置
- 建议使用 PostgreSQL 分区表便于数据清理

### 3.6 过期数据清理

需要定期清理以下过期数据：

```sql
-- 每日清理任务 (建议凌晨执行)

-- 1. 清理过期的手机验证码 (保留 24 小时内的记录用于审计)
DELETE FROM phone_verification_codes
WHERE expires_at < NOW() - INTERVAL '24 hours';

-- 2. 清理过期的密码重置令牌 (保留 24 小时内的记录用于审计)
DELETE FROM password_reset_tokens
WHERE expires_at < NOW() - INTERVAL '24 hours';

-- 3. 清理过期的 Session (保留 7 天内的记录用于审计)
DELETE FROM user_sessions
WHERE expires_at < NOW() - INTERVAL '7 days';

-- 4. 清理已撤销的 Session (立即可清理)
DELETE FROM user_sessions
WHERE revoked_at IS NOT NULL AND revoked_at < NOW() - INTERVAL '24 hours';

-- 5. (可选) 清理软删除的用户 (保留 30 天后彻底删除)
-- DELETE FROM users WHERE deleted_at < NOW() - INTERVAL '30 days';

-- 6. 清理过期的邀请链接 (保留 7 天用于审计)
DELETE FROM organization_invitations
WHERE expires_at IS NOT NULL AND expires_at < NOW() - INTERVAL '7 days';

-- 7. 清理过期的认证审计日志 (默认保留 90 天，可通过 auth.audit_retention_days 配置)
DELETE FROM auth_audit_logs
WHERE created_at < NOW() - INTERVAL '90 days';
```

**实现方式:**
- PostgreSQL: 使用 `pg_cron` 扩展或外部调度器 (如 Kubernetes CronJob)
- 建议在低峰期执行，避免影响在线服务

---

## 4. 认证架构

### 4.1 JWT Token 设计

```rust
/// Access Token Claims (15 分钟)
pub struct AccessTokenClaims {
    pub jti: String,              // Token ID (用于黑名单吊销)
    pub sub: String,              // user_id
    pub email: String,
    pub org_id: Option<String>,   // 当前组织上下文
    pub roles: Vec<String>,       // 角色列表
    pub permissions: Vec<String>, // 扁平化权限列表 (缓存)
    pub mfa_verified: bool,
    pub session_id: String,
    pub exp: i64,
    pub iat: i64,
}

/// Refresh Token Claims (7 天)
pub struct RefreshTokenClaims {
    pub sub: String,
    pub session_id: String,
    pub family: String,           // Token 轮换追踪
    pub generation: i32,
    pub exp: i64,
}
```

### 4.2 认证流程

```
密码登录流程:
┌─────────┐    POST /auth/login      ┌──────────────┐
│ Client  │ ───────────────────────> │  AuthHandler │
└─────────┘    {email, password}     └──────┬───────┘
                                            │
                   ┌────────────────────────┼────────────────────────┐
                   │                        v                        │
                   │  1. 检查账户锁定      [UserStore]               │
                   │  2. Argon2id 验证     [PasswordValidator]       │
                   │  3. 检查 MFA          [MfaChecker]              │
                   │                        │                        │
                   │                        v                        │
                   │  [如果 MFA 启用]                                │
                   │  ← 202 {mfa_token, methods}                     │
                   │                                                 │
                   │  POST /auth/mfa/verify                          │
                   │  → {mfa_token, code}                            │
                   │                        │                        │
                   │                        v                        │
                   │  4. 创建 Session      [SessionManager]          │
                   │  5. 生成 JWT          [TokenService]            │
                   │                        │                        │
                   └────────────────────────┼────────────────────────┘
                                            v
                   ← 200 {access_token, refresh_token, expires_in}
```

### 4.2.1 多组织登录流程

用户属于多个 Organization 时的登录流程（SaaS 和私有化部署均适用）。

用户可以属于多个组织，登录后需要选择当前工作组织：

```
多组织登录流程 (用户属于多个组织):

┌─────────┐    POST /auth/login           ┌──────────────┐
│ Client  │ ──────────────────────────────> │  AuthHandler │
└─────────┘    {email, password}           └──────┬───────┘
                                                   │
               ┌───────────────────────────────────┼───────────────────────────────────┐
               │                                   v                                   │
               │  1. 验证密码                    [UserStore]                           │
               │  2. 查询用户组织                [OrganizationMemberStore]             │
               │     SELECT organization_id FROM organization_members                 │
               │     WHERE user_id = ? ORDER BY joined_at DESC                        │
               │                                   │                                   │
               │                                   v                                   │
               │  [如果只有 1 个组织]                                                   │
               │  → 直接设为 current_organization                                      │
               │                                                                       │
               │  [如果有多个组织]                                                     │
               │  ← 200 {organizations: [{id, name, role}...], select_required: true} │
               │                                                                       │
               │  POST /auth/select-org                                               │
               │  → {organization_id}                                                 │
               │                                   │                                   │
               │                                   v                                   │
               │  3. 验证用户是否为该组织成员                                          │
               │  4. 创建 Session (含 organization_id)                                │
               │  5. 生成 JWT (claims 含 org_id, org_role)                            │
               │                                   │                                   │
               └───────────────────────────────────┼───────────────────────────────────┘
                                                   v
               ← 200 {access_token, refresh_token, organization: {id, name, role}}
```

**JWT Claims 结构:**

```json
{
  "sub": "usr_xxx",
  "org_id": "org_xxx",
  "org_role": "admin",
  "orgs": ["org_xxx", "org_yyy"],  // 用户所属的所有组织
  "exp": 1234567890,
  "iat": 1234567800
}
```

**切换组织 (无需重新登录):**

```
POST /auth/switch-org
Authorization: Bearer <access_token>
{
  "organization_id": "org_yyy"
}

← 200 {
  "access_token": "new_token_with_org_yyy",
  "organization": {"id": "org_yyy", "name": "Acme Corp", "role": "member"}
}
```

### 4.3 SSO 流程 (OIDC)

```
1. GET /auth/sso/{org_slug}/oidc
   → 302 Redirect to IdP

2. User authenticates at IdP

3. GET /auth/sso/callback?code=xxx&state=xxx
   → Exchange code for tokens
   → Verify JWT signature (JWKS)
   → Extract claims
   → JIT Provision / Link user
   → Create session
   → 302 + Set-Cookie

SAML 类似，使用 POST Binding
```

### 4.4 手机验证码登录流程

```
手机验证码登录/注册 (一步完成):

┌─────────┐   POST /auth/phone/code      ┌──────────────┐
│ Client  │ ─────────────────────────────> │  AuthHandler │
└─────────┘   {phone, country_code}       └──────┬───────┘
                                                  │
                    ┌─────────────────────────────┼─────────────────────────────┐
                    │  1. 验证手机号格式          │                             │
                    │  2. 检查发送频率限制        [RateLimiter]                 │
                    │     - 同号码 60s 间隔                                     │
                    │     - 同 IP 10次/小时                                     │
                    │  3. 生成 6 位验证码        [CodeGenerator]                │
                    │  4. 发送短信              [SmsService]                    │
                    │     - 国内: 阿里云 SMS                                    │
                    │     - 海外: Twilio                                        │
                    │  5. 存储验证码            [PhoneVerificationStore]        │
                    │     (5 分钟有效期)                                        │
                    └─────────────────────────────┼─────────────────────────────┘
                                                  v
                    ← 200 {expires_in: 300}

┌─────────┐   POST /auth/phone/verify    ┌──────────────┐
│ Client  │ ─────────────────────────────> │  AuthHandler │
└─────────┘   {phone, country_code, code} └──────┬───────┘
                                                  │
                    ┌─────────────────────────────┼─────────────────────────────┐
                    │  1. 查找验证码             [PhoneVerificationStore]       │
                    │  2. 检查有效期和尝试次数                                  │
                    │  3. 验证码匹配?                                          │
                    │     ├── 失败: attempts++ (最多 5 次)                      │
                    │     └── 成功:                                            │
                    │         a. 标记验证码已使用                               │
                    │         b. 查找/创建用户   [UserStore]                    │
                    │         c. 创建 Session   [SessionManager]                │
                    │         d. 生成 JWT       [TokenService]                  │
                    └─────────────────────────────┼─────────────────────────────┘
                                                  v
                    ← 200 {access_token, refresh_token, user, is_new_user}
```

### 4.5 社交登录流程

```
社交登录 (OAuth 2.0 Authorization Code Flow):

┌─────────┐                                          ┌──────────────┐
│ Client  │                                          │  AuthHandler │
└────┬────┘                                          └──────┬───────┘
     │                                                      │
     │  GET /auth/social/{provider}/login                   │
     │  {redirect_uri, state}                               │
     │ ─────────────────────────────────────────────────────>
     │                                                      │
     │                    ┌─────────────────────────────────┤
     │                    │  1. 验证 provider 已启用        │
     │                    │  2. 生成 state (防 CSRF)        │
     │                    │  3. 构建授权 URL                │
     │                    └─────────────────────────────────┤
     │                                                      │
     │ <───────── 302 Redirect to Provider ─────────────────
     │
     │            ┌───────────────────────────────────┐
     │ ──────────>│       第三方 OAuth 服务器          │
     │            │  (Google/GitHub/WeChat/Apple)     │
     │ <──────────│  用户授权                         │
     │            └───────────────────────────────────┘
     │
     │  GET /auth/social/callback                           │
     │  {code, state}                                       │
     │ ─────────────────────────────────────────────────────>
     │                                                      │
     │                    ┌─────────────────────────────────┤
     │                    │  1. 验证 state                  │
     │                    │  2. 用 code 换取 access_token   │
     │                    │  3. 获取用户信息 (userinfo)     │
     │                    │  4. 查找已绑定账号?             │
     │                    │     ├── 是: 直接登录           │
     │                    │     └── 否: 创建用户 + 绑定     │
     │                    │  5. 创建 Session                │
     │                    │  6. 生成 JWT                    │
     │                    └─────────────────────────────────┤
     │                                                      │
     │ <───────── 302 Redirect to frontend + tokens ────────
     │
```

**各提供商特殊处理:**

| 提供商 | 授权 URL | Token 交换 | 用户信息 | 特殊说明 |
|--------|----------|-----------|----------|----------|
| **Google** | accounts.google.com/o/oauth2/v2/auth | oauth2.googleapis.com/token | openidconnect.googleapis.com/v1/userinfo | 标准 OIDC，支持 id_token |
| **GitHub** | github.com/login/oauth/authorize | github.com/login/oauth/access_token | api.github.com/user | 需要额外请求 /user/emails |
| **微信** | open.weixin.qq.com/connect/qrconnect | api.weixin.qq.com/sns/oauth2/access_token | api.weixin.qq.com/sns/userinfo | unionid 用于关联多端 |
| **Apple** | appleid.apple.com/auth/authorize | appleid.apple.com/auth/token | id_token 解析 | 首次登录才返回 email/name |

### 4.6 用户注册后置逻辑

新用户注册成功后，系统自动执行以下操作：

```rust
/// 用户注册后置处理器
pub struct UserRegistrationHandler {
    org_store: Arc<OrganizationStore>,
    member_store: Arc<OrganizationMemberStore>,
}

impl UserRegistrationHandler {
    /// 用户注册后自动创建个人工作区
    pub async fn on_user_registered(&self, user: &User) -> Result<Organization> {
        // 1. 创建个人工作区 (org_type = "personal")
        let personal_org = Organization {
            id: generate_id("org"),
            name: format!(
                "{}'s Workspace",
                user.display_name.as_deref().unwrap_or("Personal")
            ),
            slug: format!("personal-{}", user.id),
            org_type: "personal".into(),  // 标记为个人空间
            ..Default::default()
            // 注: owner 关系通过 organization_members.role = 'owner' 表达
        };
        self.org_store.create(&personal_org).await?;

        // 2. 添加用户为 owner
        self.member_store.create(OrganizationMember {
            id: generate_id("om"),
            organization_id: personal_org.id.clone(),
            user_id: user.id.clone(),
            role: "owner".into(),
            ..Default::default()
        }).await?;

        Ok(personal_org)
    }
}
```

**触发时机:**
- 邮箱密码注册成功
- 手机验证码首次登录 (`is_new_user = true`)
- 社交账号首次登录 (创建新用户时)
- SSO JIT Provisioning (首次登录时)

**个人空间特性:**
- `org_type = "personal"` 区别于团队组织
- 用户自动成为 owner
- 不可删除，随用户账号生命周期
- 可邀请成员协作 (可选)

### 4.7 账号绑定流程

```rust
/// 用户可绑定多个社交账号
pub struct AccountBindingService {
    store: Arc<SocialAccountStore>,
}

impl AccountBindingService {
    /// 已登录用户绑定新社交账号
    pub async fn bind_social_account(
        &self,
        user_id: &str,
        provider: &str,
        oauth_code: &str,
    ) -> Result<SocialAccount> {
        // 1. 用 code 换取 access_token
        let tokens = self.exchange_code(provider, oauth_code).await?;

        // 2. 获取社交账号信息
        let social_info = self.fetch_userinfo(provider, &tokens.access_token).await?;

        // 3. 检查是否已被其他用户绑定
        if let Some(existing) = self.store.find_by_provider_id(provider, &social_info.id).await? {
            if existing.user_id != user_id {
                return Err(Error::SocialAccountAlreadyBound);
            }
            return Ok(existing); // 已绑定到当前用户
        }

        // 4. 创建绑定
        self.store.create(SocialAccount {
            user_id: user_id.into(),
            provider: provider.into(),
            provider_user_id: social_info.id,
            email: social_info.email,
            display_name: social_info.name,
            avatar_url: social_info.avatar,
            ..Default::default()
        }).await
    }

    /// 解绑社交账号
    pub async fn unbind_social_account(
        &self,
        user_id: &str,
        provider: &str,
    ) -> Result<()> {
        // 检查用户至少保留一种登录方式
        let user = self.user_store.get(user_id).await?;
        let social_count = self.store.count_by_user(user_id).await?;

        let has_password = user.password_hash.is_some();
        let has_phone = user.phone.is_some() && user.phone_verified;

        if social_count <= 1 && !has_password && !has_phone {
            return Err(Error::CannotUnbindLastLoginMethod);
        }

        self.store.delete_by_user_and_provider(user_id, provider).await
    }
}
```

### 4.8 密码策略

```rust
pub struct PasswordPolicy {
    pub min_length: usize,           // 默认: 8
    pub require_uppercase: bool,     // 默认: true
    pub require_lowercase: bool,     // 默认: true
    pub require_digit: bool,         // 默认: true
    pub require_special: bool,       // 默认: false
    pub max_failed_attempts: i32,    // 默认: 5
    pub lockout_duration_secs: i64,  // 默认: 1800 (30分钟)
    pub check_pwned: bool,           // 默认: true (HaveIBeenPwned)
}

/// Argon2id 哈希参数 (OWASP 推荐)
pub struct Argon2Config {
    pub memory_cost: u32,            // 默认: 65536 (64 MiB)
    pub time_cost: u32,              // 默认: 3 (迭代次数)
    pub parallelism: u32,            // 默认: 4 (并行度)
    pub output_len: usize,           // 默认: 32 (256-bit hash)
}

impl Default for Argon2Config {
    fn default() -> Self {
        Self {
            memory_cost: 65536,  // 64 MiB
            time_cost: 3,
            parallelism: 4,
            output_len: 32,
        }
    }
}
```

### 4.9 认证审计事件 (Phase 1)

核心认证事件从 Phase 1 开始记录，为安全分析和合规提供基础数据。

```rust
/// 认证相关审计事件
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum AuthAuditEvent {
    /// 登录成功
    LoginSuccess {
        method: AuthMethod,      // password, phone_code, social, sso
        ip: IpAddr,
        user_agent: Option<String>,
    },
    /// 登录失败
    LoginFailed {
        method: AuthMethod,
        reason: String,          // invalid_password, user_not_found, mfa_required, etc.
        ip: IpAddr,
    },
    /// 登出
    LogoutSuccess,
    /// 密码变更
    PasswordChanged {
        via_reset: bool,         // 通过重置还是手动修改
    },
    /// MFA 状态变更
    MfaEnabled { method: MfaMethod },
    MfaDisabled,
    /// 社交账号关联
    SsoLinked { provider: String },
    SsoUnlinked { provider: String },
    /// Session 吊销
    SessionRevoked {
        reason: String,          // user_request, admin_action, security_alert
        count: usize,            // 吊销的 session 数量
    },
}

#[derive(Debug, Clone, Serialize)]
pub enum AuthMethod {
    Password,
    PhoneCode,
    Social(String),  // google, wechat, github, apple
    Sso(String),     // oidc, saml
}
```

---

## 5. 权限模型

### 5.1 RBAC + 资源级权限

```
权限字符串格式: <resource>:<action>

资源类型:
  - user, organization, team
  - endpoint, provider, api_key
  - settings, billing, audit

动作类型:
  - create, read, update, delete
  - use (运行时使用, 如 endpoint:use)
  - manage (完全管理权限)

作用域层级:
  organization (租户级) > team (项目级) > resource (资源级)
```

### 5.2 权限解析

```rust
pub struct PermissionEvaluator {
    store: Arc<UserStore>,
    cache: Arc<moka::future::Cache<PermissionKey, HashSet<String>>>,
}

impl PermissionEvaluator {
    /// 检查权限
    pub async fn has_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool> {
        let key = PermissionKey::new(user_id, org_id);

        // 1. 检查缓存 (Moka, 5分钟 TTL)
        if let Some(perms) = self.cache.get(&key).await {
            return Ok(perms.contains(permission));
        }

        // 2. 从数据库加载
        let perms = self.load_permissions(user_id, org_id).await?;
        self.cache.insert(key, perms.clone()).await;

        Ok(perms.contains(permission))
    }

    /// 检查资源级权限
    pub async fn can_access_resource(
        &self,
        user_id: &str,
        org_id: &str,
        resource_type: &str,
        resource_id: &str,
        action: &str,
    ) -> Result<bool> {
        // 1. 检查全局权限
        let perm = format!("{}:{}", resource_type, action);
        if self.has_permission(user_id, Some(org_id), &perm).await? {
            return Ok(true);
        }

        // 2. 检查资源级绑定
        self.store.has_resource_assignment(
            user_id, resource_type, resource_id, action
        ).await
    }
}
```

### 5.3 权限缓存失效

```rust
// Redis Pub/Sub 订阅权限变更
pub async fn subscribe_permission_invalidation(&self, redis_url: &str) {
    let mut pubsub = redis_client.get_async_pubsub().await?;
    pubsub.subscribe("permission:invalidate").await?;

    while let Some(msg) = pubsub.on_message().next().await {
        let payload: String = msg.get_payload()?;
        // payload: "user_id:org_id" 或 "user_id:*"
        if let Some((user_id, org_pattern)) = payload.split_once(':') {
            self.cache.invalidate_matching(|k| {
                k.user_id == user_id &&
                (org_pattern == "*" || k.org_id.as_deref() == Some(org_pattern))
            }).await;
        }
    }
}

// 权限变更时发布失效消息
pub async fn invalidate_user_permissions(&self, user_id: &str, org_id: Option<&str>) {
    let pattern = org_id.unwrap_or("*");
    self.redis.publish("permission:invalidate", format!("{}:{}", user_id, pattern)).await?;
}
```

---

## 6. API 设计

### 6.1 认证 API (HTTP REST)

```
# 邮箱密码登录
POST   /auth/login                     密码登录
POST   /auth/logout                    登出
POST   /auth/refresh                   刷新令牌
GET    /auth/me                        获取当前用户
POST   /auth/password/reset            发起密码重置
POST   /auth/password/reset/confirm    确认密码重置
POST   /auth/mfa/verify                验证 MFA

# 手机验证码登录
POST   /auth/phone/code                发送验证码
POST   /auth/phone/verify              验证码登录/注册

# 社交登录
GET    /auth/social/providers          列出可用社交登录
GET    /auth/social/{provider}/login   发起社交登录 (302 → OAuth)
GET    /auth/social/callback           OAuth 回调 (code → token)

# 企业 SSO (租户级)
GET    /auth/sso/providers             列出可用 SSO
GET    /auth/sso/{provider}/login      发起 SSO 登录
GET    /auth/sso/callback              SSO 回调 (OIDC)
POST   /auth/sso/acs                   SAML ACS

# 多组织支持
GET    /auth/me/organizations          列出用户所属组织
POST   /auth/switch-org                切换当前组织上下文
GET    /auth/invitations/accept/{code} 接受邀请加入组织
```

### 6.2 手机验证码 API 详情

```yaml
# 发送验证码
POST /auth/phone/code
Request:
  phone: "+8613800138000"      # 带国际区号的手机号
  purpose: "login"             # login | register | reset_password | bind_phone
Response:
  expires_in: 300              # 验证码有效期 (秒)
  retry_after: 60              # 可再次发送等待时间 (秒)
Errors:
  400 phone_invalid            # 手机号格式错误
  429 rate_limited             # 发送频率限制 (60s/次/号, 10次/小时/IP)

# 验证码登录
POST /auth/phone/verify
Request:
  phone: "+8613800138000"
  code: "123456"
Response:
  access_token: "eyJ..."
  refresh_token: "eyJ..."
  expires_in: 900
  user:
    id: "usr_xxx"
    phone: "+8613800138000"
    phone_verified: true
  is_new_user: true            # 是否新注册用户
Errors:
  400 code_invalid             # 验证码错误
  400 code_expired             # 验证码已过期
  429 too_many_attempts        # 尝试次数过多 (5次)
```

### 6.3 社交登录 API 详情

```yaml
# 列出可用社交登录
GET /auth/social/providers
Response:
  providers:
    - id: "google"
      name: "Google"
      icon_url: "..."
      enabled: true
    - id: "wechat"
      name: "微信"
      icon_url: "..."
      enabled: true
    - id: "github"
      name: "GitHub"
      icon_url: "..."
      enabled: true
    - id: "apple"
      name: "Apple"
      icon_url: "..."
      enabled: true

# 发起社交登录
GET /auth/social/{provider}/login
Query:
  redirect_uri: "https://app.example.com/auth/callback"  # 前端回调地址
  state: "abc123"                                        # 可选，前端自定义状态
Response:
  302 → https://accounts.google.com/o/oauth2/v2/auth?
        client_id=xxx&
        redirect_uri=https://api.example.com/auth/social/callback&
        scope=openid+email+profile&
        state=encoded_state&
        response_type=code

# OAuth 回调 (由第三方重定向)
GET /auth/social/callback
Query:
  code: "xxx"                  # OAuth authorization code
  state: "encoded_state"       # 包含 provider + redirect_uri + 防 CSRF token
Response:
  302 → {redirect_uri}?
        access_token=eyJ...&
        refresh_token=eyJ...&
        is_new_user=true
Errors:
  400 invalid_state            # state 无效或过期
  400 oauth_error              # OAuth 授权失败
  409 account_linked           # 该社交账号已绑定其他用户
```

### 6.4 账号绑定 API

```yaml
# 获取当前用户已绑定的社交账号
GET /api/v1/me/social-accounts
Headers:
  Authorization: Bearer {access_token}
Response:
  accounts:
    - provider: "google"
      provider_user_id: "12345"
      email: "user@gmail.com"
      display_name: "John Doe"
      avatar_url: "..."
      linked_at: "2025-12-23T10:00:00Z"
    - provider: "github"
      provider_user_id: "67890"
      email: null
      display_name: "johndoe"
      avatar_url: "..."
      linked_at: "2025-12-23T11:00:00Z"

# 绑定新社交账号
POST /api/v1/me/social-accounts/{provider}/link
Query:
  redirect_uri: "..."
Response:
  302 → OAuth 授权流程

# 解绑社交账号
DELETE /api/v1/me/social-accounts/{provider}
Response:
  204 No Content
Errors:
  400 cannot_unbind_last       # 不能解绑最后一个登录方式

# 绑定手机号
POST /api/v1/me/phone/bind
Request:
  phone: "+8613800138000"
  code: "123456"
Response:
  phone: "+8613800138000"
  phone_verified: true
Errors:
  409 phone_already_bound      # 该手机号已被其他用户绑定
```

### 6.5 用户管理 API

```
GET    /api/v1/users                   列出用户
POST   /api/v1/users                   创建用户
GET    /api/v1/users/{id}              获取用户
PUT    /api/v1/users/{id}              更新用户
DELETE /api/v1/users/{id}              删除用户
PUT    /api/v1/users/{id}/password     修改密码
POST   /api/v1/users/{id}/enable       启用用户
POST   /api/v1/users/{id}/disable      禁用用户
```

### 6.6 组织和项目 API

```
# 组织 (租户)
GET    /api/v1/organizations           列出组织
POST   /api/v1/organizations           创建组织
GET    /api/v1/organizations/{id}      获取组织
PUT    /api/v1/organizations/{id}      更新组织
DELETE /api/v1/organizations/{id}      删除组织

# 组织成员
GET    /api/v1/organizations/{id}/members           列出组织成员
POST   /api/v1/organizations/{id}/members           添加组织成员
PUT    /api/v1/organizations/{id}/members/{uid}     更新成员角色
DELETE /api/v1/organizations/{id}/members/{uid}     移除组织成员
POST   /api/v1/organizations/{id}/invitations       创建邀请链接
GET    /api/v1/organizations/{id}/invitations       列出邀请链接
DELETE /api/v1/organizations/{id}/invitations/{iid} 撤销邀请链接

# 项目 (灵活成员组)
GET    /api/v1/projects                   列出项目
POST   /api/v1/projects                   创建项目
GET    /api/v1/projects/{id}              获取项目
PUT    /api/v1/projects/{id}              更新项目
DELETE /api/v1/projects/{id}              删除项目
GET    /api/v1/projects/{id}/members      列出成员
POST   /api/v1/projects/{id}/members      添加成员
DELETE /api/v1/projects/{id}/members/{uid} 移除成员
```

### 6.7 角色和权限 API

```
GET    /api/v1/roles                   列出角色
POST   /api/v1/roles                   创建自定义角色
GET    /api/v1/roles/{id}              获取角色
PUT    /api/v1/roles/{id}              更新角色
DELETE /api/v1/roles/{id}              删除角色
GET    /api/v1/roles/{id}/permissions  获取角色权限
PUT    /api/v1/roles/{id}/permissions  设置角色权限

GET    /api/v1/permissions             列出所有权限
GET    /api/v1/users/{id}/roles        获取用户角色
POST   /api/v1/users/{id}/roles        分配角色
DELETE /api/v1/users/{id}/roles/{rid}  移除角色
```

### 6.8 SSO 配置 API

```
GET    /api/v1/sso/providers           列出 SSO 提供商
POST   /api/v1/sso/providers           添加 SSO 提供商
GET    /api/v1/sso/providers/{id}      获取配置
PUT    /api/v1/sso/providers/{id}      更新配置
DELETE /api/v1/sso/providers/{id}      删除配置
POST   /api/v1/sso/providers/{id}/test 测试连接
```

---

## 7. 服务间集成 (RPC)

> **注意**: airlock-gateway 与 orthic-user 无直接通信。本节展示 **orthic-admin** 如何调用 orthic-user。

### 7.1 orthic-admin 集成

orthic-admin (Dashboard BFF) 通过 gRPC 客户端调用 orthic-user 服务：

```rust
// crates/orthic-admin/src/user_client.rs

use orthic_user_client::{CachedUserClient, TokenInfo};

/// Dashboard 后端使用的 user 服务客户端
pub struct AdminUserClient {
    inner: CachedUserClient,
    jwt_verifier: LocalJwtVerifier,  // 本地验签 (参见 10.1 节)
}

impl AdminUserClient {
    pub async fn connect(endpoint: &str, public_key_pem: &str) -> Result<Self> {
        let inner = CachedUserClient::connect(endpoint).await?;
        let jwt_verifier = LocalJwtVerifier::from_public_key_pem(
            public_key_pem, "https://user.orthic.io", "orthic-dashboard"
        )?;

        Ok(Self { inner, jwt_verifier })
    }

    /// 验证 JWT Token (本地验签，无 RPC)
    pub fn verify_token_local(&self, token: &str) -> Result<TokenClaims, JwtError> {
        self.jwt_verifier.verify(token)
    }

    /// 检查 Dashboard 操作权限 (需要 RPC，可缓存)
    pub async fn check_permission(
        &self,
        user_id: &str,
        org_id: Option<&str>,
        permission: &str,
    ) -> Result<bool> {
        self.inner.check_permission(user_id, org_id, permission).await
    }

    /// 获取用户列表 (管理操作)
    pub async fn list_users(&self, org_id: &str, page: u32) -> Result<Vec<User>> {
        self.inner.list_users(org_id, page).await
    }
}
```

### 7.2 orthic-admin 中间件

```rust
// crates/orthic-admin/src/middleware/auth.rs

/// Dashboard API 认证中间件
pub struct DashboardAuthMiddleware {
    user_client: Arc<AdminUserClient>,
}

impl DashboardAuthMiddleware {
    pub async fn authenticate(&self, req: &Request) -> Result<DashboardAuth> {
        let token = extract_bearer_token(req)?;

        // 1. 本地验证 JWT 签名 (RS256，零 RPC)
        let claims = self.user_client.verify_token_local(token)?;

        // 2. 可选：检查 Session 是否被吊销 (需要 RPC 或 Redis)
        //    对于短期 Token (15min) 可以跳过此步骤
        // self.check_session_valid(&claims.session_id).await?;

        Ok(DashboardAuth {
            user_id: claims.sub,
            email: claims.email,
            organization_id: claims.org_id,
            roles: claims.roles,
            permissions: claims.permissions,
        })
    }
}
```

### 7.3 Gateway 不调用 orthic-user

```rust
// crates/airlock-gateway/src/hooks.rs
//
// ⚠️ airlock-gateway 只使用本地数据:
// - API Key: 从 PostgreSQL 缓存查询
// - Quota: 从 Redis 检查
// - 不依赖 orthic-user 服务

impl EnterpriseHooks {
    /// Gateway 的认证完全本地化
    pub async fn authenticate(&self, api_key: &str) -> Result<AuthContext> {
        // 查本地缓存的 api_keys 表，不调用 orthic-user
        let key = self.cached_store.get_api_key(api_key).await?
            .ok_or(AuthError::InvalidApiKey)?;

        Ok(AuthContext {
            api_key: key,
            // 权限直接存在 API Key 上 (allowed_endpoint_ids)
            // 不需要 RBAC 查询
        })
    }
}
```

---

## 8. Crate 结构 (微服务架构)

```
orthic/
├── crates/
│   │
│   ├── orthic-user/              # ★ 独立用户服务
│   │   ├── Cargo.toml
│   │   ├── build.rs              # Protobuf 代码生成
│   │   ├── proto/                # gRPC 定义
│   │   │   └── user/v1/user.proto
│   │   ├── src/
│   │   │   ├── main.rs           # 服务入口
│   │   │   ├── lib.rs
│   │   │   │
│   │   │   ├── server/           # HTTP + gRPC 服务器
│   │   │   │   ├── mod.rs
│   │   │   │   ├── http.rs       # REST API 服务器
│   │   │   │   └── grpc.rs       # gRPC 服务器
│   │   │   │
│   │   │   ├── service/          # 业务逻辑 (gRPC 实现)
│   │   │   │   ├── mod.rs
│   │   │   │   ├── auth.rs       # AuthService 实现
│   │   │   │   ├── permission.rs # PermissionService 实现
│   │   │   │   ├── user.rs       # UserService 实现
│   │   │   │   └── role.rs       # RoleService 实现
│   │   │   │
│   │   │   ├── models/           # 数据模型
│   │   │   ├── auth/             # 认证逻辑
│   │   │   ├── sso/              # SSO 连接器
│   │   │   ├── rbac/             # 权限逻辑
│   │   │   ├── store/            # 数据库存储
│   │   │   └── error.rs
│   │   │
│   │   └── tests/
│   │
│   ├── orthic-user-client/       # ★ gRPC 客户端库
│   │   ├── Cargo.toml
│   │   ├── build.rs              # 从 proto 生成 client
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── client.rs         # UserClient
│   │       ├── cached.rs         # CachedUserClient (带 Moka 缓存)
│   │       └── error.rs
│   │
│   ├── airlock-gateway/          # 不依赖 orthic-user (独立认证)
│   │   ├── Cargo.toml            # 仅依赖 orthic-storage (api_keys 表)
│   │   └── src/
│   │       └── auth/
│   │           ├── mod.rs
│   │           └── apikey.rs     # 本地 API Key 认证 (无 RPC)
│   │
│   └── ... (其他 crate 不变)
│
└── proto/                        # 共享 Protobuf 定义
    └── user/v1/user.proto
```

---

## 9. 配置设计

在 `orthic-config` 添加:

```rust
#[derive(Debug, Clone, Deserialize)]
pub struct UserConfig {
    pub jwt: JwtConfig,
    pub password: PasswordConfig,
    pub session: SessionConfig,
    pub sso: SsoConfig,
    pub phone: PhoneAuthConfig,      // 手机验证码配置
    pub social: SocialAuthConfig,    // 社交登录配置
}

/// JWT 签名/验证统一配置
///
/// 支持两种模式:
/// - HS256: 对称密钥 (简单部署，使用 secret)
/// - RS256: 非对称密钥 (生产推荐，使用 private_key_pem/public_key_pem)
#[derive(Debug, Clone, Deserialize)]
pub struct JwtConfig {
    // === 算法选择 ===
    pub algorithm: JwtAlgorithm,             // 默认: RS256 (生产)

    // === HS256 配置 (对称密钥) ===
    pub secret: Option<String>,              // 环境变量: AIRLOCK_USER__JWT__SECRET

    // === RS256 配置 (非对称密钥) ===
    pub private_key_pem: Option<String>,     // 私钥 (PEM 格式，仅 orthic-user 持有)
    pub public_key_pem: Option<String>,      // 公钥 (PEM 格式，分发给需要验签的服务)
    pub jwks_url: Option<String>,            // 备用: JWKS 端点 (定期获取公钥)

    // === Token 配置 ===
    pub issuer: String,                      // 签发者, e.g., "https://user.orthic.io"
    pub audience: String,                    // 受众, e.g., "orthic-dashboard"
    pub access_token_ttl_secs: u64,          // 默认: 300 (5分钟，安全优先)
    pub refresh_token_ttl_secs: u64,         // 默认: 604800 (7天)

    // === 紧急吊销配置 ===
    pub enable_blacklist: bool,              // 默认: false (高安全场景启用)
}

/// Token 黑名单 (高安全场景使用)
///
/// 仅存储被吊销的 jti，不存储完整 token
/// TTL = access_token 剩余有效期，自动过期
#[derive(Debug, Clone)]
pub struct TokenBlacklist {
    redis: redis::Client,
    key_prefix: String,  // "user:token_blacklist:"
}

impl TokenBlacklist {
    /// 吊销 token (用于紧急禁用用户)
    pub async fn revoke(&self, jti: &str, remaining_ttl_secs: u64) -> Result<()> {
        let key = format!("{}:{}", self.key_prefix, jti);
        self.redis.set_ex(&key, "1", remaining_ttl_secs).await
    }

    /// 检查 token 是否被吊销
    pub async fn is_revoked(&self, jti: &str) -> Result<bool> {
        let key = format!("{}:{}", self.key_prefix, jti);
        self.redis.exists(&key).await
    }
}

/// Token 黑名单相关 orthic-settings 配置项
///
/// | Key | Type | Default | Description | Scope |
/// |-----|------|---------|-------------|-------|
/// | `auth.token_blacklist_enabled` | bool | false | 启用 Token 黑名单检查 | tenant |
/// | `auth.emergency_revoke_check` | bool | false | 每次请求都检查黑名单（性能影响） | tenant |
/// | `auth.audit_retention_days` | int | 90 | 认证审计日志保留天数 | global, tenant |
/// | `auth.audit_suspicious_threshold` | int | 5 | 触发可疑活动告警的失败登录次数 | tenant |

/// AuthService 初始化逻辑
impl AuthService {
    pub fn new(config: &UserConfig, redis: Option<redis::Client>) -> Self {
        let blacklist = if config.jwt.enable_blacklist {
            redis.map(|r| TokenBlacklist::new(r, "user:token_blacklist:"))
        } else {
            None
        };
        Self { blacklist, /* ... */ }
    }

    /// 验证 Token（含黑名单检查）
    pub async fn verify_token(&self, token: &str) -> Result<AccessTokenClaims> {
        let claims = self.jwt_verifier.verify(token)?;

        // 仅在启用黑名单时检查
        if let Some(blacklist) = &self.blacklist {
            if blacklist.is_revoked(&claims.jti).await? {
                return Err(AuthError::TokenRevoked);
            }
        }

        Ok(claims)
    }

    /// 紧急吊销用户所有 Token
    pub async fn emergency_revoke_user(&self, user_id: &str) -> Result<usize> {
        // 1. 获取用户所有活跃 session
        let sessions = self.session_store.list_by_user(user_id).await?;

        // 2. 计算最长 TTL (access_token 剩余有效期)
        let ttl_secs = self.config.jwt.access_token_ttl_secs;

        // 3. 将所有 session 的 jti 加入黑名单
        if let Some(blacklist) = &self.blacklist {
            for session in &sessions {
                blacklist.revoke(&session.current_jti, ttl_secs).await?;
            }
        }

        // 4. 吊销所有 session
        self.session_store.revoke_all_by_user(user_id).await?;

        Ok(sessions.len())
    }
}

/// JWKS 密钥轮换配置
#[derive(Debug, Clone, Deserialize)]
pub struct JwksRotation {
    /// 签名时使用的当前 key id
    pub current_kid: String,
    /// 验证时接受的 key ids（支持过渡期）
    pub valid_kids: Vec<String>,
    /// 密钥轮换间隔 (默认 90 天)
    pub rotation_interval_days: u32,
}

/// JWKS 密钥轮换操作流程
///
/// 1. 生成新密钥对，分配新 kid (e.g., "key-2025-01")
/// 2. 将新 kid 添加到 valid_kids（此时新旧密钥都可验签）
/// 3. 等待 access_token_ttl + buffer（确保旧 token 过期）
/// 4. 将 current_kid 切换到新 kid（新签发的 token 用新密钥）
/// 5. 等待 refresh_token_ttl（确保旧 refresh token 过期）
/// 6. 从 valid_kids 移除旧 kid
impl JwksRotation {
    /// 推荐的过渡期：refresh_token_ttl + 1 day
    pub fn recommended_transition_period(&self, config: &JwtConfig) -> Duration {
        Duration::from_secs(config.refresh_token_ttl_secs + 86400)
    }

    /// 检查是否需要轮换
    pub fn needs_rotation(&self, last_rotation: DateTime<Utc>) -> bool {
        let days_since = (Utc::now() - last_rotation).num_days();
        days_since >= self.rotation_interval_days as i64
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub enum JwtAlgorithm {
    HS256,
    #[default]
    RS256,
    ES256,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PasswordConfig {
    pub min_length: usize,                   // 默认: 8
    pub require_uppercase: bool,
    pub require_lowercase: bool,
    pub require_digit: bool,
    pub require_special: bool,
    pub max_failed_attempts: i32,            // 默认: 5
    pub lockout_duration_secs: u64,          // 默认: 1800
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionConfig {
    pub idle_timeout_secs: u64,              // 默认: 3600
    pub max_sessions_per_user: usize,        // 默认: 10
}

// ========== 手机验证码配置 ==========

#[derive(Debug, Clone, Deserialize)]
pub struct PhoneAuthConfig {
    pub enabled: bool,                       // 默认: true
    pub code_length: usize,                  // 默认: 6
    pub code_ttl_secs: u64,                  // 默认: 300 (5分钟)
    pub resend_interval_secs: u64,           // 默认: 60 (1分钟)
    pub max_attempts: u32,                   // 默认: 5
    pub sms: SmsConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SmsConfig {
    pub provider: SmsProvider,               // aliyun | twilio
    pub aliyun: Option<AliyunSmsConfig>,
    pub twilio: Option<TwilioSmsConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub enum SmsProvider {
    Aliyun,
    Twilio,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AliyunSmsConfig {
    pub access_key_id: String,               // 环境变量: ALIYUN_SMS_ACCESS_KEY_ID
    pub access_key_secret: String,           // 环境变量: ALIYUN_SMS_ACCESS_KEY_SECRET
    pub sign_name: String,                   // 短信签名
    pub template_code: String,               // 短信模板
    pub region: String,                      // 默认: cn-hangzhou
}

#[derive(Debug, Clone, Deserialize)]
pub struct TwilioSmsConfig {
    pub account_sid: String,                 // 环境变量: TWILIO_ACCOUNT_SID
    pub auth_token: String,                  // 环境变量: TWILIO_AUTH_TOKEN
    pub from_number: String,                 // 发送号码
    pub messaging_service_sid: Option<String>, // 可选: Messaging Service SID
}

// ========== 社交登录配置 ==========

#[derive(Debug, Clone, Deserialize)]
pub struct SocialAuthConfig {
    pub enabled: bool,                       // 默认: true
    pub callback_base_url: String,           // e.g., "https://api.example.com"
    pub google: Option<GoogleOAuthConfig>,
    pub github: Option<GithubOAuthConfig>,
    pub wechat: Option<WechatOAuthConfig>,
    pub apple: Option<AppleSignInConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleOAuthConfig {
    pub enabled: bool,
    pub client_id: String,                   // 环境变量: GOOGLE_CLIENT_ID
    pub client_secret: String,               // 环境变量: GOOGLE_CLIENT_SECRET
    pub scopes: Vec<String>,                 // 默认: ["openid", "email", "profile"]
}

#[derive(Debug, Clone, Deserialize)]
pub struct GithubOAuthConfig {
    pub enabled: bool,
    pub client_id: String,                   // 环境变量: GITHUB_CLIENT_ID
    pub client_secret: String,               // 环境变量: GITHUB_CLIENT_SECRET
    pub scopes: Vec<String>,                 // 默认: ["read:user", "user:email"]
}

#[derive(Debug, Clone, Deserialize)]
pub struct WechatOAuthConfig {
    pub enabled: bool,
    pub app_id: String,                      // 环境变量: WECHAT_APP_ID
    pub app_secret: String,                  // 环境变量: WECHAT_APP_SECRET
    pub app_type: WechatAppType,             // open (开放平台) | mp (公众号)
    /// 是否使用 UnionID（多端统一身份）
    /// 需要绑定开放平台账号，建议默认 true
    pub use_union_id: bool,                  // 默认: true
}

#[derive(Debug, Clone, Deserialize)]
pub enum WechatAppType {
    Open,  // 微信开放平台 (网页扫码登录)
    Mp,    // 微信公众号 (服务号授权)
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppleSignInConfig {
    pub enabled: bool,
    pub client_id: String,                   // Service ID (e.g., com.example.app)
    pub team_id: String,                     // Apple Developer Team ID
    pub key_id: String,                      // Sign In with Apple Key ID
    pub private_key_path: String,            // .p8 私钥路径
    // 或直接配置私钥内容
    pub private_key: Option<String>,         // 环境变量: APPLE_PRIVATE_KEY
}
```

---

## 10. 安全机制

### 10.1 JWT Token 验证 (RS256 本地验签)

为避免每次 Dashboard API 调用都 RPC 到 orthic-user，使用非对称签名 (RS256/ES256)。

> **配置定义**: 见 [第 9 节 JwtConfig](#9-配置管理)

```rust
/// 本地 JWT 验证器 (无 RPC)
pub struct LocalJwtVerifier {
    public_key: jsonwebtoken::DecodingKey,
    validation: jsonwebtoken::Validation,
}

impl LocalJwtVerifier {
    /// 从公钥初始化验证器
    pub fn from_public_key_pem(pem: &str, issuer: &str, audience: &str) -> Result<Self> {
        let public_key = jsonwebtoken::DecodingKey::from_rsa_pem(pem.as_bytes())?;
        let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::RS256);
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);

        Ok(Self { public_key, validation })
    }

    /// 验证 Token (纯本地，零 RPC)
    pub fn verify(&self, token: &str) -> Result<TokenClaims, JwtError> {
        let token_data = jsonwebtoken::decode::<TokenClaims>(
            token,
            &self.public_key,
            &self.validation
        )?;
        Ok(token_data.claims)
    }
}
```

**关键点:**
- **orthic-user** 使用私钥签发 Token
- **orthic-admin** 等服务使用公钥本地验签，无需 RPC
- 公钥可通过 JWKS 端点动态获取，支持密钥轮换

### 10.2 多租户 RLS 策略

Row Level Security 确保数据库级别的租户隔离：

```sql
-- ============================================================
-- 多租户 RLS 策略
-- ============================================================

-- 启用 RLS
ALTER TABLE users ENABLE ROW LEVEL SECURITY;
ALTER TABLE organization_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE projects ENABLE ROW LEVEL SECURITY;
ALTER TABLE project_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE role_assignments ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE resource_permissions ENABLE ROW LEVEL SECURITY;

-- 创建租户上下文设置函数
CREATE OR REPLACE FUNCTION current_tenant_id() RETURNS VARCHAR AS $$
  SELECT current_setting('app.current_tenant_id', true);
$$ LANGUAGE sql STABLE;

CREATE OR REPLACE FUNCTION current_user_id() RETURNS VARCHAR AS $$
  SELECT current_setting('app.current_user_id', true);
$$ LANGUAGE sql STABLE;

-- 辅助函数: 检查用户是否为当前租户成员
CREATE OR REPLACE FUNCTION is_tenant_member(uid VARCHAR, tenant_id VARCHAR) RETURNS BOOLEAN AS $$
  SELECT EXISTS (
    SELECT 1 FROM organization_members
    WHERE user_id = uid AND organization_id = tenant_id
  );
$$ LANGUAGE sql STABLE;

-- 辅助函数: 检查用户在当前租户是否为管理员
CREATE OR REPLACE FUNCTION is_tenant_admin(uid VARCHAR, tenant_id VARCHAR) RETURNS BOOLEAN AS $$
  SELECT EXISTS (
    SELECT 1 FROM organization_members om
    WHERE om.user_id = uid
      AND om.organization_id = tenant_id
      AND om.role IN ('owner', 'admin')
  );
$$ LANGUAGE sql STABLE;

-- ========== Users 表策略 ==========
-- 用户可以看自己的信息，或者同组织成员（受管理员限制）
CREATE POLICY users_select ON users
    FOR SELECT USING (
        id = current_user_id()
        -- 同组织管理员可以看组织成员
        OR (
            is_tenant_admin(current_user_id(), current_tenant_id())
            AND is_tenant_member(id, current_tenant_id())
        )
        -- super_admin 可以看所有
        OR EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
            AND r.name = 'super_admin'
        )
    );

-- 只有管理员可以修改用户
CREATE POLICY users_update ON users
    FOR UPDATE USING (
        id = current_user_id()  -- 用户可以改自己
        OR (
            is_tenant_admin(current_user_id(), current_tenant_id())
            AND is_tenant_member(id, current_tenant_id())
        )
    );

-- ========== Organization Members 表策略 ==========
CREATE POLICY org_members_tenant_isolation ON organization_members
    FOR ALL USING (
        organization_id = current_tenant_id()
        OR EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
            AND r.name = 'super_admin'
        )
    );

-- ========== Projects 表策略 ==========
CREATE POLICY projects_tenant_isolation ON projects
    FOR ALL USING (organization_id = current_tenant_id());

-- ========== Role Assignments 表策略 ==========
CREATE POLICY role_assignments_tenant ON role_assignments
    FOR ALL USING (
        -- 当前租户的角色分配
        (scope_type = 'organization' AND scope_id = current_tenant_id())
        -- 或当前租户下项目的角色分配
        OR (scope_type = 'project' AND EXISTS (
            SELECT 1 FROM projects p
            WHERE p.id = scope_id AND p.organization_id = current_tenant_id()
        ))
        -- super_admin 可以访问所有
        OR EXISTS (
            SELECT 1 FROM role_assignments ra
            JOIN roles r ON r.id = ra.role_id
            WHERE ra.user_id = current_user_id()
            AND r.name = 'super_admin'
        )
    );

-- 应用程序设置租户上下文
-- Rust 示例:
-- sqlx::query("SET LOCAL app.current_tenant_id = $1")
--     .bind(&organization_id)
--     .execute(&mut tx)
--     .await?;
```

### 10.3 密码重置安全

```rust
/// 密码重置流程
pub struct PasswordResetService {
    store: Arc<UserStore>,
    email_sender: Arc<dyn EmailSender>,
    token_ttl: Duration,           // 默认: 1小时
}

impl PasswordResetService {
    /// 发起密码重置
    pub async fn initiate(&self, email: &str) -> Result<()> {
        // 1. 查找用户 (不管存在与否都返回成功，防止枚举)
        let user = match self.store.find_by_email(email).await? {
            Some(u) => u,
            None => {
                // 防止时序攻击，模拟延迟
                tokio::time::sleep(Duration::from_millis(rand::random::<u64>() % 500)).await;
                return Ok(());  // 静默成功
            }
        };

        // 2. 生成安全的重置 Token
        let token = generate_secure_token(32);  // 256 bits
        let token_hash = sha256::hash(token.as_bytes());

        // 3. 存储 Token (带过期时间)
        self.store.save_reset_token(&user.id, &token_hash, self.token_ttl).await?;

        // 4. 发送邮件 (异步，不阻塞响应)
        let reset_url = format!("https://app.example.com/reset-password?token={}", token);
        self.email_sender.send_reset_email(&user.email, &reset_url).await?;

        Ok(())
    }

    /// 确认密码重置
    pub async fn confirm(&self, token: &str, new_password: &str) -> Result<()> {
        let token_hash = sha256::hash(token.as_bytes());

        // 1. 查找并验证 Token
        let reset = self.store.find_reset_token(&token_hash).await?
            .ok_or(AuthError::InvalidResetToken)?;

        if reset.expires_at < Utc::now() {
            return Err(AuthError::ResetTokenExpired);
        }

        // 2. 验证密码强度
        self.validate_password(new_password)?;

        // 3. 更新密码 (Argon2id)
        let password_hash = argon2id_hash(new_password)?;
        self.store.update_password(&reset.user_id, &password_hash).await?;

        // 4. 删除 Token + 吊销所有会话 (强制重新登录)
        self.store.delete_reset_token(&token_hash).await?;
        self.store.revoke_all_sessions(&reset.user_id).await?;

        Ok(())
    }
}
```

### 10.4 社交登录账号合并策略

当用户通过不同方式注册后使用社交登录时的处理：

```rust
/// 账号合并策略
pub enum AccountMergePolicy {
    /// 严格模式：邮箱必须完全匹配且已验证
    Strict,
    /// 宽松模式：如果社交账号邮箱与已有账号匹配，提示绑定
    Prompt,
    /// 自动模式：自动合并同邮箱账号 (不推荐)
    Auto,
}

pub struct SocialLoginService {
    policy: AccountMergePolicy,
    store: Arc<SocialAccountStore>,
}

impl Default for AccountMergePolicy {
    fn default() -> Self {
        // SaaS 模式默认 Prompt（用户体验友好）
        // 私有化/企业模式应配置为 Strict（安全优先）
        #[cfg(feature = "enterprise")]
        { Self::Strict }
        #[cfg(not(feature = "enterprise"))]
        { Self::Prompt }
    }
}

impl SocialLoginService {
    /// 处理社交登录
    pub async fn handle_callback(
        &self,
        provider: &str,
        oauth_user: OAuthUserInfo,
    ) -> Result<LoginResult> {
        // 1. 检查是否已有绑定
        if let Some(existing) = self.store
            .find_by_provider_id(provider, &oauth_user.id).await?
        {
            // 已绑定，直接登录
            return Ok(LoginResult::Success { user_id: existing.user_id });
        }

        // 2. 检查邮箱是否匹配现有用户
        let existing_user = if let Some(email) = &oauth_user.email {
            self.store.find_user_by_email(email).await?
        } else {
            None
        };

        match (&self.policy, existing_user) {
            // 严格模式：邮箱匹配 + 已验证才允许绑定
            (AccountMergePolicy::Strict, Some(user)) if user.email_verified => {
                // 需要用户确认绑定
                Ok(LoginResult::MergeRequired {
                    existing_user_id: user.id,
                    social_info: oauth_user,
                })
            }

            // 宽松模式：提示用户
            (AccountMergePolicy::Prompt, Some(user)) => {
                Ok(LoginResult::MergePrompt {
                    existing_email: user.email,
                    social_info: oauth_user,
                    message: "该邮箱已注册，请登录后绑定此社交账号",
                })
            }

            // 无匹配或自动模式：创建新用户
            _ => {
                let new_user = self.create_user_from_social(&oauth_user).await?;
                self.store.bind_social_account(&new_user.id, provider, &oauth_user).await?;
                Ok(LoginResult::Success { user_id: new_user.id })
            }
        }
    }
}

pub enum LoginResult {
    Success { user_id: String },
    MergeRequired { existing_user_id: String, social_info: OAuthUserInfo },
    MergePrompt { existing_email: String, social_info: OAuthUserInfo, message: &'static str },
}
```

### 10.5 Rate Limiting (认证相关)

```rust
/// 认证相关速率限制配置
#[derive(Debug, Clone, Deserialize)]
pub struct AuthRateLimitConfig {
    /// 密码登录尝试 (IP + 邮箱)
    pub login_attempts: RateLimitRule,
    /// 手机验证码发送 (手机号)
    pub sms_send: RateLimitRule,
    /// 手机验证码验证 (手机号)
    pub sms_verify: RateLimitRule,
    /// 密码重置请求 (邮箱)
    pub password_reset: RateLimitRule,
    /// Token 刷新 (用户)
    pub token_refresh: RateLimitRule,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RateLimitRule {
    pub requests: u32,      // 允许次数
    pub window_secs: u64,   // 时间窗口
    pub block_secs: u64,    // 超限后封禁时间
}

impl Default for AuthRateLimitConfig {
    fn default() -> Self {
        Self {
            login_attempts: RateLimitRule {
                requests: 5,        // 5 次
                window_secs: 300,   // 5 分钟内
                block_secs: 1800,   // 封禁 30 分钟
            },
            sms_send: RateLimitRule {
                requests: 1,        // 1 次
                window_secs: 60,    // 60 秒 (同号码)
                block_secs: 0,      // 不额外封禁，等待即可
            },
            sms_verify: RateLimitRule {
                requests: 5,        // 5 次
                window_secs: 300,   // 5 分钟内
                block_secs: 1800,   // 封禁 30 分钟
            },
            password_reset: RateLimitRule {
                requests: 3,        // 3 次
                window_secs: 3600,  // 1 小时内
                block_secs: 3600,   // 封禁 1 小时
            },
            token_refresh: RateLimitRule {
                requests: 10,       // 10 次
                window_secs: 60,    // 1 分钟内
                block_secs: 60,     // 封禁 1 分钟
            },
        }
    }
}

/// Redis 实现的速率限制器
pub struct RedisRateLimiter {
    redis: redis::Client,
}

impl RedisRateLimiter {
    /// 检查并记录请求
    pub async fn check(&self, key: &str, rule: &RateLimitRule) -> Result<bool, RateLimitError> {
        let block_key = format!("rate:block:{}", key);
        let count_key = format!("rate:count:{}", key);

        // 1. 检查是否被封禁
        if self.redis.exists(&block_key).await? {
            let ttl: i64 = self.redis.ttl(&block_key).await?;
            return Err(RateLimitError::Blocked { retry_after: ttl as u64 });
        }

        // 2. 增加计数
        let count: u32 = self.redis.incr(&count_key, 1).await?;

        // 首次请求设置过期时间
        if count == 1 {
            self.redis.expire(&count_key, rule.window_secs as usize).await?;
        }

        // 3. 检查是否超限
        if count > rule.requests {
            // 设置封禁标记
            if rule.block_secs > 0 {
                self.redis.setex(&block_key, rule.block_secs as usize, "1").await?;
            }
            return Err(RateLimitError::Exceeded {
                limit: rule.requests,
                retry_after: rule.block_secs,
            });
        }

        Ok(true)
    }
}
```

---

## 11. 实现阶段

### Phase 1: 基础用户系统
1. 数据库迁移 `007_users.sql`
2. 用户 CRUD 和密码认证
3. JWT Token 服务
4. 基础 Session 管理
5. orthic-admin 集成 (JWT 验证中间件)

### Phase 2: 权限系统
1. RBAC 模型实现
2. PermissionEvaluator + 缓存
3. 权限检查 Pipeline Handler
4. 管理 API

### Phase 3: SSO 集成
1. OIDC 连接器
2. SAML 连接器
3. JIT Provisioning
4. SSO 配置 API

### Phase 4: 高级功能
1. MFA (TOTP)
2. 账户锁定策略
3. 审计日志集成
4. 密码策略强化

---

## 12. 关键文件列表

### 需要修改的现有文件
- `crates/orthic-storage/migrations/` - 添加 007_users.sql
- `crates/orthic-storage/src/id.rs` - 添加 ID 前缀
- `crates/orthic-config/src/lib.rs` - 添加 UserConfig

### 需要创建的新文件
- `crates/orthic-user/` - 整个新 crate
- `crates/orthic-user/src/auth/` - 认证模块
- `crates/orthic-user/src/rbac/` - 权限模块
- `crates/orthic-user/src/sso/` - SSO 模块

### 参考的现有模式
- `crates/orthic-storage/src/organization.rs` - Store 模式
- `crates/orthic-storage/src/models.rs` - Entity + Changeset 模式
- `crates/orthic-storage/src/cached.rs` - 缓存失效模式
- `crates/orthic-settings/src/pg_store.rs` - 分层配置模式

---

*最后更新: 2025-12-23 (架构优化：两条独立认证链路 + 安全机制完善)*
