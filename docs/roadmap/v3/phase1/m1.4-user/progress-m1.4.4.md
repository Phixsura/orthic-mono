# M1.4.4 社交登录进度

> Phase 1.4.4: Social Login

## 当前状态: **✅ 全部完成 (100%) - 包含安全增强**

---

## 任务列表

### P0 优先级（核心功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| OAuth 2.0 通用框架 | ✅ | SocialLoginProvider trait + 类型系统 |
| MergeRequired 资料保存 | ✅ | 合并 Token 包含 profile_json |
| WeChat 无邮箱处理 | ✅ | 生成占位符邮箱 |

### P1 优先级（重要功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| Google OAuth | ✅ | OIDC 支持 + ID Token 解码 |
| GitHub OAuth | ✅ | 标准 OAuth 2.0 + Emails API |
| 账号合并策略 | ✅ | SocialLoginService + 4 种策略 |
| **ID Token 签名验证** | ✅ | **JWKS 公钥验证 (Google/Apple)** |
| **Redis OAuth State** | ✅ | **分布式部署支持** |

### P2 优先级（可选功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| 微信扫码登录 | ✅ | appid/openid/unionid 支持 |
| Apple Sign In | ✅ | JWT client_secret + form_post |

### P3 优先级（边缘情况）

| 任务 | 状态 | 说明 |
|------|------|------|
| CreateNew 邮箱冲突 | ✅ | Plus addressing 生成唯一邮箱 |

---

## 设计概览

### OAuth 2.0 通用框架

```rust
#[async_trait]
pub trait SocialLoginProvider: Send + Sync {
    /// 返回提供者类型
    fn provider(&self) -> SocialProvider;

    /// 构建授权 URL
    fn authorization_url(&self, state: &str, nonce: Option<&str>) -> String;

    /// 用授权码交换 Token
    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError>;

    /// 获取用户资料
    async fn get_profile(&self, tokens: &OAuthTokens) -> Result<SocialProfile, AuthError>;

    /// 解码 ID Token (OIDC)
    async fn decode_id_token(&self, id_token: &str) -> Result<Option<SocialProfile>, AuthError>;
}
```

### 账号合并策略

```rust
pub enum MergePolicy {
    /// 自动通过邮箱匹配合并 (信任邮箱验证)
    AutoLinkByEmail,
    /// 提示用户确认合并
    Prompt,
    /// 创建新账户 (允许重复邮箱)
    CreateNew,
    /// 拒绝 (阻止登录，要求使用已有账户)
    Reject,
}
```

### 社交登录流程

```
GET /auth/social/{provider}/login
  ↓
1. 生成 state token (CSRF 保护)
2. 重定向到提供者授权页
  ↓
GET /auth/social/{provider}/callback?code=xxx&state=yyy
  ↓
1. 验证 state token
2. 用 code 交换 access_token
3. 获取用户资料 (SocialProfile)
4. 查找已关联账户
   ├─ 已关联 → 直接登录
   └─ 未关联 → 按邮箱匹配
      ├─ 邮箱匹配 → 应用合并策略
      └─ 无匹配 → 创建新账户
```

---

## 已完成

### 1. SocialLoginProvider Trait (OAuth 框架) ✅

**文件:** `crates/orthic-user/src/social/mod.rs` (~200 行)

**核心类型:**
- ✅ `SocialLoginProvider` trait - 提供者抽象
- ✅ `SocialProfile` - 统一的用户资料格式
- ✅ `OAuthTokens` - Token 响应封装
- ✅ `OAuthConfig` - 提供者配置
- ✅ `OAuthState` - CSRF 保护状态
- ✅ `MergePolicy` - 账号合并策略枚举
- ✅ `LinkResult` - 账号关联结果

**功能特性:**
- 异步 trait (async_trait)
- 可选 ID Token 解码 (OIDC)
- 统一的错误处理 (AuthError::SocialLoginFailed)

### 2. GoogleProvider (OIDC) ✅

**文件:** `crates/orthic-user/src/social/google.rs` (~290 行)

**端点:**
- 授权: `https://accounts.google.com/o/oauth2/v2/auth`
- Token: `https://oauth2.googleapis.com/token`
- UserInfo: `https://www.googleapis.com/oauth2/v3/userinfo`

**功能特性:**
- ✅ 标准 OAuth 2.0 授权码流程
- ✅ OIDC ID Token 解码
- ✅ 刷新 Token 获取 (`access_type=offline`)
- ✅ Nonce 支持 (防重放攻击)
- ✅ UserInfo 端点调用

**Scopes:**
- `openid` - OIDC 必需
- `email` - 邮箱地址
- `profile` - 姓名和头像

### 3. GitHubProvider (OAuth 2.0) ✅

**文件:** `crates/orthic-user/src/social/github.rs` (~300 行)

**端点:**
- 授权: `https://github.com/login/oauth/authorize`
- Token: `https://github.com/login/oauth/access_token`
- User API: `https://api.github.com/user`
- Emails API: `https://api.github.com/user/emails`

**功能特性:**
- ✅ 标准 OAuth 2.0 流程
- ✅ User-Agent 头 (GitHub API 要求)
- ✅ 主邮箱获取 (需 `user:email` scope)
- ✅ 私密邮箱支持 (Emails API)
- ✅ 头像和个人信息

**Scopes:**
- `read:user` - 读取用户资料
- `user:email` - 读取邮箱列表

### 4. WeChatProvider (微信扫码) ✅

**文件:** `crates/orthic-user/src/social/wechat.rs` (~265 行)

**端点:**
- 授权: `https://open.weixin.qq.com/connect/qrconnect`
- Token: `https://api.weixin.qq.com/sns/oauth2/access_token`
- UserInfo: `https://api.weixin.qq.com/sns/userinfo`

**功能特性:**
- ✅ 微信 Web 扫码登录 (需企业资质)
- ✅ appid/secret 参数 (非标准 OAuth)
- ✅ openid (应用内唯一)
- ✅ unionid (跨应用唯一，需绑定开放平台)
- ✅ 自定义 `get_profile_with_openid` 方法

**特殊处理:**
- 微信不返回邮箱
- `get_profile` 返回错误 (需要 openid)
- 提供专用 `get_profile_with_openid` 方法

### 5. AppleProvider (Sign In with Apple) ✅

**文件:** `crates/orthic-user/src/social/apple.rs` (~280 行)

**端点:**
- 授权: `https://appleid.apple.com/auth/authorize`
- Token: `https://appleid.apple.com/auth/token`
- Keys: `https://appleid.apple.com/auth/keys`

**功能特性:**
- ✅ ES256 JWT 签名的 client_secret
- ✅ form_post 响应模式
- ✅ ID Token 解码 (无 UserInfo 端点)
- ✅ "Hide My Email" 支持
- ✅ real_user_status 检测

**特殊处理:**
- client_secret 是 JWT (非静态字符串)
- 用户信息只在首次授权时返回
- 所有用户信息来自 ID Token

### 6. SocialLoginService (账号合并) ✅

**文件:** `crates/orthic-user/src/social/service.rs` (~340 行)

**功能特性:**
- ✅ 完整社交登录流程编排
- ✅ 4 种合并策略实现
- ✅ 信任邮箱提供者配置
- ✅ 合并确认 Token 生成
- ✅ 新用户自动创建

**AccountLinkResult 枚举:**
```rust
pub enum AccountLinkResult {
    LoggedIn { user_id, is_new_user },    // 登录成功
    Created { user_id },                   // 新建账户
    MergeRequired { existing_user_id, merge_token }, // 需合并
    AlreadyLinked { linked_user_id },      // 已关联其他账户
    EmailConflict { existing_email },      // 邮箱冲突
    RegistrationDisabled,                  // 注册已禁用
}
```

**配置项:**
```rust
pub struct SocialLoginConfig {
    pub merge_policy: MergePolicy,           // 默认: Prompt
    pub trust_provider_email: bool,          // 默认: true
    pub trusted_email_providers: Vec<SocialProvider>, // [Google, Apple]
    pub allow_registration: bool,            // 默认: true
    pub default_locale: String,              // 默认: "en-US"
}
```

---

## 新增错误码

| 错误码 | 常量名 | HTTP | 说明 |
|--------|--------|------|------|
| 4020034 | AUTH_SOCIAL_LOGIN_FAILED | 401 | 社交登录失败 |

---

## 测试覆盖

### 单元测试 (13 个新增)

**social/mod.rs:**
- test_oauth_state_new
- test_oauth_state_expiration
- test_merge_policy_default
- test_link_result_serialization
- test_social_profile_serialization

**social/google.rs:**
- test_google_provider_creation
- test_authorization_url
- test_authorization_url_without_nonce

**social/github.rs:**
- test_github_provider_creation
- test_authorization_url
- test_github_user_deserialization

**social/wechat.rs:**
- test_wechat_provider_creation
- test_authorization_url

**social/apple.rs:**
- test_apple_provider_creation
- test_authorization_url

**social/service.rs:**
- test_social_login_config_default
- test_account_link_result_serialization
- test_account_link_result_deserialization

**social/service.rs (新增):**
- test_token_generation
- test_token_hashing

**social/handlers.rs (新增):**
- test_social_handler_config_default
- test_initiate_login_request_serialization
- test_callback_response_success_serialization
- test_callback_response_merge_required_serialization
- test_callback_response_error_serialization
- test_generate_random_string
- test_linked_account_info_serialization

### 测试统计

| 指标 | 数值 |
|------|------|
| 新增单元测试 | 37 个 |
| 总测试数 | 227 个 |
| 通过率 | 100% |

---

## 代码统计

| 指标 | 数值 |
|------|------|
| 新增文件 | 10 个 (mod.rs, google.rs, github.rs, wechat.rs, apple.rs, service.rs, handlers.rs, jwks_verifier.rs, store/redis.rs, 011_social_accounts.sql) |
| 修改文件 | 5 个 (error.rs, orthic_error.rs, store/mod.rs, store/postgres.rs, types.rs) |
| 新增代码行 | ~3,200 行 |

---

## 依赖

```toml
# 已有 (oauth feature)
oauth2 = { version = "4", optional = true }
reqwest = { version = "0.12", features = ["json"], optional = true }

# 已有 (核心)
async-trait = "0.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
base64 = "0.22"
urlencoding = "2"
chrono = "0.4"
rand = "0.8"
jsonwebtoken = "9"
```

---

## 已完成 (Storage Layer)

### 7. SocialAccountStore (存储层) ✅

**文件:** `crates/orthic-user/src/store/mod.rs` (~50 行新增)

**核心类型:**
- ✅ `SocialAccountStore` trait - 社交账号存储抽象
- ✅ `SocialMergeTokenStore` trait - 合并 Token 存储抽象
- ✅ `CreateSocialAccount` struct - 创建账号参数
- ✅ `CreateSocialMergeToken` struct - 创建合并 Token 参数

**SocialAccountStore 方法:**
```rust
#[async_trait]
pub trait SocialAccountStore: Send + Sync {
    async fn find_by_provider_id(&self, provider: SocialProvider, provider_user_id: &str) -> Result<Option<SocialAccount>, AuthError>;
    async fn find_by_user_id(&self, user_id: &str) -> Result<Vec<SocialAccount>, AuthError>;
    async fn find_by_wechat_union_id(&self, union_id: &str) -> Result<Option<SocialAccount>, AuthError>;
    async fn link(&self, account: CreateSocialAccount) -> Result<SocialAccount, AuthError>;
    async fn unlink(&self, user_id: &str, provider: SocialProvider) -> Result<(), AuthError>;
    async fn update_last_login(&self, id: &str) -> Result<(), AuthError>;
    async fn update_profile(&self, id: &str, ...) -> Result<(), AuthError>;
}
```

### 8. 数据库迁移 ✅

**文件:** `crates/orthic-storage/migrations/011_social_accounts.sql` (~75 行)

**表结构:**
- ✅ `social_accounts` 表 - 社交账号关联
- ✅ `social_merge_tokens` 表 - 合并确认 Token
- ✅ 索引: user_id, wechat_union_id, token_hash

### 9. PgSocialAccountStore 实现 ✅

**文件:** `crates/orthic-user/src/store/postgres.rs` (~200 行新增)

**功能特性:**
- ✅ 完整 CRUD 操作
- ✅ 微信 UnionID 跨应用查找
- ✅ 最后登录时间更新
- ✅ 资料同步更新

### 10. PgSocialMergeTokenStore 实现 ✅

**文件:** `crates/orthic-user/src/store/postgres.rs` (~100 行新增)

**功能特性:**
- ✅ Token 创建和查询
- ✅ SHA256 哈希存储
- ✅ 使用状态标记
- ✅ 过期 Token 清理

### 11. SocialLoginService 集成 ✅

**文件:** `crates/orthic-user/src/social/service.rs` (全面重构 ~540 行)

**新增功能:**
- ✅ 通用存储层集成 (泛型 Store trait)
- ✅ 微信 UnionID 跨应用登录
- ✅ 合并 Token 数据库持久化
- ✅ 账号解绑 (保护最后登录方式)
- ✅ 已关联账号查询

**更新签名:**
```rust
pub struct SocialLoginService<U, S, M>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
{
    user_store: Arc<U>,
    social_account_store: Arc<S>,
    merge_token_store: Arc<M>,
    config: SocialLoginConfig,
}
```

### 12. OAuthStateStore (状态存储) ✅

**文件:** `crates/orthic-user/src/store/mod.rs` (~80 行新增)

**核心类型:**
- ✅ `OAuthStateStore` trait - OAuth 状态存储抽象
- ✅ `OAuthStateData` struct - 状态数据 (provider, nonce, redirect_url, ttl)
- ✅ `InMemoryOAuthStateStore` - 内存实现 (单实例部署)

**功能特性:**
- ✅ 状态存储和自动过期
- ✅ 单次使用 (get_and_remove)
- ✅ 过期清理

### 13. SocialLoginHandler (HTTP 处理器) ✅

**文件:** `crates/orthic-user/src/social/handlers.rs` (~500 行)

**核心类型:**
- ✅ `SocialLoginHandler<U, S, M, O>` - 通用 HTTP 处理器
- ✅ `SocialHandlerConfig` - 处理器配置
- ✅ `InitiateLoginRequest/Response` - 发起登录
- ✅ `CallbackParams/Response` - OAuth 回调
- ✅ `ConfirmMergeRequest/Response` - 账号合并确认
- ✅ `UnlinkRequest/Response` - 账号解绑
- ✅ `LinkedAccountInfo` - 已关联账号信息

**处理器方法:**
```rust
impl<U, S, M, O> SocialLoginHandler<U, S, M, O>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
    O: OAuthStateStore,
{
    pub async fn initiate_login(&self, provider, request) -> Result<InitiateLoginResponse>;
    pub async fn handle_callback(&self, provider, params, session_store, ip, ua) -> Result<CallbackResponse>;
    pub async fn get_linked_accounts(&self, user_id) -> Result<Vec<LinkedAccountInfo>>;
    pub async fn unlink_account(&self, user_id, provider) -> Result<UnlinkResponse>;
}
```

**新增测试:**
- test_social_handler_config_default
- test_initiate_login_request_serialization
- test_callback_response_success_serialization
- test_callback_response_merge_required_serialization
- test_callback_response_error_serialization
- test_generate_random_string
- test_linked_account_info_serialization

---

## 安全增强 (已完成)

### 14. JwksVerifier (ID Token 签名验证) ✅

**文件:** `crates/orthic-user/src/social/jwks_verifier.rs` (~500 行)

**功能特性:**
- ✅ JWKS 公钥获取 (Google/Apple 端点)
- ✅ RSA/EC 密钥支持
- ✅ JWT 签名验证 (RS256, ES256)
- ✅ 公钥缓存 (可配置 TTL，默认 1 小时)
- ✅ issuer/audience 验证
- ✅ nonce 验证 (防重放攻击)
- ✅ 过期时间验证

**核心类型:**
```rust
pub struct JwksVerifier {
    client: Client,
    cache: Arc<RwLock<HashMap<SocialProvider, CachedJwks>>>,
    configs: HashMap<SocialProvider, ProviderJwksConfig>,
    cache_ttl: Duration,
}

pub struct ProviderJwksConfig {
    pub jwks_url: String,      // JWKS 端点
    pub issuer: String,        // 预期 issuer
    pub client_id: String,     // 预期 audience
    pub algorithms: Vec<Algorithm>,
}

pub struct IdTokenClaims {
    pub sub: String,
    pub iss: String,
    pub aud: IdTokenAudience,
    pub exp: i64,
    pub nonce: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub name: Option<String>,
    pub picture: Option<String>,
}
```

**使用方式:**
```rust
// 创建验证器
let verifier = Arc::new(
    JwksVerifier::new()
        .with_cache_ttl(Duration::from_secs(3600))
        .register_provider(SocialProvider::Google, ProviderJwksConfig::google(client_id))
        .register_provider(SocialProvider::Apple, ProviderJwksConfig::apple(client_id))
);

// 配置 Provider 使用 JWKS 验证
let google = GoogleProvider::with_credentials(...)
    .with_jwks_verifier(verifier.clone());
```

**新增测试:**
- test_provider_jwks_config_google
- test_provider_jwks_config_apple
- test_id_token_audience_single
- test_id_token_audience_multiple
- test_jwks_verifier_creation
- test_cached_jwks_expiration

### 15. RedisOAuthStateStore (分布式状态存储) ✅

**文件:** `crates/orthic-user/src/store/redis.rs` (~250 行)

**功能特性:**
- ✅ Redis 分布式存储
- ✅ 自动 TTL 过期
- ✅ GETDEL 原子操作 (单次使用)
- ✅ 可配置 key 前缀

**核心类型:**
```rust
pub struct RedisOAuthStateStore {
    conn: redis::aio::ConnectionManager,
    key_prefix: String,
}

impl OAuthStateStore for RedisOAuthStateStore {
    async fn store(&self, state: &str, data: OAuthStateData) -> Result<(), AuthError>;
    async fn get_and_remove(&self, state: &str) -> Result<Option<OAuthStateData>, AuthError>;
    async fn cleanup_expired(&self) -> Result<u64, AuthError>; // Redis 自动处理
}
```

**新增测试:**
- test_redis_oauth_state_data_serialization
- test_redis_oauth_state_data_expiration
- test_redis_oauth_state_data_not_expired
- test_to_oauth_state_data_preserves_fields

### 16. CreateNew 邮箱冲突处理 ✅

**文件:** `crates/orthic-user/src/social/service.rs` (修改)

**功能特性:**
- ✅ Plus addressing 生成唯一邮箱
- ✅ 格式: `user+{provider}_{short_id}@domain.com`
- ✅ 避免 CreateNew 策略下的邮箱唯一性冲突

**实现:**
```rust
fn modify_email_for_create_new(&self, profile: &SocialProfile) -> SocialProfile {
    let mut modified = profile.clone();
    if let Some(ref email) = profile.email {
        if let Some((local, domain)) = email.rsplit_once('@') {
            let short_id = &profile.provider_user_id[..8.min(id.len())];
            let provider_name = profile.provider.as_str();
            modified.email = Some(format!("{}+{}_{}@{}", local, provider_name, short_id, domain));
        }
    }
    modified
}
```

---

## 代码质量检查 ✅

| 检查项 | 结果 | 说明 |
|--------|------|------|
| TODO/FIXME | ✅ 无 | 无遗留待办 |
| panic! 调用 | ✅ 安全 | 仅在测试代码中使用 |
| unwrap() 调用 | ✅ 安全 | 生产代码使用 `?` 或 `map_err` |
| expect() 调用 | ✅ 安全 | 仅用于不可失败的初始化 |
| 编译器警告 | ⚠️ 13 个 | 未使用代码（预留接口），非关键 |

---

## 下一步工作

**M1.4.5 企业 SSO:**
- [ ] OIDC Provider 抽象
- [ ] SAML Provider 抽象 (可选)
- [ ] IdP 配置存储
- [ ] SSO 登录流程

---

*最后更新: 2025-12-24*
