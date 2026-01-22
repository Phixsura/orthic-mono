# 重试与降级

本文档介绍 Orthic Gateway 的重试和故障降级机制。

## 重试机制

### 基本配置

```yaml
retry:
  enabled: true
  max_attempts: 3
  initial_delay_ms: 1000
  max_delay_ms: 30000
  backoff: exponential
```

### 退避策略

| 策略 | 描述 | 延迟序列 |
|------|------|----------|
| `exponential` | 指数退避 | 1s, 2s, 4s, 8s... |
| `linear` | 线性退避 | 1s, 2s, 3s, 4s... |
| `constant` | 固定延迟 | 1s, 1s, 1s, 1s... |

### 指数退避示例

```
尝试 1: 立即
尝试 2: 等待 1s
尝试 3: 等待 2s
尝试 4: 等待 4s (受 max_delay_ms 限制)
```

```yaml
retry:
  backoff: exponential
  initial_delay_ms: 1000   # 初始延迟
  max_delay_ms: 30000      # 最大延迟
  jitter: true             # 添加随机抖动，避免惊群
```

### 可重试错误

```yaml
retry:
  retryable_errors:
    # 错误类型
    - timeout           # 请求超时
    - rate_limit        # 触发限流
    - connection_error  # 连接失败

    # HTTP 状态码
    - 500               # Internal Server Error
    - 502               # Bad Gateway
    - 503               # Service Unavailable
    - 504               # Gateway Timeout

  # 不重试的错误
  non_retryable_errors:
    - 400               # Bad Request
    - 401               # Unauthorized
    - 403               # Forbidden
    - 404               # Not Found
```

### 条件重试

```yaml
retry:
  conditions:
    # 只在特定时段重试
    - time_window:
        start: "00:00"
        end: "06:00"
      max_attempts: 5     # 低峰期多重试

    # 默认配置
    - default:
        max_attempts: 3
```

## 故障降级

当主 Provider 失败时，自动切换到备用 Provider。

### 基本配置

```yaml
routing:
  provider: openai
  model: gpt-4o

fallback:
  - provider: anthropic
    model: claude-3-opus
  - provider: azure_openai
    model: gpt-4
```

### 降级触发条件

```yaml
fallback:
  - provider: anthropic
    model: claude-3-opus
    conditions:
      # 错误类型
      - error_type: rate_limit
      - error_type: timeout
      - error_type: unavailable

      # 状态码
      - status_code: 429
      - status_code: 503

      # 响应时间
      - latency_gt_ms: 10000  # 延迟超过 10 秒
```

### 降级策略

| 策略 | 描述 |
|------|------|
| `sequential` | 按顺序依次尝试 |
| `parallel` | 并行请求，取最快响应 |
| `priority` | 按优先级，高优先级失败才尝试低优先级 |

```yaml
fallback:
  strategy: sequential
  max_total_attempts: 5    # 所有 Provider 总尝试次数

  providers:
    - provider: openai
      model: gpt-4o
      priority: 1
      max_attempts: 2

    - provider: anthropic
      model: claude-3-opus
      priority: 2
      max_attempts: 2

    - provider: azure_openai
      model: gpt-4
      priority: 3
      max_attempts: 1
```

### 降级映射

不同 Provider 的模型能力映射：

```yaml
fallback:
  model_mapping:
    # 从 gpt-4o 降级
    gpt-4o:
      - anthropic: claude-3-opus
      - azure: gpt-4

    # 从 gpt-3.5 降级
    gpt-3.5-turbo:
      - anthropic: claude-3-sonnet
      - deepseek: deepseek-chat
```

## 熔断器

防止持续向故障服务发送请求。

### 熔断状态

```
     ┌─────────────────────────────────────────────────────┐
     │                                                      │
     ▼                                                      │
┌─────────┐  失败率超阈值  ┌─────────┐  超时后  ┌─────────┐ │
│ CLOSED  │ ────────────▶ │  OPEN   │ ───────▶ │HALF-OPEN│─┘
│ (正常)  │               │ (熔断)  │          │ (试探)  │
└─────────┘               └─────────┘          └─────────┘
     ▲                                              │
     │              成功率恢复                       │
     └──────────────────────────────────────────────┘
```

### 熔断配置

```yaml
circuit_breaker:
  enabled: true

  # 熔断触发条件
  failure_threshold: 5        # 连续失败 5 次
  failure_rate_threshold: 50  # 或失败率 > 50%
  min_requests: 10            # 最少 10 个请求才计算

  # 熔断恢复
  open_timeout_seconds: 30    # 熔断 30 秒后进入 half-open
  half_open_requests: 3       # half-open 状态允许 3 个试探请求
  success_threshold: 2        # 连续成功 2 次恢复
```

## 超时配置

```yaml
timeout:
  # 连接超时
  connect_ms: 5000

  # 请求超时（非流式）
  request_ms: 60000

  # 流式超时
  stream:
    first_byte_ms: 30000    # 首字节超时
    idle_ms: 15000          # 空闲超时（两个 chunk 之间）
    total_ms: 300000        # 总超时
```

## 完整示例

### 高可用配置

```yaml
routing:
  provider: openai
  model: gpt-4o

retry:
  enabled: true
  max_attempts: 3
  backoff: exponential
  initial_delay_ms: 1000
  jitter: true
  retryable_errors:
    - timeout
    - rate_limit
    - 502
    - 503

fallback:
  strategy: sequential
  providers:
    - provider: anthropic
      model: claude-3-opus
      conditions:
        - error_type: rate_limit
        - error_type: unavailable
    - provider: azure_openai
      model: gpt-4

circuit_breaker:
  enabled: true
  failure_threshold: 5
  open_timeout_seconds: 60

timeout:
  connect_ms: 5000
  request_ms: 30000
```

### 成本敏感配置

```yaml
# 少重试，快速降级到便宜模型
retry:
  max_attempts: 1

fallback:
  - provider: openai
    model: gpt-3.5-turbo  # 降级到便宜模型
    conditions:
      - error_type: rate_limit
```

## 监控指标

| 指标 | 描述 |
|------|------|
| `retry_attempts_total` | 重试次数 |
| `fallback_triggers_total` | 降级触发次数 |
| `circuit_breaker_state` | 熔断器状态 |
| `request_duration_seconds` | 请求耗时（含重试） |

## 下一步

- [负载均衡](./load-balancing.md) - 多 Key 负载均衡
- [路由配置](./routing.md) - Provider 路由配置
- [指标系统](../observability/metrics.md) - 监控重试和降级
