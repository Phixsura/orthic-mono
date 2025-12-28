# Feature Guides

本目录包含 Airlock Gateway 各功能特性的使用指南。

## 入门

| 文档 | 描述 |
|------|------|
| [快速开始](./quickstart.md) | 快速启动 Airlock Gateway |

## 核心功能

| 文档 | 描述 | 配置节 |
|------|------|--------|
| [配额与限流](./quota.md) | 配置 RPM/TPM/RPD/TPD 限制 | `quota`, `ratelimit` |
| [审计日志](./audit.md) | 配置审计日志输出 | `audit` |
| [加密配置](./encryption.md) | Provider API Key 加密 | `encryption` |
| [可观测性](./observability.md) | Prometheus 指标 + OpenTelemetry 追踪 | `metrics`, `tracing` |

## 开发指南

| 文档 | 描述 |
|------|------|
| [测试指南](./testing.md) | 如何运行测试、添加测试、负载测试 |

## 配置速查

### 最小配置（Simple 模式）

```yaml
mode: simple

server:
  port: 8080
```

### 生产配置（Enterprise 模式）

```yaml
env: production
mode: enterprise

server:
  host: "0.0.0.0"
  port: 8080

database:
  url: "postgres://localhost:5432/airlock"

redis:
  url: "redis://localhost:6379"

quota:
  algorithm: token_bucket

audit:
  enabled: true
  output: database
```

## 配置节概览

| 配置节 | 描述 | 指南 |
|--------|------|------|
| `server` | 服务器地址和端口 | [快速开始](./quickstart.md) |
| `database` | PostgreSQL 连接 | [快速开始](./quickstart.md) |
| `redis` | Redis 连接 | [快速开始](./quickstart.md) |
| `providers` | LLM Provider 配置 | [快速开始](./quickstart.md) |
| `routing` | 模型路由配置 | [快速开始](./quickstart.md) |
| `ratelimit` | 全局限流 | [配额与限流](./quota.md) |
| `quota` | 租户配额 | [配额与限流](./quota.md) |
| `filter` | 内容过滤 | - |
| `encryption` | 密钥加密 | [加密配置](./encryption.md) |
| `logging` | 日志配置 | - |
| `metrics` | 指标暴露 | - |
| `audit` | 审计日志 | [审计日志](./audit.md) |

## 环境变量覆盖

所有配置项都可通过环境变量覆盖：

```bash
# 格式: AIRLOCK__<SECTION>__<KEY>
AIRLOCK__SERVER__PORT=9090
AIRLOCK__DATABASE__URL="postgres://..."
AIRLOCK__QUOTA__ALGORITHM="token_bucket"
```

## 相关链接

- [配置文件示例](../../config/airlock.example.yaml)
- [架构文档](../architecture/README.md)
- [设计文档](../design/README.md)
