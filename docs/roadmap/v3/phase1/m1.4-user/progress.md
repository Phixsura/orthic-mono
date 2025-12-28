# orthic-user 开发进度

> Phase 1 / Milestone 1.4 / 用户认证与权限管理

## 当前状态: **✅ M1.4.1-M1.4.10 已完成 (P0/P1/P2)**

---

## 架构概述

### 与 Gateway 的解耦策略

**核心原则: 两条独立链路，零 RPC 开销**

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ 链路 1: LLM 调用 (核心路径，低延迟要求)                                       │
│                                                                             │
│   Client ──(API Key)──→ airlock-gateway ──→ Provider                        │
│            sk-air-xxx         │                                             │
│                               │                                             │
│                     ┌─────────┴─────────┐                                   │
│                     │ 本地验证 (无 RPC)  │                                   │
│                     │ - api_keys 表查询 │                                   │
│                     │ - Redis 配额检查  │                                   │
│                     └───────────────────┘                                   │
│                                                                             │
│   ⚠️ Gateway 完全不知道 orthic-user 的存在                                   │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│ 链路 2: Dashboard 管理 (后台操作)                                            │
│                                                                             │
│   Browser ──(JWT)──→ orthic-admin ──(gRPC)──→ orthic-user                   │
│                             │                      │                        │
│                             │                      ├── 用户登录/SSO         │
│                     ┌───────┴───────┐              ├── RBAC 权限检查        │
│                     │ Dashboard API │              ├── API Key 创建         │
│                     │ - API Key 管理 │              └── 组织管理             │
│                     │ - 查看用量     │                    │                  │
│                     └───────────────┘                    │                  │
│                                                          ▼                  │
│                                                   ┌──────────────┐          │
│                                                   │ PostgreSQL   │          │
│                                                   │ - api_keys   │ ← 共享表 │
│                                                   │ - users      │          │
│                                                   │ - orgs       │          │
│                                                   └──────────────┘          │
└─────────────────────────────────────────────────────────────────────────────┘
```

### 共享组件复用

| 组件 | 复用方式 | 说明 |
|------|----------|------|
| `orthic-storage` | DbPool + 新增模型 | 复用连接池，新增 user 相关表 |
| `orthic-settings` | 直接依赖 | 读取 auth.* 配置项 |
| `orthic-telemetry` | 直接依赖 | 日志、metrics、tracing |
| `orthic-common` | 直接依赖 | LogId、ID 生成等 |
| `orthic-config` | 新增 user 配置 | JWT、SSO、密码策略配置 |

### 数据层整合

**关键约束:**
- `api_keys.owner_id` → 外键指向 `users.id` (可选，软约束)
- `api_keys.organization_id` → 外键指向 `organizations.id`
- Gateway 读 `api_keys` 时**不 JOIN users 表**，保持零 RPC

**迁移策略:**
- 新增迁移 `006_users.sql` 包含所有 user 相关表
- 不修改现有 `001_init.sql` 中的 `api_keys` 表结构
- 通过应用层代码维护数据一致性

---

## 开发阶段

### Phase 1.4.1: 基础设施 (Core Infrastructure) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| 创建 `crates/orthic-user/` 骨架 | ✅ | P0 | Cargo.toml + lib.rs |
| 定义核心类型 | ✅ | P0 | User, Organization, Session, Role |
| 定义错误类型 | ✅ | P0 | AuthError, UserError |
| 创建迁移脚本 `007_users.sql` | ✅ | P0 | 17 张用户相关表 |
| 实现 UserStore trait | ✅ | P0 | PostgreSQL 实现 |
| 实现 OrganizationStore trait | ✅ | P0 | PostgreSQL 实现 |
| 实现 SessionStore trait | ✅ | P0 | PostgreSQL 实现 |
| 实现 ProjectStore trait | ✅ | P0 | PostgreSQL 实现 |

**详细进度:** [progress-m1.4.1.md](./progress-m1.4.1.md)

### Phase 1.4.2: 认证系统 (Authentication) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| JWT 签发与验证 | ✅ | P0 | RS256/HS256 双算法支持 |
| 密码哈希 (Argon2id) | ✅ | P0 | OWASP 推荐参数 |
| OrthicError 错误码集成 | ✅ | P0 | 401/402/403_xxxx 格式 |
| Token 黑名单 (Redis) | ✅ | P1 | JTI + 用户级吊销 |
| Refresh Token 轮换 | ✅ | P0 | access_token + refresh_token |
| Session 管理 | ✅ | P0 | SessionService + 多设备支持 |
| JWKS 端点 | ✅ | P1 | RFC 7517 标准实现 |
| JWKS 密钥轮换 | ✅ | P3 | KeyRotationService 完整实现 + RSA 密钥生成 |
| 直接 JWT 签发 (无 Session) | ✅ | P3 | LoginService.api_login() 用于 API-only 认证 |

**详细进度:** [progress-m1.4.2.md](./progress-m1.4.2.md)

### Phase 1.4.3: 登录方式 (Login Methods) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| 邮箱+密码登录 | ✅ | P0 | LoginService 完整实现 |
| 密码重置流程 | ✅ | P0 | PasswordResetService + ResetTokenStore |
| 邮箱验证流程 | ✅ | P1 | EmailVerificationService |
| 手机验证码登录 | ✅ | P1 | PhoneVerificationService + PgPhoneCodeStore |
| MFA (TOTP) | ✅ | P2 | MfaService 完整实现 |
| MFA 恢复码 | ✅ | P2 | 10 个恢复码 + SHA256 哈希 |
| MFA 禁用 API (密码验证) | ✅ | P3 | MfaService.disable_with_password() 完整实现 |

**详细进度:** [progress-m1.4.3.md](./progress-m1.4.3.md)

### Phase 1.4.4: 社交登录 (Social Login) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| OAuth 2.0 通用框架 | ✅ | P0 | SocialLoginProvider trait |
| Google OAuth | ✅ | P1 | OIDC + ID Token 解码 |
| GitHub OAuth | ✅ | P1 | 标准 OAuth + Emails API |
| 微信扫码登录 | ✅ | P2 | appid/openid/unionid 支持 |
| Apple Sign In | ✅ | P2 | JWT client_secret + form_post |
| 账号合并策略 | ✅ | P1 | SocialLoginService + 4 种策略 |

**详细进度:** [progress-m1.4.4.md](./progress-m1.4.4.md)

### Phase 1.4.5: 企业 SSO (Enterprise SSO) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| OIDC Provider | ✅ | P0 | OpenID Connect 完整实现 (sso/oidc.rs) |
| IdP 存储层 | ✅ | P0 | IdentityProviderStore trait + Postgres |
| SSO 登录流程 | ✅ | P0 | SsoService + SsoHandler |
| UserIdentity 存储 | ✅ | P1 | UserIdentityStore trait + Postgres |
| JIT Provisioning | ✅ | P1 | 首次登录自动创建用户 |
| SSO Handlers | ✅ | P1 | HTTP 端点处理器 |
| SAML Provider | ✅ | P2 | SAML 2.0 支持 (sso/saml.rs) |
| SAML 签名验证 | ✅ | P3 | RSA-SHA256/SHA1 (sso/signature.rs) |
| SCIM 用户同步 | ✅ | P3 | SCIM 2.0 协议 (sso/scim.rs) |
| Single Logout | ✅ | P3 | SAML SLO + OIDC RP-Initiated (sso/logout.rs) |
| Client Secret 加密 | ✅ | P3 | AES-256-GCM 加密存储 |

**详细进度:** [progress-m1.4.5.md](./progress-m1.4.5.md)

### Phase 1.4.6: 权限系统 (RBAC) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| 内置角色定义 | ✅ | P0 | RoleType 枚举 (super_admin/owner/admin/member/viewer/custom) |
| 权限定义 | ✅ | P0 | permissions 模块 (25+ 权限常量) |
| scope_types 定义 | ✅ | P0 | system/organization/project/resource |
| PgRoleStore 实现 | ✅ | P0 | PostgreSQL 存储层 |
| RbacService 实现 | ✅ | P0 | PermissionChecker trait 实现 |
| RbacHandler 实现 | ✅ | P0 | HTTP 处理器 (list/get/assign/revoke/check) |
| 角色分配 | ✅ | P0 | assign_role/revoke_role API |
| 权限检查 API | ✅ | P0 | has_permission/require_permission |
| 集成测试 | ✅ | P0 | 22 个测试用例全部通过 |
| 权限缓存 (Moka) | ✅ | P1 | CachedRbacService + Redis pub/sub 失效 |
| RLS 策略 | ✅ | P1 | 013_rls_policies.sql + RlsContext |

**详细进度:** [progress-m1.4.6.md](./progress-m1.4.6.md)

### Phase 1.4.7: 组织管理 (Organization) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| 个人工作区自动创建 | ✅ | P0 | 注册时创建 (幂等) |
| 组织 CRUD | ✅ | P0 | 创建、更新、删除 |
| 成员邀请 | ✅ | P0 | 邀请链接 + 邮件限制 |
| 成员移除 | ✅ | P0 | 踢出成员 (owner 保护) |
| 组织切换 | ✅ | P0 | 重新签发 JWT |
| OrganizationHandler | ✅ | P0 | 12 个 HTTP 端点 |
| 集成测试 | ✅ | P0 | 24 个测试全部通过 |
| 团队/项目 (可选) | ⏳ | P2 | 子组织结构 |

**详细进度:** [progress-m1.4.7.md](./progress-m1.4.7.md)

### Phase 1.4.8: 审计与安全 (Audit & Security) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| 认证审计日志 | ✅ | P1 | AuditService + AuthAuditStore + 15+ 事件类型 |
| 登录失败计数 | ✅ | P1 | BruteForceStatus + should_block_login() |
| 可疑活动检测 | ✅ | P2 | is_known_ip/device + SecurityAlert |
| 会话强制撤销 | ✅ | P1 | AdminService.revoke_session/all |
| 紧急用户禁用 | ✅ | P1 | AdminService.emergency_disable_user() |

### Phase 1.4.9: HTTP/gRPC 服务 (Service Layer) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| HTTP REST API | ✅ | P0 | /auth/* (8), /users/* (5) |
| Health/Ready 端点 | ✅ | P0 | /health, /ready |
| 请求提取器 | ✅ | P0 | AuthUser, ClientIp, UserAgent |
| 错误响应映射 | ✅ | P0 | ApiError + From impls |
| gRPC 服务定义 | ✅ | P1 | user.proto (288 行, 16 RPC 方法) |
| gRPC 服务实现 | ✅ | P1 | UserServiceImpl (617 行) |
| Auth 中间件 | ✅ | P1 | JWT 验证 + authenticate/authenticate_self |
| Metrics 端点 | ✅ | P1 | Prometheus (20+ metrics) |
| API 文档 (OpenAPI) | ✅ | P2 | Swagger UI + utoipa (1070 行) |

**详细进度:** [progress-m1.4.9.md](./progress-m1.4.9.md)

### Phase 1.4.10: 测试与集成 (Testing & Integration) ✅

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| 单元测试 | ✅ | P0 | 373 个测试通过 (228 单元 + 外部测试) |
| 集成测试 | ✅ | P0 | 6 个测试 (需 PostgreSQL) |
| E2E 测试 | ✅ | P1 | 8 个测试 (需运行服务) |
| 性能基准测试 | ✅ | P2 | 生成 50.5万 TPS, 验证 85.5万 TPS |
| 安全测试 | ✅ | P2 | 16 个 OWASP 测试 (A01/A02/A07) |

---

## 设计阶段 (已完成)

| 任务 | 状态 | 备注 |
|------|------|------|
| 需求分析 | ✅ | SaaS + 私有化场景 |
| 架构设计 | ✅ | 独立微服务，两条链路解耦 |
| 数据模型设计 | ✅ | 14 张表 |
| JWT Token 设计 | ✅ | jti + 黑名单 + JWKS 轮换 |
| RBAC 模型设计 | ✅ | 4 内置角色 + 25 权限 |
| SSO 集成设计 | ✅ | OIDC + SAML |
| 社交登录设计 | ✅ | Google/GitHub/微信/Apple |
| 安全策略设计 | ✅ | Argon2id + Token 吊销 + 审计 |
| API 设计 | ✅ | REST + gRPC |
| 配置项设计 | ✅ | orthic-settings 集成 |

---

## 待创建/修改文件

### 新增 Crate

| 文件 | 说明 |
|------|------|
| `crates/orthic-user/Cargo.toml` | 依赖配置 |
| `crates/orthic-user/src/lib.rs` | 公共 API 导出 |
| `crates/orthic-user/src/types.rs` | User, Organization, Session |
| `crates/orthic-user/src/error.rs` | AuthError, UserError |
| `crates/orthic-user/src/auth/mod.rs` | 认证模块 |
| `crates/orthic-user/src/auth/jwt.rs` | JWT 签发/验证 |
| `crates/orthic-user/src/auth/password.rs` | Argon2id 哈希 |
| `crates/orthic-user/src/auth/blacklist.rs` | Token 黑名单 |
| `crates/orthic-user/src/auth/session.rs` | 会话管理 |
| `crates/orthic-user/src/auth/mfa.rs` | TOTP 多因素 |
| `crates/orthic-user/src/social/mod.rs` | 社交登录 |
| `crates/orthic-user/src/social/google.rs` | Google OAuth |
| `crates/orthic-user/src/social/github.rs` | GitHub OAuth |
| `crates/orthic-user/src/social/wechat.rs` | 微信登录 |
| `crates/orthic-user/src/sso/mod.rs` | 企业 SSO |
| `crates/orthic-user/src/sso/oidc.rs` | OIDC Provider |
| `crates/orthic-user/src/sso/saml.rs` | SAML Provider |
| `crates/orthic-user/src/rbac/mod.rs` | 权限系统 |
| `crates/orthic-user/src/rbac/roles.rs` | 内置角色 |
| `crates/orthic-user/src/rbac/permissions.rs` | 权限定义 |
| `crates/orthic-user/src/rbac/checker.rs` | 权限检查 |
| `crates/orthic-user/src/store/mod.rs` | 存储层 |
| `crates/orthic-user/src/store/user.rs` | UserStore |
| `crates/orthic-user/src/store/org.rs` | OrganizationStore |
| `crates/orthic-user/src/store/session.rs` | SessionStore |
| `crates/orthic-user/src/api/mod.rs` | HTTP API |
| `crates/orthic-user/src/api/auth.rs` | /auth/* 端点 |
| `crates/orthic-user/src/api/users.rs` | /users/* 端点 |
| `crates/orthic-user/src/api/orgs.rs` | /organizations/* 端点 |
| `crates/orthic-user/src/grpc/mod.rs` | gRPC 服务 |
| `crates/orthic-user/src/main.rs` | 服务入口 |

### 修改现有文件

| 文件 | 说明 |
|------|------|
| `crates/orthic-storage/migrations/006_users.sql` | 用户相关表 |
| `crates/orthic-storage/src/lib.rs` | 导出 UserStore 等 |
| `crates/orthic-config/src/lib.rs` | 添加 UserConfig |
| `Cargo.toml` (workspace) | 添加 orthic-user member |

---

## API 端点设计

### 认证 API

| 方法 | 路径 | 说明 |
|------|------|------|
| POST | `/auth/login` | 密码登录 |
| POST | `/auth/logout` | 登出 |
| POST | `/auth/refresh` | 刷新 Token |
| POST | `/auth/register` | 注册 |
| POST | `/auth/password/reset` | 请求密码重置 |
| POST | `/auth/password/reset/confirm` | 确认密码重置 |
| POST | `/auth/verify-email` | 验证邮箱 |
| POST | `/auth/phone/send-code` | 发送验证码 |
| POST | `/auth/phone/verify` | 手机验证码登录 |
| GET | `/auth/social/{provider}/login` | 发起社交登录 |
| GET | `/auth/social/{provider}/callback` | 社交登录回调 |
| GET | `/auth/sso/{provider}/login` | 发起 SSO 登录 |
| POST | `/auth/sso/{provider}/callback` | SSO 回调 |

### 用户 API

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/users/me` | 当前用户信息 |
| PUT | `/users/me` | 更新当前用户 |
| PUT | `/users/me/password` | 修改密码 |
| GET | `/users/me/sessions` | 会话列表 |
| DELETE | `/users/me/sessions/{id}` | 撤销会话 |
| POST | `/users/me/mfa/enable` | 启用 MFA |
| POST | `/users/me/mfa/disable` | 禁用 MFA |

### 组织 API

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/organizations` | 我的组织列表 |
| POST | `/organizations` | 创建组织 |
| GET | `/organizations/{id}` | 组织详情 |
| PUT | `/organizations/{id}` | 更新组织 |
| DELETE | `/organizations/{id}` | 删除组织 |
| GET | `/organizations/{id}/members` | 成员列表 |
| POST | `/organizations/{id}/invitations` | 创建邀请 |
| POST | `/organizations/{id}/members` | 添加成员 |
| DELETE | `/organizations/{id}/members/{uid}` | 移除成员 |
| PUT | `/organizations/{id}/members/{uid}/role` | 修改角色 |
| POST | `/organizations/switch` | 切换当前组织 |

---

## orthic-settings 配置项

| Key | Type | Default | Description | Scope |
|-----|------|---------|-------------|-------|
| `auth.token_blacklist_enabled` | bool | false | 启用 Token 黑名单检查 | tenant |
| `auth.emergency_revoke_check` | bool | false | 每次请求都检查黑名单 | tenant |
| `auth.audit_retention_days` | int | 90 | 审计日志保留天数 | global, tenant |
| `auth.audit_suspicious_threshold` | int | 5 | 触发可疑活动告警的失败次数 | tenant |
| `auth.mfa_required` | bool | false | 强制启用 MFA | tenant |
| `auth.password_min_length` | int | 8 | 密码最小长度 | global |
| `auth.session_max_count` | int | 10 | 单用户最大会话数 | tenant |
| `auth.social_login_enabled` | bool | true | 允许社交登录 | global, tenant |
| `auth.sso_required` | bool | false | 强制使用 SSO | tenant |

---

## 依赖关系

```
orthic-user
├── orthic-storage (DbPool, 迁移)
├── orthic-settings (配置读取)
├── orthic-telemetry (日志、指标)
├── orthic-common (ID 生成、LogId)
├── orthic-config (UserConfig)
├── jsonwebtoken (JWT)
├── argon2 (密码哈希)
├── totp-lite (TOTP MFA)
├── oauth2 (OAuth 2.0)
├── openidconnect (OIDC)
├── samael (SAML) [可选]
├── tonic (gRPC)
├── axum (HTTP)
└── moka (权限缓存)
```

---

## 风险与注意事项

1. **api_keys 表兼容性**: 不修改现有结构，通过应用层维护与 users 的关联
2. **零 RPC 原则**: Gateway 验证 API Key 时绝不调用 orthic-user
3. **权限缓存一致性**: Redis Pub/Sub 失效 + 短 TTL 兜底
4. **SSO 复杂性**: SAML 实现复杂度高，建议先完成 OIDC
5. **微信登录资质**: 需要企业资质，开发环境可跳过

---

## 里程碑

| 里程碑 | 目标 | 状态 |
|--------|------|------|
| M1.4.1 | 基础设施 (类型 + Store + 迁移) | ✅ |
| M1.4.2 | 认证系统 (JWT + 密码 + Session + 黑名单 + JWKS) | ✅ |
| M1.4.3 | 登录方式 (邮箱 + 手机 + 验证) | ✅ |
| M1.4.4 | 社交登录 (OAuth 2.0 + 4 个提供者) | ✅ |
| M1.4.5 | 企业 SSO (OIDC + SAML) | ✅ |
| M1.4.6 | RBAC 权限系统 | ✅ |
| M1.4.7 | 组织管理 (个人工作区/成员/邀请/切换) | ✅ |
| M1.4.8 | 审计与安全 (AuditService + AdminService) | ✅ |
| M1.4.9 | HTTP/gRPC 服务 + OpenAPI | ✅ |
| M1.4.10 | 测试与集成 (373 测试 + 性能基准) | ✅ |

---

## 更新日志

### 2024-12-23
- **M1.4.1 + M1.4.2 完成 (全面单元测试覆盖)**:

  **M1.4.1 基础设施:**
  - ✅ 核心类型系统 (User, Organization, Session, Role, Permission)
  - ✅ Store traits 定义 (UserStore, OrganizationStore, SessionStore, ProjectStore)
  - ✅ 数据库迁移 `007_users.sql` (17 张表)
  - ✅ PostgreSQL Store 实现 (~1000 行)

  **M1.4.2 认证系统:**
  - ✅ JWT 签发与验证 (RS256/HS256 双算法支持)
  - ✅ 密码哈希 (Argon2id, OWASP 参数)
  - ✅ Refresh Token 轮换机制 (Token Family 防盗检测)
  - ✅ OrthicError 错误码集成 (401/402/403_xxxx + SESSION_LIMIT_EXCEEDED)
  - ✅ Token 黑名单 (Redis JTI 吊销 + 用户级吊销 + BlacklistChecker)
  - ✅ Session 管理服务 (创建/刷新/撤销/家族检测/限制)
  - ✅ JWKS 端点 (RFC 7517 标准实现 + 密钥轮换支持)

  **单元测试覆盖 (104 个测试全部通过):**
  - ✅ **M1.4.1 类型系统测试 (22 个新增)**:
    - UserStatus/User 认证逻辑测试
    - Session 过期/吊销/有效性检测
    - Role/RoleAssignment 完整性测试
    - OrganizationInvitation 过期/限制测试
    - 所有枚举类型 as_str/from_str 转换

  - ✅ **M1.4.1 RBAC 测试 (14 个新增)**:
    - 5 种内置角色权限集完整性
    - 角色层级验证 (权限数量递减)
    - PermissionContext/Result 测试
    - 特定权限类别验证

  - ✅ **M1.4.2 密码边界测试 (14 个新增)**:
    - 空密码/超长密码/Unicode/Emoji
    - Null 字节/空白字符安全处理
    - 大小写敏感/损坏哈希验证
    - 自定义策略/密码强度级别

  - ✅ **M1.4.2 原有测试 (54 个)**:
    - Token Blacklist (5) - JTI/用户级吊销
    - Session 管理 (4) - MockStore + 限制
    - JWKS (11) - RSA/EC + 轮换 + 序列化
    - JWT (10) - 生成/验证/Claims/家族
    - Password (5) - Argon2/策略/Rehash
    - Error (5) - 错误码/安全事件

  **测试统计:** 104 passed, 0 failed (从 54 → 104, 新增 50 个)

### 2024-12-23 (晚)
- **M1.4.3 登录方式骨架完成**:

  **LoginService (邮箱+密码登录):**
  - ✅ LoginService 结构和类型定义 (LoginRequest/LoginResponse)
  - ✅ 账户状态检查 (locked/suspended/deleted/pending)
  - ✅ 失败登录追踪 (5 次锁定 15 分钟)
  - ✅ MFA 检测流程 (mfa_token 生成)
  - ✅ Session 集成 (SessionService + JwtService)
  - ✅ 密码哈希分离存储 (user_passwords 表 + get_password_hash)

  **PasswordResetService (密码重置):**
  - ✅ PasswordResetService 结构和类型
  - ✅ Token 生成 (32 字节随机 + URL-safe base64)
  - ✅ Token 安全存储 (SHA256 哈希)
  - ✅ Token 过期机制 (默认 1 小时)
  - ✅ 请求/确认流程骨架

  **错误码扩展:**
  - ✅ AUTH_ACCOUNT_SUSPENDED (4020018)
  - ✅ AUTH_ACCOUNT_NOT_ACTIVATED (4020019)
  - ✅ AUTH_PASSWORD_RESET_INVALID (4020020)
  - ✅ AUTH_PASSWORD_RESET_USED (4020021)

  **Store 扩展:**
  - ✅ UserStore::get_password_hash() 方法
  - ✅ PgUserStore::get_password_hash() 实现

  **依赖添加:**
  - ✅ rand = "0.8" (Token 生成)
  - ✅ sha2 = "0.10" (Token 哈希)
  - ✅ base64 = "0.22" (URL-safe 编码)

  **测试统计:** 126 passed, 0 failed (从 104 → 126, 新增 22 个)
  - LoginService 骨架测试 (config, serialization, User struct)
  - PasswordResetService 骨架测试 (token gen, hash, serialization)

  **待实现 (Full Implementation):**
  - [x] Password reset token storage table (password_reset_tokens)
  - [x] Email verification service (P1)
  - [x] Phone verification login (P1)
  - [ ] MFA TOTP implementation (P2)
  - [ ] Organization selection flow
  - [x] Integration tests with mocks

### 2024-12-24
- **M1.4.3 完成 (P0 + P1 全部完成)**:

  **PhoneVerificationService:**
  - ✅ phone_verification_codes 迁移 (009_phone_verification_codes.sql)
  - ✅ PhoneCodeStore trait 定义 (store/mod.rs)
  - ✅ PgPhoneCodeStore 实现 (+122 行)
  - ✅ PhoneVerificationService 完整功能 (302 行)
  - ✅ 4 个新错误码 (4020026-4020029)
  - ✅ 12 个集成测试全部通过

  **安全特性:**
  - E.164 格式验证
  - 频率限制（60 秒间隔）
  - 6 位验证码 SHA256 哈希存储
  - 尝试次数限制（3 次）
  - 5 分钟过期

  **测试统计:** 167 passed, 0 failed
  - 单元测试: 136 个
  - 集成测试: 31 个 (Login 9 + Reset 10 + Phone 12)

### 2025-12-24 (Dead Code 集成)
- **M1.4.2/M1.4.3 P3 功能完整实现**:

  **KeyRotationService 集成:**
  - ✅ 实际 RSA 密钥生成 (2048/4096 bits)
  - ✅ KeyPair.generate_rsa() 使用 rsa crate
  - ✅ JWKS 中正确提取 modulus/exponent
  - ✅ 密钥轮换 + 自动清理 + 统计信息
  - ✅ 导出所有公共类型 (KeyRotationConfig, KeyRotationService, KeyPair, KeyRotationStats)

  **API-only 认证 (LoginService.api_login):**
  - ✅ 直接 JWT 签发，无 Session 创建
  - ✅ 服务间认证场景支持
  - ✅ MFA 账户自动拒绝 (返回 MfaRequired)
  - ✅ ApiLoginRequest/ApiLoginResponse 类型

  **MFA 禁用 API (MfaService.disable_with_password):**
  - ✅ 密码验证后禁用 MFA
  - ✅ MfaDisableRequest/MfaDisableResponse 类型
  - ✅ PasswordHasher 可选集成

  **测试统计:** 208+ passed, 0 failed

### 2025-12-24 (代码审查)
- **M1.4.1-M1.4.5 代码质量改进**:

  **FromStr trait 迁移:**
  - ✅ 7 个枚举类型改用标准 `FromStr` trait:
    - UserStatus, OrganizationType, AuthMethod, SsoProtocol, IdpStatus, SocialProvider (types.rs)
    - RoleType (rbac/mod.rs)
  - ✅ 调用方式从 `Type::from_str(s)` 改为 `s.parse::<Type>().ok()`

  **Dead Code 处理:**
  - ✅ 添加 `#[allow(dead_code)]` 标注到计划中但尚未集成的代码:
    - jwks.rs: KeyRotationService 系列 (待集成到 JwtService)
    - login.rs: jwt_service 字段 (待实现 API-only 认证)
    - mfa.rs: MfaDisableRequest (待实现 handler)
    - sms.rs/wechat.rs/jwks_verifier.rs: API 响应字段
  - ✅ 将需要实现的功能排入 roadmap (3 项 P3 任务)

  **SAML 证书验证增强:**
  - ✅ 新增证书有效期检查 (not_before/not_after)
  - ✅ CertificateMetadata 结构体
  - ✅ verify_certificate_validity() 函数

  **Clippy 警告修复:**
  - ✅ 移除不必要的类型转换 (blacklist.rs: `as u64`)
  - ✅ 移除无用的 format! (sms.rs)
  - ✅ 使用 `#[derive(Default)]` + `#[default]` 属性

  **提交:** `09145c6 refactor(user): improve code quality for M1.4.1-M1.4.5`

### 2025-12-24
- **M1.4.4 社交登录完成 (P0 + P1 + P2 全部完成)**:

  **OAuth 2.0 通用框架:**
  - ✅ SocialLoginProvider trait 定义
  - ✅ SocialProfile 统一用户资料格式
  - ✅ OAuthTokens / OAuthConfig / OAuthState 类型
  - ✅ MergePolicy 账号合并策略枚举

  **4 个社交登录提供者:**
  - ✅ GoogleProvider (OIDC + ID Token 解码)
  - ✅ GitHubProvider (标准 OAuth + Emails API)
  - ✅ WeChatProvider (appid/openid/unionid)
  - ✅ AppleProvider (JWT client_secret + form_post)

  **SocialLoginService (账号合并):**
  - ✅ 4 种合并策略 (AutoLinkByEmail, Prompt, CreateNew, Reject)
  - ✅ 信任邮箱提供者配置
  - ✅ 合并确认 Token 生成
  - ✅ 新用户自动创建

  **错误码扩展:**
  - ✅ AUTH_SOCIAL_LOGIN_FAILED (4020034)

  **测试统计:** 208 passed, 0 failed
  - 单元测试: 173 个
  - 集成测试: 35 个 (Login 9 + Reset 10 + Phone 16)

### 2025-12-25 (M1.4.6 P1)
- **M1.4.6 P1 完成**:

  **权限缓存 (CachedRbacService):**
  - ✅ Moka 进程内缓存 (TTL 5分钟, TTI 1分钟)
  - ✅ PermissionCacheConfig 配置类
  - ✅ 自动缓存 get_permissions/get_roles
  - ✅ invalidate_user/invalidate_all 失效方法
  - ✅ Redis pub/sub 缓存失效支持 (可选)
  - ✅ CacheStats 统计信息

  **RLS 策略 (PostgreSQL 行级安全):**
  - ✅ 013_rls_policies.sql 迁移
  - ✅ set_current_user_context() 函数
  - ✅ is_super_admin() / has_org_access() 检查函数
  - ✅ 7 张表启用 RLS (users, organizations, org_members, projects, api_keys, sessions, role_assignments)
  - ✅ RlsContext Rust 模块
  - ✅ with_rls_context() 便捷函数

  **测试:** 6 个新增测试通过

### 2025-12-24 (M1.4.6 RBAC)
- **M1.4.6 权限系统完成 (P0 全部完成)**:

  **PgRoleStore (PostgreSQL 存储层):**
  - ✅ 实现 RoleStore trait 所有方法
  - ✅ get_role_by_id/get_role_by_name/list_roles
  - ✅ get_role_permissions/get_user_roles
  - ✅ assign_role/revoke_role/has_permission
  - ✅ 支持 organization/project/system 作用域

  **RbacService (核心服务层):**
  - ✅ 实现 PermissionChecker trait
  - ✅ check/get_permissions/get_roles 方法
  - ✅ 内置角色权限回退检查
  - ✅ scope 验证 (system 无需 scope_id, organization/project 必需)

  **RbacHandler (HTTP 处理器):**
  - ✅ ListRolesRequest/Response
  - ✅ GetRoleRequest/Response (含权限列表)
  - ✅ AssignRoleRequest/Response
  - ✅ RevokeRoleRequest/Response
  - ✅ GetUserRolesRequest/Response
  - ✅ CheckPermissionRequest/Response

  **scope_types 常量模块:**
  - ✅ SYSTEM / ORGANIZATION / PROJECT / RESOURCE

  **集成测试:**
  - ✅ test_list_roles
  - ✅ test_get_role_with_permissions
  - ✅ test_assign_and_revoke_role
  - ✅ test_check_permission
  - ✅ test_get_user_roles
  - ✅ test_permission_checker_implementation
  - ✅ test_scope_validation
  - ✅ test_role_not_found
  - ✅ test_role_type_parsing

  **测试统计:** 217+ passed, 0 failed

### 2025-12-25 (M1.4.7 组织管理)
- **M1.4.7 P0 完成**:

  **OrganizationService:**
  - ✅ 个人工作区自动创建 (幂等)
  - ✅ 组织 CRUD (create/read/update/delete)
  - ✅ 成员管理 (add/remove/update_role)
  - ✅ 邀请功能 (create/accept/revoke)
  - ✅ 组织切换 (JWT 重签)
  - ✅ 配置项 (邀请过期/成员限制/工作区名称格式)

  **OrganizationHandler:**
  - ✅ 12 个 HTTP 端点
  - ✅ OrganizationInfo/MemberInfo 响应类型
  - ✅ Request/Response 类型定义

  **新增错误类型:**
  - ✅ NotAuthorized / LimitExceeded / InvalidData
  - ✅ InvitationNotFound / InvitationExpired / InvitationEmailMismatch
  - ✅ 5 个新错误码 (4011009-4011013)

  **JWT 扩展:**
  - ✅ JwtService.issue_token_with_org() 组织上下文签发

  **集成测试:**
  - ✅ 47 个测试全部通过 (权限控制 + 边界条件完整覆盖)
  - ✅ 个人工作区测试 (3)
  - ✅ 组织 CRUD 测试 (8) - 增加 not_found、not_owner 测试
  - ✅ 成员管理测试 (12) - 增加权限检查、限制、角色验证测试
  - ✅ 邀请测试 (8) - 增加无权限、无效角色、not_found 测试
  - ✅ 组织切换测试 (2) - 非成员、无 JWT 服务测试
  - ✅ Handler 测试 (4)
  - ✅ 权限控制测试 (6) - update_organization、add_member、list_invitations 权限

  **安全修复:**
  - ✅ update_organization/add_member 添加权限检查
  - ✅ create_invitation 添加邀请数量限制
  - ✅ list_invitations 新增方法
  - ✅ get_organization/list_members Handler 添加成员验证

  **测试统计:** 360 passed, 0 failed

---

### 2025-12-27 (M1.4 完成)
- **M1.4.9 P2 完成 (OpenAPI 文档)**:

  **OpenAPI/Swagger UI:**
  - ✅ `openapi.rs` 模块 (1070+ 行)
  - ✅ utoipa 5 + utoipa-swagger-ui 9 集成
  - ✅ 30+ API 端点文档化
  - ✅ JWT Bearer 认证安全定义
  - ✅ 完整的请求/响应 Schema 定义
  - ✅ Swagger UI 端点: `/swagger-ui/`
  - ✅ OpenAPI JSON: `/api-docs/openapi.json`

  **文档化的 API:**
  - 认证: register, login, logout, refresh, password reset, MFA
  - 用户: profile, update, change password, sessions
  - 组织: CRUD, members, invitations, switch
  - 健康检查: health, ready

- **M1.4.9 P1 完成 (gRPC + Metrics)**:

  **gRPC 服务:**
  - ✅ user.proto (288 行, 16 RPC 方法)
    - 认证: Login, Logout, Register, RefreshToken, GetJwks
    - 用户: GetCurrentUser, UpdateUser, ChangePassword
    - 会话: ListSessions, RevokeSession
    - MFA: SetupMfa, VerifyMfa, DisableMfa
    - 组织: ListOrganizations, SwitchOrganization, CreateOrganization
  - ✅ UserServiceImpl (617 行)
  - ✅ 完整的 gRPC 类型转换

  **Auth 中间件:**
  - ✅ authenticate() - 验证任意有效 JWT
  - ✅ authenticate_self() - 验证用户自身操作权限

  **Prometheus Metrics:**
  - ✅ 20+ 指标定义 (metrics.rs)
    - 认证: login_total, login_errors, token_refresh_total
    - 会话: sessions_active, sessions_created, sessions_revoked
    - 用户: users_total, users_registered
    - HTTP: requests_total, request_duration, active_connections

*最后更新: 2025-12-27*
