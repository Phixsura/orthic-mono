# orthic-user 集成指南

## 概述

本文档介绍如何将 orthic-user 服务集成到您的应用中，包括前端集成、后端集成 (orthic-console)、以及与其他 Orthic 服务的集成。

## 架构概览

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
│  /auth/*          │   │  /api-keys/*      │   │  /v1/chat/completions │
│  /users/*         │   │  /endpoints/*     │   │  /v1/embeddings       │
│  /orgs/*          │   │  /usage/*         │   │                       │
│  /rbac/*          │   │  /billing/*       │   │                       │
│                   │   │                   │   │                       │
│  (gRPC:50051)     │◄──│  内部调用          │   │                       │
└───────────────────┘   └───────────────────┘   └───────────────────────┘
        │                       │                       │
        ▼                       ▼                       ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                            PostgreSQL                                    │
└─────────────────────────────────────────────────────────────────────────┘
```

**服务职责**:

| 服务 | 职责 | 路由 |
|------|------|------|
| **orthic-user** | 用户认证、RBAC、SSO、组织管理 | `/auth/*`, `/users/*`, `/orgs/*`, `/rbac/*` |
| **orthic-console** | API Key 管理、用量统计、计费账单 | `/api-keys/*`, `/endpoints/*`, `/usage/*`, `/billing/*` |
| **airlock-gateway** | LLM 请求代理 | `/v1/*` |

**服务间通信**:
- 前端直接访问三个服务 (HTTP)
- orthic-console 需要用户信息时，通过 gRPC 调用 orthic-user (内网)

---

## 前端集成

### API 客户端配置

前端需要配置三个独立的 API 客户端：

```typescript
// config/api.ts

// 服务端点配置
const API_ENDPOINTS = {
  // 用户认证服务
  user: process.env.NEXT_PUBLIC_USER_API || 'https://user.orthic.io',
  // API 管理服务
  console: process.env.NEXT_PUBLIC_CONSOLE_API || 'https://console.orthic.io',
  // LLM 代理服务
  gateway: process.env.NEXT_PUBLIC_GATEWAY_API || 'https://api.orthic.io',
};

// 创建 API 客户端
function createClient(baseUrl: string) {
  return {
    async request(path: string, options: RequestInit = {}) {
      const token = localStorage.getItem('access_token');
      const headers = new Headers(options.headers);

      if (token) {
        headers.set('Authorization', `Bearer ${token}`);
      }
      headers.set('Content-Type', 'application/json');

      const response = await fetch(`${baseUrl}${path}`, {
        ...options,
        headers,
      });

      if (response.status === 401) {
        // Token 过期，尝试刷新
        await refreshToken();
        return this.request(path, options);
      }

      return response;
    },

    get: (path: string) => this.request(path),
    post: (path: string, body: any) => this.request(path, { method: 'POST', body: JSON.stringify(body) }),
    put: (path: string, body: any) => this.request(path, { method: 'PUT', body: JSON.stringify(body) }),
    delete: (path: string) => this.request(path, { method: 'DELETE' }),
  };
}

// 导出三个客户端
export const userApi = createClient(API_ENDPOINTS.user);
export const consoleApi = createClient(API_ENDPOINTS.console);
export const gatewayApi = createClient(API_ENDPOINTS.gateway);
```

### 使用示例

```typescript
// 登录 (orthic-user)
await userApi.post('/auth/login', { email, password });

// 获取用户信息 (orthic-user)
await userApi.get('/users/me');

// 获取 API Keys (orthic-console)
await consoleApi.get('/api-keys');

// 获取用量统计 (orthic-console)
await consoleApi.get('/usage/summary');

// 调用 LLM (airlock-gateway) - 通常使用 API Key 而非 JWT
await fetch('https://api.orthic.io/v1/chat/completions', {
  method: 'POST',
  headers: {
    'Authorization': `Bearer ${apiKey}`,
    'Content-Type': 'application/json',
  },
  body: JSON.stringify({ model: 'gpt-4', messages: [...] }),
});
```

### 登录流程

#### 1. 邮箱密码登录

```typescript
// 1. 登录请求 (orthic-user)
const response = await userApi.post('/auth/login', {
  email: 'user@example.com',
  password: 'password123'
});

// 原始 fetch 写法
const response = await fetch(`${API_ENDPOINTS.user}/auth/login`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    email: 'user@example.com',
    password: 'password123'
  })
});

const data = await response.json();

// 2. 检查是否需要 MFA
if (data.mfa_required) {
  // 跳转到 MFA 验证页面
  window.location.href = `/mfa?session=${data.mfa_session_token}`;
  return;
}

// 3. 存储令牌
localStorage.setItem('access_token', data.access_token);
localStorage.setItem('refresh_token', data.refresh_token);

// 4. 重定向到 Dashboard
window.location.href = '/dashboard';
```

#### 2. MFA 验证

```typescript
const response = await fetch('/auth/mfa/verify', {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    session_token: sessionToken,
    code: '123456'  // TOTP 码或恢复码
  })
});

const data = await response.json();
localStorage.setItem('access_token', data.access_token);
localStorage.setItem('refresh_token', data.refresh_token);
```

#### 3. 社交登录

```typescript
// 1. 发起社交登录
function startSocialLogin(provider: string) {
  const redirectUri = encodeURIComponent(window.location.origin + '/auth/callback');
  window.location.href = `/auth/social/${provider}?redirect_uri=${redirectUri}`;
}

// 2. 处理回调 (在 /auth/callback 页面)
async function handleCallback() {
  const params = new URLSearchParams(window.location.search);
  const code = params.get('code');
  const state = params.get('state');

  const response = await fetch('/auth/social/callback', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ code, state, provider: 'google' })
  });

  const data = await response.json();
  localStorage.setItem('access_token', data.access_token);
  localStorage.setItem('refresh_token', data.refresh_token);
}
```

### 令牌管理

#### 自动刷新令牌

```typescript
// utils/auth.ts
class AuthManager {
  private refreshPromise: Promise<void> | null = null;

  async getAccessToken(): Promise<string | null> {
    const token = localStorage.getItem('access_token');
    if (!token) return null;

    // 检查是否即将过期 (5分钟内)
    if (this.isTokenExpiringSoon(token)) {
      await this.refreshTokens();
      return localStorage.getItem('access_token');
    }

    return token;
  }

  private isTokenExpiringSoon(token: string): boolean {
    try {
      const payload = JSON.parse(atob(token.split('.')[1]));
      const expiresAt = payload.exp * 1000;
      const fiveMinutes = 5 * 60 * 1000;
      return Date.now() > expiresAt - fiveMinutes;
    } catch {
      return true;
    }
  }

  async refreshTokens(): Promise<void> {
    // 避免并发刷新
    if (this.refreshPromise) {
      return this.refreshPromise;
    }

    this.refreshPromise = this.doRefresh();
    try {
      await this.refreshPromise;
    } finally {
      this.refreshPromise = null;
    }
  }

  private async doRefresh(): Promise<void> {
    const refreshToken = localStorage.getItem('refresh_token');
    if (!refreshToken) {
      this.logout();
      return;
    }

    const response = await fetch('/auth/refresh', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refresh_token: refreshToken })
    });

    if (!response.ok) {
      this.logout();
      return;
    }

    const data = await response.json();
    localStorage.setItem('access_token', data.access_token);
    localStorage.setItem('refresh_token', data.refresh_token);
  }

  logout(): void {
    localStorage.removeItem('access_token');
    localStorage.removeItem('refresh_token');
    window.location.href = '/login';
  }
}

export const authManager = new AuthManager();
```

#### API 请求拦截器

```typescript
// utils/api.ts
import { authManager } from './auth';

async function apiRequest(url: string, options: RequestInit = {}) {
  const token = await authManager.getAccessToken();

  const headers = new Headers(options.headers);
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }

  const response = await fetch(url, {
    ...options,
    headers
  });

  // 处理 401 错误
  if (response.status === 401) {
    await authManager.refreshTokens();
    const newToken = await authManager.getAccessToken();

    if (newToken) {
      headers.set('Authorization', `Bearer ${newToken}`);
      return fetch(url, { ...options, headers });
    }
  }

  return response;
}
```

### 组织切换

```typescript
// 获取用户的组织列表
async function getOrganizations() {
  const response = await apiRequest('/organizations');
  return response.json();
}

// 切换当前组织
async function switchOrganization(orgId: string) {
  const response = await apiRequest('/auth/switch-organization', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ organization_id: orgId })
  });

  const data = await response.json();

  // 更新令牌 (新令牌包含新的 org_id)
  localStorage.setItem('access_token', data.access_token);
  localStorage.setItem('refresh_token', data.refresh_token);

  // 刷新页面或重新加载数据
  window.location.reload();
}
```

---

## 后端集成

### orthic-console 集成 orthic-user

orthic-console 需要获取用户信息或验证权限时，通过 gRPC 调用 orthic-user。

#### Rust gRPC 客户端

```rust
// orthic-console/src/user_client.rs

use tonic::transport::Channel;

// 从 proto 生成的代码
pub mod user_v1 {
    tonic::include_proto!("orthic.user.v1");
}

use user_v1::user_service_client::UserServiceClient;
use user_v1::{GetUserRequest, CheckPermissionRequest};

/// orthic-user gRPC 客户端
pub struct UserClient {
    client: UserServiceClient<Channel>,
}

impl UserClient {
    /// 连接到 orthic-user gRPC 服务
    pub async fn connect(addr: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Channel::from_shared(addr.to_string())?
            .connect()
            .await?;

        Ok(Self {
            client: UserServiceClient::new(channel),
        })
    }

    /// 获取用户信息
    pub async fn get_user(&mut self, user_id: &str) -> Result<UserInfo, tonic::Status> {
        let request = GetUserRequest {
            user_id: user_id.to_string(),
        };
        let response = self.client.get_user(request).await?;
        Ok(response.into_inner().user.unwrap())
    }

    /// 检查用户权限
    pub async fn check_permission(
        &mut self,
        user_id: &str,
        org_id: &str,
        permission: &str,
    ) -> Result<bool, tonic::Status> {
        let request = CheckPermissionRequest {
            user_id: user_id.to_string(),
            organization_id: org_id.to_string(),
            permission: permission.to_string(),
        };
        let response = self.client.check_permission(request).await?;
        Ok(response.into_inner().allowed)
    }
}
```

#### 在 orthic-console 中使用

```rust
// orthic-console/src/handlers/api_keys.rs

use axum::{extract::State, Json};
use crate::user_client::UserClient;
use crate::auth::Claims;

/// 获取 API Keys 列表
pub async fn list_api_keys(
    State(state): State<AppState>,
    claims: Claims,  // 从 JWT 解析
) -> Result<Json<Vec<ApiKey>>, ApiError> {
    // 1. 通过 gRPC 检查用户权限
    let mut user_client = state.user_client.lock().await;
    let allowed = user_client
        .check_permission(&claims.sub, &claims.org_id.unwrap_or_default(), "api_keys:read")
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    if !allowed {
        return Err(ApiError::Forbidden);
    }

    // 2. 从数据库查询 API Keys
    let api_keys = sqlx::query_as::<_, ApiKey>(
        "SELECT * FROM api_keys WHERE owner_id = $1"
    )
    .bind(&claims.sub)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(api_keys))
}
```

#### 典型调用流程

```
┌──────────┐     ┌───────────────┐     ┌─────────────┐     ┌──────────┐
│Dashboard │────▶│orthic-console │────▶│ orthic-user │     │PostgreSQL│
└──────────┘     └───────────────┘     └─────────────┘     └──────────┘
     │                  │                     │                  │
     │  GET /api-keys   │                     │                  │
     │  (带 JWT)        │                     │                  │
     │─────────────────▶│                     │                  │
     │                  │                     │                  │
     │                  │ CheckPermission     │                  │
     │                  │ (gRPC)              │                  │
     │                  │────────────────────▶│                  │
     │                  │                     │                  │
     │                  │     allowed: true   │                  │
     │                  │◀────────────────────│                  │
     │                  │                     │                  │
     │                  │ SELECT * FROM api_keys                 │
     │                  │────────────────────────────────────────▶│
     │                  │                                        │
     │                  │◀────────────────────────────────────────│
     │                  │                     │                  │
     │  API Keys 列表   │                     │                  │
     │◀─────────────────│                     │                  │
```

---

### JWT 验证

#### Rust 示例

```rust
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,           // 用户 ID
    pub iss: String,           // 签发者
    pub aud: Option<String>,   // 受众
    pub exp: i64,              // 过期时间
    pub iat: i64,              // 签发时间
    pub jti: String,           // 令牌 ID
    pub email: String,         // 用户邮箱
    pub org_id: Option<String>,// 组织 ID
    pub roles: Vec<String>,    // 角色列表
    pub sid: Option<String>,   // 会话 ID
}

pub struct JwtValidator {
    decoding_key: DecodingKey,
    validation: Validation,
}

impl JwtValidator {
    pub fn new(public_key_pem: &str, issuer: &str, audience: Option<&str>) -> Self {
        let decoding_key = DecodingKey::from_rsa_pem(public_key_pem.as_bytes())
            .expect("Invalid RSA public key");

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[issuer]);
        if let Some(aud) = audience {
            validation.set_audience(&[aud]);
        }

        Self { decoding_key, validation }
    }

    pub fn validate(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        let token_data = decode::<Claims>(token, &self.decoding_key, &self.validation)?;
        Ok(token_data.claims)
    }
}

// 使用示例
fn main() {
    let public_key = std::fs::read_to_string("/etc/orthic/keys/jwt-public.pem").unwrap();
    let validator = JwtValidator::new(&public_key, "orthic-user", Some("orthic"));

    let token = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9...";
    match validator.validate(token) {
        Ok(claims) => {
            println!("User ID: {}", claims.sub);
            println!("Organization: {:?}", claims.org_id);
            println!("Roles: {:?}", claims.roles);
        }
        Err(e) => {
            eprintln!("Invalid token: {}", e);
        }
    }
}
```

#### Python 示例

```python
import jwt
from typing import Optional

class JwtValidator:
    def __init__(
        self,
        public_key: str,
        issuer: str,
        audience: Optional[str] = None
    ):
        self.public_key = public_key
        self.issuer = issuer
        self.audience = audience

    def validate(self, token: str) -> dict:
        return jwt.decode(
            token,
            self.public_key,
            algorithms=["RS256"],
            issuer=self.issuer,
            audience=self.audience
        )


# 使用示例
with open("/etc/orthic/keys/jwt-public.pem") as f:
    public_key = f.read()

validator = JwtValidator(
    public_key=public_key,
    issuer="orthic-user",
    audience="orthic"
)

try:
    claims = validator.validate(token)
    print(f"User ID: {claims['sub']}")
    print(f"Organization: {claims.get('org_id')}")
    print(f"Roles: {claims.get('roles', [])}")
except jwt.InvalidTokenError as e:
    print(f"Invalid token: {e}")
```

#### Go 示例

```go
package auth

import (
    "crypto/rsa"
    "fmt"
    "github.com/golang-jwt/jwt/v5"
    "os"
)

type Claims struct {
    jwt.RegisteredClaims
    Email  string   `json:"email"`
    OrgID  string   `json:"org_id,omitempty"`
    Roles  []string `json:"roles"`
    SID    string   `json:"sid,omitempty"`
}

type JwtValidator struct {
    publicKey *rsa.PublicKey
    issuer    string
    audience  string
}

func NewJwtValidator(publicKeyPath, issuer, audience string) (*JwtValidator, error) {
    keyData, err := os.ReadFile(publicKeyPath)
    if err != nil {
        return nil, err
    }

    publicKey, err := jwt.ParseRSAPublicKeyFromPEM(keyData)
    if err != nil {
        return nil, err
    }

    return &JwtValidator{
        publicKey: publicKey,
        issuer:    issuer,
        audience:  audience,
    }, nil
}

func (v *JwtValidator) Validate(tokenString string) (*Claims, error) {
    token, err := jwt.ParseWithClaims(tokenString, &Claims{}, func(token *jwt.Token) (interface{}, error) {
        if _, ok := token.Method.(*jwt.SigningMethodRSA); !ok {
            return nil, fmt.Errorf("unexpected signing method: %v", token.Header["alg"])
        }
        return v.publicKey, nil
    })

    if err != nil {
        return nil, err
    }

    claims, ok := token.Claims.(*Claims)
    if !ok || !token.Valid {
        return nil, fmt.Errorf("invalid token")
    }

    // 验证 issuer 和 audience
    if claims.Issuer != v.issuer {
        return nil, fmt.Errorf("invalid issuer")
    }

    if v.audience != "" {
        found := false
        for _, aud := range claims.Audience {
            if aud == v.audience {
                found = true
                break
            }
        }
        if !found {
            return nil, fmt.Errorf("invalid audience")
        }
    }

    return claims, nil
}
```

### Axum 中间件

```rust
use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::Response,
};

#[derive(Clone)]
pub struct AuthState {
    pub validator: Arc<JwtValidator>,
}

pub async fn auth_middleware<B>(
    State(state): State<AuthState>,
    mut request: Request<B>,
    next: Next<B>,
) -> Result<Response, StatusCode> {
    // 提取 Authorization header
    let auth_header = request
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // 解析 Bearer token
    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // 验证 token
    let claims = state
        .validator
        .validate(token)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    // 将 claims 添加到 request extensions
    request.extensions_mut().insert(claims);

    Ok(next.run(request).await)
}

// 在路由中使用
use axum::routing::get;
use axum::Router;

let app = Router::new()
    .route("/api/protected", get(protected_handler))
    .layer(axum::middleware::from_fn_with_state(auth_state, auth_middleware));
```

### 权限检查

```rust
use axum::{extract::Extension, http::StatusCode};

pub async fn check_permission(
    Extension(claims): Extension<Claims>,
    required_permission: &str,
) -> Result<(), StatusCode> {
    // 简单角色检查
    if claims.roles.contains(&"admin".to_string()) {
        return Ok(());
    }

    // 或调用 orthic-user gRPC 接口检查权限
    // ...

    Err(StatusCode::FORBIDDEN)
}

// 使用宏简化权限检查
macro_rules! require_permission {
    ($claims:expr, $permission:expr) => {
        if !$claims.roles.iter().any(|r| r == "admin" || r == $permission) {
            return Err(StatusCode::FORBIDDEN.into());
        }
    };
}
```

---

## gRPC 集成

### 服务发现

orthic-user 提供 gRPC 接口用于服务间通信：

```protobuf
syntax = "proto3";
package orthic.user.v1;

service UserService {
  rpc GetUser(GetUserRequest) returns (User);
  rpc ValidateToken(ValidateTokenRequest) returns (ValidateTokenResponse);
  rpc CheckPermission(CheckPermissionRequest) returns (CheckPermissionResponse);
}
```

### Rust 客户端

```rust
use tonic::transport::Channel;

// 生成的 protobuf 代码
pub mod user_v1 {
    tonic::include_proto!("orthic.user.v1");
}

use user_v1::user_service_client::UserServiceClient;

pub struct UserClient {
    client: UserServiceClient<Channel>,
}

impl UserClient {
    pub async fn new(addr: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Channel::from_shared(addr.to_string())?
            .connect()
            .await?;

        Ok(Self {
            client: UserServiceClient::new(channel),
        })
    }

    pub async fn validate_token(&mut self, token: &str) -> Result<Claims, tonic::Status> {
        let request = user_v1::ValidateTokenRequest {
            token: token.to_string(),
        };

        let response = self.client.validate_token(request).await?;
        let inner = response.into_inner();

        // 转换为本地 Claims 类型
        Ok(Claims {
            sub: inner.user_id,
            email: inner.email,
            org_id: inner.organization_id,
            roles: inner.roles,
            // ...
        })
    }

    pub async fn check_permission(
        &mut self,
        user_id: &str,
        org_id: &str,
        permission: &str,
    ) -> Result<bool, tonic::Status> {
        let request = user_v1::CheckPermissionRequest {
            user_id: user_id.to_string(),
            organization_id: org_id.to_string(),
            permission: permission.to_string(),
        };

        let response = self.client.check_permission(request).await?;
        Ok(response.into_inner().allowed)
    }
}
```

---

## 与 airlock-gateway 集成

### 架构说明

```
用户 (Dashboard)          用户 (API)
     │                        │
     ▼                        ▼
┌─────────┐            ┌─────────────────┐
│orthic-  │            │ airlock-gateway │
│ user    │            │                 │
└────┬────┘            └────────┬────────┘
     │                          │
     │  JWT Token               │  API Key
     │                          │
     ▼                          ▼
┌─────────────────────────────────────────┐
│              PostgreSQL                  │
│  ┌──────────┐  ┌──────────┐  ┌────────┐ │
│  │  users   │  │ api_keys │  │endpoints│ │
│  └──────────┘  └──────────┘  └────────┘ │
└─────────────────────────────────────────┘
```

**关键区别**:
- **Dashboard 用户**: 使用 JWT Token 认证，由 orthic-user 签发
- **API 用户**: 使用 API Key 认证，由 airlock-gateway 验证

### 共享数据模型

orthic-user 和 airlock-gateway 共享以下数据：

| 表 | 用途 |
|----|------|
| `organizations` | 组织信息 |
| `organization_members` | 组织成员 |
| `users` | 用户基本信息 |
| `api_keys` | API 密钥 (airlock-gateway 使用) |
| `endpoints` | 端点配置 (airlock-gateway 使用) |

### API Key 管理

orthic-user 提供 API Key 管理接口供 Dashboard 使用：

```bash
# 创建 API Key
POST /api-keys
{
  "name": "Production Key",
  "endpoints": ["ep_xxx"],
  "expires_at": "2025-01-01T00:00:00Z"
}

# 列出 API Keys
GET /api-keys

# 删除 API Key
DELETE /api-keys/{key_id}
```

airlock-gateway 直接从数据库读取 API Key 进行验证，不经过 orthic-user。

---

## Webhook 集成

### 支持的事件

orthic-user 支持配置 Webhook 接收认证事件：

| 事件 | 说明 |
|------|------|
| `user.created` | 用户注册 |
| `user.updated` | 用户信息更新 |
| `user.deleted` | 用户删除 |
| `user.login` | 用户登录 |
| `user.logout` | 用户登出 |
| `organization.member.added` | 成员加入组织 |
| `organization.member.removed` | 成员离开组织 |

### 配置 Webhook

```yaml
webhooks:
  - url: "https://your-service.com/webhook/orthic-user"
    events:
      - user.created
      - user.login
    secret: "${WEBHOOK_SECRET}"
    headers:
      X-Custom-Header: "value"
```

### 验证 Webhook

Webhook 请求包含签名 header：

```
X-Orthic-Signature: sha256=...
X-Orthic-Timestamp: 1703750400
```

验证示例 (Python):

```python
import hmac
import hashlib
import time

def verify_webhook(payload: bytes, signature: str, timestamp: str, secret: str) -> bool:
    # 检查时间戳 (防止重放)
    if abs(time.time() - int(timestamp)) > 300:  # 5 分钟窗口
        return False

    # 计算期望签名
    message = f"{timestamp}.{payload.decode()}"
    expected = hmac.new(
        secret.encode(),
        message.encode(),
        hashlib.sha256
    ).hexdigest()

    # 比较签名
    provided = signature.replace("sha256=", "")
    return hmac.compare_digest(expected, provided)
```

### Webhook 负载格式

```json
{
  "id": "evt_xxx",
  "type": "user.login",
  "created_at": "2024-01-01T00:00:00Z",
  "data": {
    "user_id": "usr_xxx",
    "email": "user@example.com",
    "ip_address": "203.0.113.1",
    "user_agent": "Mozilla/5.0...",
    "method": "password"
  }
}
```

---

## 错误处理

### HTTP 错误码

| HTTP 状态码 | 业务错误码 | 说明 |
|-------------|------------|------|
| 400 | 4010003 | 请求参数无效 |
| 401 | 4020001 | 凭证无效 |
| 401 | 4020002 | 令牌过期 |
| 403 | 4030001 | 权限不足 |
| 404 | 4010001 | 用户不存在 |
| 409 | 4010002 | 用户已存在 |
| 429 | 4020020 | 请求过于频繁 |

### 错误响应格式

```json
{
  "error": {
    "code": 4020001,
    "message": "Invalid credentials",
    "details": {
      "field": "password",
      "reason": "incorrect"
    }
  }
}
```

### 前端错误处理

```typescript
async function handleApiError(response: Response) {
  if (response.ok) return;

  const error = await response.json();
  const code = error.error?.code;

  switch (code) {
    case 4020001:  // 凭证无效
      showError('邮箱或密码错误');
      break;
    case 4020002:  // 令牌过期
      await authManager.refreshTokens();
      break;
    case 4020008:  // 需要 MFA
      showMfaPrompt();
      break;
    case 4020020:  // 速率限制
      showError('请求过于频繁，请稍后再试');
      break;
    case 4030001:  // 权限不足
      showError('您没有权限执行此操作');
      break;
    default:
      showError('发生未知错误');
  }
}
```

---

## 测试集成

### 测试账号

开发环境可创建测试账号：

```bash
# 创建测试用户
curl -X POST http://localhost:3000/auth/register \
  -H "Content-Type: application/json" \
  -d '{
    "email": "test@example.com",
    "password": "Test123!@#",
    "display_name": "Test User"
  }'
```

### Mock JWT

用于单元测试的 JWT 生成：

```rust
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};

fn create_test_token(user_id: &str, roles: Vec<String>) -> String {
    let claims = Claims {
        sub: user_id.to_string(),
        iss: "orthic-user".to_string(),
        aud: Some("orthic".to_string()),
        exp: (chrono::Utc::now() + chrono::Duration::hours(1)).timestamp(),
        iat: chrono::Utc::now().timestamp(),
        nbf: chrono::Utc::now().timestamp(),
        jti: format!("test_{}", uuid::Uuid::new_v4()),
        email: "test@example.com".to_string(),
        org_id: Some("org_test".to_string()),
        roles,
        sid: None,
    };

    // 使用测试密钥签名
    let test_key = include_str!("../test-keys/jwt-private.pem");
    encode(
        &Header::new(Algorithm::RS256),
        &claims,
        &EncodingKey::from_rsa_pem(test_key.as_bytes()).unwrap(),
    )
    .unwrap()
}
```

---

## 相关文档

- [API 文档](./api.md) - RESTful API 接口详情
- [gRPC 文档](./grpc.md) - gRPC API 接口详情
- [安全文档](./security.md) - 安全设计
- [架构文档](./architecture.md) - 系统架构
