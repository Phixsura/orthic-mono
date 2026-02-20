# 预算控制

> **设置花费上限，告别账单惊喜**

在使用 LLM API 时，最担心的事情之一就是费用失控。一个 bug、一次循环调用、或者一个滥用用户，都可能让你的账单飙升。Orthic 的预算控制功能帮你设置花费上限，在超限时自动阻止请求或发出告警。

---

## 预算控制能帮你做什么？

| 场景 | 预算控制的作用 |
|------|---------------|
| **防止 bug 导致的费用暴涨** | 设置日预算，超限自动阻止 |
| **控制月度总支出** | 设置月预算，确保不超过预期 |
| **提前预警** | 在达到 80% 时收到告警 |
| **灵活响应** | 选择阻止请求或仅记录告警 |

---

## 快速开始

### 30 秒设置预算

在 Route 配置中添加预算限制：

```yaml
routes:
  - name: production-chat
    quota:
      budget:
        daily_usd: 100      # 每日最多 $100
        monthly_usd: 2000   # 每月最多 $2000
        alert_threshold: 0.8  # 80% 时告警
        action: block       # 超限时阻止请求
```

就这么简单！配置生效后，当日花费超过 $100，新请求会被拒绝。

---

## 工作原理

### 预算检查流程

```
请求到达
    │
    ▼
┌─────────────────────────┐
│  BudgetHandler (检查)    │
│  1. 获取当前日/月花费     │
│  2. 对比配置的限制        │
│  3. 判断是否超限         │
└───────────┬─────────────┘
            │
    ┌───────┴───────┐
    │               │
    ▼               ▼
超限           未超限
    │               │
    ▼               ▼
action=block?   继续处理
    │               │
    ▼               ▼
返回 429        请求完成
                    │
                    ▼
            ┌───────────────┐
            │ 记录花费到 Redis │
            └───────────────┘
```

### 花费记录时机

花费在 **请求完成后** 记录（而非请求前），因为：
- Token 数量需要等 Provider 返回才知道
- 成本计算基于实际消耗

所以预算检查是 **软限制**：最后一个请求可能导致略微超限。

---

## 配置选项

### 预算限制

| 选项 | 说明 | 示例 |
|------|------|------|
| `daily_usd` | 每日预算（美元） | `100` |
| `monthly_usd` | 每月预算（美元） | `2000` |
| `alert_threshold` | 告警阈值（0-1） | `0.8` |
| `action` | 超限动作 | `block` 或 `alert` |

### 完整示例

```yaml
routes:
  - name: production-chat
    quota:
      budget:
        # 限额
        daily_usd: 100        # 每日最多 $100
        monthly_usd: 2000     # 每月最多 $2000

        # 告警
        alert_threshold: 0.8  # 达到 80% 时触发告警

        # 超限动作
        action: block         # block = 阻止请求, alert = 仅告警
```

### 超限动作

| 动作 | 说明 | 适用场景 |
|------|------|----------|
| `block` | 拒绝请求，返回 HTTP 429 | 严格控制成本 |
| `alert` | 记录告警日志，继续处理 | 软限制，监控为主 |

---

## 超限响应

当预算超限且 `action: block` 时，请求会收到 HTTP 429 响应：

```json
{
  "error": {
    "code": "quota_exceeded",
    "message": "Budget limit exceeded",
    "type": "budget_exceeded"
  }
}
```

客户端应该：
1. 捕获 429 错误
2. 通知用户或管理员
3. 等待预算重置或调整限额

---

## 预算重置时间

| 类型 | 重置时间 |
|------|----------|
| 日预算 | 每天 UTC 00:00 |
| 月预算 | 每月 1 日 UTC 00:00 |

所有时间基于 **UTC**，便于全球一致性。

---

## 存储机制

预算数据存储在 Redis 中，具有自动过期特性：

### Redis Key 结构

```
orthic:budget:daily:{workspace_id}:{YYYYMMDD}
orthic:budget:monthly:{workspace_id}:{YYYYMM}
```

### 自动过期

| Key 类型 | TTL |
|----------|-----|
| 日预算 | 25 小时 |
| 月预算 | 32 天 |

超过 TTL 后，Key 自动删除，无需手动清理。

---

## 监控预算使用

### 通过 Dashboard

1. 登录 **Web Console**
2. 进入 **Routes** 页面
3. 选择对应 Route
4. 查看 **Budget** 标签页

页面显示：

| 指标 | 今日 | 本月 |
|------|------|------|
| 已用 | $45.20 | $850.00 |
| 限额 | $100.00 | $2000.00 |
| 使用率 | 45.2% | 42.5% |

### 通过 API

```bash
# 获取当前预算使用情况
curl "http://console:8080/api/v1/routes/{route_id}/budget" \
  -H "Authorization: Bearer admin-token"
```

响应：

```json
{
  "daily": {
    "used_usd": 45.20,
    "limit_usd": 100.00,
    "percent": 45.2
  },
  "monthly": {
    "used_usd": 850.00,
    "limit_usd": 2000.00,
    "percent": 42.5
  }
}
```

### 通过指标

Prometheus 指标：

```promql
# 日预算使用率
orthic_budget_daily_used_usd{workspace_id="xxx"} / 100

# 月预算使用率
orthic_budget_monthly_used_usd{workspace_id="xxx"} / 2000

# 预算超限次数
rate(orthic_budget_exceeded_total[5m])
```

---

## 告警配置

### 阈值告警

当达到 `alert_threshold` 时会触发告警：

```yaml
quota:
  budget:
    daily_usd: 100
    alert_threshold: 0.8  # 达到 $80 时告警
```

告警日志：

```json
{
  "level": "warn",
  "message": "budget alert threshold reached",
  "workspace_id": "ws_xxx",
  "daily_used": 80000000,     // micro_cents
  "daily_limit": 100000000,   // micro_cents
  "threshold": 0.8
}
```

### 超限告警

无论 `action` 是什么，超限时都会记录警告日志：

```json
{
  "level": "warn",
  "message": "budget exceeded, blocking request",  // 或 "alert only (continuing)"
  "workspace_id": "ws_xxx",
  "daily_used": 105000000,
  "daily_limit": 100000000
}
```

### 通知渠道

配置 Webhook 通知：

```yaml
notifications:
  webhooks:
    - url: https://hooks.slack.com/services/xxx
      events:
        - budget_alert
        - budget_exceeded
```

---

## 最佳实践

### 1. 分层预算

为不同环境设置不同预算：

```yaml
# 开发环境：宽松
routes:
  - name: dev-chat
    quota:
      budget:
        daily_usd: 50
        action: alert  # 仅告警，不阻止

# 生产环境：严格
routes:
  - name: prod-chat
    quota:
      budget:
        daily_usd: 500
        monthly_usd: 10000
        action: block  # 阻止请求
```

### 2. 合理设置告警阈值

```yaml
quota:
  budget:
    daily_usd: 100
    alert_threshold: 0.7  # 70% 时告警，留有 30% 缓冲
```

建议阈值：
- 日预算：70-80%
- 月预算：80-90%

### 3. 配合配额使用

预算控制 + 配额限流，双重保护：

```yaml
quota:
  # 速率限流
  rpm: 100
  tpm: 100000

  # 预算控制
  budget:
    daily_usd: 100
    monthly_usd: 2000
```

### 4. 监控和告警

设置 Prometheus 告警规则：

```yaml
groups:
  - name: budget
    rules:
      # 日预算即将耗尽
      - alert: DailyBudgetAlmostExhausted
        expr: orthic_budget_daily_used_usd / orthic_budget_daily_limit_usd > 0.9
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "Daily budget > 90% used"

      # 月预算异常增长
      - alert: MonthlyBudgetSpiking
        expr: rate(orthic_budget_monthly_used_usd[1h]) > 100
        for: 10m
        labels:
          severity: warning
        annotations:
          summary: "Monthly budget increasing > $100/hour"
```

---

## 与配额的区别

| 维度 | 配额 (Quota) | 预算 (Budget) |
|------|-------------|---------------|
| **限制什么** | 请求数、Token 数 | 花费金额 |
| **重置周期** | 分钟、天 | 天、月 |
| **检查时机** | 请求前 | 请求前（检查）+ 请求后（记录） |
| **适用场景** | 防止滥用 | 控制成本 |

两者可以同时使用：

```yaml
quota:
  rpm: 100          # 每分钟最多 100 请求（防滥用）
  budget:
    daily_usd: 100  # 每日最多 $100（控成本）
```

---

## 常见问题

### Q: 预算是按 Workspace 还是 Route 计算？

A: 按 **Workspace** 计算。同一个 Workspace 下所有 Route 共享预算额度。

### Q: 为什么实际花费会略微超过限额？

A: 因为预算检查在请求前，花费记录在请求后。最后一个请求可能导致略微超限。这是设计决策，避免因为检查太严格而拒绝大部分请求。

### Q: 预算重置后需要手动操作吗？

A: 不需要。Redis Key 会自动过期，新的一天/月会从 0 开始计算。

### Q: 单位是什么？

A: 配置中使用 **美元 (USD)**。内部存储使用 **micro_cents**（1 USD = 1,000,000 micro_cents）以避免浮点数精度问题。

### Q: 如何手动重置预算？

A: 可以通过 Dashboard 或直接删除 Redis Key：

```bash
# 删除日预算
redis-cli DEL "orthic:budget:daily:ws_xxx:20240115"

# 删除月预算
redis-cli DEL "orthic:budget:monthly:ws_xxx:202401"
```

---

## 下一步

- [配额限流](../billing/quota.md) — 限制请求速率
- [审计日志](./logging.md) — 查看花费明细
- [指标系统](./metrics.md) — 监控预算使用
