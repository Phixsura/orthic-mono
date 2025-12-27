# orthic-user API Reference

## Overview

orthic-user 提供用户认证和授权服务的 RESTful API 和 gRPC API。所有 HTTP API 返回 JSON 格式数据。

**HTTP Base URL**: `http://localhost:3000`
**gRPC Endpoint**: `localhost:3001`

---

## 通用响应格式

### 成功响应

```json
{
  "data": { ... },
  "message": "Operation successful"
}
```

### 错误响应

```json
{
  "error": {
    "code": 100001,
    "name": "AUTH_INVALID_CREDENTIALS",
    "message": "Invalid email or password"
  }
}
```

### HTTP 状态码

| 状态码 | 说明 |
|--------|------|
| 200 | 成功 |
| 201 | 创建成功 |
| 400 | 请求参数错误 |
| 401 | 未认证 |
| 403 | 权限不足 |
| 404 | 资源不存在 |
| 409 | 资源冲突 |
| 422 | 业务逻辑错误 |
| 429 | 请求过于频繁 |
| 500 | 服务器内部错误 |

---

## 健康检查

### GET /health

存活探针，检查服务是否运行。

**认证**: 无需认证

**响应**:
```json
{
  "status": "ok"
}
```

---

### GET /ready

就绪探针，检查服务是否可以接受流量（数据库连接正常）。

**认证**: 无需认证

**响应**:
```json
{
  "status": "ready",
  "database": "connected"
}
```

---

### GET /metrics

Prometheus 格式的监控指标。

**认证**: 无需认证

**响应**: `text/plain` 格式的 Prometheus 指标

---

## 认证 API

### POST /auth/register

注册新用户账号。

**认证**: 无需认证

**请求体**:
```json
{
  "email": "user@example.com",
  "password": "SecureP@ssw0rd!",
  "display_name": "John Doe"
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| email | string | 是 | 用户邮箱，需唯一 |
| password | string | 是 | 密码，至少8字符，需包含大小写字母和数字 |
| display_name | string | 否 | 显示名称 |

**响应** (201):
```json
{
  "success": true,
  "user_id": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
  "email": "user@example.com",
  "message": "Registration successful. Please check your email for verification."
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4010002 | 邮箱已被注册 (USER_ALREADY_EXISTS) |
| 4020009 | 密码不符合要求 (AUTH_PASSWORD_TOO_WEAK) |

---

### POST /auth/login

用户登录。

**认证**: 无需认证

**请求体**:
```json
{
  "email": "user@example.com",
  "password": "SecureP@ssw0rd!",
  "organization_id": "org_abc123"
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| email | string | 是 | 用户邮箱 |
| password | string | 是 | 用户密码 |
| organization_id | string | 否 | 指定登录的组织，用户属于多组织时需要 |

**响应** - 登录成功 (200):
```json
{
  "type": "success",
  "access_token": "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9...",
  "refresh_token": "rt_abc123...",
  "expires_at": 1735344000,
  "refresh_expires_at": 1735948800,
  "user": {
    "id": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
    "email": "user@example.com",
    "email_verified": true,
    "display_name": "John Doe",
    "avatar_url": "https://example.com/avatar.jpg",
    "mfa_enabled": false,
    "locale": "zh-CN"
  },
  "organization": {
    "id": "org_abc123",
    "name": "Acme Corp",
    "role": "admin"
  }
}
```

**响应** - 需要 MFA 验证 (200):
```json
{
  "type": "mfa_required",
  "mfa_token": "mfa_temp_xxx...",
  "methods": ["totp"],
  "expires_at": 1735340700
}
```

**响应** - 需要选择组织 (200):
```json
{
  "type": "org_selection_required",
  "selection_token": "sel_temp_xxx...",
  "organizations": [
    { "id": "org_abc123", "name": "Acme Corp", "role": "admin" },
    { "id": "org_def456", "name": "Beta Inc", "role": "member" }
  ],
  "expires_at": 1735341000
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020001 | 邮箱或密码错误 (AUTH_INVALID_CREDENTIALS) |
| 4020015 | 账号已锁定 (AUTH_ACCOUNT_LOCKED) |
| 4020018 | 账号已被暂停 (AUTH_ACCOUNT_SUSPENDED) |

---

### POST /auth/logout

用户登出。

**认证**: 需要 Bearer Token

**请求头**:
```
Authorization: Bearer <access_token>
```

**请求体**:
```json
{
  "all_devices": false
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| all_devices | boolean | 否 | true 时登出所有设备，默认 false |

**响应** (200):
```json
{
  "success": true,
  "message": "Logged out successfully"
}
```

---

### POST /auth/refresh

刷新访问令牌。

**认证**: 无需认证

**请求体**:
```json
{
  "refresh_token": "rt_abc123..."
}
```

**响应** (200):
```json
{
  "access_token": "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9...",
  "refresh_token": "rt_new_xyz...",
  "expires_at": 1735347600
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020003 | 刷新令牌无效 (AUTH_TOKEN_INVALID) |
| 4020002 | 刷新令牌已过期 (AUTH_TOKEN_EXPIRED) |
| 4020016 | 检测到令牌重用 (AUTH_REFRESH_TOKEN_REUSED) |

---

### POST /auth/password/reset

请求密码重置。

**认证**: 无需认证

**请求体**:
```json
{
  "email": "user@example.com"
}
```

**响应** (200):
```json
{
  "message": "If the email exists, a password reset link has been sent."
}
```

> 注意：无论邮箱是否存在都返回相同响应，防止用户枚举攻击。

---

### POST /auth/password/reset/confirm

确认密码重置。

**认证**: 无需认证

**请求体**:
```json
{
  "token": "reset_token_from_email...",
  "new_password": "NewSecureP@ss123!"
}
```

**响应** (200):
```json
{
  "message": "Password has been reset successfully. Please login with your new password."
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020020 | 重置令牌无效 (AUTH_PASSWORD_RESET_INVALID) |
| 4020010 | 重置令牌已过期 (AUTH_PASSWORD_RESET_EXPIRED) |
| 4020021 | 重置令牌已使用 (AUTH_PASSWORD_RESET_USED) |
| 4020009 | 新密码不符合要求 (AUTH_PASSWORD_TOO_WEAK) |

---

## MFA (多因素认证) API

### POST /auth/mfa/verify

验证 MFA 代码完成登录。

**认证**: 无需认证（需要 mfa_token）

**请求体**:
```json
{
  "mfa_token": "mfa_temp_xxx...",
  "code": "123456"
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| mfa_token | string | 是 | 登录时返回的临时 MFA 令牌 |
| code | string | 是 | 6位 TOTP 验证码 |

**响应** (200): 同登录成功响应

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020008 | MFA 验证码错误 (AUTH_MFA_INVALID_CODE) |
| 4020002 | MFA 令牌已过期 (AUTH_TOKEN_EXPIRED) |

---

### POST /auth/mfa/enable

启用 MFA。

**认证**: 需要 Bearer Token

**请求头**:
```
Authorization: Bearer <access_token>
```

**响应** (200):
```json
{
  "secret": "JBSWY3DPEHPK3PXP",
  "qr_code_url": "otpauth://totp/Orthic:user@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Orthic",
  "recovery_codes": [
    "ABCD-1234",
    "EFGH-5678",
    "IJKL-9012",
    "MNOP-3456",
    "QRST-7890",
    "UVWX-1234",
    "YZAB-5678",
    "CDEF-9012",
    "GHIJ-3456",
    "KLMN-7890"
  ]
}
```

> 重要：请安全保存恢复码，每个恢复码只能使用一次。

---

### POST /auth/mfa/disable

禁用 MFA。

**认证**: 需要 Bearer Token

**请求体**:
```json
{
  "password": "CurrentPassword123!"
}
```

**响应** (200):
```json
{
  "message": "MFA has been disabled successfully"
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020001 | 密码错误 (AUTH_INVALID_CREDENTIALS) |
| 4020031 | MFA 未启用 (AUTH_MFA_NOT_ENABLED) |

---

## 用户 API

### GET /users/me

获取当前用户信息。

**认证**: 需要 Bearer Token

**响应** (200):
```json
{
  "id": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
  "email": "user@example.com",
  "email_verified": true,
  "display_name": "John Doe",
  "avatar_url": "https://example.com/avatar.jpg",
  "phone": "+86138xxxx1234",
  "phone_verified": true,
  "mfa_enabled": false,
  "locale": "zh-CN",
  "created_at": "2024-01-15T08:30:00Z",
  "updated_at": "2024-12-25T10:00:00Z"
}
```

---

### PUT /users/me

更新当前用户信息。

**认证**: 需要 Bearer Token

**请求体**:
```json
{
  "display_name": "John Smith",
  "avatar_url": "https://example.com/new-avatar.jpg",
  "locale": "en-US"
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| display_name | string | 否 | 显示名称 |
| avatar_url | string | 否 | 头像 URL |
| locale | string | 否 | 语言偏好 (如 zh-CN, en-US) |

**响应** (200): 同 GET /users/me

---

### PUT /users/me/password

修改密码。

**认证**: 需要 Bearer Token

**请求体**:
```json
{
  "current_password": "OldPassword123!",
  "new_password": "NewSecureP@ss456!"
}
```

**响应** (200):
```json
{
  "message": "Password changed successfully"
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020001 | 当前密码错误 (AUTH_INVALID_CREDENTIALS) |
| 4020009 | 新密码不符合要求 (AUTH_PASSWORD_TOO_WEAK) |

---

### GET /users/me/sessions

获取当前用户所有活动会话。

**认证**: 需要 Bearer Token

**响应** (200):
```json
{
  "sessions": [
    {
      "id": "sess_7a9358f54db34a2bb854bc45dfb83ceb",
      "auth_method": "password",
      "ip_address": "192.168.1.100",
      "user_agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)...",
      "last_active_at": "2024-12-27T08:30:00Z",
      "created_at": "2024-12-20T10:00:00Z",
      "is_current": true
    },
    {
      "id": "sess_abc123",
      "auth_method": "sso",
      "ip_address": "10.0.0.50",
      "user_agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)...",
      "last_active_at": "2024-12-26T15:00:00Z",
      "created_at": "2024-12-15T09:00:00Z",
      "is_current": false
    }
  ]
}
```

---

### DELETE /users/me/sessions/{session_id}

撤销指定会话。

**认证**: 需要 Bearer Token

**路径参数**:
- `session_id`: 会话 ID

**响应** (200):
```json
{
  "message": "Session revoked successfully"
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4020005 | 会话不存在 (AUTH_SESSION_NOT_FOUND) |

---

## 组织 API

### POST /organizations

创建组织。

**认证**: 需要 Bearer Token

**请求体**:
```json
{
  "name": "Acme Corporation",
  "description": "Leading AI solutions provider"
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| name | string | 是 | 组织名称，需唯一 |
| description | string | 否 | 组织描述 |

**响应** (201):
```json
{
  "id": "org_abc123",
  "name": "Acme Corporation",
  "description": "Leading AI solutions provider",
  "type": "enterprise",
  "owner_id": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
  "created_at": "2024-12-27T10:00:00Z"
}
```

---

### GET /organizations

获取当前用户所属的所有组织。

**认证**: 需要 Bearer Token

**响应** (200):
```json
{
  "organizations": [
    {
      "id": "org_abc123",
      "name": "Acme Corporation",
      "type": "enterprise",
      "role": "owner",
      "member_count": 15,
      "created_at": "2024-01-15T08:30:00Z"
    },
    {
      "id": "org_def456",
      "name": "Beta Inc",
      "type": "enterprise",
      "role": "member",
      "member_count": 8,
      "created_at": "2024-06-01T12:00:00Z"
    }
  ]
}
```

---

### GET /organizations/{org_id}

获取组织详情。

**认证**: 需要 Bearer Token

**权限**: 需要组织成员权限

**路径参数**:
- `org_id`: 组织 ID

**响应** (200):
```json
{
  "id": "org_abc123",
  "name": "Acme Corporation",
  "description": "Leading AI solutions provider",
  "type": "enterprise",
  "status": "active",
  "owner_id": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
  "member_count": 15,
  "created_at": "2024-01-15T08:30:00Z",
  "updated_at": "2024-12-25T10:00:00Z"
}
```

---

### PUT /organizations/{org_id}

更新组织信息。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.update` 权限

**请求体**:
```json
{
  "name": "Acme Corp",
  "description": "Updated description"
}
```

**响应** (200): 同 GET /organizations/{org_id}

---

### DELETE /organizations/{org_id}

删除组织。

**认证**: 需要 Bearer Token

**权限**: 需要 owner 角色

**响应** (200):
```json
{
  "message": "Organization deleted successfully"
}
```

> 警告：删除组织会同时删除所有相关的 API 密钥、端点配置等资源。

---

### GET /organizations/{org_id}/members

获取组织成员列表。

**认证**: 需要 Bearer Token

**权限**: 需要组织成员权限

**查询参数**:
- `page`: 页码，默认 1
- `per_page`: 每页数量，默认 20，最大 100

**响应** (200):
```json
{
  "members": [
    {
      "user_id": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
      "email": "owner@example.com",
      "display_name": "John Doe",
      "role": "owner",
      "joined_at": "2024-01-15T08:30:00Z"
    },
    {
      "user_id": "usr_xyz789",
      "email": "member@example.com",
      "display_name": "Jane Smith",
      "role": "admin",
      "joined_at": "2024-03-20T14:00:00Z"
    }
  ],
  "total": 15,
  "page": 1,
  "per_page": 20
}
```

---

### POST /organizations/{org_id}/members

添加成员到组织。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.invite` 权限

**请求体**:
```json
{
  "user_id": "usr_new_member",
  "role": "member"
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| user_id | string | 是 | 用户 ID |
| role | string | 是 | 角色: owner, admin, member, viewer |

**响应** (201):
```json
{
  "user_id": "usr_new_member",
  "organization_id": "org_abc123",
  "role": "member",
  "added_at": "2024-12-27T10:00:00Z"
}
```

---

### PUT /organizations/{org_id}/members/{user_id}/role

更新成员角色。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.update` 权限，且只能设置比自己低的角色

**请求体**:
```json
{
  "role": "admin"
}
```

**响应** (200):
```json
{
  "user_id": "usr_xyz789",
  "role": "admin",
  "updated_at": "2024-12-27T10:00:00Z"
}
```

---

### DELETE /organizations/{org_id}/members/{user_id}

移除组织成员。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.update` 权限

**响应** (200):
```json
{
  "message": "Member removed successfully"
}
```

---

### POST /organizations/{org_id}/invitations

创建邀请链接。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.invite` 权限

**请求体**:
```json
{
  "role": "member",
  "email": "specific@example.com",
  "max_uses": 10
}
```

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| role | string | 是 | 被邀请者角色 |
| email | string | 否 | 限制特定邮箱使用 |
| max_uses | integer | 否 | 最大使用次数，不填则无限制 |

**响应** (201):
```json
{
  "code": "inv_abc123xyz",
  "role": "member",
  "email": "specific@example.com",
  "max_uses": 10,
  "use_count": 0,
  "expires_at": "2025-01-27T10:00:00Z",
  "invite_url": "https://app.orthic.ai/invite/inv_abc123xyz"
}
```

---

### GET /organizations/{org_id}/invitations

获取组织邀请列表。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.invite` 权限

**响应** (200):
```json
{
  "invitations": [
    {
      "code": "inv_abc123xyz",
      "role": "member",
      "email": null,
      "max_uses": null,
      "use_count": 5,
      "created_by": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
      "expires_at": "2025-01-27T10:00:00Z",
      "created_at": "2024-12-27T10:00:00Z"
    }
  ]
}
```

---

### DELETE /organizations/invitations/{code}

撤销邀请。

**认证**: 需要 Bearer Token

**权限**: 需要 `organization.invite` 权限

**响应** (200):
```json
{
  "message": "Invitation revoked successfully"
}
```

---

### POST /organizations/invitations/accept

接受邀请加入组织。

**认证**: 需要 Bearer Token

**请求体**:
```json
{
  "invitation_code": "inv_abc123xyz"
}
```

**响应** (200):
```json
{
  "organization": {
    "id": "org_abc123",
    "name": "Acme Corporation",
    "role": "member"
  },
  "message": "Successfully joined the organization"
}
```

**错误码**:
| 错误码 | 说明 |
|--------|------|
| 4011012 | 邀请不存在 (ORG_INVITATION_NOT_FOUND) |
| 4011007 | 邀请已过期 (ORG_INVITATION_EXPIRED) |
| 4011006 | 邀请无效或已达使用上限 (ORG_INVITATION_INVALID) |
| 4011013 | 邮箱不匹配 (ORG_INVITATION_EMAIL_MISMATCH) |

---

### POST /organizations/switch

切换当前组织上下文。

**认证**: 需要 Bearer Token

**请求体**:
```json
{
  "organization_id": "org_def456"
}
```

**响应** (200):
```json
{
  "access_token": "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9...",
  "refresh_token": "rt_new_xyz...",
  "expires_at": 1735347600,
  "organization": {
    "id": "org_def456",
    "name": "Beta Inc",
    "role": "member"
  }
}
```

---

## 社交登录 API

### GET /auth/social/{provider}/login

发起社交登录。

**认证**: 无需认证

**路径参数**:
- `provider`: 提供商，支持 `google`, `github`, `wechat`, `apple`

**查询参数**:
- `redirect_uri`: 可选，登录成功后重定向地址

**响应**: 302 重定向到提供商授权页面

---

### GET /auth/social/{provider}/callback

社交登录回调（由提供商调用）。

**查询参数**:
- `code`: 授权码
- `state`: 状态参数

**响应**:
- 成功: 重定向到前端，URL 中包含 token
- 需要合并账户: 返回合并确认页面

---

### POST /auth/social/{provider}/confirm-merge

确认合并社交账号到现有账户。

**认证**: 无需认证

**请求体**:
```json
{
  "merge_token": "merge_xxx..."
}
```

**响应** (200): 同登录成功响应

---

## SSO (单点登录) API

### GET /auth/sso/oidc/authorize

发起 OIDC SSO 登录。

**认证**: 无需认证

**查询参数**:
- `organization_id`: 组织 ID（用于确定 IdP 配置）

**响应**: 302 重定向到 IdP 授权页面

---

### GET /auth/sso/oidc/callback

OIDC 回调处理。

**查询参数**:
- `code`: 授权码
- `state`: 状态参数

**响应**: 重定向到前端，URL 中包含 token

---

### GET /auth/sso/saml/login

发起 SAML SSO 登录。

**认证**: 无需认证

**查询参数**:
- `organization_id`: 组织 ID

**响应**: 302 重定向到 IdP SSO URL（带 SAML AuthnRequest）

---

### POST /auth/sso/saml/acs

SAML Assertion Consumer Service（断言消费端点）。

**请求体**: `application/x-www-form-urlencoded`
- `SAMLResponse`: Base64 编码的 SAML Response

**响应**: 重定向到前端，URL 中包含 token

---

## JWT 令牌格式

### Access Token Claims

```json
{
  "sub": "usr_57b9ae08-cfe7-4181-ab2d-0860323eac70",
  "email": "user@example.com",
  "org_id": "org_abc123",
  "roles": ["admin"],
  "sid": "sess_7a9358f54db34a2bb854bc45dfb83ceb",
  "iss": "orthic-user",
  "aud": "orthic",
  "exp": 1735347600,
  "iat": 1735344000,
  "nbf": 1735344000,
  "jti": "jti_uuid"
}
```

| 字段 | 说明 |
|------|------|
| sub | 用户 ID |
| email | 用户邮箱 |
| org_id | 当前组织 ID（可选） |
| roles | 在当前组织的角色列表 |
| sid | 会话 ID |
| iss | 签发者 |
| aud | 受众 |
| exp | 过期时间 (Unix timestamp) |
| iat | 签发时间 |
| nbf | 生效时间 |
| jti | 令牌唯一 ID（用于黑名单） |

---

## 错误码参考

错误码格式为 7 位数字：`MMM_EEEE`
- MMM (3位): 模块标识符
- EEEE (4位): 模块内错误码

orthic-user 模块分配：
- `401_xxxx`: 用户/组织管理错误
- `402_xxxx`: 认证/会话错误
- `403_xxxx`: RBAC 权限错误
- `888_xxxx`: 系统/基础设施错误

---

### 用户管理错误 (401_xxxx)

| 错误码 | 名称 | HTTP 状态 | 说明 |
|--------|------|-----------|------|
| 4010001 | USER_NOT_FOUND | 404 | 用户不存在 |
| 4010002 | USER_ALREADY_EXISTS | 409 | 用户已存在 |
| 4010003 | USER_SUSPENDED | 403 | 用户账号已暂停 |
| 4010004 | USER_LOCKED | 403 | 用户账号已锁定 |
| 4010005 | USER_EMAIL_NOT_VERIFIED | 403 | 邮箱未验证 |
| 4010006 | USER_INVALID_STATUS | 400 | 无效的用户状态转换 |
| 4010007 | USER_UPDATE_FAILED | 500 | 用户更新失败 |
| 4010008 | USER_DELETE_FAILED | 500 | 用户删除失败 |

### 组织管理错误 (4011_xxx)

| 错误码 | 名称 | HTTP 状态 | 说明 |
|--------|------|-----------|------|
| 4011001 | ORG_NOT_FOUND | 404 | 组织不存在 |
| 4011002 | ORG_ALREADY_EXISTS | 409 | 组织已存在 |
| 4011003 | ORG_CANNOT_DELETE_PERSONAL | 403 | 无法删除个人工作空间 |
| 4011004 | ORG_MEMBER_NOT_FOUND | 404 | 组织成员不存在 |
| 4011005 | ORG_MEMBER_ALREADY_EXISTS | 409 | 已是组织成员 |
| 4011006 | ORG_INVITATION_INVALID | 400 | 邀请无效 |
| 4011007 | ORG_INVITATION_EXPIRED | 410 | 邀请已过期 |
| 4011008 | ORG_LAST_OWNER | 403 | 无法移除最后一个所有者 |
| 4011009 | ORG_NOT_AUTHORIZED | 403 | 未授权的组织操作 |
| 4011010 | ORG_LIMIT_EXCEEDED | 400 | 超出组织限制 |
| 4011011 | ORG_INVALID_DATA | 400 | 无效的组织数据 |
| 4011012 | ORG_INVITATION_NOT_FOUND | 404 | 邀请不存在 |
| 4011013 | ORG_INVITATION_EMAIL_MISMATCH | 403 | 邀请邮箱不匹配 |

---

### 认证错误 (402_xxxx)

| 错误码 | 名称 | HTTP 状态 | 说明 |
|--------|------|-----------|------|
| 4020001 | AUTH_INVALID_CREDENTIALS | 401 | 邮箱或密码错误 |
| 4020002 | AUTH_TOKEN_EXPIRED | 401 | Token 已过期 |
| 4020003 | AUTH_TOKEN_INVALID | 401 | Token 无效（格式错误或签名错误） |
| 4020004 | AUTH_TOKEN_REVOKED | 401 | Token 已被撤销 |
| 4020005 | AUTH_SESSION_NOT_FOUND | 401 | 会话不存在 |
| 4020006 | AUTH_SESSION_EXPIRED | 401 | 会话已过期 |
| 4020007 | AUTH_MFA_REQUIRED | 403 | 需要 MFA 验证 |
| 4020008 | AUTH_MFA_INVALID_CODE | 401 | MFA 验证码错误 |
| 4020009 | AUTH_PASSWORD_TOO_WEAK | 400 | 密码强度不足 |
| 4020010 | AUTH_PASSWORD_RESET_EXPIRED | 410 | 密码重置链接已过期 |
| 4020011 | AUTH_PHONE_CODE_INVALID | 400 | 手机验证码无效 |
| 4020012 | AUTH_PHONE_CODE_EXPIRED | 410 | 手机验证码已过期 |
| 4020013 | AUTH_SSO_REQUIRED | 403 | 此组织需要 SSO 登录 |
| 4020014 | AUTH_SSO_FAILED | 401 | SSO 认证失败 |
| 4020015 | AUTH_ACCOUNT_LOCKED | 403 | 账号已锁定（登录失败次数过多） |
| 4020016 | AUTH_REFRESH_TOKEN_REUSED | 401 | 刷新令牌被重用（可能被盗） |
| 4020017 | AUTH_SESSION_LIMIT_EXCEEDED | 429 | 超出用户会话数限制 |
| 4020018 | AUTH_ACCOUNT_SUSPENDED | 403 | 账号已被管理员暂停 |
| 4020019 | AUTH_ACCOUNT_NOT_ACTIVATED | 403 | 账号未激活（需邮箱验证） |
| 4020020 | AUTH_PASSWORD_RESET_INVALID | 400 | 密码重置令牌无效 |
| 4020021 | AUTH_PASSWORD_RESET_USED | 410 | 密码重置令牌已使用 |
| 4020022 | AUTH_EMAIL_ALREADY_VERIFIED | 409 | 邮箱已验证 |
| 4020023 | AUTH_EMAIL_VERIFICATION_INVALID | 400 | 邮箱验证令牌无效 |
| 4020024 | AUTH_EMAIL_VERIFICATION_EXPIRED | 410 | 邮箱验证令牌已过期 |
| 4020025 | AUTH_EMAIL_VERIFICATION_USED | 410 | 邮箱验证令牌已使用 |
| 4020026 | AUTH_PHONE_FORMAT_INVALID | 400 | 手机号格式无效 |
| 4020027 | AUTH_PHONE_CODE_RATE_LIMITED | 429 | 验证码请求过于频繁 |
| 4020028 | AUTH_PHONE_CODE_ALREADY_USED | 410 | 验证码已使用 |
| 4020029 | AUTH_PHONE_CODE_MAX_ATTEMPTS | 429 | 验证码尝试次数过多 |
| 4020030 | AUTH_MFA_ALREADY_ENABLED | 409 | MFA 已启用 |
| 4020031 | AUTH_MFA_NOT_ENABLED | 400 | MFA 未启用 |
| 4020032 | AUTH_MFA_INVALID_SECRET | 400 | MFA 密钥格式无效 |
| 4020033 | AUTH_MFA_NO_RECOVERY_CODES | 403 | 无剩余恢复码 |
| 4020034 | AUTH_SOCIAL_LOGIN_FAILED | 401 | 社交登录失败 |

---

### RBAC 权限错误 (403_xxxx)

| 错误码 | 名称 | HTTP 状态 | 说明 |
|--------|------|-----------|------|
| 4030001 | RBAC_PERMISSION_DENIED | 403 | 权限不足 |
| 4030002 | RBAC_ROLE_NOT_FOUND | 404 | 角色不存在 |
| 4030003 | RBAC_ROLE_ALREADY_ASSIGNED | 409 | 角色已分配 |
| 4030004 | RBAC_CANNOT_MODIFY_BUILTIN | 403 | 无法修改内置角色 |
| 4030005 | RBAC_INVALID_SCOPE | 400 | 无效的角色分配范围 |
| 4030006 | RBAC_PERMISSION_NOT_FOUND | 404 | 权限不存在 |
| 4030007 | RBAC_ROLE_DUPLICATE | 409 | 角色名称已存在 |
| 4030008 | RBAC_ROLE_IN_USE | 409 | 角色仍在使用中 |

---

### 系统错误 (888_xxxx)

| 错误码 | 名称 | HTTP 状态 | 说明 |
|--------|------|-----------|------|
| 8880001 | INTERNAL | 500 | 内部服务器错误 |
| 8880002 | DATABASE | 500 | 数据库错误 |
| 8880003 | CACHE | 503 | 缓存/Redis 错误 |
| 8880004 | PROVIDER_ERROR | 502 | 上游服务错误 |
| 8880005 | PROVIDER_TIMEOUT | 504 | 上游服务超时 |
| 8880006 | PROVIDER_RATE_LIMITED | 429 | 上游服务限流 |
| 8880007 | PROVIDER_UNAVAILABLE | 503 | 上游服务不可用 |
| 8880008 | NETWORK | 502 | 网络错误 |
| 8880009 | SERIALIZATION | 500 | 序列化错误 |
| 8880010 | CONFIG | 500 | 配置错误 |

---

## 速率限制

| 端点 | 限制 |
|------|------|
| POST /auth/login | 10 次/分钟/IP |
| POST /auth/password/reset | 5 次/小时/邮箱 |
| POST /auth/register | 5 次/小时/IP |
| 其他认证端点 | 60 次/分钟/用户 |
| API 端点 | 300 次/分钟/用户 |

超过限制时返回 HTTP 429，响应头包含:
- `X-RateLimit-Limit`: 限制次数
- `X-RateLimit-Remaining`: 剩余次数
- `X-RateLimit-Reset`: 重置时间 (Unix timestamp)
