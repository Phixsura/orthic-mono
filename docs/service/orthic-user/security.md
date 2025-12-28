# orthic-user 安全设计文档

## 概述

本文档详细描述 orthic-user 服务的安全设计，包括认证机制、密码策略、会话管理、数据保护等方面。

## 认证机制

### 密码认证

#### 密码哈希

使用 **Argon2id** 算法进行密码哈希，遵循 OWASP 推荐参数：

| 参数 | 值 | 说明 |
|------|------|------|
| Algorithm | Argon2id | 混合模式，兼顾抗 GPU 和侧信道攻击 |
| Memory (m) | 19 MiB (19456 KiB) | 内存成本 |
| Iterations (t) | 2 | 时间成本 |
| Parallelism (p) | 1 | 并行度 |
| Salt | 16 bytes (random) | 使用 OsRng 生成 |
| Output | 32 bytes | 哈希输出长度 |

**参考**: [OWASP Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)

#### 密码策略

系统支持可配置的密码策略：

**默认策略**:
```yaml
password:
  min_length: 8
  max_length: 128
  require_uppercase: false
  require_lowercase: false
  require_digit: false
  require_special: false
  min_strength: fair
```

**严格策略** (推荐生产环境):
```yaml
password:
  min_length: 12
  max_length: 128
  require_uppercase: true
  require_lowercase: true
  require_digit: true
  require_special: true
  min_strength: strong
```

**密码强度等级**:
| 等级 | 分数 | 说明 |
|------|------|------|
| VeryWeak | < 2 | 非常弱，不建议使用 |
| Weak | 2 | 弱，容易被破解 |
| Fair | 3 | 一般，最低推荐 |
| Strong | 4 | 强，推荐使用 |

密码强度使用 zxcvbn 算法评估，考虑：
- 常见密码列表
- 键盘模式 (qwerty, 12345)
- 重复字符
- 字典词汇

### 多因素认证 (MFA)

#### TOTP (Time-based One-Time Password)

基于 RFC 6238 标准实现：

| 参数 | 值 | 说明 |
|------|------|------|
| Algorithm | HMAC-SHA1 | 哈希算法 |
| Digits | 6 | 验证码位数 |
| Period | 30 seconds | 时间窗口 |
| Secret | 20 bytes (160 bits) | Base32 编码 |

**验证流程**:
```
1. 用户提交 TOTP 码
2. 服务端计算当前时间窗口的期望码
3. 允许 ±1 个时间窗口的偏差 (防止时钟漂移)
4. 比较用户提交的码与期望码
```

#### 恢复码

用于 MFA 设备丢失时的紧急访问：

| 属性 | 值 |
|------|------|
| 数量 | 10 个 |
| 长度 | 8 字符 (字母数字) |
| 存储 | SHA-256 哈希 |
| 使用次数 | 每个恢复码仅可使用一次 |

**格式示例**: `XXXX-XXXX` (如 `A3B7-K9M2`)

### 社交登录

支持 OAuth 2.0 / OpenID Connect 协议：

| Provider | 协议 | 说明 |
|----------|------|------|
| Google | OIDC | Google Sign-In |
| GitHub | OAuth 2.0 | GitHub OAuth Apps |
| WeChat | OAuth 2.0 | 微信开放平台 |
| Apple | OIDC | Sign in with Apple |

**安全措施**:
- State 参数防止 CSRF
- PKCE (Proof Key for Code Exchange) 支持
- ID Token 签名验证 (RS256)
- Nonce 参数防止重放攻击

### 企业 SSO

#### OpenID Connect (OIDC)

支持标准 OIDC 流程：

```
1. 用户访问登录页面，选择 SSO
2. 重定向到 IdP 授权端点
3. 用户在 IdP 认证
4. IdP 回调携带 authorization code
5. 服务端用 code 换取 tokens
6. 验证 ID Token 并提取用户信息
7. 创建或关联本地用户账号
```

**ID Token 验证**:
- 验证签名 (使用 JWKS)
- 验证 issuer (iss)
- 验证 audience (aud)
- 验证过期时间 (exp)
- 验证 nonce (防重放)

#### SAML 2.0

支持 SP-Initiated SSO 流程：

```
1. 用户访问服务提供商 (SP)
2. SP 生成 AuthnRequest 并重定向到 IdP
3. 用户在 IdP 认证
4. IdP 返回签名的 SAML Response
5. SP 验证签名和断言
6. 提取用户属性并创建会话
```

**SAML Response 验证**:
- XML 签名验证 (RSA-SHA256)
- 证书验证 (X.509)
- Assertion 条件验证
  - NotBefore / NotOnOrAfter
  - Audience Restriction
- InResponseTo 验证 (防重放)

---

## 令牌与会话

### JWT (JSON Web Token)

#### 令牌类型

| 类型 | 用途 | 有效期 |
|------|------|------|
| Access Token | API 认证 | 5 分钟 (可配置) |
| Refresh Token | 刷新 Access Token | 7 天 (可配置) |

#### Access Token 结构

**Header**:
```json
{
  "alg": "RS256",
  "typ": "JWT"
}
```

**Payload**:
```json
{
  "sub": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
  "iss": "orthic-user",
  "aud": "orthic",
  "exp": 1703750400,
  "iat": 1703750100,
  "nbf": 1703750100,
  "jti": "jti_9a8b4cd3-de86-4e6c-98a0-8f135e6cfa22",
  "email": "user@example.com",
  "org_id": "org_Xk9mN2pQr4sT",
  "roles": ["admin", "member"],
  "sid": "ses_7a9358f54db34a2bb854bc45"
}
```

**Claims 说明**:
| Claim | 说明 |
|-------|------|
| `sub` | 用户 ID |
| `iss` | 令牌签发者 |
| `aud` | 令牌受众 |
| `exp` | 过期时间 (Unix timestamp) |
| `iat` | 签发时间 |
| `nbf` | 生效时间 |
| `jti` | 令牌唯一 ID (用于黑名单) |
| `email` | 用户邮箱 |
| `org_id` | 当前组织 ID |
| `roles` | 用户角色列表 |
| `sid` | 会话 ID |

#### 签名算法

**推荐 (RS256)**:
```yaml
jwt:
  algorithm: rs256
  private_key_path: "/etc/orthic/keys/jwt-private.pem"
  public_key_path: "/etc/orthic/keys/jwt-public.pem"
```

- 使用 RSA 2048-bit 或更高
- 私钥仅用于签名
- 公钥可分发给需要验证的服务

**备选 (HS256)**:
```yaml
jwt:
  algorithm: hs256
  secret: "${JWT_SECRET}"  # 至少 256 bits
```

- 使用对称密钥
- 适用于单服务场景
- 密钥需要安全存储

### Refresh Token

**特性**:
- 不透明令牌 (opaque token)
- 以 SHA-256 哈希形式存储在数据库
- 使用令牌家族 (token family) 机制

**令牌家族机制**:
```
初始登录: 生成 RT1, family = F1
刷新 RT1: 生成 RT2, 撤销 RT1, family = F1
刷新 RT2: 生成 RT3, 撤销 RT2, family = F1
检测重放 RT1: 撤销整个 F1 家族的所有令牌
```

这种机制可以检测令牌泄露：如果攻击者和合法用户都尝试刷新同一个令牌，会触发家族撤销。

### 会话管理

**会话存储信息**:
```sql
{
  id: "ses_7a9358f54db34a2bb854bc45",
  user_id: "usr_...",
  token_hash: "SHA256(refresh_token)",
  token_family: "fam_...",
  ip_address: "203.0.113.1",
  user_agent: "Mozilla/5.0...",
  device_info: {"os": "macOS", "browser": "Chrome"},
  created_at: "2024-01-01T00:00:00Z",
  last_active_at: "2024-01-01T01:00:00Z",
  expires_at: "2024-01-08T00:00:00Z",
  revoked_at: null
}
```

**会话生命周期**:
1. **创建**: 用户登录成功
2. **刷新**: 使用 refresh token 刷新
3. **撤销**: 用户登出或管理员操作
4. **过期**: 超过 expires_at 自动失效

**多设备登录**:
- 默认允许多设备同时登录
- 每个设备有独立的会话
- 用户可查看和撤销任意会话

---

## 访问控制

### RBAC (基于角色的访问控制)

**权限检查流程**:
```
1. 从 JWT 提取 user_id 和 org_id
2. 查询用户在该组织的角色分配
3. 查询角色关联的权限
4. 检查请求的操作是否在权限列表中
5. 返回允许或拒绝
```

**内置角色权限**:

| 角色 | 权限范围 |
|------|----------|
| `super_admin` | 全部权限 |
| `owner` | 组织所有权限 + 删除组织 |
| `admin` | 组织管理权限 (不含删除组织) |
| `member` | 读写资源权限 |
| `viewer` | 只读权限 |

**权限缓存**:
- 使用 Redis 缓存用户权限
- TTL: 5 分钟
- 角色变更时主动失效缓存

### 资源级权限

除了角色权限，还支持细粒度的资源级权限：

```sql
-- 授予用户对特定资源的权限
INSERT INTO resource_permissions (
  user_id, resource_type, resource_id, permission
) VALUES (
  'usr_...', 'endpoint', 'ep_...', 'admin'
);
```

**权限检查优先级**:
1. 资源级权限 (最高)
2. 角色权限
3. 默认拒绝

---

## 数据保护

### 敏感数据加密

**加密算法**: AES-256-GCM

**加密存储的字段**:
| 字段 | 表 | 说明 |
|------|------|------|
| `mfa_secret` | users | TOTP 密钥 |
| `access_token` | social_accounts | OAuth 访问令牌 |
| `refresh_token` | social_accounts | OAuth 刷新令牌 |
| `oidc_client_secret` | identity_providers | OIDC 客户端密钥 |

**加密密钥管理**:
```yaml
encryption:
  # 使用环境变量注入主密钥
  master_key: "${ENCRYPTION_MASTER_KEY}"
  # 或使用 KMS
  kms_key_id: "arn:aws:kms:..."
```

### 哈希存储

**不可逆哈希的字段**:
| 字段 | 算法 | 说明 |
|------|------|------|
| `password_hash` | Argon2id | 用户密码 |
| `token_hash` | SHA-256 | Refresh Token |
| `code_hash` | SHA-256 | MFA 恢复码 |
| `token_hash` | SHA-256 | 密码重置令牌 |

### 传输安全

**TLS 配置**:
```yaml
server:
  tls:
    enabled: true
    cert_path: "/etc/orthic/tls/server.crt"
    key_path: "/etc/orthic/tls/server.key"
    min_version: "1.2"
    cipher_suites:
      - TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384
      - TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256
```

**推荐**:
- 生产环境强制使用 HTTPS
- 最低 TLS 1.2
- 禁用弱密码套件

---

## 安全防护

### 登录保护

#### 速率限制

```yaml
rate_limit:
  login:
    # 每 IP 每分钟最多 10 次登录尝试
    per_ip:
      requests: 10
      window_secs: 60
    # 每账号每分钟最多 5 次登录尝试
    per_account:
      requests: 5
      window_secs: 60
```

**Redis 实现**:
```
INCR rate:login:ip:203.0.113.1
EXPIRE rate:login:ip:203.0.113.1 60
```

#### 账号锁定

```yaml
security:
  account_lockout:
    # 失败阈值
    max_failed_attempts: 5
    # 锁定时间 (秒)
    lockout_duration_secs: 1800  # 30 分钟
    # 计数窗口 (秒)
    window_secs: 900  # 15 分钟
```

**锁定流程**:
```
1. 登录失败 -> 增加失败计数
2. 失败次数 >= 阈值 -> 锁定账号
3. 锁定期间拒绝所有登录尝试
4. 锁定时间过后自动解锁
5. 登录成功 -> 清零失败计数
```

### 令牌安全

#### 令牌黑名单

用于立即撤销已签发的 JWT：

```yaml
security:
  token_blacklist:
    enabled: true
    storage: redis  # 或 memory
    ttl_secs: 3600  # 黑名单项 TTL
```

**实现**:
```
# 添加到黑名单
SET blacklist:jti:jti_xxx 1 EX 3600

# 验证时检查
EXISTS blacklist:jti:jti_xxx
```

#### Refresh Token 轮换

每次刷新时：
1. 验证旧 refresh token
2. 生成新 refresh token
3. 撤销旧 refresh token
4. 返回新的令牌对

### 输入验证

**邮箱验证**:
- 格式验证 (RFC 5322)
- 长度限制 (max 255)
- 可选域名白名单

**密码验证**:
- 长度检查 (8-128 字符)
- 强度评估
- 常见密码检测

**用户输入**:
- 所有输入参数化查询 (防 SQL 注入)
- HTML 转义 (防 XSS)
- 长度限制

### CSRF 防护

**OAuth 流程**:
- 使用 `state` 参数
- State 存储在服务端会话或加密 cookie
- 回调时验证 state 匹配

**API 请求**:
- 使用 JWT Bearer Token
- SameSite Cookie 策略

---

## 审计日志

### 记录的事件

| 事件类型 | 说明 | 严重性 |
|----------|------|--------|
| `login.password` | 密码登录成功 | INFO |
| `login.social` | 社交登录成功 | INFO |
| `login.sso` | SSO 登录成功 | INFO |
| `login.mfa` | MFA 验证成功 | INFO |
| `login.failed` | 登录失败 | WARN |
| `login.blocked` | 登录被阻止 (速率限制) | WARN |
| `logout` | 用户登出 | INFO |
| `password.change` | 密码修改 | INFO |
| `password.reset.request` | 请求密码重置 | INFO |
| `password.reset.complete` | 完成密码重置 | INFO |
| `mfa.enable` | 启用 MFA | INFO |
| `mfa.disable` | 禁用 MFA | WARN |
| `mfa.recovery_used` | 使用恢复码 | WARN |
| `session.revoke` | 撤销会话 | INFO |
| `session.revoke_all` | 撤销所有会话 | WARN |
| `account.lock` | 账号锁定 | WARN |
| `account.unlock` | 账号解锁 | INFO |
| `token.refresh` | 刷新令牌 | DEBUG |
| `token.refresh.reuse` | 检测到令牌重用 | ERROR |

### 日志格式

```json
{
  "id": "audit_xxx",
  "event_type": "login.password",
  "user_id": "usr_xxx",
  "organization_id": "org_xxx",
  "ip_address": "203.0.113.1",
  "user_agent": "Mozilla/5.0...",
  "metadata": {
    "method": "password",
    "mfa_required": true,
    "session_id": "ses_xxx"
  },
  "created_at": "2024-01-01T00:00:00Z"
}
```

### 日志保留

```yaml
audit:
  # 保留天数
  retention_days: 90
  # 归档策略
  archive:
    enabled: true
    storage: s3
    bucket: "orthic-audit-logs"
```

---

## 安全建议

### 部署清单

- [ ] 使用 HTTPS (TLS 1.2+)
- [ ] 配置 RS256 JWT 签名
- [ ] 设置强密码策略
- [ ] 启用速率限制
- [ ] 启用账号锁定
- [ ] 配置审计日志
- [ ] 定期轮换密钥
- [ ] 监控异常登录

### 密钥管理

1. **JWT 密钥**:
   - 生产环境使用 RS256
   - 私钥存储在 KMS 或 HSM
   - 定期轮换 (建议 90 天)

2. **加密密钥**:
   - 使用云 KMS (AWS KMS, GCP KMS)
   - 或使用 HashiCorp Vault
   - 支持密钥版本管理

3. **OAuth 密钥**:
   - 存储在环境变量或密钥管理器
   - 避免硬编码在配置文件

### 安全响应

**安全事件处理**:
1. 检测到令牌重放 -> 撤销令牌家族，通知用户
2. 多次登录失败 -> 锁定账号，发送告警
3. 密码重置请求 -> 发送邮件通知
4. 新设备登录 -> 发送邮件通知

**紧急响应**:
```bash
# 撤销所有用户会话
POST /admin/users/{user_id}/sessions/revoke-all

# 强制所有用户重新登录
POST /admin/sessions/revoke-all

# 轮换 JWT 密钥
POST /admin/keys/rotate
```

---

## 合规性

### 数据保护

**GDPR 合规**:
- 数据最小化原则
- 用户可导出个人数据
- 用户可请求删除账号
- 审计日志追踪数据访问

**数据分类**:
| 类别 | 字段示例 | 保护级别 |
|------|----------|----------|
| PII | email, phone, display_name | 高 |
| 认证 | password_hash, mfa_secret | 最高 |
| 会话 | session tokens | 高 |
| 审计 | audit logs | 中 |

### 密码学标准

| 用途 | 算法 | 标准 |
|------|------|------|
| 密码哈希 | Argon2id | OWASP 推荐 |
| JWT 签名 | RS256 | RFC 7518 |
| TOTP | HMAC-SHA1 | RFC 6238 |
| 对称加密 | AES-256-GCM | NIST |
| 哈希 | SHA-256 | FIPS 180-4 |

---

## 相关文档

- [架构文档](./architecture.md) - 系统架构设计
- [数据库文档](./database.md) - 数据库设计
- [API 文档](./api.md) - RESTful API 接口
- [部署文档](./deployment.md) - 部署与运维
