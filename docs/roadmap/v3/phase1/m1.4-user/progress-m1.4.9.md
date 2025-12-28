# M1.4.9 HTTP/gRPC 服务层 进度

> Phase 1 / Milestone 1.4.9 / HTTP REST API + gRPC 服务

## 当前状态: **P1 完成**

---

## 概述

M1.4.9 实现 orthic-user 的 HTTP 和 gRPC 服务层，提供 RESTful API 和 gRPC 端点供 orthic-admin 调用。

### 完成项 (P0 + P1)

| 任务 | 状态 | 备注 |
|------|------|------|
| HTTP 模块结构 | ✅ | `src/http/mod.rs` + 子模块 |
| Health/Ready 端点 | ✅ | `/health`, `/ready` |
| Auth 路由 | ✅ | `/auth/*` (8 个端点) |
| Users 路由 | ✅ | `/users/*` (5 个端点) |
| 请求提取器 | ✅ | AuthUser, ClientIp, UserAgent, OptionalAuthUser |
| 错误响应映射 | ✅ | ApiError + From impls |
| AppState 定义 | ✅ | 泛型状态容器 |
| Auth 中间件 | ✅ | `auth_middleware` + `require_auth_middleware` |
| Metrics 端点 | ✅ | `/metrics` (Prometheus 格式) |
| gRPC Proto 定义 | ✅ | `proto/user.proto` |
| gRPC 服务实现 | ✅ | `UserServiceImpl` (15 个 RPC) |

### 待完成项 (P2)

| 任务 | 状态 | 优先级 | 备注 |
|------|------|--------|------|
| API 文档 (OpenAPI) | ⏳ | P2 | Swagger/ReDoc |

---

## 文件结构

```
crates/orthic-user/
├── build.rs           # Proto 编译脚本
├── proto/
│   └── user.proto     # gRPC 服务定义
└── src/
    ├── http/
    │   ├── mod.rs          # AppState, build_router, HttpConfig
    │   ├── auth.rs         # 认证端点 (login, logout, refresh, mfa, password reset)
    │   ├── users.rs        # 用户端点 (profile, password, sessions)
    │   ├── health.rs       # Health/Ready 端点
    │   ├── error.rs        # ApiError + From impls
    │   ├── extract.rs      # 请求提取器 (AuthUser, ClientIp, UserAgent)
    │   ├── middleware.rs   # JWT 验证中间件
    │   └── metrics.rs      # Prometheus metrics 端点
    └── grpc/
        ├── mod.rs          # GrpcState, UserServiceServer 导出
        ├── service.rs      # UserServiceImpl 实现
        └── gen/            # 生成的 protobuf 代码
            └── orthic.user.v1.rs
```

---

## HTTP API 端点

### 认证 API (`/auth/*`)

| 方法 | 路径 | 说明 | 状态 |
|------|------|------|------|
| POST | `/auth/login` | 密码登录 | ✅ |
| POST | `/auth/logout` | 登出 | ✅ |
| POST | `/auth/refresh` | 刷新 Token | ✅ |
| POST | `/auth/password/reset` | 请求密码重置 | ✅ |
| POST | `/auth/password/reset/confirm` | 确认密码重置 | ✅ |
| POST | `/auth/mfa/verify` | 验证 MFA 码 | ✅ |
| POST | `/auth/mfa/enable` | 启用 MFA (获取 secret) | ✅ |
| POST | `/auth/mfa/disable` | 禁用 MFA | ✅ |

### 用户 API (`/users/*`)

| 方法 | 路径 | 说明 | 状态 |
|------|------|------|------|
| GET | `/users/me` | 获取当前用户 | ✅ |
| PUT | `/users/me` | 更新用户资料 | ✅ |
| PUT | `/users/me/password` | 修改密码 | ✅ |
| GET | `/users/me/sessions` | 会话列表 | ✅ |
| DELETE | `/users/me/sessions/:id` | 撤销会话 | ✅ |

### 健康检查 & 监控

| 方法 | 路径 | 说明 | 状态 |
|------|------|------|------|
| GET | `/health` | 服务存活检查 | ✅ |
| GET | `/ready` | 服务就绪检查 | ✅ |
| GET | `/metrics` | Prometheus 指标 | ✅ |

---

## gRPC 服务

### Proto 定义 (`proto/user.proto`)

```protobuf
package orthic.user.v1;

service UserService {
  // Authentication
  rpc Login(LoginRequest) returns (LoginResponse);
  rpc Logout(LogoutRequest) returns (LogoutResponse);
  rpc RefreshToken(RefreshTokenRequest) returns (RefreshTokenResponse);

  // MFA
  rpc VerifyMfa(VerifyMfaRequest) returns (VerifyMfaResponse);
  rpc EnableMfa(EnableMfaRequest) returns (EnableMfaResponse);
  rpc DisableMfa(DisableMfaRequest) returns (DisableMfaResponse);

  // Password Reset
  rpc RequestPasswordReset(...) returns (...);
  rpc ConfirmPasswordReset(...) returns (...);

  // User Profile
  rpc GetProfile(...) returns (...);
  rpc UpdateProfile(...) returns (...);
  rpc ChangePassword(...) returns (...);

  // Sessions
  rpc ListSessions(...) returns (...);
  rpc RevokeSession(...) returns (...);

  // User Management (Admin)
  rpc GetUser(...) returns (...);
  rpc ListUsers(...) returns (...);
  rpc CreateUser(...) returns (...);
  rpc UpdateUser(...) returns (...);
  rpc DeleteUser(...) returns (...);
}
```

### 使用方式

```rust
use orthic_user::grpc::{GrpcState, UserServiceServer};

// 创建 gRPC 状态
let state = GrpcState::new(
    jwt_service,
    user_store,
    session_store,
    org_store,
    mfa_token_store,
    session_service,
    login_service,
    mfa_service,
    reset_service,
);

// 获取 tonic 服务
let server = state.into_server();

// 使用 tonic 运行
tonic::transport::Server::builder()
    .add_service(server)
    .serve(addr)
    .await?;
```

---

## 依赖添加

```toml
# Cargo.toml
[dependencies]
# HTTP
axum = { version = "0.8", optional = true }
tower = { version = "0.5", optional = true }
tower-http = { version = "0.6", features = ["cors", "trace"], optional = true }
http = { version = "1.0", optional = true }
metrics = { version = "0.24", optional = true }
metrics-exporter-prometheus = { version = "0.16", optional = true }

# gRPC
tonic = { version = "0.12", optional = true }
prost = { version = "0.13", optional = true }
prost-types = { version = "0.13", optional = true }

[build-dependencies]
tonic-build = { version = "0.12", optional = true }

[features]
http = ["dep:axum", "dep:tower", "dep:tower-http", "dep:http", "dep:metrics", "dep:metrics-exporter-prometheus"]
grpc = ["dep:tonic", "dep:prost", "dep:prost-types", "dep:tonic-build"]
full = ["redis", "oauth", "oidc", "email", "sms", "http", "grpc"]
```

---

## 测试

### 编译测试

```bash
cargo check -p orthic-user --features http
# ✅ 通过

cargo check -p orthic-user --features grpc
# ✅ 通过

cargo test -p orthic-user --features grpc
# ✅ 所有测试通过
```

---

## 下一步

1. **P2: OpenAPI 文档** - 自动生成 API 文档

---

*最后更新: 2025-12-25*
