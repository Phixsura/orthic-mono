# orthic-user 部署文档

## 概述

本文档介绍 orthic-user 服务的部署方式，包括本地开发、Docker 容器化和 Kubernetes 生产部署。

---

## 系统要求

### 最低要求

| 组件 | 要求 |
|------|------|
| CPU | 2 核 |
| 内存 | 1 GB |
| 磁盘 | 10 GB |
| Rust | 1.75+ |
| PostgreSQL | 14+ |

### 推荐配置 (生产)

| 组件 | 要求 |
|------|------|
| CPU | 4 核 |
| 内存 | 4 GB |
| 磁盘 | 50 GB SSD |
| PostgreSQL | 15+ (主从复制) |
| Redis | 7+ (可选，用于缓存) |

### 依赖服务

| 服务 | 用途 | 必需 |
|------|------|------|
| PostgreSQL | 用户数据存储 | 是 |
| Redis | 会话缓存、令牌黑名单 | 否 (推荐) |
| SMTP 服务器 | 邮件通知 | 否 |
| SMS 服务 | 短信验证 | 否 |

---

## 配置说明

### 配置加载优先级

1. 环境变量 (`USER_*` 前缀)
2. 配置文件 (`--config` 参数或 `USER_CONFIG` 环境变量)
3. 内置默认配置

### 配置文件格式

支持 YAML 和 TOML 格式。

#### 完整配置示例 (YAML)

```yaml
# config/user.yaml

# 环境标识
env: production

# 服务器配置
server:
  host: "0.0.0.0"
  port: 3000

# 数据库配置
database:
  url: "postgres://user:password@localhost:5432/orthic_user"
  max_connections: 20
  min_connections: 5
  acquire_timeout_secs: 30
  idle_timeout_secs: 600

# JWT 配置
jwt:
  # 算法: hs256 (对称) 或 rs256 (非对称)
  algorithm: rs256

  # HS256 密钥 (至少 32 字节)
  # secret: "your-super-secret-key-at-least-32-bytes"

  # RS256 密钥对
  private_key_path: "/etc/orthic/keys/jwt-private.pem"
  public_key_path: "/etc/orthic/keys/jwt-public.pem"

  # 令牌签发者
  issuer: "orthic-user"
  # 令牌受众
  audience: "orthic"

  # Access Token 有效期 (秒)
  access_token_ttl_secs: 3600      # 1 小时
  # Refresh Token 有效期 (秒)
  refresh_token_ttl_secs: 604800   # 7 天

# 会话配置
session:
  # 每用户最大会话数
  max_sessions_per_user: 10
  # 会话 TTL (秒)
  ttl_secs: 2592000               # 30 天

# Redis 配置 (可选)
redis:
  url: "redis://localhost:6379"
  pool_size: 10
  # 连接超时 (毫秒)
  connect_timeout_ms: 5000

# 邮件配置 (可选)
email:
  smtp_host: "smtp.example.com"
  smtp_port: 587
  smtp_username: "noreply@example.com"
  smtp_password: "smtp-password"
  from_address: "Orthic <noreply@example.com>"
  use_tls: true

# 短信配置 (可选)
sms:
  # 提供商: twilio, aliyun
  provider: "twilio"
  account_sid: "ACxxxxx"
  auth_token: "your-auth-token"
  from_number: "+14155551234"

# 社交登录配置 (可选)
oauth:
  google:
    client_id: "xxx.apps.googleusercontent.com"
    client_secret: "GOCSPX-xxx"
    redirect_uri: "https://app.example.com/auth/social/google/callback"

  github:
    client_id: "Iv1.xxx"
    client_secret: "xxx"
    redirect_uri: "https://app.example.com/auth/social/github/callback"

# 日志配置
logging:
  level: "info"                   # debug, info, warn, error
  format: "json"                  # json, pretty

# 安全配置
security:
  # 密码策略
  password_min_length: 8
  password_require_uppercase: true
  password_require_lowercase: true
  password_require_number: true
  password_require_special: false

  # 登录保护
  max_login_attempts: 5
  lockout_duration_secs: 900      # 15 分钟

  # 密码重置令牌有效期 (秒)
  reset_token_ttl_secs: 3600      # 1 小时

  # MFA 配置
  mfa_issuer: "Orthic"
  mfa_recovery_codes_count: 10
```

### 环境变量

所有配置项可通过环境变量覆盖，格式为 `USER__SECTION__KEY`（双下划线分隔）。

```bash
# 数据库
export USER__DATABASE__URL="postgres://user:pass@localhost:5432/orthic_user"
export USER__DATABASE__MAX_CONNECTIONS=20

# JWT
export USER__JWT__ALGORITHM="rs256"
export USER__JWT__PRIVATE_KEY_PATH="/etc/orthic/keys/jwt-private.pem"
export USER__JWT__PUBLIC_KEY_PATH="/etc/orthic/keys/jwt-public.pem"
export USER__JWT__ISSUER="orthic-user"
export USER__JWT__ACCESS_TOKEN_TTL_SECS=3600

# 服务器
export USER__SERVER__HOST="0.0.0.0"
export USER__SERVER__PORT=3000

# Redis
export USER__REDIS__URL="redis://localhost:6379"

# 日志
export USER__LOGGING__LEVEL="info"
```

---

## 密钥管理

### 生成 RS256 密钥对

```bash
# 生成私钥 (2048 位)
openssl genrsa -out jwt-private.pem 2048

# 从私钥导出公钥
openssl rsa -in jwt-private.pem -pubout -out jwt-public.pem

# 设置权限
chmod 600 jwt-private.pem
chmod 644 jwt-public.pem
```

### 生成 HS256 密钥

```bash
# 生成 32 字节随机密钥
openssl rand -base64 32 > jwt-secret.txt

# 或者使用 hex 格式
openssl rand -hex 32
```

### 密钥轮换

1. 生成新密钥对
2. 更新配置指向新密钥
3. 重启服务
4. 旧令牌将在过期后失效（或使用 JWKS 支持多密钥）

---

## 数据库设置

### 创建数据库

```bash
# 创建数据库
createdb orthic_user

# 或使用 psql
psql -U postgres -c "CREATE DATABASE orthic_user;"
```

### 运行迁移

迁移文件位于 `crates/orthic-storage/migrations/`。

```bash
# 使用 sqlx-cli 运行迁移
export DATABASE_URL="postgres://user:pass@localhost:5432/orthic_user"
sqlx migrate run --source crates/orthic-storage/migrations
```

### 主要表结构

迁移会创建以下表：

- `users` - 用户账号
- `user_passwords` - 密码哈希
- `user_sessions` - 用户会话
- `organizations` - 组织
- `organization_members` - 组织成员
- `organization_invitations` - 邀请
- `roles` - 角色定义
- `permissions` - 权限定义
- `role_permissions` - 角色权限映射
- `role_assignments` - 用户角色分配
- `social_accounts` - 社交账号关联
- `identity_providers` - SSO 身份提供商
- `auth_audit_logs` - 审计日志

---

## 本地开发

### 1. 安装依赖

```bash
# macOS
brew install postgresql@16 redis

# Ubuntu/Debian
sudo apt install postgresql-16 redis-server
```

### 2. 启动服务

```bash
# 启动 PostgreSQL
brew services start postgresql@16
# 或
sudo systemctl start postgresql

# 启动 Redis (可选)
brew services start redis
# 或
sudo systemctl start redis
```

### 3. 初始化数据库

```bash
# 创建数据库
createdb orthic_user

# 运行迁移
export DATABASE_URL="postgres://localhost:5432/orthic_user"
sqlx migrate run --source crates/orthic-storage/migrations
```

### 4. 配置文件

创建 `config/user.development.yaml`:

```yaml
env: development

server:
  host: "127.0.0.1"
  port: 3000

database:
  url: "postgres://localhost:5432/orthic_user"
  max_connections: 5

jwt:
  algorithm: hs256
  secret: "development-secret-key-at-least-32-bytes-long"
  issuer: "orthic-user-dev"
  audience: "orthic"
  access_token_ttl_secs: 3600
  refresh_token_ttl_secs: 604800

logging:
  level: debug
```

### 5. 编译运行

orthic-user 提供两个独立的服务入口：HTTP 和 gRPC。

```bash
# 开发模式编译
cargo build -p orthic-user

# 启动 HTTP 服务 (RESTful API)
cargo run --bin orthic-user-http --features http

# 启动 gRPC 服务 (供 orthic-admin 调用)
cargo run --bin orthic-user-grpc --features grpc

# 使用环境变量覆盖配置
ORTHIC_USER__SERVER__PORT=3000 cargo run --bin orthic-user-http --features http
ORTHIC_USER__GRPC__PORT=50051 cargo run --bin orthic-user-grpc --features grpc
```

**Feature 说明**:
| Feature | 说明 |
|---------|------|
| `http` | 启用 HTTP/REST API 服务 (Axum) |
| `grpc` | 启用 gRPC 服务 (Tonic) |
| `redis` | 启用 Redis 缓存支持 |
| `oauth` | 启用 OAuth 2.0 社交登录 |
| `email` | 启用 SMTP 邮件发送 |
| `sms` | 启用短信服务 (Twilio/Aliyun) |
| `full` | 启用所有功能 |

### 6. 验证

```bash
# 健康检查
curl http://localhost:3000/health
# {"status":"ok"}

# 就绪检查
curl http://localhost:3000/ready
# {"status":"ready","database":"connected"}
```

---

## Docker 部署

### Dockerfile

```dockerfile
# Dockerfile
FROM rust:1.75-slim-bookworm AS builder

WORKDIR /app

# 安装依赖
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# 复制源码
COPY . .

# 编译
RUN cargo build --release -p orthic-user --features "http,redis,oauth,email"

# 运行时镜像
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# 复制二进制
COPY --from=builder /app/target/release/orthic-user /app/orthic-user

# 创建非 root 用户
RUN useradd -r -s /bin/false orthic
USER orthic

# 暴露端口
EXPOSE 3000

# 健康检查
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:3000/health || exit 1

# 启动命令
ENTRYPOINT ["/app/orthic-user"]
```

### docker-compose.yml

```yaml
version: '3.8'

services:
  orthic-user:
    build:
      context: .
      dockerfile: Dockerfile
    ports:
      - "3000:3000"
    environment:
      - USER__DATABASE__URL=postgres://postgres:postgres@postgres:5432/orthic_user
      - USER__REDIS__URL=redis://redis:6379
      - USER__JWT__ALGORITHM=hs256
      - USER__JWT__SECRET=${JWT_SECRET}
      - USER__SERVER__HOST=0.0.0.0
      - USER__SERVER__PORT=3000
      - USER__LOGGING__LEVEL=info
    depends_on:
      postgres:
        condition: service_healthy
      redis:
        condition: service_started
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:3000/health"]
      interval: 30s
      timeout: 5s
      retries: 3
    restart: unless-stopped

  postgres:
    image: postgres:16-alpine
    environment:
      - POSTGRES_USER=postgres
      - POSTGRES_PASSWORD=postgres
      - POSTGRES_DB=orthic_user
    volumes:
      - postgres_data:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U postgres"]
      interval: 10s
      timeout: 5s
      retries: 5

  redis:
    image: redis:7-alpine
    volumes:
      - redis_data:/data
    command: redis-server --appendonly yes

volumes:
  postgres_data:
  redis_data:
```

### 启动

```bash
# 设置密钥
export JWT_SECRET=$(openssl rand -base64 32)

# 构建并启动
docker-compose up -d

# 运行迁移 (首次)
docker-compose exec orthic-user /app/migrate

# 查看日志
docker-compose logs -f orthic-user
```

---

## Kubernetes 部署

### 命名空间和配置

```yaml
# namespace.yaml
apiVersion: v1
kind: Namespace
metadata:
  name: orthic
---
# configmap.yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: orthic-user-config
  namespace: orthic
data:
  USER__SERVER__HOST: "0.0.0.0"
  USER__SERVER__PORT: "3000"
  USER__JWT__ALGORITHM: "rs256"
  USER__JWT__ISSUER: "orthic-user"
  USER__JWT__AUDIENCE: "orthic"
  USER__JWT__ACCESS_TOKEN_TTL_SECS: "3600"
  USER__JWT__REFRESH_TOKEN_TTL_SECS: "604800"
  USER__LOGGING__LEVEL: "info"
  USER__LOGGING__FORMAT: "json"
```

### Secrets

```yaml
# secrets.yaml
apiVersion: v1
kind: Secret
metadata:
  name: orthic-user-secrets
  namespace: orthic
type: Opaque
stringData:
  DATABASE_URL: "postgres://user:password@postgres-service:5432/orthic_user"
  REDIS_URL: "redis://redis-service:6379"
  JWT_PRIVATE_KEY: |
    -----BEGIN RSA PRIVATE KEY-----
    ...
    -----END RSA PRIVATE KEY-----
  JWT_PUBLIC_KEY: |
    -----BEGIN PUBLIC KEY-----
    ...
    -----END PUBLIC KEY-----
```

### Deployment

```yaml
# deployment.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: orthic-user
  namespace: orthic
  labels:
    app: orthic-user
spec:
  replicas: 3
  selector:
    matchLabels:
      app: orthic-user
  strategy:
    type: RollingUpdate
    rollingUpdate:
      maxSurge: 1
      maxUnavailable: 0
  template:
    metadata:
      labels:
        app: orthic-user
      annotations:
        prometheus.io/scrape: "true"
        prometheus.io/port: "3000"
        prometheus.io/path: "/metrics"
    spec:
      serviceAccountName: orthic-user
      securityContext:
        runAsNonRoot: true
        runAsUser: 1000
        fsGroup: 1000
      containers:
        - name: orthic-user
          image: your-registry/orthic-user:latest
          imagePullPolicy: Always
          ports:
            - containerPort: 3000
              protocol: TCP
          envFrom:
            - configMapRef:
                name: orthic-user-config
          env:
            - name: USER__DATABASE__URL
              valueFrom:
                secretKeyRef:
                  name: orthic-user-secrets
                  key: DATABASE_URL
            - name: USER__REDIS__URL
              valueFrom:
                secretKeyRef:
                  name: orthic-user-secrets
                  key: REDIS_URL
            - name: USER__JWT__PRIVATE_KEY
              valueFrom:
                secretKeyRef:
                  name: orthic-user-secrets
                  key: JWT_PRIVATE_KEY
            - name: USER__JWT__PUBLIC_KEY
              valueFrom:
                secretKeyRef:
                  name: orthic-user-secrets
                  key: JWT_PUBLIC_KEY
          resources:
            requests:
              cpu: "250m"
              memory: "512Mi"
            limits:
              cpu: "1000m"
              memory: "1Gi"
          livenessProbe:
            httpGet:
              path: /health
              port: 3000
            initialDelaySeconds: 10
            periodSeconds: 15
            timeoutSeconds: 5
            failureThreshold: 3
          readinessProbe:
            httpGet:
              path: /ready
              port: 3000
            initialDelaySeconds: 5
            periodSeconds: 10
            timeoutSeconds: 5
            failureThreshold: 3
          volumeMounts:
            - name: tmp
              mountPath: /tmp
      volumes:
        - name: tmp
          emptyDir: {}
      affinity:
        podAntiAffinity:
          preferredDuringSchedulingIgnoredDuringExecution:
            - weight: 100
              podAffinityTerm:
                labelSelector:
                  matchLabels:
                    app: orthic-user
                topologyKey: kubernetes.io/hostname
```

### Service

```yaml
# service.yaml
apiVersion: v1
kind: Service
metadata:
  name: orthic-user
  namespace: orthic
  labels:
    app: orthic-user
spec:
  type: ClusterIP
  ports:
    - port: 3000
      targetPort: 3000
      protocol: TCP
      name: http
  selector:
    app: orthic-user
```

### Ingress

```yaml
# ingress.yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: orthic-user
  namespace: orthic
  annotations:
    kubernetes.io/ingress.class: nginx
    cert-manager.io/cluster-issuer: letsencrypt-prod
    nginx.ingress.kubernetes.io/ssl-redirect: "true"
    nginx.ingress.kubernetes.io/proxy-body-size: "10m"
spec:
  tls:
    - hosts:
        - auth.example.com
      secretName: orthic-user-tls
  rules:
    - host: auth.example.com
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: orthic-user
                port:
                  number: 3000
```

### HPA (自动扩缩容)

```yaml
# hpa.yaml
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: orthic-user
  namespace: orthic
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: orthic-user
  minReplicas: 3
  maxReplicas: 10
  metrics:
    - type: Resource
      resource:
        name: cpu
        target:
          type: Utilization
          averageUtilization: 70
    - type: Resource
      resource:
        name: memory
        target:
          type: Utilization
          averageUtilization: 80
  behavior:
    scaleUp:
      stabilizationWindowSeconds: 60
      policies:
        - type: Pods
          value: 2
          periodSeconds: 60
    scaleDown:
      stabilizationWindowSeconds: 300
      policies:
        - type: Percent
          value: 10
          periodSeconds: 60
```

### PodDisruptionBudget

```yaml
# pdb.yaml
apiVersion: policy/v1
kind: PodDisruptionBudget
metadata:
  name: orthic-user
  namespace: orthic
spec:
  minAvailable: 2
  selector:
    matchLabels:
      app: orthic-user
```

### 部署命令

```bash
# 创建命名空间
kubectl apply -f namespace.yaml

# 创建配置和密钥
kubectl apply -f configmap.yaml
kubectl apply -f secrets.yaml

# 部署应用
kubectl apply -f deployment.yaml
kubectl apply -f service.yaml
kubectl apply -f ingress.yaml
kubectl apply -f hpa.yaml
kubectl apply -f pdb.yaml

# 检查状态
kubectl -n orthic get pods
kubectl -n orthic get svc
kubectl -n orthic logs -f deployment/orthic-user
```

---

## 高可用部署

### 架构图

```
                    ┌─────────────────────────────────────┐
                    │          Load Balancer              │
                    │     (Nginx / Cloud LB / Ingress)    │
                    └─────────────────────────────────────┘
                                     │
            ┌────────────────────────┼────────────────────────┐
            ▼                        ▼                        ▼
    ┌───────────────┐        ┌───────────────┐        ┌───────────────┐
    │ orthic-user   │        │ orthic-user   │        │ orthic-user   │
    │  Instance 1   │        │  Instance 2   │        │  Instance 3   │
    │  (Zone A)     │        │  (Zone B)     │        │  (Zone C)     │
    └───────────────┘        └───────────────┘        └───────────────┘
            │                        │                        │
            └────────────────────────┼────────────────────────┘
                                     │
                    ┌────────────────┴────────────────┐
                    ▼                                 ▼
            ┌───────────────┐                 ┌───────────────┐
            │   PostgreSQL  │                 │    Redis      │
            │   (Primary)   │                 │   (Cluster)   │
            │               │                 │               │
            │  ┌─────────┐  │                 │  ┌─────────┐  │
            │  │ Replica │  │                 │  │ Replica │  │
            │  └─────────┘  │                 │  └─────────┘  │
            └───────────────┘                 └───────────────┘
```

### 关键配置

#### 多实例 JWT 验证

使用 RS256 算法，所有实例共享公钥：

```yaml
jwt:
  algorithm: rs256
  private_key_path: "/secrets/jwt-private.pem"
  public_key_path: "/secrets/jwt-public.pem"
```

或通过 JWKS 端点动态获取：

```yaml
jwt:
  jwks_url: "https://auth.example.com/.well-known/jwks.json"
```

#### PostgreSQL 连接池

```yaml
database:
  url: "postgres://user:pass@pgbouncer:6432/orthic_user"
  max_connections: 20          # 每实例
  min_connections: 5
  acquire_timeout_secs: 30
```

推荐使用 PgBouncer 作为连接池代理。

#### Redis Cluster

```yaml
redis:
  url: "redis://redis-cluster:6379"
  # 或 Sentinel
  # sentinel_master: "mymaster"
  # sentinel_urls:
  #   - "redis://sentinel1:26379"
  #   - "redis://sentinel2:26379"
  #   - "redis://sentinel3:26379"
```

---

## 监控与告警

### Prometheus 指标

orthic-user 在 `/metrics` 端点暴露 Prometheus 指标。

```yaml
# prometheus scrape config
scrape_configs:
  - job_name: 'orthic-user'
    kubernetes_sd_configs:
      - role: pod
    relabel_configs:
      - source_labels: [__meta_kubernetes_pod_annotation_prometheus_io_scrape]
        action: keep
        regex: true
      - source_labels: [__meta_kubernetes_pod_annotation_prometheus_io_path]
        action: replace
        target_label: __metrics_path__
        regex: (.+)
```

### 关键指标

| 指标 | 类型 | 说明 |
|------|------|------|
| `orthic_user_login_total` | Counter | 登录总数 (按方法/结果) |
| `orthic_user_http_requests_total` | Counter | HTTP 请求总数 |
| `orthic_user_http_request_duration_seconds` | Histogram | 请求延迟 |
| `orthic_user_active_sessions_gauge` | Gauge | 活跃会话数 |
| `orthic_user_db_connections_gauge` | Gauge | 数据库连接数 |

### Grafana 仪表板

推荐创建以下面板：

1. **概览**
   - QPS (每秒请求数)
   - 延迟 P50/P95/P99
   - 错误率

2. **认证**
   - 登录成功/失败率
   - MFA 验证率
   - 令牌刷新频率

3. **资源**
   - CPU/内存使用率
   - 数据库连接池状态
   - Redis 连接状态

### 告警规则

```yaml
# alerting-rules.yaml
groups:
  - name: orthic-user
    rules:
      - alert: HighErrorRate
        expr: |
          sum(rate(orthic_user_http_requests_total{status=~"5.."}[5m]))
          /
          sum(rate(orthic_user_http_requests_total[5m])) > 0.05
        for: 5m
        labels:
          severity: critical
        annotations:
          summary: "High error rate on orthic-user"
          description: "Error rate is {{ $value | humanizePercentage }}"

      - alert: HighLatency
        expr: |
          histogram_quantile(0.99,
            sum(rate(orthic_user_http_request_duration_seconds_bucket[5m])) by (le)
          ) > 1
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "High latency on orthic-user"
          description: "P99 latency is {{ $value }}s"

      - alert: LoginFailureSpike
        expr: |
          sum(rate(orthic_user_login_total{result="failure"}[5m]))
          /
          sum(rate(orthic_user_login_total[5m])) > 0.3
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "High login failure rate"
          description: "Login failure rate is {{ $value | humanizePercentage }}"

      - alert: DatabaseConnectionExhausted
        expr: orthic_user_db_connections_gauge{state="active"} / orthic_user_db_connections_gauge{state="max"} > 0.9
        for: 2m
        labels:
          severity: critical
        annotations:
          summary: "Database connection pool near exhaustion"
```

---

## 日志管理

### 日志格式

生产环境使用 JSON 格式：

```json
{
  "timestamp": "2024-12-27T10:30:00.123Z",
  "level": "INFO",
  "target": "orthic_user::auth::login",
  "span": {"request_id": "req_abc123"},
  "message": "User logged in successfully",
  "user_id": "usr_xyz",
  "method": "password",
  "ip": "192.168.1.100"
}
```

### 日志收集

推荐使用 Fluent Bit / Fluentd 收集日志到 Elasticsearch 或 Loki。

```yaml
# fluent-bit configmap
[INPUT]
    Name              tail
    Tag               orthic-user.*
    Path              /var/log/containers/orthic-user*.log
    Parser            docker
    Mem_Buf_Limit     5MB

[FILTER]
    Name              kubernetes
    Match             orthic-user.*
    Merge_Log         On
    K8S-Logging.Parser On

[OUTPUT]
    Name              es
    Match             orthic-user.*
    Host              elasticsearch
    Port              9200
    Index             orthic-user
```

---

## 备份与恢复

### PostgreSQL 备份

```bash
# 逻辑备份
pg_dump -h localhost -U postgres orthic_user > backup.sql

# 压缩备份
pg_dump -h localhost -U postgres orthic_user | gzip > backup.sql.gz

# 定时备份 (cron)
0 2 * * * pg_dump -h localhost -U postgres orthic_user | gzip > /backups/orthic_user_$(date +\%Y\%m\%d).sql.gz
```

### 恢复

```bash
# 恢复
psql -h localhost -U postgres orthic_user < backup.sql

# 从压缩文件恢复
gunzip -c backup.sql.gz | psql -h localhost -U postgres orthic_user
```

---

## 故障排查

### 常见问题

#### 1. 服务无法启动

```bash
# 检查配置
./orthic-user --config config.yaml --check

# 检查数据库连接
psql $DATABASE_URL -c "SELECT 1"

# 检查 Redis 连接
redis-cli -u $REDIS_URL ping
```

#### 2. 数据库连接超时

```bash
# 检查连接数
psql $DATABASE_URL -c "SELECT count(*) FROM pg_stat_activity WHERE datname = 'orthic_user'"

# 检查慢查询
psql $DATABASE_URL -c "SELECT * FROM pg_stat_activity WHERE state = 'active' AND query_start < NOW() - INTERVAL '30 seconds'"
```

#### 3. 令牌验证失败

```bash
# 检查密钥配置
./orthic-user --check-jwt

# 验证令牌 (debug)
echo $TOKEN | jwt decode -
```

#### 4. 高延迟

```bash
# 检查数据库性能
psql $DATABASE_URL -c "EXPLAIN ANALYZE SELECT * FROM users WHERE email = 'test@example.com'"

# 检查 Redis 延迟
redis-cli -u $REDIS_URL --latency
```

### 日志级别调整

临时开启 debug 日志：

```bash
# 环境变量
export USER__LOGGING__LEVEL=debug

# 或运行时修改 (如支持)
curl -X POST http://localhost:3000/admin/log-level -d '{"level": "debug"}'
```

---

## 安全加固

### 1. 网络安全

```yaml
# NetworkPolicy
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: orthic-user-network-policy
  namespace: orthic
spec:
  podSelector:
    matchLabels:
      app: orthic-user
  policyTypes:
    - Ingress
    - Egress
  ingress:
    - from:
        - namespaceSelector:
            matchLabels:
              name: ingress-nginx
      ports:
        - protocol: TCP
          port: 3000
  egress:
    - to:
        - namespaceSelector:
            matchLabels:
              name: orthic
      ports:
        - protocol: TCP
          port: 5432  # PostgreSQL
        - protocol: TCP
          port: 6379  # Redis
```

### 2. 密钥管理

使用 Kubernetes Secrets 或外部密钥管理系统（如 HashiCorp Vault）。

```yaml
# 使用 external-secrets operator
apiVersion: external-secrets.io/v1beta1
kind: ExternalSecret
metadata:
  name: orthic-user-secrets
  namespace: orthic
spec:
  refreshInterval: 1h
  secretStoreRef:
    name: vault-backend
    kind: ClusterSecretStore
  target:
    name: orthic-user-secrets
  data:
    - secretKey: DATABASE_URL
      remoteRef:
        key: orthic/user
        property: database_url
    - secretKey: JWT_PRIVATE_KEY
      remoteRef:
        key: orthic/user
        property: jwt_private_key
```

### 3. 审计

确保启用审计日志并保留足够时间：

```yaml
security:
  audit:
    enabled: true
    retention_days: 90
    include_request_body: false  # 避免记录敏感信息
```

---

## 版本升级

### 滚动更新

```bash
# 更新镜像
kubectl -n orthic set image deployment/orthic-user orthic-user=your-registry/orthic-user:v2.0.0

# 监控更新状态
kubectl -n orthic rollout status deployment/orthic-user

# 回滚（如有问题）
kubectl -n orthic rollout undo deployment/orthic-user
```

### 数据库迁移

1. 备份数据库
2. 运行新版本迁移
3. 滚动更新应用

```bash
# 使用 Job 运行迁移
kubectl -n orthic apply -f migration-job.yaml
kubectl -n orthic wait --for=condition=complete job/orthic-user-migration

# 更新应用
kubectl -n orthic set image deployment/orthic-user orthic-user=your-registry/orthic-user:v2.0.0
```

---

## 性能调优

### 数据库索引

确保关键查询有索引：

```sql
-- 用户查询
CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_status ON users(status) WHERE deleted_at IS NULL;

-- 会话查询
CREATE INDEX idx_sessions_user_id ON user_sessions(user_id) WHERE revoked_at IS NULL;
CREATE INDEX idx_sessions_token_hash ON user_sessions(token_hash);

-- 角色分配查询
CREATE INDEX idx_role_assignments_user_scope ON role_assignments(user_id, scope_type, scope_id) WHERE is_active = TRUE;
```

### 连接池配置

根据负载调整：

| 场景 | max_connections | min_connections |
|------|-----------------|-----------------|
| 低流量 | 10 | 2 |
| 中流量 | 30 | 10 |
| 高流量 | 50+ | 20 |

### Redis 缓存

启用 RBAC 缓存减少数据库查询：

```yaml
redis:
  url: "redis://localhost:6379"
  rbac_cache_ttl_secs: 300  # 5 分钟
  session_cache_ttl_secs: 60
```
