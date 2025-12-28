# orthic-console

统一管理控制台后端 - API Key、用量统计、计费管理

## 简介

orthic-console 是 Orthic 平台的统一管理控制台后端服务，提供 API Key 管理、端点配置、用量统计、计费账单等功能。作为 Dashboard 的核心后端，与 orthic-user (认证服务) 和 airlock-gateway (LLM 代理) 协同工作。

> **注意**: 管理 API 从 airlock-gateway 迁移至此服务，gateway 专注于高性能代理。

## 核心功能

| 功能 | 说明 |
|------|------|
| API Key 管理 | 创建、查看、轮换、撤销 API Key |
| Endpoint 管理 | 配置 LLM 模型端点及配额 |
| Provider 管理 | 管理 LLM 提供商 (平台/BYOK) |
| 用量统计 | Token 用量、请求统计、实时监控 |
| 计费管理 | 额度充值、费用统计、账单生成 |
| Webhook | 事件通知配置 |

## 系统架构

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         Dashboard (Web Frontend)                         │
└─────────────────────────────────────────────────────────────────────────┘
        │                       │                       │
        ▼                       ▼                       ▼
┌───────────────────┐   ┌───────────────────┐   ┌───────────────────────┐
│   orthic-user     │   │  orthic-console   │   │   airlock-gateway     │
│   (HTTP:3001)     │   │   (HTTP:3002)     │   │     (HTTP:8080)       │
│   (gRPC:50051)    │   │                   │   │                       │
│                   │   │  API Key/用量/计费 │   │  LLM 请求代理 (只读)  │
│  认证/RBAC/SSO    │◄──│                   │   │                       │
│  组织/用户管理    │   │                   │   │                       │
└───────────────────┘   └───────────────────┘   └───────────────────────┘
                                 │                       │
                                 └───────────┬───────────┘
                                             ▼
                                    ┌───────────────┐
                                    │  PostgreSQL   │
                                    │  (共享数据库)  │
                                    └───────────────┘
```

### 服务职责

| 服务 | 职责 |
|------|------|
| orthic-user | 认证、RBAC、SSO、组织管理 |
| orthic-console | API Key、Endpoint、Provider、用量、计费 |
| airlock-gateway | LLM 代理转发、配额执行、用量记录 (只读配置) |

## 快速开始

### 环境要求

- Rust 1.75+
- PostgreSQL 14+ (与 airlock-gateway 共享)

### 编译

```bash
cargo build -p orthic-console
```

### 运行

```bash
DATABASE_URL="postgres://localhost:5432/airlock" \
JWT_SECRET="shared-with-orthic-user" \
./target/release/orthic-console
```

### 健康检查

```bash
curl http://localhost:3002/health
# {"status":"ok"}
```

## API 端点

### API Key 管理

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /api/keys | 列出 API Keys |
| POST | /api/keys | 创建 API Key |
| GET | /api/keys/:id | 获取详情 |
| PATCH | /api/keys/:id | 更新 |
| DELETE | /api/keys/:id | 撤销 |
| POST | /api/keys/:id/rotate | 轮换密钥 |

### Endpoint 管理

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /api/endpoints | 列出 Endpoints |
| POST | /api/endpoints | 创建 |
| GET | /api/endpoints/:id | 获取详情 |
| PATCH | /api/endpoints/:id | 更新 |
| DELETE | /api/endpoints/:id | 删除 |

### Provider 管理

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /api/providers | 列出 Providers |
| POST | /api/providers | 创建 (BYOK) |
| GET | /api/providers/:id | 获取详情 |
| PATCH | /api/providers/:id | 更新 |
| DELETE | /api/providers/:id | 删除 |

### 用量统计

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /api/usage | 用量概览 |
| GET | /api/usage/by-endpoint | 按 Endpoint 统计 |
| GET | /api/usage/by-key | 按 API Key 统计 |
| GET | /api/usage/realtime | 实时用量 |

### 计费管理

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /api/credits | 获取额度 |
| POST | /api/credits/recharge | 充值 |
| GET | /api/billing/invoices | 账单列表 |
| GET | /api/billing/invoices/:id | 账单详情 |
| GET | /api/billing/invoices/:id/pdf | 下载 PDF |

### Webhook 管理

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | /api/webhooks | 列出 Webhooks |
| POST | /api/webhooks | 创建 |
| PATCH | /api/webhooks/:id | 更新 |
| DELETE | /api/webhooks/:id | 删除 |
| POST | /api/webhooks/:id/test | 测试 |

## 配置

### 环境变量

```bash
# 服务器
CONSOLE_SERVER__HOST=0.0.0.0
CONSOLE_SERVER__PORT=3002

# 数据库 (与 gateway 共享)
DATABASE_URL=postgres://localhost:5432/airlock

# JWT (与 orthic-user 共享密钥)
JWT_SECRET=your-shared-secret

# 日志
RUST_LOG=info
```

### 配置文件

```yaml
# config/console.yaml
server:
  host: "0.0.0.0"
  port: 3002

database:
  url: "postgres://localhost:5432/airlock"
  max_connections: 20

jwt:
  secret: "your-shared-secret"
  # 或使用公钥验证
  public_key_path: "/path/to/public.pem"

webhook:
  enabled: true
  retry_count: 3
```

## 目录结构

```
crates/orthic-console/
├── src/
│   ├── main.rs              # 服务入口
│   ├── config.rs            # 配置管理
│   ├── api/                 # HTTP 处理器
│   │   ├── keys.rs
│   │   ├── endpoints.rs
│   │   ├── providers.rs
│   │   ├── usage.rs
│   │   ├── billing.rs
│   │   └── webhooks.rs
│   ├── service/             # 业务服务
│   ├── middleware/          # 中间件
│   └── dto/                 # 数据传输对象
└── config/
```

## 依赖关系

```
orthic-console
├── orthic-storage      # 数据存储 (共享 gateway 的表)
├── orthic-common       # 公共类型
├── orthic-telemetry    # 可观测性
├── orthic-settings     # 配置管理
├── axum                # HTTP 框架
├── sqlx                # 数据库
└── jsonwebtoken        # JWT 验证
```

## 相关文档

- [架构设计](./architecture.md)
- [API 文档](./api.md)

## 相关服务

| 服务 | 说明 |
|------|------|
| [orthic-user](../orthic-user/README.md) | 用户认证服务 |
| [airlock-gateway](../airlock-gateway/README.md) | LLM 代理网关 |
| [orthic-storage](../orthic-storage/README.md) | 数据存储层 |
