# 配额限流

> **保护你的 LLM 服务，防止滥用和成本失控**

配额限流是你 AI 应用的安全阀。它防止突发流量冲击、单用户资源滥用，以及意外的成本暴涨。无论是保护 API 稳定性，还是公平分配资源，配额都是必不可少的。

:::tip 核心能力
- **4 种配额维度** — RPM/TPM/RPD/TPD 全覆盖
- **2 种限流算法** — 固定窗口 + 滑动窗口
- **3 种超限响应** — 拒绝/队列等待/降级
- **多级配额** — Route + API Key 双层控制
- **实时监控** — 配额使用率可视化
:::

---

## 配额能帮你做什么？

| 场景 | 配额的作用 |
|------|-----------|
| **防止突发流量** | 限制每分钟请求数，保护服务稳定 |
| **控制用户滥用** | 每个 API Key 独立配额，公平分配 |
| **保护 Provider 额度** | 避免超出 OpenAI/Anthropic 的速率限制 |
| **控制 Token 消耗** | 限制单次和总体 Token 使用量 |
| **分层服务** | 不同用户享受不同的配额等级 |

---

## 快速开始

### 30 秒设置配额

在 Route 配置中添加配额限制：

```yaml
routes:
  - name: production-chat
    quota:
      rpm: 100         # 每分钟最多 100 个请求
      tpm: 100000      # 每分钟最多 10 万 Token
      rpd: 10000       # 每天最多 1 万个请求
      tpd: 10000000    # 每天最多 1000 万 Token
      max_tokens: 4096 # 单次响应最多 4096 Token
```

配置生效后，超过限制的请求会收到 HTTP 429 响应。

---

## 配额维度

### 请求配额

控制请求的数量：

| 配额 | 全称 | 说明 | 典型值 |
|------|------|------|--------|
| `rpm` | Requests Per Minute | 每分钟请求数 | 60-1000 |
| `rpd` | Requests Per Day | 每天请求数 | 1,000-100,000 |

**使用场景：**

```yaml
# 场景 1: 限制 API 调用频率
quota:
  rpm: 60  # 每分钟最多 60 次调用

# 场景 2: 限制每日总量
quota:
  rpd: 1000  # 每天最多 1000 次调用
```

---

### Token 配额

控制 Token 的使用量：

| 配额 | 全称 | 说明 | 典型值 |
|------|------|------|--------|
| `tpm` | Tokens Per Minute | 每分钟 Token 数 | 10,000-1,000,000 |
| `tpd` | Tokens Per Day | 每天 Token 数 | 100,000-10,000,000 |
| `max_tokens` | Max Output Tokens | 单次最大输出 Token | 1,024-8,192 |
| `max_input_tokens` | Max Input Tokens | 单次最大输入 Token | 4,096-128,000 |

**使用场景：**

```yaml
# 场景 1: 限制单次请求的 Token
quota:
  max_tokens: 2048        # 输出最多 2048 Token
  max_input_tokens: 8000  # 输入最多 8000 Token

# 场景 2: 限制总体 Token 消耗
quota:
  tpm: 50000     # 每分钟最多 5 万 Token
  tpd: 5000000   # 每天最多 500 万 Token
```

---

### 成本配额

控制花费金额（详见 [预算控制](../observability/budget.md)）：

| 配额 | 说明 | 典型值 |
|------|------|--------|
| `daily_budget_cents` | 每日预算（美分） | 1,000-100,000 |
| `monthly_budget_cents` | 每月预算（美分） | 10,000-1,000,000 |

```yaml
quota:
  budget:
    daily_usd: 100      # 每日最多 $100
    monthly_usd: 2000   # 每月最多 $2000
```

---

## 配置层级

### Route 级别配额

为整个 Route 设置默认配额：

```yaml
routes:
  - name: production-bot
    quota:
      rpm: 100
      tpm: 100000
      rpd: 10000
      max_tokens: 4096
```

### API Key 级别配额

为特定 API Key 覆盖默认配额：

```yaml
api_keys:
  - name: premium-user
    quota:
      rpm: 200      # 比默认更高
      tpm: 200000

  - name: trial-user
    quota:
      rpm: 10       # 比默认更低
      tpm: 10000
```

### 配额优先级

当同时存在多层配额时，取 **最小值**：

```
最终配额 = min(API Key 配额, Route 配额, Provider 限制)
```

**示例：**

```
Route 配额:    rpm=100, tpm=100000
API Key 配额:  rpm=50,  tpm=未设置
Provider 限制: rpm=500, tpm=200000

最终生效:      rpm=50,  tpm=100000
```

---

## 限流算法

### 固定窗口 (Fixed Window)

默认算法，简单高效：

```
时间线:
├─ Minute 1 ─┼─ Minute 2 ─┼─ Minute 3 ─┤
│  9 requests│ 10 requests│  3 requests│
│  (允许)    │  (达到限制)│  (重置)    │
```

**特点：**
- ✅ 实现简单，开销低
- ⚠️ 边界突发：相邻分钟各 100 请求 = 2 秒内可能有 200 请求

### 滑动窗口 (Sliding Window)

更平滑的限流，推荐生产环境使用：

```yaml
quota:
  algorithm: sliding_window
  rpm: 100
```

**特点：**
- ✅ 更平滑，无边界突发问题
- ⚠️ 略高的计算开销

**原理：**

```
当前时间: 10:30:45
检查窗口: 10:29:45 - 10:30:45

上一分钟请求: 80 (权重 0.25，因为只算后 15 秒)
当前分钟请求: 30

有效请求 = 80 × 0.25 + 30 = 50
限制 = 100
结果 = 允许
```

---

## 超限行为

### 拒绝请求（默认）

超限时立即返回 HTTP 429：

```yaml
quota:
  rpm: 100
  on_limit: reject  # 默认行为
```

响应：

```json
{
  "error": {
    "code": "rate_limited",
    "message": "Rate limit exceeded. Try again in 30 seconds.",
    "retry_after": 30
  }
}
```

客户端应该：
1. 解析 `retry_after` 字段
2. 等待指定时间后重试
3. 实现指数退避

### 队列等待

请求进入队列，等待配额释放：

```yaml
quota:
  rpm: 100
  on_limit: queue
  queue_timeout_ms: 5000  # 最多等待 5 秒
```

**特点：**
- ✅ 客户端无需处理重试
- ⚠️ 增加延迟
- ⚠️ 队列可能堆积

### 降级处理

超限时使用更便宜的模型：

```yaml
quota:
  rpm: 100
  on_limit: degrade
  degrade_model: gpt-4o-mini  # 降级到便宜模型
```

**适用场景：**
- 成本敏感的应用
- 可以接受质量下降的场景

---

## 配额检查流程

### 检查时机

```
请求处理流程:

1. AuthHandler        → 解析 API Key + Route
2. QuotaHandler       → 检查 RPM (请求前)
                      → 检查 max_input_tokens (请求前)
3. TokenizerHandler   → 预估 Token 数量
4. BudgetHandler      → 检查预算
5. Forward            → 调用 Provider
6. QuotaHandler       → 更新 TPM/TPD (响应后)
```

### Pre-request vs Post-response

| 检查时机 | 检查项 | 失败行为 |
|----------|--------|----------|
| **请求前** | RPM | 立即拒绝 |
| **请求前** | max_input_tokens | 立即拒绝 |
| **响应后** | TPM/TPD | 下次请求时拒绝 |

为什么 TPM/TPD 在响应后检查？
- Token 数量需要等 Provider 返回才知道
- 流式响应的 Token 需要累计

---

## 存储机制

### Redis 计数器

配额使用 Redis 计数器存储：

```
Key 格式:
quota:{workspace_id}:{route_id}:{api_key_id}:rpm:{minute}
quota:{workspace_id}:{route_id}:{api_key_id}:tpm:{minute}
quota:{workspace_id}:{route_id}:{api_key_id}:rpd:{date}
quota:{workspace_id}:{route_id}:{api_key_id}:tpd:{date}
```

### 自动过期

| 计数器 | TTL | 说明 |
|--------|-----|------|
| RPM | 2 分钟 | 允许跨窗口查询 |
| TPM | 2 分钟 | 允许跨窗口查询 |
| RPD | 25 小时 | 覆盖时区差异 |
| TPD | 25 小时 | 覆盖时区差异 |

---

## 监控配额

### 通过 Dashboard

1. 登录 **Web Console**
2. 进入 **Routes** 页面
3. 选择对应 Route
4. 查看 **Quota** 标签页

显示内容：

| 指标 | 限制 | 已使用 | 剩余 | 使用率 |
|------|------|--------|------|--------|
| RPM | 100 | 45 | 55 | 45% |
| TPM | 100,000 | 12,500 | 87,500 | 12.5% |
| RPD | 10,000 | 3,200 | 6,800 | 32% |
| TPD | 10,000,000 | 850,000 | 9,150,000 | 8.5% |

### 通过 Prometheus

```promql
# RPM 使用率
orthic_quota_usage{type="rpm"} / orthic_quota_limit{type="rpm"}

# 配额即将耗尽（< 10%）
orthic_quota_remaining{type="tpd"} < (orthic_quota_limit{type="tpd"} * 0.1)

# 限流次数
rate(orthic_rate_limit_total[5m])

# 按 Route 统计限流
sum by (route_id) (rate(orthic_rate_limit_total[5m]))
```

### 重置配额

**方式 1: 通过 Dashboard**

1. 进入 Route 的 **Quota** 标签页
2. 点击 **重置配额**
3. 选择要重置的配额类型
4. 确认重置

**方式 2: 通过 Redis**

```bash
# 重置特定 Route 的 RPM
redis-cli DEL "quota:ws_xxx:route_xxx:*:rpm:*"

# 重置特定 API Key 的所有配额
redis-cli DEL "quota:ws_xxx:*:key_xxx:*"
```

---

## 最佳实践

### 1. 分层配额策略

为不同类型的用户设置不同配额：

```yaml
# 试用层（严格）
routes:
  - name: trial-api
    quota:
      rpm: 10
      tpm: 10000
      rpd: 100
      max_tokens: 1024

# 标准层
routes:
  - name: standard-api
    quota:
      rpm: 60
      tpm: 60000
      rpd: 5000
      max_tokens: 2048

# 高级层（宽松）
routes:
  - name: premium-api
    quota:
      rpm: 300
      tpm: 300000
      rpd: 50000
      max_tokens: 4096
```

### 2. 组合使用配额和预算

```yaml
quota:
  # 速率限流（防滥用）
  rpm: 100
  tpm: 100000

  # 预算控制（控成本）
  budget:
    daily_usd: 100
    monthly_usd: 2000
```

**效果：**
- 配额防止短时间内的大量请求
- 预算防止长期的成本累积

### 3. 预留缓冲空间

```yaml
# 不要设置得太满
quota:
  rpm: 80   # 而不是 100，留 20% 缓冲
  tpm: 80000
```

**原因：**
- 预留突发空间
- 避免正常用户被误限

### 4. 监控和告警

```yaml
# Prometheus 告警规则
groups:
  - name: quota-alerts
    rules:
      # 配额即将耗尽
      - alert: QuotaAlmostExhausted
        expr: orthic_quota_remaining / orthic_quota_limit < 0.1
        for: 2m
        labels:
          severity: warning
        annotations:
          summary: "配额剩余不足 10%"

      # 频繁限流
      - alert: HighRateLimitRate
        expr: rate(orthic_rate_limit_total[5m]) > 1
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "限流频率过高"
```

### 5. 逐步提升配额

新用户从低配额开始，根据使用情况逐步提升：

```
注册 → Trial (10 RPM)
  ↓ 7 天后
验证 → Starter (60 RPM)
  ↓ 付费后
付费 → Pro (300 RPM)
  ↓ 按需
企业 → Enterprise (1000+ RPM)
```

---

## 常见问题

### Q: 配额是按 Workspace、Route 还是 API Key 计算？

A: 配额按 **Workspace + Route + API Key** 的组合计算。同一个 API Key 在不同 Route 有独立的配额。

### Q: 为什么 TPM/TPD 配额不是精确控制？

A: 因为 Token 数量在请求完成后才知道，所以 TPM/TPD 是 **软限制**。最后一个请求可能导致略微超限。

### Q: 配额重置的时间是什么？

A:
- RPM/TPM: 每分钟重置（:00 秒）
- RPD/TPD: 每天 UTC 00:00 重置

### Q: 如何处理客户端的 429 错误？

A: 推荐实现指数退避重试：

```python
import time
import random

def call_api_with_retry(max_retries=5):
    for attempt in range(max_retries):
        response = call_api()
        if response.status_code == 429:
            retry_after = int(response.headers.get('Retry-After', 60))
            wait_time = retry_after + random.uniform(0, 1)
            time.sleep(wait_time)
        else:
            return response
    raise Exception("Max retries exceeded")
```

### Q: 配额和 Provider 的速率限制有什么关系？

A: Orthic 的配额是独立于 Provider 的。你应该：
1. 了解 Provider 的速率限制（如 OpenAI 的 TPM）
2. 将 Orthic 配额设置得 **低于** Provider 限制
3. 这样 Orthic 会先触发限流，避免 Provider 返回 429

---

## 下一步

- [用量统计](./usage.md) — 分析用量数据
- [预算控制](../observability/budget.md) — 设置花费上限
- [监控指标](../observability/metrics.md) — 配额监控
