# 安装部署

本指南介绍 Orthic 的各种部署方式。

## 部署选项

| 方式 | 适用场景 | 复杂度 |
|------|----------|--------|
| Docker Compose | 开发测试、小规模生产 | 低 |
| Kubernetes | 生产环境、大规模部署 | 中 |
| 源码编译 | 开发调试、定制化 | 高 |

## Docker Compose 部署

### 最小部署

```bash
# 下载配置文件
curl -O https://raw.githubusercontent.com/anthropics/orthic/main/deploy/docker/docker-compose.yaml

# 配置环境变量
cat > .env << EOF
DATABASE_URL=postgres://orthic:orthic@postgres:5432/orthic
REDIS_URL=redis://redis:6379
MASTER_KEY=your-32-byte-hex-master-key
EOF

# 启动服务
docker-compose up -d
```

### 完整部署（含可观测性）

```bash
# 使用完整配置
docker-compose -f docker-compose.yaml -f docker-compose.observability.yaml up -d
```

包含的服务：
- Gateway (端口 8080)
- Console (端口 3000)
- PostgreSQL (端口 5432)
- Redis (端口 6379)
- Prometheus (端口 9090)
- Grafana (端口 3001)

## Kubernetes 部署

### 使用 Helm

```bash
# 添加 Helm 仓库
helm repo add orthic https://charts.orthic.io
helm repo update

# 安装
helm install orthic orthic/orthic \
  --namespace orthic \
  --create-namespace \
  --set postgresql.enabled=true \
  --set redis.enabled=true
```

### 自定义配置

```yaml
# values.yaml
gateway:
  replicas: 3
  resources:
    requests:
      memory: "256Mi"
      cpu: "250m"
    limits:
      memory: "512Mi"
      cpu: "500m"

console:
  replicas: 2

postgresql:
  enabled: true
  primary:
    persistence:
      size: 10Gi

redis:
  enabled: true
  master:
    persistence:
      size: 1Gi
```

```bash
helm install orthic orthic/orthic -f values.yaml
```

## 源码编译

### 前置条件

- Rust 1.75+
- PostgreSQL 14+
- Redis 7+

### 编译

```bash
# 克隆代码
git clone https://github.com/anthropics/orthic.git
cd orthic

# 编译
cargo build --release

# 二进制文件位置
ls target/release/orthic-gateway
ls target/release/orthic-console
```

### 运行

```bash
# 配置数据库
export DATABASE_URL=postgres://user:pass@localhost:5432/orthic

# 运行迁移
cargo run -p orthic-storage --bin migrate

# 启动 Gateway
./target/release/orthic-gateway --config config/gateway.yaml

# 启动 Console（另一个终端）
./target/release/orthic-console --config config/console.yaml
```

## 配置

详细配置选项请参考 [配置参考](../deployment/configuration.md)。

### 必需的环境变量

| 变量 | 描述 | 示例 |
|------|------|------|
| `DATABASE_URL` | PostgreSQL 连接串 | `postgres://user:pass@host:5432/db` |
| `REDIS_URL` | Redis 连接串 | `redis://host:6379` |
| `MASTER_KEY` | 加密主密钥（32 字节 hex） | `0123456789abcdef...` |

### 可选的环境变量

| 变量 | 描述 | 默认值 |
|------|------|--------|
| `GATEWAY_PORT` | Gateway 监听端口 | `8080` |
| `CONSOLE_PORT` | Console 监听端口 | `3000` |
| `LOG_LEVEL` | 日志级别 | `info` |

## 健康检查

```bash
# Gateway 健康检查
curl http://localhost:8080/health

# Console 健康检查
curl http://localhost:3000/health
```

## 下一步

- [第一个请求](./first-request.md) - 发送 LLM 请求
- [Docker 部署详解](../deployment/docker.md) - 详细的 Docker 配置
- [Kubernetes 部署详解](../deployment/kubernetes.md) - 详细的 K8s 配置
