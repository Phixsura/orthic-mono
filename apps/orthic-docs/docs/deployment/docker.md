# Docker 部署

本文档介绍如何使用 Docker 部署 Orthic Gateway。

## 快速开始

### 单容器部署

```bash
docker run -d \
  --name orthic-gateway \
  -p 8080:8080 \
  -p 9090:9090 \
  -e DATABASE_URL=postgres://user:pass@host:5432/orthic \
  -e REDIS_URL=redis://host:6379 \
  -e ORTHIC__ENCRYPTION__MASTER_KEY=your-32-byte-key \
  orthic/gateway:latest
```

### Docker Compose

创建 `docker-compose.yaml`：

```yaml
version: '3.8'

services:
  gateway:
    image: orthic/gateway:latest
    ports:
      - "8080:8080"   # API 端口
      - "9090:9090"   # Metrics 端口
    environment:
      - DATABASE_URL=postgres://orthic:orthic@postgres:5432/orthic
      - REDIS_URL=redis://redis:6379
      - ORTHIC__ENCRYPTION__MASTER_KEY=${MASTER_KEY}
      - RUST_LOG=info
    depends_on:
      - postgres
      - redis
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      timeout: 10s
      retries: 3

  console:
    image: orthic/console:latest
    ports:
      - "3000:3000"
    environment:
      - DATABASE_URL=postgres://orthic:orthic@postgres:5432/orthic
      - REDIS_URL=redis://redis:6379
      - JWT_SECRET=${JWT_SECRET}
    depends_on:
      - postgres
      - redis

  postgres:
    image: postgres:15
    environment:
      - POSTGRES_USER=orthic
      - POSTGRES_PASSWORD=orthic
      - POSTGRES_DB=orthic
    volumes:
      - postgres_data:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U orthic"]
      interval: 10s
      timeout: 5s
      retries: 5

  redis:
    image: redis:7-alpine
    volumes:
      - redis_data:/data
    healthcheck:
      test: ["CMD", "redis-cli", "ping"]
      interval: 10s
      timeout: 5s
      retries: 5

volumes:
  postgres_data:
  redis_data:
```

启动服务：

```bash
# 创建 .env 文件
echo "MASTER_KEY=$(openssl rand -hex 32)" > .env
echo "JWT_SECRET=$(openssl rand -hex 32)" >> .env

# 启动
docker-compose up -d

# 查看日志
docker-compose logs -f gateway
```

## 镜像说明

### 官方镜像

| 镜像 | 描述 |
|------|------|
| `orthic/gateway` | Gateway 服务 |
| `orthic/console` | Console 后端服务 |
| `orthic/sidecar` | 解密 Sidecar |
| `orthic/dashboard` | Web Console 界面 |

### 标签

| 标签 | 描述 |
|------|------|
| `latest` | 最新稳定版 |
| `v1.0.0` | 特定版本 |
| `main` | 开发版（不推荐生产使用） |

## 配置

### 环境变量

| 变量 | 必需 | 描述 |
|------|------|------|
| `DATABASE_URL` | 是 | PostgreSQL 连接字符串 |
| `REDIS_URL` | 是 | Redis 连接字符串 |
| `ORTHIC__ENCRYPTION__MASTER_KEY` | 是 | 32 字节加密主密钥 |
| `ORTHIC__SERVER__PORT` | 否 | API 端口（默认 8080） |
| `ORTHIC__METRICS__PORT` | 否 | Metrics 端口（默认 9090） |
| `RUST_LOG` | 否 | 日志级别（默认 info） |

### 配置文件挂载

```yaml
services:
  gateway:
    volumes:
      - ./config.yaml:/app/config.yaml:ro
    environment:
      - ORTHIC_CONFIG=/app/config.yaml
```

`config.yaml` 示例：

```yaml
server:
  port: 8080
  host: 0.0.0.0

database:
  url: ${DATABASE_URL}
  max_connections: 20

redis:
  url: ${REDIS_URL}

encryption:
  master_key: ${ORTHIC__ENCRYPTION__MASTER_KEY}

metrics:
  enabled: true
  port: 9090

logging:
  level: info
  format: json
```

## 高级部署

### 带 Sidecar 的部署

```yaml
version: '3.8'

services:
  gateway:
    image: orthic/gateway:latest
    environment:
      - ORTHIC__SIDECAR__ENABLED=true
      - ORTHIC__SIDECAR__SOCKET=/var/run/sidecar/sidecar.sock
    volumes:
      - sidecar_socket:/var/run/sidecar

  sidecar:
    image: orthic/sidecar:latest
    environment:
      - SIDECAR__SOCKET=/var/run/sidecar/sidecar.sock
      - SIDECAR__ENCRYPTION__MASTER_KEY=${MASTER_KEY}
    volumes:
      - sidecar_socket:/var/run/sidecar
    # 最小权限运行
    security_opt:
      - no-new-privileges:true
    read_only: true
    tmpfs:
      - /tmp

volumes:
  sidecar_socket:
```

### 带监控的完整部署

```yaml
version: '3.8'

services:
  gateway:
    image: orthic/gateway:latest
    # ... gateway 配置 ...

  console:
    image: orthic/console:latest
    # ... console 配置 ...

  dashboard:
    image: orthic/dashboard:latest
    ports:
      - "80:80"
    environment:
      - VITE_API_URL=http://console:3000

  # 监控组件
  prometheus:
    image: prom/prometheus:latest
    ports:
      - "9091:9090"
    volumes:
      - ./prometheus.yml:/etc/prometheus/prometheus.yml
      - prometheus_data:/prometheus

  grafana:
    image: grafana/grafana:latest
    ports:
      - "3001:3000"
    volumes:
      - grafana_data:/var/lib/grafana
      - ./grafana/dashboards:/etc/grafana/provisioning/dashboards
      - ./grafana/datasources:/etc/grafana/provisioning/datasources

  jaeger:
    image: jaegertracing/all-in-one:latest
    ports:
      - "16686:16686"
      - "4317:4317"

volumes:
  prometheus_data:
  grafana_data:
```

`prometheus.yml`：

```yaml
global:
  scrape_interval: 15s

scrape_configs:
  - job_name: 'orthic-gateway'
    static_configs:
      - targets: ['gateway:9090']
```

## 网络配置

### 内部网络

```yaml
services:
  gateway:
    networks:
      - frontend
      - backend

  postgres:
    networks:
      - backend

  redis:
    networks:
      - backend

networks:
  frontend:
  backend:
    internal: true  # 不暴露到外部
```

### 外部访问

使用 Traefik 或 Nginx 作为反向代理：

```yaml
services:
  traefik:
    image: traefik:v2.10
    ports:
      - "80:80"
      - "443:443"
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock:ro
      - ./traefik.yml:/etc/traefik/traefik.yml

  gateway:
    labels:
      - "traefik.enable=true"
      - "traefik.http.routers.gateway.rule=Host(`api.example.com`)"
      - "traefik.http.routers.gateway.tls=true"
      - "traefik.http.routers.gateway.tls.certresolver=letsencrypt"
```

## 资源限制

### 推荐配置

```yaml
services:
  gateway:
    deploy:
      resources:
        limits:
          cpus: '2'
          memory: 2G
        reservations:
          cpus: '0.5'
          memory: 512M

  postgres:
    deploy:
      resources:
        limits:
          cpus: '2'
          memory: 4G

  redis:
    deploy:
      resources:
        limits:
          cpus: '1'
          memory: 1G
```

### 容量规划

| 规模 | QPS | Gateway | PostgreSQL | Redis |
|------|-----|---------|------------|-------|
| 小 | < 100 | 1C/1G | 1C/2G | 1C/512M |
| 中 | 100-500 | 2C/2G | 2C/4G | 1C/1G |
| 大 | 500-2000 | 4C/4G | 4C/8G | 2C/2G |
| 超大 | > 2000 | 多实例 | 主从 | 集群 |

## 健康检查

### Gateway 健康检查

```yaml
healthcheck:
  test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
  interval: 30s
  timeout: 10s
  retries: 3
  start_period: 10s
```

健康检查端点：

| 端点 | 描述 |
|------|------|
| `/health` | 基础健康检查 |
| `/health/ready` | 就绪检查（含依赖） |
| `/health/live` | 存活检查 |

## 日志管理

### 日志驱动

```yaml
services:
  gateway:
    logging:
      driver: json-file
      options:
        max-size: "100m"
        max-file: "5"
```

### 集中日志

```yaml
services:
  gateway:
    logging:
      driver: fluentd
      options:
        fluentd-address: localhost:24224
        tag: orthic.gateway
```

## 备份恢复

### PostgreSQL 备份

```bash
# 备份
docker-compose exec postgres pg_dump -U orthic orthic > backup.sql

# 恢复
docker-compose exec -T postgres psql -U orthic orthic < backup.sql
```

### Redis 备份

```bash
# 触发 RDB 备份
docker-compose exec redis redis-cli BGSAVE

# 复制备份文件
docker cp $(docker-compose ps -q redis):/data/dump.rdb ./redis-backup.rdb
```

## 升级流程

### 滚动升级

```bash
# 拉取新镜像
docker-compose pull

# 重启服务（零停机）
docker-compose up -d --no-deps gateway

# 验证
curl http://localhost:8080/health
```

### 回滚

```bash
# 指定旧版本
docker-compose up -d --no-deps gateway:v1.0.0
```

## 故障排查

### 查看日志

```bash
# 所有服务
docker-compose logs -f

# 特定服务
docker-compose logs -f gateway

# 最近 100 行
docker-compose logs --tail=100 gateway
```

### 进入容器

```bash
docker-compose exec gateway sh
```

### 检查网络

```bash
# 检查容器网络
docker-compose exec gateway curl -v http://postgres:5432
docker-compose exec gateway curl -v http://redis:6379
```

## 下一步

- [Kubernetes 部署](./kubernetes.md) - K8s 部署
- [配置参考](./configuration.md) - 完整配置项
- [监控配置](../features/observability/metrics.md) - 监控设置
