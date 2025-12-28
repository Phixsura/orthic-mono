# orthic-user 服务文档

## 简介

orthic-user 是 Orthic 平台的用户认证与授权微服务，为 Dashboard 管理界面提供完整的身份管理能力。

> **注意**: orthic-user **不参与** LLM API 调用路径。LLM 请求使用 API Key，由 airlock-gateway 直接验证。

## 核心功能

| 功能 | 说明 |
|------|------|
| 用户认证 | 邮箱密码登录、JWT 令牌签发 |
| 多因素认证 (MFA) | 基于 TOTP 的两步验证 |
| 社交登录 | Google、GitHub、微信、Apple |
| 企业 SSO | OpenID Connect、SAML 2.0 |
| 组织管理 | 多租户支持、成员邀请 |
| RBAC | 基于角色的访问控制 |
| 会话管理 | 多设备登录、会话撤销 |
| 审计日志 | 认证事件追踪 |

## 快速开始

### 环境要求

- Rust 1.75+
- PostgreSQL 14+
- Redis 7+ (可选，推荐)

### 本地运行

```bash
# 1. 创建数据库
createdb orthic_user

# 2. 运行迁移
export DATABASE_URL="postgres://localhost:5432/orthic_user"
sqlx migrate run --source crates/orthic-storage/migrations

# 3. 编译
cargo build -p orthic-user

# 4. 启动 HTTP 服务
cargo run --bin orthic-user-http --features http

# 或启动 gRPC 服务
cargo run --bin orthic-user-grpc --features grpc
```

**环境变量覆盖**:
```bash
# 自定义端口
ORTHIC_USER__SERVER__PORT=3000 cargo run --bin orthic-user-http --features http
ORTHIC_USER__GRPC__PORT=50051 cargo run --bin orthic-user-grpc --features grpc
```

### Docker 运行

```bash
docker-compose up -d
```

### 健康检查

```bash
curl http://localhost:3000/health
# {"status":"ok"}
```

## 文档目录

| 文档 | 说明 |
|------|------|
| [API 文档](./api.md) | RESTful API 接口详细说明 |
| [gRPC 文档](./grpc.md) | gRPC API 接口详细说明 |
| [架构文档](./architecture.md) | 系统架构、模块设计、数据模型 |
| [数据库文档](./database.md) | 数据库设计、表结构、索引策略 |
| [安全文档](./security.md) | 安全设计、认证机制、数据保护 |
| [配置参考](./configuration.md) | 配置项详解、环境变量、最佳实践 |
| [集成指南](./integration.md) | 前后端集成、JWT 验证、API 调用 |
| [部署文档](./deployment.md) | 部署配置、Docker、Kubernetes |

## 技术栈

- **语言**: Rust (async/await with Tokio)
- **HTTP 框架**: Axum
- **数据库**: PostgreSQL (sqlx)
- **缓存**: Redis (可选)
- **认证**: JWT (RS256/HS256), Argon2id
- **可观测性**: Prometheus, OpenTelemetry

## 配置示例

```yaml
env: production

server:
  host: "0.0.0.0"
  port: 3000

database:
  url: "postgres://user:pass@localhost:5432/orthic_user"
  max_connections: 20

jwt:
  algorithm: rs256
  private_key_path: "/etc/orthic/keys/jwt-private.pem"
  public_key_path: "/etc/orthic/keys/jwt-public.pem"
  issuer: "orthic-user"
  audience: "orthic"
  access_token_ttl_secs: 3600
  refresh_token_ttl_secs: 604800

logging:
  level: info
```

## API 概览

### 认证

| 方法 | 路径 | 说明 |
|------|------|------|
| POST | /auth/register | 用户注册 |
| POST | /auth/login | 用户登录 |
| POST | /auth/logout | 用户登出 |
| POST | /auth/refresh | 刷新令牌 |
| POST | /auth/password/reset | 请求密码重置 |
| POST | /auth/mfa/verify | MFA 验证 |
| POST | /auth/mfa/enable | 启用 MFA |

### 用户

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /users/me | 获取当前用户 |
| PUT | /users/me | 更新用户信息 |
| PUT | /users/me/password | 修改密码 |
| GET | /users/me/sessions | 获取会话列表 |

### 组织

| 方法 | 路径 | 说明 |
|------|------|------|
| POST | /organizations | 创建组织 |
| GET | /organizations | 获取组织列表 |
| GET | /organizations/{id} | 获取组织详情 |
| POST | /organizations/{id}/members | 添加成员 |
| POST | /organizations/{id}/invitations | 创建邀请 |

## 安全特性

- **密码哈希**: Argon2id (memory-hard)
- **令牌签名**: RS256 (非对称) / HS256 (对称)
- **刷新令牌**: SHA-256 哈希存储，令牌家族追踪
- **MFA**: TOTP (30 秒窗口) + 恢复码
- **登录保护**: 速率限制、账号锁定
- **SAML**: XML 签名验证

## 监控指标

服务在 `/metrics` 端点暴露 Prometheus 格式指标：

```
orthic_user_login_total{method="password", result="success"}
orthic_user_http_requests_total{method="POST", path="/auth/login", status="200"}
orthic_user_http_request_duration_seconds{quantile="0.99"}
orthic_user_active_sessions_gauge
```

## 目录结构

```
crates/orthic-user/
├── src/
│   ├── bin/
│   │   ├── http.rs       # HTTP 服务入口
│   │   └── grpc.rs       # gRPC 服务入口
│   ├── lib.rs            # 库入口
│   ├── config.rs         # 配置
│   ├── adapter/          # HTTP/gRPC 适配器
│   ├── auth/             # 认证模块 (含 admin.rs)
│   ├── service/          # 业务逻辑 (含 user_admin.rs)
│   ├── rbac/             # 访问控制
│   ├── social/           # 社交登录
│   ├── sso/              # 企业 SSO
│   ├── org/              # 组织管理
│   ├── store/            # 数据访问
│   ├── notify/           # 通知服务
│   └── dto/              # 数据传输对象
├── proto/
│   └── user.proto        # gRPC 服务定义
├── Cargo.toml
└── config/
    ├── user.development.yaml
    └── user.release.yaml
```

## 服务架构

Dashboard 前端直接访问三个后端服务：

```
┌─────────────────────────────────────────────────────────────────────┐
│                      Dashboard (Web Frontend)                        │
└─────────────────────────────────────────────────────────────────────┘
        │ HTTP                  │ HTTP                  │ HTTP
        ▼                       ▼                       ▼
┌───────────────┐       ┌───────────────┐       ┌─────────────────┐
│  orthic-user  │       │orthic-console │       │ airlock-gateway │
│               │       │               │       │                 │
│  /auth/*      │       │  /api-keys/*  │       │  /v1/chat/*     │
│  /users/*     │       │  /usage/*     │       │  /v1/embeddings │
│  /orgs/*      │       │  /billing/*   │       │                 │
│  /rbac/*      │       │               │       │                 │
│               │       │               │       │                 │
│  (gRPC:50051) │◄──────│ 内部调用       │       │                 │
└───────────────┘       └───────────────┘       └─────────────────┘
```

**服务职责**:
- **orthic-user**: 用户认证、RBAC、SSO、组织管理
- **orthic-console**: API Key 管理、用量统计、计费账单
- **airlock-gateway**: LLM 请求代理

**服务间通信**: orthic-console 需要用户信息时，通过 gRPC 调用 orthic-user (内网)。

## 相关服务

| 服务 | 说明 |
|------|------|
| orthic-console | API 管理与计费服务，通过 gRPC 调用 orthic-user |
| airlock-gateway | LLM 请求代理，API Key 验证，配额计费 |
| orthic-storage | 共享数据库模型和迁移 |

## 许可证

Proprietary - Orthic Inc.
