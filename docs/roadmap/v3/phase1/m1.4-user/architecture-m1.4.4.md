# M1.4.4 社交登录架构分析

> 日期: 2025-12-24

---

## 1. 整体架构

```
+-----------------------------------------------------------------------------+
|                           Social Login Architecture                          |
+-----------------------------------------------------------------------------+
|                                                                              |
|  Layer 1: HTTP Handler                                                       |
|  +------------------+                                                        |
|  | SocialLoginHandler| <-- 框架无关的 HTTP 处理器                             |
|  | - initiate_login |     接收请求，返回响应                                  |
|  | - handle_callback|                                                        |
|  | - unlink_account |                                                        |
|  +--------+---------+                                                        |
|           |                                                                  |
|           v                                                                  |
|  Layer 2: Business Logic                                                     |
|  +-----------------------+     +------------------+                          |
|  | SocialLoginService    |     | Provider (trait) |                          |
|  | - process_callback    |     | - Google         |                          |
|  | - handle_existing_user|     | - GitHub         |                          |
|  | - confirm_merge       |     | - WeChat         |                          |
|  | - unlink_account      |     | - Apple          |                          |
|  +-----------+-----------+     +------------------+                          |
|              |                                                               |
|              v                                                               |
|  Layer 3: Storage (Traits)                                                   |
|  +----------------+  +-------------------+  +---------------------+          |
|  | UserStore      |  | SocialAccountStore|  | SocialMergeTokenStore|         |
|  +----------------+  +-------------------+  +---------------------+          |
|  +----------------+  +-------------------+                                   |
|  | OAuthStateStore|  | SessionStore      |                                   |
|  +----------------+  +-------------------+                                   |
|                                                                              |
+-----------------------------------------------------------------------------+
```

---

## 2. 核心组件说明

### 2.1 SocialLoginHandler (HTTP 层)

**文件:** `social/handlers.rs`

**职责:**
- 生成 OAuth state token (CSRF 保护)
- 构建授权 URL
- 处理 OAuth 回调
- 创建 JWT 会话

**泛型参数:**
```rust
pub struct SocialLoginHandler<U, S, M, O>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
    O: OAuthStateStore,
```

### 2.2 SocialLoginService (业务逻辑层)

**文件:** `social/service.rs`

**职责:**
- 账号匹配逻辑
- 合并策略执行
- 用户创建/关联

**泛型参数:**
```rust
pub struct SocialLoginService<U, S, M>
where
    U: UserStore,
    S: SocialAccountStore,
    M: SocialMergeTokenStore,
```

### 2.3 Provider (OAuth 提供者)

**文件:** `social/google.rs`, `github.rs`, `wechat.rs`, `apple.rs`

**Trait 定义:**
```rust
#[async_trait]
pub trait SocialLoginProvider: Send + Sync {
    fn provider(&self) -> SocialProvider;
    fn authorization_url(&self, state: &str, nonce: Option<&str>) -> String;
    async fn exchange_code(&self, code: &str) -> Result<OAuthTokens, AuthError>;
    async fn get_profile(&self, tokens: &OAuthTokens) -> Result<SocialProfile, AuthError>;
    async fn decode_id_token(&self, id_token: &str) -> Result<Option<SocialProfile>, AuthError>;
}
```

---

## 3. 完整数据流转

### 3.1 流程 1: 发起登录

```
Frontend                    Handler                   StateStore              Provider
   |                           |                           |                      |
   |  GET /social/google/login |                           |                      |
   |  {redirect_url: "/dash"}  |                           |                      |
   |-------------------------->|                           |                      |
   |                           |                           |                      |
   |                           |  1. generate state (32B)  |                      |
   |                           |  2. generate nonce (32B)  |                      |
   |                           |                           |                      |
   |                           |  3. store(state, {        |                      |
   |                           |       provider,           |                      |
   |                           |       nonce,              |                      |
   |                           |       redirect_url,       |                      |
   |                           |       ttl: 10min          |                      |
   |                           |     })                    |                      |
   |                           |-------------------------->|                      |
   |                           |                           |                      |
   |                           |  4. authorization_url(state, nonce)              |
   |                           |--------------------------------------------->    |
   |                           |                                                  |
   |                           |  https://accounts.google.com/o/oauth2/v2/auth    |
   |                           |    ?client_id=xxx                                |
   |                           |    &redirect_uri=xxx                             |
   |                           |    &scope=openid email profile                   |
   |                           |    &state=<state>                                |
   |                           |    &nonce=<nonce>                                |
   |                           |<---------------------------------------------|   |
   |                           |                           |                      |
   |  {authorization_url,      |                           |                      |
   |   state}                  |                           |                      |
   |<--------------------------|                           |                      |
   |                           |                           |                      |
   |  Frontend: redirect to    |                           |                      |
   |  authorization_url        |                           |                      |
   |-------------------------->|                           |                      |
                               Google 登录页面
```

### 3.2 流程 2: OAuth 回调

```
Google                      Handler                   Service                    DB
   |                           |                           |                      |
   |  User completes login     |                           |                      |
   |  GET /callback            |                           |                      |
   |    ?code=AUTH_CODE        |                           |                      |
   |    &state=STATE_TOKEN     |                           |                      |
   |-------------------------->|                           |                      |
   |                           |                           |                      |
   |                           |  Step 1: Verify State     |                      |
   |                           |  get_and_remove(state)    |                      |
   |                           |-------------------------->| StateStore           |
   |                           |  state_data or None       |                      |
   |                           |<--------------------------|                      |
   |                           |                           |                      |
   |                           |  if None: return Error    |                      |
   |                           |  if provider != expected: |                      |
   |                           |    return Error           |                      |
   |                           |                           |                      |
   |                           |  Step 2: Exchange Code    |                      |
   |                           |  POST /oauth/token        |                      |
   |                           |    code=AUTH_CODE         |                      |
   |                           |    client_id=xxx          |                      |
   |                           |    client_secret=xxx      |                      |
   |<--------------------------|                           |                      |
   |                           |                           |                      |
   |  {access_token,           |                           |                      |
   |   id_token,               |                           |                      |
   |   refresh_token}          |                           |                      |
   |-------------------------->|                           |                      |
   |                           |                           |                      |
   |                           |  Step 3: Get Profile      |                      |
   |                           |  decode_id_token() or     |                      |
   |                           |  GET /userinfo            |                      |
   |<--------------------------|                           |                      |
   |                           |                           |                      |
   |  SocialProfile {          |                           |                      |
   |    provider: Google,      |                           |                      |
   |    provider_user_id,      |                           |                      |
   |    email,                 |                           |                      |
   |    email_verified,        |                           |                      |
   |    display_name,          |                           |                      |
   |    avatar_url             |                           |                      |
   |  }                        |                           |                      |
   |-------------------------->|                           |                      |
   |                           |                           |                      |
   |                           |  Step 4: Process Login    |                      |
   |                           |  process_callback(profile)|                      |
   |                           |-------------------------->|                      |
   |                           |                           |  (see decision tree) |
   |                           |  AccountLinkResult        |                      |
   |                           |<--------------------------|                      |
   |                           |                           |                      |
   |                           |  Step 5: Create Session   |                      |
   |                           |  (if LoggedIn or Created) |                      |
   |                           |  generate_token_pair()    |                      |
   |                           |  session_store.create()   |                      |
   |                           |------------------------------------------->      |
   |                           |                           |                      |
   |  CallbackResponse {       |                           |                      |
   |    status: "success",     |                           |                      |
   |    access_token,          |                           |                      |
   |    refresh_token,         |                           |                      |
   |    expires_in,            |                           |                      |
   |    is_new_user,           |                           |                      |
   |    redirect_url           |                           |                      |
   |  }                        |                           |                      |
   |<--------------------------|                           |                      |
```

---

## 4. 账号匹配决策树

```
process_callback(profile: SocialProfile)
|
|-- Step 1: 查找已关联账号
|   |
|   |-- Query: social_accounts WHERE provider = ? AND provider_user_id = ?
|   |
|   +-- 找到
|   |   |-- update last_login_at
|   |   |-- update profile (display_name, avatar_url)
|   |   +-- return LoggedIn { user_id, is_new_user: false }
|   |
|   +-- 未找到 -> 继续
|
|-- Step 1b: [WeChat Only] 查找 UnionID
|   |
|   |-- Query: social_accounts WHERE wechat_union_id = ?
|   |
|   +-- 找到
|   |   |-- 关联新的 openid 到同一用户
|   |   +-- return LoggedIn { user_id, is_new_user: false }
|   |
|   +-- 未找到 -> 继续
|
|-- Step 2: 按邮箱查找用户
|   |
|   |-- if profile.email is None -> 跳到 Step 3
|   |
|   |-- Query: users WHERE email = ?
|   |
|   +-- 找到 existing_user
|   |   |
|   |   |-- 检查用户状态
|   |   |   +-- locked -> return Error(AccountLocked)
|   |   |   +-- suspended -> return Error(AccountSuspended)
|   |   |
|   |   |-- 应用合并策略 (MergePolicy)
|   |   |
|   |   +-- AutoLinkByEmail
|   |   |   |-- if provider in trusted_providers AND email_verified:
|   |   |   |   |-- link_social_account()
|   |   |   |   +-- return LoggedIn
|   |   |   +-- else:
|   |   |       +-- create_merge_token() -> return MergeRequired
|   |   |
|   |   +-- Prompt
|   |   |   +-- create_merge_token() -> return MergeRequired
|   |   |
|   |   +-- CreateNew
|   |   |   |-- create_user_from_profile()
|   |   |   |-- link_social_account()
|   |   |   +-- return Created
|   |   |
|   |   +-- Reject
|   |       +-- return EmailConflict
|   |
|   +-- 未找到 -> 继续
|
|-- Step 3: 创建新用户
|   |
|   |-- if !allow_registration:
|   |   +-- return RegistrationDisabled
|   |
|   |-- create_user_from_profile(profile)
|   |-- link_social_account(user_id, profile)
|   +-- return Created { user_id }
```

---

## 5. 数据库表结构

### 5.1 表关系图

```
+------------------+          +------------------------+
|      users       |          |    social_accounts     |
+------------------+          +------------------------+
| id (PK)          |<---------| user_id (FK)           |
| email            |          | id (PK)                |
| password_hash    |          | provider               |
| display_name     |          | provider_user_id       |
| email_verified   |          | email                  |
| phone            |          | display_name           |
| phone_verified   |          | avatar_url             |
| status           |          | raw_profile (JSONB)    |
| mfa_enabled      |          | wechat_union_id        |
| created_at       |          | last_login_at          |
| updated_at       |          | created_at             |
+------------------+          +------------------------+
                              | UNIQUE(provider,       |
                              |   provider_user_id)    |
                              +------------------------+

+------------------+          +------------------------+
|      users       |          | social_merge_tokens    |
+------------------+          +------------------------+
| id (PK)          |<---------| existing_user_id (FK)  |
+------------------+          | id (PK)                |
                              | provider               |
                              | provider_user_id       |
                              | token_hash (SHA256)    |
                              | expires_at             |
                              | used_at                |
                              | created_at             |
                              +------------------------+
                              | INDEX(token_hash)      |
                              | WHERE used_at IS NULL  |
                              +------------------------+
```

### 5.2 关键约束

| 表 | 约束 | 说明 |
|----|------|------|
| social_accounts | UNIQUE(provider, provider_user_id) | 一个社交账号只能关联一个用户 |
| social_accounts | FK(user_id) ON DELETE CASCADE | 用户删除时自动删除关联 |
| social_merge_tokens | INDEX(token_hash) WHERE used_at IS NULL | 只索引未使用的 token |

---

## 6. 特殊处理

### 6.1 WeChat UnionID

微信生态中:
- **OpenID**: 每个应用内唯一
- **UnionID**: 同一开放平台下所有应用唯一

```
用户在 App A 登录 -> openid_a, unionid_x
用户在 App B 登录 -> openid_b, unionid_x (同一个 unionid)

查找逻辑:
1. 先按 provider + openid 查找
2. 未找到则按 unionid 查找
3. 找到后关联新的 openid 到同一用户
```

### 6.2 Apple Sign In 特殊性

```
1. client_secret 是 JWT (非静态字符串)
   - 需要用 private key 签名
   - 有效期最长 6 个月

2. 用户信息只在首次授权返回
   - 后续登录 user 对象为空
   - 需要从 id_token 获取

3. "Hide My Email" 功能
   - 返回 xxx@privaterelay.appleid.com
   - 真实邮箱不可见
```

### 6.3 合并 Token 流程

```
+----------+     +----------+     +----------+     +----------+
|  User    |     | Frontend |     | Backend  |     |    DB    |
+----------+     +----------+     +----------+     +----------+
     |                |                |                |
     | 1. Google 登录  |                |                |
     |--------------->|                |                |
     |                | 2. OAuth 回调   |                |
     |                |--------------->|                |
     |                |                | 3. 发现邮箱已存在 |
     |                |                |--------------->|
     |                |                |                |
     |                | 4. MergeRequired|                |
     |                |   {merge_token, |                |
     |                |    existing_email}              |
     |                |<---------------|                |
     |                |                |                |
     | 5. 显示确认页面 |                |                |
     |   "是否关联到   |                |                |
     |    xxx@xx.com?"|                |                |
     |<---------------|                |                |
     |                |                |                |
     | 6. 用户确认    |                |                |
     |--------------->|                |                |
     |                | 7. confirm_merge|                |
     |                |   {merge_token} |                |
     |                |--------------->|                |
     |                |                | 8. 验证 token  |
     |                |                | 9. 关联账号    |
     |                |                |--------------->|
     |                |                |                |
     |                | 10. Success    |                |
     |                |   {access_token}|               |
     |                |<---------------|                |
     |                |                |                |
```

---

## 7. 发现的问题

### 7.1 P0 级别 (严重 - 功能不可用)

#### 问题 1: MergeRequired 时 profile 丢失

**位置:** `handlers.rs:385-393`, `service.rs:354-358`

**现象:**
```rust
// 回调时返回 MergeRequired，但没有保存 profile
AccountLinkResult::MergeRequired { merge_token, .. } => Ok(CallbackResponse::MergeRequired { .. })

// 确认合并时需要 profile，但已经丢失
pub async fn confirm_merge(&self, merge_token: &str, profile: &SocialProfile)
//                                                    ^^^^^^^ 从哪来?
```

**影响:** 账号合并功能完全不可用

**解决方案:**
1. 方案 A: 在 `social_merge_tokens` 表增加 `profile_json` 列
2. 方案 B: 确认时重新 OAuth 获取 profile

---

#### 问题 2: WeChat 无邮箱创建用户失败

**位置:** `service.rs:330-333`

**现象:**
```rust
let email = profile.email.clone().ok_or_else(|| {
    AuthError::SocialLoginFailed("Email is required for registration".to_string())
})?;  // WeChat 用户没有邮箱，会失败
```

**影响:** 微信登录完全不可用

**解决方案:**
1. 方案 A: 修改 users 表，email 改为可选
2. 方案 B: 微信登录后跳转补充邮箱页面
3. 方案 C: 生成占位符邮箱 `wechat_<openid>@placeholder.local`

---

### 7.2 P1 级别 (安全漏洞)

#### 问题 3: ID Token 未验证签名

**位置:** `google.rs`, `apple.rs` 的 `decode_id_token`

**现象:**
```rust
// 当前只是 decode，没有 verify 签名
let token_data = decode::<Claims>(id_token, &DecodingKey::from_secret(&[]), &validation)?;
```

**影响:** 攻击者可以伪造 ID Token，冒充任何用户登录

**解决方案:**
1. 获取提供者的 JWKS 公钥
2. 缓存公钥 (1小时刷新)
3. 用公钥验证 JWT 签名

---

#### 问题 4: Nonce 未验证

**位置:** `handlers.rs`

**现象:**
```rust
// 生成了 nonce
let nonce = generate_random_string(32);
state_data.nonce = Some(nonce.clone());

// 但回调时没有验证
let profile = self.get_profile(oauth_provider.as_ref(), &tokens).await?;
// id_token 中的 nonce 没有和 state_data.nonce 比对
```

**影响:** 可能被重放攻击

**解决方案:**
```rust
// 在 decode_id_token 中验证
if claims.nonce != Some(expected_nonce) {
    return Err(AuthError::SocialLoginFailed("Nonce mismatch"));
}
```

---

### 7.3 P2 级别 (生产环境问题)

#### 问题 5: State Token 分布式问题

**位置:** `store/mod.rs - InMemoryOAuthStateStore`

**现象:**
```rust
pub struct InMemoryOAuthStateStore {
    states: Arc<RwLock<HashMap<String, OAuthStateData>>>,
}
// 内存存储，多实例不共享
```

**影响:**
- 用户在实例 A 发起登录
- 回调到实例 B
- State 验证失败

**解决方案:**
1. 方案 A: 实现 Redis 版本的 OAuthStateStore
2. 方案 B: 使用签名 JWT 作为 state (无状态方案)

---

#### 问题 6: 解绑时未验证用户身份

**位置:** `handlers.rs:489`

**现象:**
```rust
pub async fn unlink_account(
    &self,
    user_id: &str,  // 直接信任传入的 user_id
    provider: SocialProvider,
)
```

**影响:** 如果 HTTP 层没有正确验证，可能解绑他人账号

**解决方案:**
Handler 层应该从 JWT 中提取 user_id，而不是从请求参数

---

### 7.4 P3 级别 (边界情况)

#### 问题 7: CreateNew 邮箱冲突

**位置:** `service.rs:261-271`

**现象:**
如果 users 表有 UNIQUE(email) 约束，MergePolicy::CreateNew 会失败

**解决方案:**
1. 检查约束设置
2. CreateNew 时使用带后缀的邮箱: `user+social1@example.com`

---

## 8. 修复优先级总结

| 优先级 | 问题 | 影响范围 | 工作量 |
|--------|------|----------|--------|
| P0 | MergeRequired profile 丢失 | 合并功能不可用 | 中 |
| P0 | WeChat 无邮箱创建失败 | 微信登录不可用 | 中 |
| P1 | ID Token 未验签 | 安全漏洞 | 大 |
| P1 | Nonce 未验证 | 安全漏洞 | 小 |
| P2 | 分布式 State 存储 | 生产环境必需 | 中 |
| P2 | 解绑身份验证 | 安全漏洞 | 小 |
| P3 | CreateNew 邮箱冲突 | 边界情况 | 小 |

---

## 9. 建议修复顺序

1. **立即修复 (P0)**
   - 问题 1: 增加 profile 缓存
   - 问题 2: 支持无邮箱用户或占位符

2. **安全加固 (P1)**
   - 问题 3: 实现 JWKS 验签
   - 问题 4: 增加 nonce 验证

3. **生产准备 (P2)**
   - 问题 5: 实现 Redis StateStore
   - 问题 6: 修复身份验证

4. **边界处理 (P3)**
   - 问题 7: 处理邮箱冲突

---

*文档生成时间: 2025-12-24*
