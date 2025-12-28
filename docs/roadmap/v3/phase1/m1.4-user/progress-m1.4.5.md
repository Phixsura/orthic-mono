# M1.4.5 企业 SSO 进度

> Phase 1.4.5: Enterprise SSO

## 当前状态: **✅ P0/P1/P2/P3 完成 (100%)**

---

## 任务列表

### P0 优先级（核心功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| OIDC Provider 实现 | ✅ | OpenID Connect 完整流程 (sso/oidc.rs) |
| IdP 存储层 | ✅ | IdentityProviderStore trait + Postgres 实现 |
| SSO 登录流程 | ✅ | SsoService + SsoHandler |

### P1 优先级（重要功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| UserIdentity 存储 | ✅ | UserIdentityStore trait + Postgres 实现 |
| JIT Provisioning | ✅ | 首次登录自动创建用户 |
| SSO Handlers | ✅ | HTTP 端点处理器 |
| 数据库迁移 | ✅ | 012_identity_provider_nonce.sql (表已在 007_users.sql) |

### P2 优先级（可选功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| SAML Provider | ✅ | SAML 2.0 支持 (sso/saml.rs) |
| 集成测试 | ✅ | 33 个测试全部通过 |

### P3 优先级（企业级功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| SAML 签名验证 | ✅ | RSA-SHA256/SHA1 签名验证 (sso/signature.rs) |
| OIDC Provider | ✅ | OpenID Connect 完整实现 (sso/oidc.rs) |
| SCIM 用户同步 | ✅ | SCIM 2.0 协议支持 (sso/scim.rs) |
| Single Logout | ✅ | SAML SLO + OIDC RP-Initiated Logout (sso/logout.rs) |

---

## 已完成

### 2024-12-24 - 核心 SSO 框架

**新增文件:**
- `crates/orthic-user/src/sso/oidc.rs` - OIDC Provider 实现 (暂时禁用，需完善 async HTTP client)
- `crates/orthic-user/src/sso/saml.rs` - SAML 2.0 Provider 完整实现
- `crates/orthic-user/src/sso/service.rs` - SSO Service 完整实现
- `crates/orthic-user/src/sso/handlers.rs` - HTTP 处理器
- `crates/orthic-storage/migrations/012_identity_provider_nonce.sql` - 加密 nonce 列
- `crates/orthic-user/tests/sso_test.rs` - SSO 集成测试 (23 个测试)

**修改文件:**
- `crates/orthic-user/src/sso/mod.rs` - 导出 Service 和 Handlers
- `crates/orthic-user/src/store/mod.rs` - 新增 IdentityProviderStore, UserIdentityStore, SsoStateStore traits
- `crates/orthic-user/src/store/postgres.rs` - 新增 PgIdentityProviderStore, PgUserIdentityStore
- `crates/orthic-user/Cargo.toml` - 新增 openidconnect, aes-gcm, hex 依赖

**主要功能:**
1. **SsoService** - 完整 SSO 登录流程
   - `initiate_login()` - 生成授权 URL，存储 PKCE/nonce state
   - `handle_callback()` - 处理回调，验证 token，JIT 用户创建
   - `build_auth_url()` - 构建 OIDC 授权 URL
   - `find_or_create_user()` - JIT Provisioning 逻辑
   - `upsert_user_identity()` - 更新/创建 SSO 身份

2. **SsoHandler** - HTTP 接口
   - `list_providers()` - 列出组织可用 IdP
   - `initiate_login()` - 发起 SSO 登录
   - `handle_callback()` - 处理回调并创建会话

3. **Postgres 存储层**
   - `PgIdentityProviderStore` - IdP CRUD + 加密 client secret
   - `PgUserIdentityStore` - 用户 SSO 身份链接

4. **SamlProvider** - SAML 2.0 完整实现
   - AuthnRequest 生成 (HTTP-Redirect binding)
   - SAML Response 解析和验证
   - Assertion 条件验证 (NotBefore/NotOnOrAfter)
   - 属性提取 (email, name, groups)
   - 支持常见 IdP 属性命名规范

5. **安全特性**
   - AES-256-GCM 加密 OIDC client secrets
   - PKCE (S256) 防止授权码劫持
   - State token 防止 CSRF
   - Email domain 白名单
   - SAML 时间戳验证 (5 分钟时钟偏差容忍)

---

## 设计概览

### 企业 SSO vs 社交登录

| 特性 | 社交登录 (M1.4.4) | 企业 SSO (M1.4.5) |
|------|-------------------|-------------------|
| 配置级别 | 平台级 | 组织级 |
| 提供商 | 固定 (Google/GitHub/WeChat/Apple) | 动态配置 (Okta/Azure AD/ADFS) |
| 协议 | OAuth 2.0 | OIDC / SAML 2.0 |
| 用户创建 | 可选 | JIT Provisioning |
| 适用场景 | C 端用户 | B 端企业用户 |

### SSO 登录流程 (OIDC)

```
1. GET /auth/sso/{org_slug}/{idp_id}/login
   ├─ 查找组织的 IdP 配置
   ├─ 生成 state token (CSRF)
   └─ 302 Redirect to IdP authorization URL

2. User authenticates at IdP (Okta/Azure AD/etc.)

3. GET /auth/sso/callback?code=xxx&state=yyy
   ├─ 验证 state token
   ├─ 用 code 交换 tokens
   ├─ 获取 ID Token claims
   ├─ JIT: 创建或更新用户
   └─ 发放 JWT tokens
```

### 架构设计

```rust
// SSO Provider trait (已定义在 sso/mod.rs)
#[async_trait]
pub trait SsoProvider: Send + Sync {
    fn protocol(&self) -> SsoProtocol;
    fn idp(&self) -> &IdentityProvider;
    async fn login_url(&self, state: &str, redirect_uri: &str) -> Result<String, AuthError>;
    async fn authenticate(&self, params: &CallbackParams) -> Result<SsoAuthResult, AuthError>;
}

// OIDC Provider 实现
pub struct OidcProvider {
    idp: IdentityProvider,
    client: CoreClient,           // openidconnect crate
    http_client: reqwest::Client,
}

// SSO Service
pub struct SsoService<I, U, UI, S>
where
    I: IdentityProviderStore,
    U: UserStore,
    UI: UserIdentityStore,
    S: SsoStateStore,
{
    idp_store: Arc<I>,
    user_store: Arc<U>,
    identity_store: Arc<UI>,
    state_store: Arc<S>,
    config: SsoServiceConfig,
    encryption_key: [u8; 32],
}
```

---

## 依赖

```toml
[dependencies]
# OIDC
openidconnect = { version = "3", optional = true }

# Encryption for client secrets
aes-gcm = "0.10"
hex = "0.4"

# SAML (DEFLATE compression)
flate2 = "1.0"

[features]
oidc = ["dep:openidconnect", "dep:reqwest"]
```

---

## 数据库表

### identity_providers (007_users.sql)

```sql
CREATE TABLE identity_providers (
    id              VARCHAR(64) PRIMARY KEY,    -- idp_xxx
    organization_id VARCHAR(32) NOT NULL,
    name            VARCHAR(255) NOT NULL,
    protocol        VARCHAR(16) NOT NULL,       -- oidc, saml
    status          VARCHAR(32) NOT NULL DEFAULT 'inactive',

    -- OIDC 配置
    oidc_issuer_url     TEXT,
    oidc_client_id      VARCHAR(255),
    oidc_client_secret  TEXT,                    -- Encrypted
    oidc_scopes         TEXT[] DEFAULT '{openid,email,profile}',

    -- 自动配置
    auto_provision_users BOOLEAN NOT NULL DEFAULT TRUE,
    default_role_id     VARCHAR(64),
    email_domains       TEXT[],

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

### 012_identity_provider_nonce.sql

```sql
ALTER TABLE identity_providers
    ADD COLUMN IF NOT EXISTS oidc_client_secret_nonce BYTEA;
```

### user_identities (007_users.sql)

```sql
CREATE TABLE user_identities (
    id              VARCHAR(64) PRIMARY KEY,    -- uid_xxx
    user_id         VARCHAR(64) NOT NULL,
    provider_id     VARCHAR(64) NOT NULL,
    subject         VARCHAR(255) NOT NULL,
    email           VARCHAR(255),
    raw_profile     JSONB,
    last_login_at   TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT uq_user_identity UNIQUE (provider_id, subject)
);
```

---

## API 端点

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/auth/sso/{org_slug}/providers` | 列出组织可用 SSO |
| GET | `/auth/sso/{org_slug}/{idp_id}/login` | 发起 SSO 登录 |
| GET | `/auth/sso/callback` | OIDC 回调 |
| POST | `/auth/sso/acs` | SAML ACS (P2) |

### 2025-12-24 - 代码审查修复

**代码修复:**
1. **SsoService.create_provider()** - 连接 SamlProvider 实现，支持 SAML 回调处理
2. **SsoService.build_auth_url()** - 修复 SAML 协议支持，使用 SamlProvider 生成授权 URL
3. **extract_xml_attr()** - 新增函数解析 SAML Conditions 元素的 NotBefore/NotOnOrAfter 属性

**新增测试 (+10):**
- `test_saml_provider_missing_sso_url` - SSO URL 缺失验证
- `test_saml_assertion_issuer_mismatch` - Issuer 不匹配检查
- `test_saml_response_parsing_valid` - 完整 SAML Response 解析
- `test_saml_response_parsing_missing_nameid` - NameID 缺失验证
- `test_saml_response_parsing_expired` - 过期断言验证
- `test_saml_response_invalid_base64` - Base64 编码错误处理
- `test_saml_response_missing` - 缺失 SAML Response 处理
- `test_saml_extract_groups` - 多组属性值提取
- `test_sso_state_expiration` - State token 过期清理
- `test_saml_service_initiate_login` - SAML 登录流程集成测试

---

### 2025-12-24 - P3 企业级功能完成

**新增文件:**
- `crates/orthic-user/src/sso/signature.rs` - SAML XML 签名验证
  - RSA-SHA256 / RSA-SHA1 签名算法
  - X.509 证书解析和公钥提取
  - Canonical XML 处理
  - 完整的 SignedInfo/Reference 验证

- `crates/orthic-user/src/sso/scim.rs` - SCIM 2.0 协议实现
  - ScimUser / ScimGroup 资源类型
  - ScimListResponse 分页响应
  - ScimError 标准错误格式
  - ScimServiceProviderConfig 服务发现

- `crates/orthic-user/src/sso/logout.rs` - 单点登出
  - SamlLogoutRequest (HTTP-Redirect binding)
  - OidcLogoutRequest (RP-Initiated Logout)
  - SAML LogoutResponse 解析
  - DEFLATE 压缩 + Base64 编码

**修改文件:**
- `crates/orthic-user/src/sso/oidc.rs` - 修复 async HTTP client API
- `crates/orthic-user/src/sso/mod.rs` - 新增模块导出
- `crates/orthic-user/Cargo.toml` - 新增 rsa, x509-parser, quick-xml 依赖

**主要功能:**
1. **SAML 签名验证** - 生产级 XML 签名验证
   - 支持 RSA-SHA256 和 RSA-SHA1
   - X.509 证书公钥提取
   - DigestValue 验证
   - SignatureValue 验证

2. **OIDC Provider** - OpenID Connect 完整实现
   - Discovery (.well-known/openid-configuration)
   - Authorization Code Flow + PKCE
   - ID Token 验证
   - Claims 提取和映射

3. **SCIM 2.0** - 企业用户目录同步协议
   - 标准资源类型 (User/Group)
   - 分页和过滤支持
   - 服务提供商配置

4. **Single Logout** - 单点登出
   - SAML 2.0 SLO (HTTP-Redirect)
   - OIDC RP-Initiated Logout
   - State 参数 CSRF 保护

**新增依赖:**
```toml
rsa = "0.9"
x509-parser = "0.16"
quick-xml = "0.37"
sha1 = { version = "0.10", features = ["oid"] }
sha2 = { version = "0.10", features = ["oid"] }
```

---

### 2025-12-24 - Client Secret 加密集成

**修改文件:**
- `crates/orthic-user/src/sso/service.rs` - 新增加密方法
  - `encrypt_and_store_client_secret()` - AES-256-GCM 加密并存储
  - 移除 `encryption_key` 和 `decrypt_client_secret` 的 dead_code 注解
  - `decrypt_client_secret()` 添加 `#[cfg(feature = "oidc")]` feature gate

- `crates/orthic-user/src/store/mod.rs` - 新增 trait 方法
  - `set_client_secret(id, encrypted, nonce)` - 存储加密后的 secret

- `crates/orthic-user/src/store/postgres.rs` - Postgres 实现
  - `set_client_secret()` - 更新 identity_providers 表

**使用流程:**
```rust
// 1. 创建 IdP
let idp = idp_store.create(CreateIdentityProvider { ... }).await?;

// 2. 加密并存储 client secret
sso_service.encrypt_and_store_client_secret(&idp.id, "my-secret").await?;

// 3. OIDC 登录时自动解密
// (在 SsoService::create_provider 中调用 decrypt_client_secret)
```

---

## 下一步工作

**M1.4.6 权限系统 (RBAC):**
- [ ] 内置角色定义
- [ ] 权限检查 API
- [ ] 角色分配

---

*最后更新: 2025-12-24*
