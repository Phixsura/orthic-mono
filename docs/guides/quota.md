# 配额与限流配置

本指南介绍如何配置 Airlock Gateway 的配额和限流功能。

## 概述

Airlock 提供两层限流：

1. **全局限流**（`[ratelimit]`）：保护网关整体
2. **租户配额**（`[quota]`）：按 API Key 的 RPM/TPM/RPD/TPD 限制

## 限流算法

### Fixed Window（固定窗口）

简单的计数器模式，每个时间窗口独立计数。

```toml
[quota]
algorithm = "fixed_window"
```

**特点**：
- 实现简单，性能高
- 窗口边界可能出现突发（2x burst）
- 适合大多数场景

### Token Bucket（令牌桶）

平滑限流，支持突发但有上限。

```toml
[quota]
algorithm = "token_bucket"

[quota.token_bucket]
burst_divisor = 6.0  # burst = limit / divisor
```

**特点**：
- 更平滑的流量控制
- 允许短时突发，但总量受控
- 适合流式请求（Streaming）

**Burst 计算示例**：

| RPM Limit | burst_divisor | Burst Capacity |
|-----------|---------------|----------------|
| 60 | 6.0 | 10 requests |
| 120 | 6.0 | 20 requests |
| 60 | 3.0 | 20 requests |

## 配置示例

### 全局限流

```toml
[ratelimit]
enabled = true
requests_per_second = 100   # 全局 RPS 上限
burst = 200                 # 突发容量
```

### 租户配额（Enterprise 模式）

通过数据库配置每个 API Key 的配额：

```sql
-- 查看 API Key 配额
SELECT ak.id, ak.name,
       e.rpm_limit, e.tpm_limit,
       e.rpd_limit, e.tpd_limit
FROM api_keys ak
JOIN endpoints e ON ak.endpoint_id = e.id;

-- 更新 Endpoint 配额
UPDATE endpoints
SET rpm_limit = 100,     -- 每分钟请求数
    tpm_limit = 100000,  -- 每分钟 Token 数
    rpd_limit = 10000,   -- 每天请求数
    tpd_limit = 1000000  -- 每天 Token 数
WHERE id = 'ep_xxx';
```

### 配额字段说明

| 字段 | 描述 | 默认值 |
|------|------|--------|
| `rpm_limit` | Requests Per Minute | 60 |
| `tpm_limit` | Tokens Per Minute | 100000 |
| `rpd_limit` | Requests Per Day | NULL (无限制) |
| `tpd_limit` | Tokens Per Day | NULL (无限制) |

## 流式请求的 Token 计数

流式请求（`stream: true`）使用**预扣 + 结算**机制：

```
1. 请求开始 → 预扣估算 Token（基于 input tokens）
2. 流式响应 → 累计实际 output tokens
3. 请求结束 → 结算差额（实际 - 预扣）
```

```toml
[quota]
algorithm = "token_bucket"  # 推荐流式请求使用

[quota.token_bucket]
burst_divisor = 6.0
```

## 配额超限响应

当配额超限时，返回 HTTP 429：

```json
{
  "error": {
    "code": "rate_limit_exceeded",
    "message": "Rate limit exceeded: RPM limit (60) reached",
    "type": "rate_limit_error"
  }
}
```

响应头包含限流信息：

```
X-RateLimit-Limit-Requests: 60
X-RateLimit-Remaining-Requests: 0
X-RateLimit-Reset-Requests: 45s
```

## Redis Key 设计

配额数据存储在 Redis 中：

```
# Fixed Window
quota:{endpoint_id}:rpm:{minute_bucket}
quota:{endpoint_id}:tpm:{minute_bucket}
quota:{endpoint_id}:rpd:{day_bucket}
quota:{endpoint_id}:tpd:{day_bucket}

# Token Bucket
bucket:{endpoint_id}:rpm
bucket:{endpoint_id}:tpm
```

## 监控配额使用

### 查询当前使用量

```bash
# RPM 使用量
redis-cli GET "quota:ep_xxx:rpm:$(date +%Y%m%d%H%M)"

# TPD 使用量
redis-cli GET "quota:ep_xxx:tpd:$(date +%Y%m%d)"
```

### 日志

```bash
# 启用 debug 日志查看配额检查
RUST_LOG=airlock_gateway::quota=debug ./target/release/airlock
```

## 最佳实践

### 1. 生产环境推荐配置

```toml
[quota]
algorithm = "token_bucket"

[quota.token_bucket]
burst_divisor = 6.0
```

### 2. 设置合理的 RPD/TPD

```sql
-- 防止单个用户消耗过多资源
UPDATE endpoints
SET rpd_limit = 10000,
    tpd_limit = 1000000
WHERE id = 'ep_xxx';
```

### 3. 监控告警

监控以下指标：
- `airlock_quota_exceeded_total` - 配额超限次数
- `airlock_quota_usage_ratio` - 配额使用率

## 配置参考

完整配置示例：

```toml
# 全局限流
[ratelimit]
enabled = true
requests_per_second = 1000
burst = 2000

# 配额算法
[quota]
algorithm = "token_bucket"

[quota.token_bucket]
burst_divisor = 6.0
```

## 相关文档

- [设计文档：配额原子性](../design/quota-atomicity.md)
- [设计文档：令牌桶限流](../design/token-bucket-with-reserve.md)
