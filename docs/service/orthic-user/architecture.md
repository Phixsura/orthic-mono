# orthic-user 架构文档

## 概述

orthic-user 是 Orthic 平台的用户认证与授权服务，为 Dashboard 管理界面提供完整的身份管理能力。该服务**不参与** LLM 调用路径（LLM 请求使用 API Key 由 airlock-gateway 验证）。

### 核心职责

- 用户注册、登录、密码管理
- JWT 令牌签发与验证
- 多因素认证 (MFA/TOTP)
- 社交登录 (Google, GitHub, WeChat, Apple)
- 企业级单点登录 (OpenID Connect, SAML 2.0)
- 基于角色的访问控制 (RBAC)
- 组织与项目管理
- 会话管理与审计日志

---

## 系统架构

### 整体架构

Dashboard 前端直接访问三个后端服务，各服务职责清晰分离：

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         Dashboard (Web Frontend)                         │
└─────────────────────────────────────────────────────────────────────────┘
        │ HTTP                  │ HTTP                  │ HTTP
        ▼                       ▼                       ▼
┌───────────────────┐   ┌───────────────────┐   ┌───────────────────────┐
│   orthic-user     │   │  orthic-console   │   │   airlock-gateway     │
│   (HTTP:3001)     │   │   (HTTP:3002)     │   │     (HTTP:8080)       │
│                   │   │                   │   │                       │
│  用户认证与授权     │   │  API 管理与计费     │   │     LLM 请求代理        │
│                   │   │                   │   │                       │
│  /auth/*          │   │  /api-keys/*      │   │  /v1/chat/completions │
│  /users/*         │   │  /endpoints/*     │   │  /v1/embeddings       │
│  /orgs/*          │   │  /providers/*     │   │  /v1/images/*         │
│  /rbac/*          │   │  /usage/*         │   │                       │
│  /sessions/*      │   │  /billing/*       │   │                       │
│                   │   │                   │   │                       │
│  (gRPC:50051)     │◄──│  内部调用获取       │   │                       │
│                   │   │  用户信息/权限      │   │                       │
└───────────────────┘   └───────────────────┘   └───────────────────────┘
        │                       │                       │
        ▼                       ▼                       ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                            PostgreSQL                                   │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐     │
│  │   users     │  │  api_keys   │  │usage_records│  │  endpoints  │     │
│  │   orgs      │  │  providers  │  │ usage_costs │  │   quotas    │     │
│  │   roles     │  │  billing    │  │   credits   │  │             │     │
│  └─────────────┘  └─────────────┘  └─────────────┘  └─────────────┘     │
│   orthic-user      orthic-console   共享 (写/读)     airlock-gateway     │
└─────────────────────────────────────────────────────────────────────────┘
```

### 服务职责划分

| 服务 | 职责 | 对外接口 | 路由前缀 |
|------|------|----------|----------|
| **orthic-user** | 用户认证、RBAC、SSO、组织管理 | HTTP (公网) + gRPC (内网) | `/auth/*`, `/users/*`, `/orgs/*`, `/rbac/*` |
| **orthic-console** | API Key 管理、用量统计、计费账单 | HTTP (公网) | `/api-keys/*`, `/endpoints/*`, `/usage/*`, `/billing/*` |
| **airlock-gateway** | LLM 请求代理、API Key 验证、配额计费 | HTTP (公网) | `/v1/*` |

### 服务间通信

| 调用方 | 被调用方 | 协议 | 场景 |
|--------|----------|------|------|
| Dashboard | orthic-user | HTTP | 用户登录、个人信息、组织管理 |
| Dashboard | orthic-console | HTTP | API Key、用量、计费 |
| Dashboard | airlock-gateway | HTTP | LLM 请求 |
| orthic-console | orthic-user | **gRPC** | 获取用户信息、验证权限 |

### 为什么这样设计？

1. **职责分离**: 每个服务专注于自己的领域
   - orthic-user: 用户身份领域
   - orthic-console: API 管理领域
   - airlock-gateway: LLM 代理领域

2. **前端直连**: 前端直接访问各服务，无需聚合层，减少延迟

3. **内部 gRPC**: orthic-console 需要用户信息时，通过 gRPC 调用 orthic-user，避免暴露敏感接口

4. **共享数据库**: 各服务共享 PostgreSQL，但操作不同的表，避免数据同步问题

### 典型请求流程

**用户查看 API Keys 列表**:

```
1. Dashboard → orthic-console: GET /api-keys (带 JWT)
2. orthic-console 解析 JWT 得到 user_id
3. orthic-console → orthic-user (gRPC): CheckPermission(user_id, "api_keys:read")
4. orthic-console → PostgreSQL: SELECT * FROM api_keys WHERE owner_id = ?
5. orthic-console → Dashboard: 返回 API Keys 列表
```

**用户调用 LLM API**:

```
1. Client → airlock-gateway: POST /v1/chat/completions (带 API Key)
2. airlock-gateway → PostgreSQL: 验证 API Key、检查配额
3. airlock-gateway → LLM Provider: 转发请求
4. airlock-gateway → PostgreSQL: 记录用量
5. airlock-gateway → Client: 返回响应
```

### 部署拓扑

**开发环境 (单机)**:

```bash
# 启动所有服务
orthic-user     --port 3001
orthic-console  --port 3002
airlock-gateway --port 8080
```

**生产环境 (多域名)**:

```
user.orthic.io    → orthic-user (HTTP)
console.orthic.io → orthic-console (HTTP)
api.orthic.io     → airlock-gateway (HTTP)

# 内网
orthic-user:50051 → gRPC (仅 orthic-console 访问)
```

**生产环境 (单域名 + 路由)**:

```
app.orthic.io/auth/*      → orthic-user
app.orthic.io/users/*     → orthic-user
app.orthic.io/orgs/*      → orthic-user
app.orthic.io/api-keys/*  → orthic-console
app.orthic.io/usage/*     → orthic-console
app.orthic.io/billing/*   → orthic-console
api.orthic.io/v1/*        → airlock-gateway
```

---

## 模块结构

```
orthic-user/
├── src/
│   ├── bin/
│   │   ├── http.rs             # HTTP 服务入口
│   │   └── grpc.rs             # gRPC 服务入口
│   ├── lib.rs                  # 库根
│   ├── config.rs               # 配置加载
│   ├── init.rs                 # 服务初始化
│   ├── error.rs                # 错误类型
│   ├── types.rs                # 核心类型定义
│   │
│   ├── adapter/                # 传输层适配器
│   │   ├── http/               # HTTP/REST API (feature: http)
│   │   │   ├── mod.rs          # 路由构建
│   │   │   ├── auth.rs         # 认证端点
│   │   │   ├── users.rs        # 用户端点
│   │   │   ├── organizations.rs # 组织端点
│   │   │   ├── middleware.rs   # 认证中间件
│   │   │   ├── extract.rs      # Axum 提取器
│   │   │   ├── error.rs        # HTTP 错误处理
│   │   │   ├── health.rs       # 健康检查
│   │   │   └── metrics.rs      # Prometheus 指标
│   │   │
│   │   └── grpc/               # gRPC 服务 (feature: grpc)
│   │       ├── mod.rs          # gRPC 服务实现
│   │       ├── service.rs      # UserService 实现
│   │       └── gen/            # protobuf 生成代码
│   │
│   ├── auth/                   # 认证核心模块
│   │   ├── jwt.rs              # JWT 生成/验证
│   │   ├── login.rs            # 登录流程
│   │   ├── password.rs         # 密码哈希 (Argon2id)
│   │   ├── session.rs          # 会话管理
│   │   ├── mfa.rs              # 多因素认证
│   │   ├── reset.rs            # 密码重置
│   │   ├── verification.rs     # 邮箱验证
│   │   ├── phone.rs            # 手机验证
│   │   ├── blacklist.rs        # 令牌黑名单
│   │   ├── jwks.rs             # JWKS 端点
│   │   ├── audit.rs            # 认证审计
│   │   └── admin.rs            # 管理员操作
│   │
│   ├── service/                # 业务逻辑层
│   │   ├── auth_flow.rs        # 认证流程编排
│   │   ├── profile.rs          # 用户资料管理
│   │   ├── session.rs          # 会话服务
│   │   └── user_admin.rs       # 用户管理
│   │
│   ├── rbac/                   # 基于角色的访问控制
│   │   ├── service.rs          # 权限检查服务
│   │   ├── handlers.rs         # 角色/权限 API
│   │   ├── cache.rs            # RBAC 缓存
│   │   └── rls.rs              # 行级安全上下文
│   │
│   ├── social/                 # 社交登录
│   │   ├── google.rs           # Google OAuth
│   │   ├── github.rs           # GitHub OAuth
│   │   ├── wechat.rs           # 微信 OAuth
│   │   ├── apple.rs            # Apple Sign In
│   │   ├── service.rs          # 社交登录服务
│   │   ├── handlers.rs         # OAuth 回调
│   │   └── jwks_verifier.rs    # JWKS 验证器
│   │
│   ├── sso/                    # 企业级单点登录
│   │   ├── oidc.rs             # OpenID Connect
│   │   ├── saml.rs             # SAML 2.0
│   │   ├── service.rs          # SSO 编排
│   │   ├── handlers.rs         # SSO 端点
│   │   ├── signature.rs        # SAML 签名验证
│   │   ├── scim.rs             # SCIM 2.0 用户同步
│   │   └── logout.rs           # 单点登出
│   │
│   ├── org/                    # 组织管理
│   │   ├── service.rs          # 组织 CRUD
│   │   ├── handlers.rs         # HTTP 处理器
│   │   └── mod.rs              # 类型定义
│   │
│   ├── store/                  # 数据访问层
│   │   ├── mod.rs              # Trait 定义
│   │   ├── postgres.rs         # PostgreSQL 实现
│   │   └── redis.rs            # Redis 实现 (可选)
│   │
│   ├── notify/                 # 通知服务
│   │   ├── mod.rs              # Trait 定义
│   │   ├── email.rs            # SMTP 邮件
│   │   └── sms.rs              # 短信 (Twilio/阿里云)
│   │
│   └── dto/                    # 数据传输对象
│       ├── auth.rs
│       ├── user.rs
│       ├── profile.rs
│       ├── session.rs
│       └── mod.rs
│
├── Cargo.toml
└── config/
    ├── user.development.yaml
    └── user.release.yaml
```

---

## 分层架构

```
┌─────────────────────────────────────────────────────────────────┐
│                        Adapter Layer                             │
│              (HTTP Handlers / gRPC Services)                     │
│  - 请求解析与响应序列化                                           │
│  - 输入验证                                                       │
│  - 认证中间件                                                     │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                        Service Layer                             │
│           (LoginService, ProfileService, SessionService)         │
│  - 业务逻辑编排                                                   │
│  - 事务管理                                                       │
│  - 跨模块协调                                                     │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                         Core Modules                             │
│     (auth/, rbac/, social/, sso/, org/)                          │
│  - 领域特定逻辑                                                   │
│  - 算法实现 (JWT, Argon2, TOTP)                                  │
│  - 协议处理 (OAuth2, OIDC, SAML)                                 │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                         Store Layer                              │
│           (Traits: UserStore, SessionStore, etc.)                │
│  - 抽象数据访问                                                   │
│  - PostgreSQL 实现                                               │
│  - Redis 缓存实现 (可选)                                         │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                      Infrastructure                              │
│              (PostgreSQL, Redis, SMTP)                           │
└─────────────────────────────────────────────────────────────────┘
```

---

## 核心组件详解

### 1. 认证模块 (auth/)

#### JWT 处理 (`jwt.rs`)

```rust
pub struct JwtService {
    algorithm: Algorithm,      // HS256 或 RS256
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    issuer: String,
    audience: String,
    access_ttl: Duration,
    refresh_ttl: Duration,
}

impl JwtService {
    /// 生成访问令牌
    pub fn generate_access_token(&self, claims: &TokenClaims) -> Result<String>;

    /// 生成刷新令牌
    pub fn generate_refresh_token(&self, claims: &TokenClaims) -> Result<String>;

    /// 验证并解析令牌
    pub fn validate_token(&self, token: &str) -> Result<TokenClaims>;
}
```

**算法选择**:
- `HS256`: 适用于单实例部署，使用对称密钥
- `RS256`: 推荐用于多实例/微服务部署，使用非对称密钥对

#### 密码处理 (`password.rs`)

```rust
/// 使用 Argon2id 哈希密码
pub fn hash_password(password: &str) -> Result<String>;

/// 验证密码
pub fn verify_password(password: &str, hash: &str) -> Result<bool>;
```

**Argon2id 参数**:
- Memory: 64 MB
- Iterations: 3
- Parallelism: 4

#### 会话管理 (`session.rs`)

```rust
pub struct SessionService<S: SessionStore> {
    store: Arc<S>,
    max_sessions_per_user: usize,
    session_ttl: Duration,
}

impl<S: SessionStore> SessionService<S> {
    /// 创建新会话
    pub async fn create_session(&self, user_id: &str, metadata: SessionMetadata) -> Result<Session>;

    /// 刷新会话 (令牌轮换)
    pub async fn refresh_session(&self, refresh_token: &str) -> Result<(Session, TokenPair)>;

    /// 撤销会话
    pub async fn revoke_session(&self, session_id: &str) -> Result<()>;

    /// 检测令牌重用
    async fn detect_token_reuse(&self, session: &Session, token_family: &str) -> Result<bool>;
}
```

**会话安全机制**:
- 令牌家族追踪 (Token Family): 检测刷新令牌被盗用
- 最大会话数限制: 超出时自动撤销最旧会话
- IP/User-Agent 记录: 用于审计和异常检测

### 2. RBAC 模块 (rbac/)

```
┌─────────────────────────────────────────────────────────────────┐
│                         Permission Model                         │
└─────────────────────────────────────────────────────────────────┘

  User ────┬──── RoleAssignment ────┬──── Role ────── Permission
           │         │              │
           │    scope_type:         │    Built-in:
           │    - organization      │    - super_admin
           │    - project           │    - owner
           │    - resource          │    - admin
           │                        │    - member
           └────────────────────────┴    - viewer
```

**权限检查流程**:

```rust
pub struct PermissionChecker<S: RbacStore> {
    store: Arc<S>,
    cache: Option<Arc<RbacCache>>,
}

impl<S: RbacStore> PermissionChecker<S> {
    /// 检查用户是否有指定权限
    pub async fn check_permission(
        &self,
        user_id: &str,
        permission: &str,
        scope: PermissionScope,
    ) -> Result<bool> {
        // 1. 从缓存获取用户角色
        let roles = self.get_user_roles(user_id, &scope).await?;

        // 2. 获取角色权限
        for role in roles {
            let permissions = self.get_role_permissions(&role.id).await?;
            if permissions.contains(permission) {
                return Ok(true);
            }
        }

        // 3. 检查资源级权限
        self.check_resource_permission(user_id, permission, &scope).await
    }
}
```

**内置角色层级**:

```
super_admin (系统级)
    └── owner (组织级)
        └── admin (组织级)
            └── member (组织级)
                └── viewer (组织级)
```

### 3. 社交登录模块 (social/)

```
                     OAuth2 Flow

┌──────────┐     1. Redirect      ┌──────────────┐
│  Client  │ ──────────────────▶  │   Provider   │
│          │                      │ (Google/GH)  │
└──────────┘                      └──────────────┘
     │                                   │
     │  4. Token                         │ 2. Auth
     │                                   │
     ▼                                   ▼
┌──────────────────────────────────────────────┐
│              orthic-user                      │
│  3. Callback with code                        │
│     - Exchange code for tokens               │
│     - Fetch user profile                     │
│     - Match/create user                      │
│     - Issue JWT                              │
└──────────────────────────────────────────────┘
```

**账户关联策略**:

```rust
pub enum SocialLoginResult {
    /// 新用户，直接创建账号
    NewUser { user: User, tokens: TokenPair },

    /// 已关联，直接登录
    ExistingLink { user: User, tokens: TokenPair },

    /// 邮箱匹配但未关联，需要确认合并
    MergeRequired {
        existing_user: User,
        merge_token: String,
        expires_at: DateTime<Utc>,
    },
}
```

### 4. 企业 SSO 模块 (sso/)

#### OIDC 集成

```rust
pub struct OidcProvider {
    issuer_url: String,
    client_id: String,
    client_secret: SecretString,
    scopes: Vec<String>,
    // 自动发现
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: String,
    jwks_uri: String,
}
```

**OIDC 流程**:
1. 自动发现 IdP 元数据 (`/.well-known/openid-configuration`)
2. 生成 PKCE challenge
3. 重定向到 IdP 授权端点
4. 接收回调，交换令牌
5. 验证 ID Token 签名 (JWKS)
6. 提取用户信息，JIT 创建/更新用户

#### SAML 集成

```rust
pub struct SamlProvider {
    entity_id: String,
    sso_url: String,
    certificate: X509Certificate,
    nameid_format: NameIdFormat,
    sign_requests: bool,
}
```

**SAML 流程**:
1. 生成 AuthnRequest (可选签名)
2. 重定向/POST 到 IdP SSO URL
3. 接收 SAML Response (ACS 端点)
4. 验证 XML 签名
5. 解析 Assertion，提取属性
6. 创建/更新用户，发行 JWT

---

## 数据模型

### 用户实体

```sql
CREATE TABLE users (
    id VARCHAR(64) PRIMARY KEY,
    email VARCHAR(255) UNIQUE NOT NULL,
    email_verified BOOLEAN DEFAULT FALSE,
    display_name VARCHAR(255),
    avatar_url TEXT,
    locale VARCHAR(16) DEFAULT 'en-US',
    phone VARCHAR(32),
    phone_verified BOOLEAN DEFAULT FALSE,
    mfa_enabled BOOLEAN DEFAULT FALSE,
    mfa_secret TEXT,                    -- 加密存储
    status VARCHAR(32) DEFAULT 'pending', -- pending|active|suspended|locked
    failed_login_count INT DEFAULT 0,
    locked_until TIMESTAMPTZ,
    last_login_at TIMESTAMPTZ,
    last_login_ip VARCHAR(45),
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    deleted_at TIMESTAMPTZ              -- 软删除
);
```

### 会话实体

```sql
CREATE TABLE user_sessions (
    id VARCHAR(64) PRIMARY KEY,
    user_id VARCHAR(64) REFERENCES users(id),
    token_hash VARCHAR(128) NOT NULL,    -- SHA-256(refresh_token)
    token_family VARCHAR(64) NOT NULL,   -- 令牌轮换追踪
    auth_method VARCHAR(32) NOT NULL,    -- password|sso|phone|social
    organization_id VARCHAR(32),         -- 当前组织上下文
    ip_address VARCHAR(45),
    user_agent TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    last_active_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ DEFAULT NOW()
);
```

### 组织与成员

```sql
CREATE TABLE organizations (
    id VARCHAR(32) PRIMARY KEY,
    name VARCHAR(255) UNIQUE NOT NULL,
    type VARCHAR(32) DEFAULT 'enterprise',
    status VARCHAR(32) DEFAULT 'active',
    owner_id VARCHAR(64) REFERENCES users(id),
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

CREATE TABLE organization_members (
    id VARCHAR(64) PRIMARY KEY,
    organization_id VARCHAR(32) REFERENCES organizations(id),
    user_id VARCHAR(64) REFERENCES users(id),
    role VARCHAR(32) NOT NULL,           -- owner|admin|member|viewer
    created_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(organization_id, user_id)
);
```

### RBAC 表结构

```sql
-- 角色定义
CREATE TABLE roles (
    id VARCHAR(64) PRIMARY KEY,
    organization_id VARCHAR(32),         -- NULL = 系统角色
    name VARCHAR(64) NOT NULL,
    display_name VARCHAR(255),
    description TEXT,
    role_type VARCHAR(32) DEFAULT 'custom', -- builtin|custom
    is_enabled BOOLEAN DEFAULT TRUE,
    UNIQUE(organization_id, name)
);

-- 权限定义
CREATE TABLE permissions (
    id VARCHAR(64) PRIMARY KEY,
    resource_type VARCHAR(64) NOT NULL,  -- endpoint|api_key|user|...
    action VARCHAR(32) NOT NULL,         -- create|read|update|delete|use
    name VARCHAR(128) UNIQUE NOT NULL,   -- e.g., "endpoint.create"
    display_name VARCHAR(255),
    category VARCHAR(32)                 -- gateway|admin|billing
);

-- 角色-权限映射
CREATE TABLE role_permissions (
    role_id VARCHAR(64) REFERENCES roles(id),
    permission_id VARCHAR(64) REFERENCES permissions(id),
    PRIMARY KEY (role_id, permission_id)
);

-- 用户角色分配
CREATE TABLE role_assignments (
    id VARCHAR(64) PRIMARY KEY,
    user_id VARCHAR(64) REFERENCES users(id),
    role_id VARCHAR(64) REFERENCES roles(id),
    scope_type VARCHAR(32) NOT NULL,     -- organization|project|resource
    scope_id VARCHAR(64) NOT NULL,
    assigned_by VARCHAR(64) REFERENCES users(id),
    valid_from TIMESTAMPTZ DEFAULT NOW(),
    valid_until TIMESTAMPTZ,             -- NULL = 永久
    is_active BOOLEAN DEFAULT TRUE,
    UNIQUE(user_id, role_id, scope_type, scope_id)
);
```

---

## 安全机制

### 1. 密码安全

```
用户输入密码
      │
      ▼
┌─────────────────────────────────────────┐
│         密码复杂度验证                    │
│  - 最少 8 字符                           │
│  - 包含大小写字母                         │
│  - 包含数字                              │
│  - (可选) 包含特殊字符                    │
└─────────────────────────────────────────┘
      │
      ▼
┌─────────────────────────────────────────┐
│          Argon2id 哈希                   │
│  - Memory: 64 MB                        │
│  - Time: 3 iterations                   │
│  - Parallelism: 4 threads              │
│  - Salt: 16 bytes random               │
└─────────────────────────────────────────┘
      │
      ▼
   存储到 user_passwords 表
```

### 2. 令牌安全

```
┌─────────────────────────────────────────┐
│            Access Token                  │
│  - 短期有效 (1 小时)                     │
│  - RS256 签名                           │
│  - 包含用户 ID、组织、角色               │
│  - JTI 用于黑名单                        │
└─────────────────────────────────────────┘

┌─────────────────────────────────────────┐
│            Refresh Token                 │
│  - 长期有效 (7 天)                       │
│  - SHA-256 哈希后存储                    │
│  - Token Family 追踪                     │
│  - 检测重用 → 撤销所有会话               │
└─────────────────────────────────────────┘
```

### 3. 登录保护

```
登录尝试
    │
    ▼
┌─────────────────────────────────────────┐
│          速率限制检查                     │
│  - 10 次/分钟/IP                         │
│  - 超限返回 429                          │
└─────────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────────┐
│          账号锁定检查                     │
│  - 5 次连续失败 → 锁定 15 分钟           │
│  - 解锁后重置计数                        │
└─────────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────────┐
│          凭证验证                        │
│  - 时序安全比较                          │
│  - 失败时增加计数                        │
│  - 记录审计日志                          │
└─────────────────────────────────────────┘
```

### 4. MFA 安全

```
┌─────────────────────────────────────────┐
│              TOTP 参数                   │
│  - 算法: SHA-1                          │
│  - 时间步长: 30 秒                       │
│  - 验证窗口: ±1 步长                     │
│  - 密钥长度: 20 字节                     │
└─────────────────────────────────────────┘

┌─────────────────────────────────────────┐
│            恢复码                        │
│  - 10 个一次性恢复码                     │
│  - 格式: XXXX-XXXX (8 字符)             │
│  - Argon2 哈希存储                      │
│  - 使用后标记                           │
└─────────────────────────────────────────┘
```

### 5. SAML 安全

```
SAML Response 验证流程：

1. 解析 XML
2. 验证签名
   - 检查签名算法 (RSA-SHA256)
   - 验证 X.509 证书
   - 验证签名值
3. 验证断言
   - NotBefore / NotOnOrAfter
   - Audience 匹配
   - InResponseTo 匹配
4. 提取声明
   - NameID (Subject)
   - Attributes (email, name, groups)
```

---

## 可观测性

### 日志结构

```rust
// 使用 orthic-telemetry 宏
orthic_info!(
    event = "user_login",
    user_id = %user.id,
    method = "password",
    ip = %client_ip,
    "User logged in successfully"
);
```

**日志字段**:
- `timestamp`: ISO 8601 格式
- `level`: DEBUG/INFO/WARN/ERROR
- `target`: 模块路径
- `span`: 请求追踪 ID
- `event`: 事件类型
- `user_id`: 用户 ID (如有)
- `org_id`: 组织 ID (如有)

### Prometheus 指标

```
# 认证指标
orthic_user_login_total{method="password|sso|social", result="success|failure"}
orthic_user_logout_total
orthic_user_mfa_verify_total{result="success|failure"}
orthic_user_token_refresh_total{result="success|failure|reuse_detected"}

# 会话指标
orthic_user_active_sessions_gauge
orthic_user_session_duration_seconds_histogram

# 请求指标
orthic_user_http_requests_total{method, path, status}
orthic_user_http_request_duration_seconds_histogram{method, path}

# 数据库指标
orthic_user_db_connections_gauge{state="active|idle"}
orthic_user_db_query_duration_seconds_histogram{query}
```

### 审计日志

所有认证相关操作记录到 `auth_audit_logs` 表：

| event_type | 说明 |
|------------|------|
| login_success | 登录成功 |
| login_failed | 登录失败 |
| logout | 登出 |
| mfa_enabled | 启用 MFA |
| mfa_disabled | 禁用 MFA |
| password_changed | 密码修改 |
| password_reset_requested | 请求密码重置 |
| password_reset_completed | 完成密码重置 |
| session_revoked | 会话撤销 |
| account_locked | 账号锁定 |
| account_suspended | 账号暂停 |

---

## Feature Flags

Cargo.toml 中定义的功能开关：

```toml
[features]
default = []

# 传输层
http = ["dep:axum", "dep:tower", "dep:tower-http"]
grpc = ["dep:tonic", "dep:prost"]

# 缓存
redis = ["dep:redis", "dep:tokio-stream"]

# 社交登录
oauth = ["dep:oauth2", "dep:reqwest"]
oidc = ["dep:openidconnect", "dep:reqwest"]

# 通知
email = ["dep:lettre"]
sms = ["dep:reqwest"]

# 完整功能
full = ["redis", "oauth", "oidc", "email", "sms", "http", "grpc"]
```

**功能说明**:

| Feature | 用途 | 依赖 |
|---------|------|------|
| `http` | HTTP/REST API | axum, tower |
| `grpc` | gRPC 服务 | tonic, prost |
| `redis` | 会话缓存、令牌黑名单、RBAC 缓存 | redis |
| `oauth` | 社交登录 | oauth2, reqwest |
| `oidc` | OpenID Connect SSO | openidconnect |
| `email` | 邮件通知 | lettre |
| `sms` | 短信通知 | reqwest |

---

## 扩展点

### 1. 自定义存储实现

```rust
/// 用户存储 Trait
#[async_trait]
pub trait UserStore: Send + Sync {
    async fn get_user_by_id(&self, id: &str) -> Result<Option<User>>;
    async fn get_user_by_email(&self, email: &str) -> Result<Option<User>>;
    async fn create_user(&self, user: &CreateUser) -> Result<User>;
    async fn update_user(&self, id: &str, update: &UpdateUser) -> Result<User>;
    // ...
}

// 默认 PostgreSQL 实现
pub struct PostgresUserStore { pool: PgPool }

// 可以添加其他实现，如 MySQL、MongoDB
pub struct MySqlUserStore { pool: MySqlPool }
```

### 2. 自定义通知提供商

```rust
/// 邮件发送 Trait
#[async_trait]
pub trait EmailSender: Send + Sync {
    async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<()>;
}

// SMTP 实现
pub struct SmtpEmailSender { transport: SmtpTransport }

// 可以添加其他实现，如 SendGrid、AWS SES
pub struct SendGridEmailSender { api_key: String }
```

### 3. 自定义 SSO 提供商

```rust
/// SSO 提供商 Trait
#[async_trait]
pub trait SsoProvider: Send + Sync {
    fn protocol(&self) -> SsoProtocol;
    async fn initiate_login(&self, state: &str) -> Result<String>;
    async fn handle_callback(&self, code: &str, state: &str) -> Result<SsoUser>;
}
```

---

## 与其他服务的交互

```
┌─────────────────────────────────────────────────────────────────┐
│                        Dashboard (前端)                          │
│  - 调用 orthic-user API 进行认证                                 │
│  - 使用 Access Token 访问 airlock-gateway                        │
└─────────────────────────────────────────────────────────────────┘
                    │                       │
                    ▼                       ▼
        ┌───────────────────┐   ┌───────────────────┐
        │    orthic-user    │   │  airlock-gateway  │
        │   (认证服务)       │   │   (API 网关)       │
        │                   │   │                   │
        │ - 用户登录/注册    │   │ - 验证 JWT        │
        │ - JWT 签发        │◀──│ - (可共享 JWKS)   │
        │ - RBAC 检查       │   │ - API Key 验证    │
        │ - 组织管理        │   │ - 请求转发        │
        └───────────────────┘   └───────────────────┘
                    │
                    ▼
        ┌───────────────────────────────────────────┐
        │              PostgreSQL                    │
        │  - orthic-user: 用户、会话、RBAC          │
        │  - airlock-gateway: API Key、端点、配额   │
        │  (共享数据库或独立数据库)                   │
        └───────────────────────────────────────────┘
```

**JWT 验证选项**:

1. **共享密钥**: orthic-user 和 airlock-gateway 使用相同的 JWT 密钥
2. **JWKS 端点**: orthic-user 暴露 `/.well-known/jwks.json`，airlock-gateway 获取公钥验证
3. **内部调用**: airlock-gateway 调用 orthic-user API 验证令牌

---

## 性能考量

### 数据库连接池

```yaml
database:
  max_connections: 10    # 生产环境建议 20-50
  min_connections: 2
  acquire_timeout: 30s
  idle_timeout: 600s
```

### Redis 缓存策略

- **会话查找**: 缓存活跃会话，TTL = session.expires_at
- **RBAC 权限**: 缓存用户角色权限，TTL = 5 分钟
- **令牌黑名单**: 存储被撤销的 JTI，TTL = token.exp

### 无状态设计

- 每个实例独立，不共享内存状态
- 所有状态存储在 PostgreSQL/Redis
- 支持水平扩展
