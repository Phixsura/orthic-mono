# Quick Start Guide

本指南帮助你快速启动 Orthic Gateway。

## 前置要求

- Rust 1.75+
- PostgreSQL 14+（Enterprise 模式）
- Redis 7+（Enterprise 模式）

## 运行模式

Orthic Gateway 支持两种运行模式：

| 模式 | 描述 | 依赖 | 适用场景 |
|------|------|------|----------|
| `simple` | 环境变量配置 Provider | 无 | 开发、单用户 |
| `enterprise` | 数据库配置，完整功能 | PostgreSQL + Redis | 生产、多租户 |

## Simple 模式（快速体验）

无需数据库，通过环境变量配置 Provider：

```bash
# 1. 编译
cargo build --release

# 2. 设置 Provider API Key
export OPENAI_API_KEY="sk-xxx"

# 3. 运行
ORTHIC_MODE=simple ./target/release/orthic-gateway
```

测试请求：

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "gpt-3.5-turbo",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

## Enterprise 模式（生产部署）

### 1. 准备数据库

```bash
# 创建数据库
createdb orthic

# 运行迁移（自动执行，或手动）
psql -d orthic -f migrations/init.sql
```

### 2. 准备 Redis

```bash
# 本地开发
redis-server

# 或使用 Docker
docker run -d -p 6379:6379 redis:7-alpine
```

### 3. 配置文件

创建 `config/orthic.yaml`：

```yaml
env: production
mode: enterprise

server:
  host: "0.0.0.0"
  port: 8080

database:
  url: "postgres://localhost:5432/orthic"

redis:
  url: "redis://localhost:6379"
```

### 4. 运行

```bash
./target/release/orthic-gateway --config config/orthic.yaml
```

### 5. 创建 API Key

```bash
# 通过 Management API 创建
curl -X POST http://localhost:8080/api/v1/api-keys \
  -H "Content-Type: application/json" \
  -H "X-Owner-Id: org_default" \
  -d '{"name": "test-key"}'

# 响应示例
# {"id": "key_xxx", "key": "sk-air-xxx", ...}
```

### 6. 测试请求

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer sk-air-xxx" \
  -d '{
    "model": "ep_xxx",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

## 配置优先级

配置按以下优先级加载（高到低）：

1. **环境变量**：`ORTHIC__<SECTION>__<KEY>`
2. **配置文件**：`--config` 或 `ORTHIC_CONFIG`
3. **嵌入默认值**：编译时嵌入

示例：

```bash
# 覆盖端口
ORTHIC__SERVER__PORT=9090 ./target/release/orthic-gateway

# 覆盖模式
ORTHIC__MODE=simple ./target/release/orthic-gateway

# 覆盖数据库
ORTHIC__DATABASE__URL="postgres://user:pass@host:5432/db" ./target/release/orthic-gateway
```

## 健康检查

```bash
curl http://localhost:8080/health
# {"status": "ok"}
```

## 下一步

- [配额与限流配置](./quota.md)
- [审计日志配置](./audit.md)
- [加密配置](./encryption.md)
