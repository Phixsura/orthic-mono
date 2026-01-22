# 限流配置指南

本指南介绍如何为不同场景配置合适的限流策略。

## 基础配置

### Route 级别限流

```yaml
routes:
  - name: my-api
    quota:
      rpm: 100        # 每分钟 100 请求
      tpm: 100000     # 每分钟 10 万 Token
      rpd: 10000      # 每天 1 万请求
      tpd: 10000000   # 每天 1000 万 Token
```

### API Key 级别限流

```yaml
api_keys:
  - name: premium-user
    quota:
      rpm: 200        # 覆盖 Route 默认值
      tpm: 200000

  - name: free-user
    quota:
      rpm: 10
      tpm: 10000
```

## 场景配置

### 1. SaaS 多租户

为不同定价层级设置不同限额：

```yaml
# 免费层
routes:
  - name: free-tier
    quota:
      rpm: 10
      tpm: 10000
      rpd: 100
      tpd: 100000
      max_tokens: 1024

# 基础层
routes:
  - name: starter-tier
    quota:
      rpm: 60
      tpm: 100000
      rpd: 1000
      tpd: 1000000
      max_tokens: 4096

# 专业层
routes:
  - name: pro-tier
    quota:
      rpm: 300
      tpm: 500000
      rpd: 10000
      tpd: 10000000
      max_tokens: 8192

# 企业层
routes:
  - name: enterprise-tier
    quota:
      rpm: 1000
      tpm: 2000000
      rpd: 100000
      tpd: 100000000
      max_tokens: 128000
```

### 2. 内部工具

内部工具可以设置较宽松的限制：

```yaml
routes:
  - name: internal-tools
    quota:
      rpm: 500
      tpm: 1000000
      # 不设置日限额，按需使用

      # 但设置预算控制
      daily_budget_cents: 50000  # $500/天
```

### 3. 实验/测试

测试环境设置严格限制：

```yaml
routes:
  - name: test-environment
    quota:
      rpm: 20
      tpm: 20000
      rpd: 500
      tpd: 500000
      max_tokens: 2048

      # 测试预算
      daily_budget_cents: 1000  # $10/天
```

### 4. 批量处理

批量任务可以放宽 RPM，但控制总量：

```yaml
routes:
  - name: batch-processing
    quota:
      rpm: 50           # 较低 RPM 避免冲击
      tpm: 500000       # 较高 TPM 允许大请求
      rpd: 1000         # 日请求限制
      tpd: 50000000     # 高日 Token 限额
```

## 高级配置

### 突发允许

允许短时间突发，但长期保持在限额内：

```yaml
quota:
  rpm: 100
  burst:
    enabled: true
    multiplier: 2       # 允许突发到 200 RPM
    window_seconds: 10  # 10 秒窗口内
```

### 动态限流

根据系统负载动态调整：

```yaml
quota:
  rpm: 100
  adaptive:
    enabled: true
    min_rpm: 50         # 最低限制
    max_rpm: 200        # 最高限制
    target_latency_ms: 1000  # 目标延迟
```

### 分时限流

不同时段不同限制：

```yaml
quota:
  schedules:
    # 工作时间：高限额
    - cron: "0 9-18 * * 1-5"  # 周一至周五 9-18 点
      rpm: 200
      tpm: 200000

    # 非工作时间：低限额
    - cron: "0 0-8,19-23 * * *"
      rpm: 50
      tpm: 50000

    # 周末：更低限额
    - cron: "0 * * * 0,6"
      rpm: 20
      tpm: 20000
```

## 超限处理

### 返回 429

默认行为，立即拒绝：

```yaml
quota:
  rpm: 100
  on_limit: reject
```

客户端收到：

```json
{
  "error": {
    "code": "rate_limited",
    "message": "Rate limit exceeded",
    "retry_after": 30
  }
}
```

### 排队等待

请求进入队列：

```yaml
quota:
  rpm: 100
  on_limit: queue
  queue:
    max_size: 100         # 队列最大长度
    timeout_seconds: 30   # 等待超时
```

### 自动降级

超限时使用便宜模型：

```yaml
quota:
  rpm: 100
  on_limit: degrade
  degrade:
    model: gpt-4o-mini    # 降级模型
    notify: true          # 通知客户端
```

响应头包含降级信息：

```
X-Model-Degraded: true
X-Original-Model: gpt-4o
X-Used-Model: gpt-4o-mini
```

## 客户端最佳实践

### 1. 处理 429 响应

```python
import time
from openai import OpenAI

client = OpenAI(base_url="http://gateway/v1")

def call_with_retry(messages, max_retries=3):
    for attempt in range(max_retries):
        try:
            return client.chat.completions.create(
                model="my-route",
                messages=messages
            )
        except Exception as e:
            if "429" in str(e):
                retry_after = int(e.response.headers.get("Retry-After", 30))
                print(f"Rate limited, waiting {retry_after}s...")
                time.sleep(retry_after)
            else:
                raise
    raise Exception("Max retries exceeded")
```

### 2. 使用指数退避

```python
import time
import random

def exponential_backoff(attempt, base=1, max_delay=60):
    delay = min(base * (2 ** attempt) + random.uniform(0, 1), max_delay)
    time.sleep(delay)
```

### 3. 批量请求

将多个小请求合并：

```python
# 不好：多次小请求
for item in items:
    client.chat.completions.create(
        model="my-route",
        messages=[{"role": "user", "content": item}]
    )

# 好：合并为一次请求
combined = "\n".join(items)
client.chat.completions.create(
    model="my-route",
    messages=[{"role": "user", "content": f"Process each: {combined}"}]
)
```

## 监控限流

### Prometheus 查询

```promql
# 限流次数
sum(rate(orthic_rate_limit_total[5m]))

# 按 Route 限流分布
sum by (route_id) (rate(orthic_rate_limit_total[5m]))

# 配额使用率
orthic_gateway_quota_usage{type="rpm"} / orthic_quota_limit{type="rpm"}
```

### 告警规则

```yaml
alerts:
  - name: high_rate_limit
    condition: rate(orthic_rate_limit_total[5m]) > 10
    severity: warning
    message: "High rate limiting detected"

  - name: quota_exhausted
    condition: orthic_quota_remaining{type="tpd"} < 1000
    severity: critical
    message: "Daily token quota almost exhausted"
```

## 常见问题

### Q: 为什么实际 RPM 低于配置值？

可能原因：
1. Token 配额先耗尽（TPM 限制）
2. 预算限制触发
3. Provider 自身的限流

### Q: 如何处理突发流量？

1. 启用 burst 配置允许短期突发
2. 使用队列缓冲请求
3. 配置自动降级

### Q: 多个限制同时生效的优先级？

```
执行顺序：
1. RPM 检查（请求前）
2. max_input_tokens 检查（请求前）
3. 预算检查（请求前）
4. TPM/TPD 更新（响应后）
```

## 下一步

- [配额限流](../features/billing/quota.md) - 完整配置参考
- [用量统计](../features/billing/usage.md) - 监控用量
- [多 Provider](./multi-provider.md) - 避免单点限流
