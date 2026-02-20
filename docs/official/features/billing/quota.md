# 配额限流

本文档介绍 Orthic Gateway 的配额和限流功能。

## 概述

配额限流保护你的 LLM 服务免受：
- 突发流量冲击
- 单用户资源滥用
- 成本失控

## 配额维度

### 请求配额

| 配额 | 描述 | 典型值 |
|------|------|--------|
| `rpm` | Requests Per Minute | 60-1000 |
| `rpd` | Requests Per Day | 1000-100000 |

### Token 配额

| 配额 | 描述 | 典型值 |
|------|------|--------|
| `tpm` | Tokens Per Minute | 10000-1000000 |
| `tpd` | Tokens Per Day | 100000-10000000 |
| `max_tokens` | 单次最大输出 Token | 1024-8192 |
| `max_input_tokens` | 单次最大输入 Token | 4096-128000 |

### 成本配额

| 配额 | 描述 | 典型值 |
|------|------|--------|
| `daily_budget_cents` | 每日预算（美分） | 1000-100000 |
| `monthly_budget_cents` | 每月预算（美分） | 10000-1000000 |

## 配置

### Route 级别配额

```yaml
routes:
  - name: production-bot
    quota:
      rpm: 100
      tpm: 100000
      rpd: 10000
      tpd: 10000000
      max_tokens: 4096
      daily_budget_cents: 10000  # $100/天
```

### API Key 级别配额

```yaml
api_keys:
  - name: team-alpha
    quota:
      rpm: 50          # 覆盖 Route 默认
      tpm: 50000
```

### 配额优先级

```
最终配额 = min(API Key 配额, Route 配额, Provider 配额)
```

## 限流算法

### 固定窗口 (Fixed Window)

```
┌─────────────────────────────────────────────────────────┐
│ Minute 1: [|||||||||]  9 requests                        │
│ Minute 2: [||||||||||] 10 requests (limit hit)          │
│ Minute 3: [|||]        3 requests (window reset)        │
└─────────────────────────────────────────────────────────┘
```

特点：
- 实现简单
- 边界突发（相邻分钟各 100 请求 = 2 秒内 200 请求）

### 滑动窗口 (Sliding Window)

```yaml
quota:
  algorithm: sliding_window
  rpm: 100
```

特点：
- 更平滑的限流
- 略高的计算开销

## 超限行为

### 默认行为

返回 HTTP 429:

```json
{
  "error": {
    "code": "rate_limited",
    "message": "Rate limit exceeded. Try again in 30 seconds.",
    "retry_after": 30
  }
}
```

### 等待队列

```yaml
quota:
  rpm: 100
  on_limit: queue       # reject | queue
  queue_timeout_ms: 5000
```

请求进入队列等待配额释放，超时后返回 429。

### 降级

```yaml
quota:
  rpm: 100
  on_limit: degrade
  degrade_model: gpt-4o-mini  # 降级到便宜模型
```

## 配额检查

### 检查时机

```
请求流程:
  1. AuthHandler       → API Key + Route 解析
  2. QuotaHandler      → RPM 检查（pre-request）
  3. TokenizerHandler  → Token 预估
  4. BillingHandler    → 信用检查
  5. Forward           → 请求 Provider
  6. QuotaHandler      → TPM/TPD 更新（post-response）
```

### 预检查 vs 后检查

| 阶段 | 检查项 | 失败行为 |
|------|--------|----------|
| Pre-request | RPM | 立即拒绝 |
| Pre-request | max_input_tokens | 立即拒绝 |
| Post-response | TPM/TPD | 下次请求拒绝 |

## 计数器存储

### Redis 计数器

```
quota:{workspace_id}:{route_id}:{api_key_id}:rpm:{minute}
quota:{workspace_id}:{route_id}:{api_key_id}:tpm:{minute}
quota:{workspace_id}:{route_id}:{api_key_id}:rpd:{date}
quota:{workspace_id}:{route_id}:{api_key_id}:tpd:{date}
```

### 过期策略

| 计数器 | TTL |
|--------|-----|
| RPM | 2 分钟 |
| TPM | 2 分钟 |
| RPD | 25 小时 |
| TPD | 25 小时 |

## 监控

### 配额使用指标

```promql
# 当前 RPM 使用率
orthic_gateway_quota_usage{type="rpm"} / orthic_quota_limit{type="rpm"}

# 配额即将耗尽告警
orthic_quota_remaining{type="tpd"} < 1000
```

### 限流事件

```promql
# 限流次数
rate(orthic_rate_limit_total[5m])

# 按 Route 统计限流
sum by (route_id) (rate(orthic_rate_limit_total[5m]))
```

## 配额管理

### 查询配额状态

通过 Web Console 查看：

1. 进入 **Routes** 页面
2. 选择对应 Route
3. 查看 **Quota** 标签页

页面显示当前配额使用情况：

| 指标 | 限制 | 已使用 | 剩余 |
|------|------|--------|------|
| RPM | 100 | 45 | 55 |
| TPM | 100,000 | 12,500 | 87,500 |
| RPD | 10,000 | 3,200 | 6,800 |
| TPD | 10,000,000 | 850,000 | 9,150,000 |

### 重置配额

1. 进入 Route 的 **Quota** 标签页
2. 点击 **重置配额**
3. 选择要重置的配额类型（RPM/TPM/RPD/TPD）
4. 确认重置

## 最佳实践

### 1. 分层配额

```yaml
# 基础层（宽松）
routes:
  - name: internal-tools
    quota:
      rpm: 1000
      tpm: 1000000

# 生产层（标准）
routes:
  - name: production-api
    quota:
      rpm: 100
      tpm: 100000

# 试用层（严格）
routes:
  - name: trial-api
    quota:
      rpm: 10
      tpm: 10000
```

### 2. 预算警报

```yaml
quota:
  daily_budget_cents: 10000
  alerts:
    - threshold: 0.8    # 80% 时告警
      action: notify
    - threshold: 0.95   # 95% 时限制
      action: slow_down
    - threshold: 1.0    # 100% 时阻止
      action: block
```

### 3. 逐步提升

新用户从低配额开始，根据使用情况逐步提升：

```
Trial → Starter → Pro → Enterprise
10 RPM   60 RPM   300 RPM   1000+ RPM
```

## 下一步

- [用量统计](./usage.md) - 用量分析
- [Route 配置](../../concepts/route-config.md) - 完整配置
- [监控指标](../observability/metrics.md) - 配额监控
