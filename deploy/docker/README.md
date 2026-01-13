# Orthic Private Deployment

基于 Docker Compose 的私有化部署方案。

## 架构

```
                    ┌─────────────────────────────────────────────┐
                    │              Nginx Gateway                   │
                    │            (80/443 端口)                     │
                    └─────────────────────────────────────────────┘
                                        │
           ┌────────────────────────────┼────────────────────────────┐
           │                            │                            │
           ▼                            ▼                            ▼
        /v1/*                     /api/iam/*                   /api/admin/*
  (OpenAI 兼容 API)          (身份与访问管理)                 (管理控制台)
           │                            │                            │
           ▼                            ▼                            ▼
  ┌─────────────────┐         ┌─────────────────┐          ┌─────────────────┐
  │ orthic-gateway  │         │  orthic-user    │          │ orthic-console  │
  │    (LLM代理)    │         │     (IAM)       │          │    (Admin)      │
  │     :8080       │         │     :3000       │          │     :3002       │
  └─────────────────┘         └─────────────────┘          └─────────────────┘
           │                          │                              │
           └──────────────────────────┼──────────────────────────────┘
                                      │
                    ┌─────────────────┴─────────────────┐
                    │                                   │
                    ▼                                   ▼
           ┌─────────────────┐                 ┌─────────────────┐
           │   PostgreSQL    │                 │     Redis       │
           │     :5432       │                 │     :6379       │
           └─────────────────┘                 └─────────────────┘
```

## 快速开始

### 1. 准备配置

```bash
# 复制环境配置
cp .env.example .env

# 编辑配置文件，设置安全的密码和密钥
vim .env
```

### 2. 生成密钥

```bash
# 生成加密密钥
echo "ENCRYPTION_KEY=$(openssl rand -hex 32)" >> .env

# 生成 JWT 密钥
echo "JWT_SECRET=$(openssl rand -hex 64)" >> .env
```

### 3. 准备 SSL 证书

```bash
# 创建 SSL 目录
mkdir -p ssl

# 生成自签名证书（仅用于测试）
openssl req -x509 -nodes -days 365 -newkey rsa:2048 \
  -keyout ssl/server.key \
  -out ssl/server.crt \
  -subj "/CN=orthic.local"

# 生产环境请使用真实证书（Let's Encrypt 或企业 CA）
```

### 4. 启动服务

```bash
# 拉取镜像并启动
docker-compose up -d

# 查看日志
docker-compose logs -f

# 检查服务状态
docker-compose ps
```

### 5. 运行数据库迁移

```bash
# 迁移会自动运行，也可以手动执行
docker-compose run --rm migrate
```

## API 路由

按职责划分为三个域：

### LLM Gateway (`/v1/*`) - OpenAI 兼容 API

| 路径 | 说明 |
|------|------|
| `POST /v1/chat/completions` | LLM 聊天请求（支持流式） |
| `GET /v1/models` | 获取可用模型列表 |

### IAM (`/api/iam/*`) - 身份与访问管理

| 路径 | 说明 |
|------|------|
| `/api/iam/auth/login` | 用户登录 |
| `/api/iam/auth/register` | 用户注册 |
| `/api/iam/auth/logout` | 用户登出 |
| `/api/iam/auth/refresh` | 刷新 Token |
| `/api/iam/auth/mfa/*` | MFA 管理 |
| `/api/iam/users/*` | 用户管理 |
| `/api/iam/organizations/*` | 组织管理 |
| `/api/iam/workspaces/*` | 工作空间管理 |

### Admin (`/api/admin/*`) - 管理控制台

| 路径 | 说明 |
|------|------|
| `/api/admin/keys/*` | API Key 管理 |
| `/api/admin/providers/*` | Provider 管理 |
| `/api/admin/routes/*` | Route 管理 |
| `/api/admin/usage/*` | 用量统计 |
| `/api/admin/credits/*` | 积分管理 |
| `/api/admin/billing/*` | 账单管理 |
| `/api/admin/chat-logs/*` | 聊天日志 |
| `/api/admin/pii-rules/*` | PII 规则 |
| `/api/admin/settings/*` | 系统设置 |
| `/api/admin/webhooks/*` | Webhook 管理 |

### 其他

| 路径 | 说明 |
|------|------|
| `/health` | 网关健康检查 |

> **注意**: OpenAPI 文档端点 (`/api/docs/*`) 默认关闭。如需在开发环境启用，请编辑 `nginx-gateway.conf` 取消相关注释。

## 环境变量说明

| 变量 | 必填 | 说明 |
|------|------|------|
| `POSTGRES_PASSWORD` | 是 | PostgreSQL 密码 |
| `ENCRYPTION_KEY` | 是 | API Key 加密密钥（256-bit hex） |
| `JWT_SECRET` | 是 | JWT 签名密钥 |
| `REDIS_PASSWORD` | 否 | Redis 密码（默认 orthic123） |
| `LOG_LEVEL` | 否 | 日志级别（默认 info） |

## 运维命令

```bash
# 查看服务状态
docker-compose ps

# 查看日志
docker-compose logs -f orthic-gateway
docker-compose logs -f orthic-user
docker-compose logs -f orthic-console

# 重启服务
docker-compose restart orthic-gateway

# 更新服务
docker-compose pull
docker-compose up -d

# 停止服务
docker-compose down

# 完全清理（包括数据）
docker-compose down -v
```

## 生产环境建议

1. **SSL 证书**: 使用 Let's Encrypt 或企业 CA 签发的证书
2. **密钥管理**: 使用密钥管理服务（如 HashiCorp Vault）管理敏感配置
3. **备份**: 定期备份 PostgreSQL 数据
4. **监控**: 接入 Prometheus/Grafana 监控
5. **日志**: 配置日志收集（ELK/Loki）
6. **限流**: 根据实际负载调整 Nginx 限流配置
7. **高可用**: 考虑使用外部 PostgreSQL 和 Redis 集群
