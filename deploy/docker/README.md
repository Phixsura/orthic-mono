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
  └────────┬────────┘         └─────────────────┘          └─────────────────┘
           │ Unix Socket                │                            │
           ▼                            │                            │
  ┌─────────────────┐                   │                            │
  │    Sidecar      │                   │                            │
  │ (密钥解密服务)  │                   │                            │
  │  安全隔离容器   │                   │                            │
  └─────────────────┘                   │                            │
           │                            │                            │
           └────────────────────────────┼────────────────────────────┘
                                        │
                    ┌─────────────────┬─┴─────────────────┐
                    │                 │                   │
                    ▼                 ▼                   ▼
           ┌─────────────────┐ ┌─────────────┐  ┌─────────────────┐
           │   PostgreSQL    │ │    Redis    │  │ VictoriaMetrics │
           │     :5432       │ │    :6379    │  │     :8428       │
           └─────────────────┘ └─────────────┘  └─────────────────┘
```

### 安全架构

Decryption Sidecar 是一个安全隔离的容器，专门负责 Provider API Key 的解密：

- **Gateway 不接触明文密钥**: Gateway 只通过 Unix Socket 向 Sidecar 发送解密请求
- **进程级隔离**: Sidecar 使用 PR_SET_DUMPABLE=0 防止内存读取
- **环境变量保护**: 密钥读取后立即从环境变量中清除
- **内存锁定**: 使用 mlock() 防止密钥被交换到磁盘
- **最小权限**: 容器运行时无特权、无 capabilities、只读文件系统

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

## 安全加固

### 容器安全配置

所有应用容器默认启用以下安全配置：

| 配置项 | 说明 | 防护目标 |
|--------|------|----------|
| `cap_drop: ALL` | 移除所有 Linux capabilities | 防止容器内提权 |
| `read_only: true` | 只读根文件系统 | 防止容器内写入恶意文件 |
| `no-new-privileges` | 禁止通过 setuid 等方式提权 | 防止权限提升攻击 |
| `tmpfs` | 临时文件使用内存文件系统 | 防止临时文件被持久化 |

### Decryption Sidecar 特有安全措施

| 措施 | 平台支持 | 说明 |
|------|----------|------|
| PR_SET_DUMPABLE=0 | Linux (x86, x64, arm64, 麒麟, UOS, openEuler) | 阻止 /proc/[pid]/mem 和 /proc/[pid]/environ 访问 |
| 环境变量清除 | 所有平台 | 密钥读取后立即从环境变量中删除 |
| mlock() | Linux, macOS, FreeBSD | 锁定内存防止交换到磁盘 |
| VirtualLock() | Windows | Windows 平台的内存锁定 |
| RLIMIT_CORE=0 | Unix | 禁用 core dump |

### 验证安全配置

```bash
# 检查 Sidecar 日志，应显示 "Security hardening verified"
docker logs orthic-decryption-sidecar | grep -i security

# 尝试读取 Sidecar 环境变量（应失败或不包含 ENCRYPTION_KEY）
docker exec orthic-decryption-sidecar cat /proc/1/environ

# 检查容器 capabilities（应为空）
docker exec orthic-gateway cat /proc/1/status | grep Cap
```

### 不同部署方式的安全对比

| 功能 | Docker Compose | Kubernetes | 二进制部署 |
|------|----------------|------------|-----------|
| 容器隔离 | ✓ | ✓ | ✗ |
| Seccomp Profile | Docker 默认 | RuntimeDefault | 需手动配置 |
| 只读文件系统 | ✓ | ✓ | ✗ |
| Capabilities 限制 | ✓ | ✓ | ✗ |
| PR_SET_DUMPABLE | ✓ | ✓ | ✓ (代码内置) |
| 环境变量清除 | ✓ | ✓ | ✓ (代码内置) |
| mlock | ✓ | ✓ | ✓ (代码内置) |

### 二进制部署安全建议

如果使用二进制直接部署（非容器），请确保：

1. **运行用户**: 使用专用非特权用户运行服务
   ```bash
   useradd -r -s /bin/false orthic
   sudo -u orthic ./decryption-sidecar
   ```

2. **文件权限**: 限制配置文件和密钥文件权限
   ```bash
   chmod 600 /etc/orthic/sidecar.toml
   chown orthic:orthic /etc/orthic/sidecar.toml
   ```

3. **系统加固**: 启用 SELinux/AppArmor
   ```bash
   # SELinux (RHEL/CentOS)
   semanage fcontext -a -t orthic_exec_t '/opt/orthic/bin(/.*)?'

   # AppArmor (Ubuntu/Debian)
   # 创建 /etc/apparmor.d/opt.orthic.decryption-sidecar
   ```

4. **Systemd 服务**: 使用 systemd 的安全特性
   ```ini
   [Service]
   User=orthic
   Group=orthic
   NoNewPrivileges=yes
   ProtectSystem=strict
   ProtectHome=yes
   PrivateTmp=yes
   ReadOnlyPaths=/
   ReadWritePaths=/var/run/sidecar
   ```

5. **环境变量**: 避免在命令行或 shell 配置中暴露密钥
   ```bash
   # 不推荐（会记录在 shell history 中）
   ENCRYPTION_KEY=xxx ./decryption-sidecar

   # 推荐（使用 envfile）
   ./decryption-sidecar --config /etc/orthic/sidecar.toml
   ```

## 故障排除

### Sidecar 无法启动

```bash
# 检查日志
docker logs orthic-decryption-sidecar

# 常见问题：
# 1. ENCRYPTION_KEY 未设置 -> 检查 .env 文件
# 2. Socket 目录权限 -> 检查 /var/run/sidecar 权限
# 3. mlock 失败 -> 非致命，日志中会有警告
```

### Gateway 无法连接 Sidecar

```bash
# 检查 socket 是否存在
docker exec orthic-gateway ls -la /var/run/sidecar/

# 检查 gateway 日志
docker logs orthic-gateway | grep sidecar
```

### 安全验证失败

```bash
# 如果看到 "Security hardening may not be effective"
# 可能原因：
# 1. 旧版本镜像 -> 重新构建镜像
# 2. 某些容器运行时限制 -> 检查运行时配置
```
