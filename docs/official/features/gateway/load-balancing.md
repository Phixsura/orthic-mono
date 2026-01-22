# 负载均衡

本文档介绍 Orthic Gateway 的负载均衡功能。

## 概述

负载均衡用于在多个 Provider Key 之间分配请求，实现：
- **高可用**：单个 Key 限流不影响整体服务
- **成本分摊**：多账户分担费用
- **配额叠加**：突破单 Key 的 RPM/TPM 限制

## 负载均衡策略

### 轮询 (Round Robin)

按顺序轮流使用每个 Key。

```yaml
load_balance:
  strategy: round_robin
  keys:
    - key_id: key_1
    - key_id: key_2
    - key_id: key_3
```

请求分配：`key_1 → key_2 → key_3 → key_1 → ...`

### 加权轮询 (Weighted Round Robin)

按权重分配请求比例。

```yaml
load_balance:
  strategy: weighted
  keys:
    - key_id: key_1
      weight: 70    # 70% 流量
    - key_id: key_2
      weight: 20    # 20% 流量
    - key_id: key_3
      weight: 10    # 10% 流量
```

### 最少连接 (Least Connections)

选择当前活跃连接最少的 Key。

```yaml
load_balance:
  strategy: least_connections
  keys:
    - key_id: key_1
    - key_id: key_2
```

适用于请求耗时差异大的场景。

### 随机 (Random)

随机选择一个 Key。

```yaml
load_balance:
  strategy: random
  keys:
    - key_id: key_1
    - key_id: key_2
```

## 健康检查

自动检测并排除不健康的 Key。

```yaml
load_balance:
  strategy: round_robin
  keys:
    - key_id: key_1
    - key_id: key_2

  health_check:
    enabled: true
    interval_seconds: 30
    failure_threshold: 3      # 连续失败 3 次标记为不健康
    success_threshold: 2      # 连续成功 2 次恢复
    unhealthy_timeout: 300    # 不健康状态持续 5 分钟后重试
```

### 健康状态

| 状态 | 描述 |
|------|------|
| `healthy` | 正常，参与负载均衡 |
| `unhealthy` | 异常，暂时排除 |
| `draining` | 正在排空，不接受新请求 |

## 故障转移

Key 失败时的处理策略。

```yaml
load_balance:
  strategy: round_robin
  keys:
    - key_id: key_1
    - key_id: key_2

  failover:
    enabled: true
    on_error:
      - rate_limit     # 触发限流时切换
      - timeout        # 超时时切换
      - auth_error     # 认证错误时切换
```

## 配额感知

根据 Key 的剩余配额动态调整权重。

```yaml
load_balance:
  strategy: quota_aware
  keys:
    - key_id: key_1
      quota_rpm: 100
    - key_id: key_2
      quota_rpm: 200

  quota_aware:
    enabled: true
    reserve_percent: 20  # 保留 20% 配额作为缓冲
```

当某个 Key 接近配额上限时，自动降低其权重。

## 配置示例

### 多 Key 高可用

```yaml
load_balance:
  strategy: round_robin
  keys:
    - key_id: openai_key_1
    - key_id: openai_key_2
    - key_id: openai_key_3

  health_check:
    enabled: true
    failure_threshold: 2

  failover:
    enabled: true
    on_error:
      - rate_limit
      - timeout
```

### 主备模式

```yaml
load_balance:
  strategy: weighted
  keys:
    - key_id: primary_key
      weight: 100
    - key_id: backup_key
      weight: 0        # 正常情况下不使用

  failover:
    enabled: true
    on_primary_fail: use_backup
```

### 成本优化

```yaml
load_balance:
  strategy: weighted
  keys:
    # 便宜的企业账户优先
    - key_id: enterprise_key
      weight: 80
    # 按需账户作为补充
    - key_id: payg_key
      weight: 20
```

## 通过 Web Console 管理

### 添加 Provider Key

1. 进入 **Providers** 页面
2. 选择目标 Provider
3. 在 **Keys** 标签页点击 **添加 Key**
4. 填写：
   - **名称**：如 `openai-key-2`
   - **API Key**：Provider 的 API Key
   - **权重**：负载均衡权重（如 50）
5. 点击 **添加**

### 更新权重

1. 在 Provider 的 **Keys** 标签页找到目标 Key
2. 点击 **编辑**
3. 修改权重值
4. 点击 **保存**

### 禁用 Key

1. 在 Key 列表中找到目标 Key
2. 点击 **禁用** 开关
3. 该 Key 将不再参与负载均衡

## 监控指标

| 指标 | 描述 |
|------|------|
| `provider_key_requests_total` | 每个 Key 的请求数 |
| `provider_key_errors_total` | 每个 Key 的错误数 |
| `provider_key_latency_seconds` | 每个 Key 的响应延迟 |
| `provider_key_health` | Key 健康状态 (1=健康, 0=不健康) |

### Grafana 查询示例

```promql
# 各 Key 的 QPS
rate(provider_key_requests_total[5m])

# 各 Key 的成功率
sum(rate(provider_key_requests_total{status="success"}[5m])) by (key_id)
/
sum(rate(provider_key_requests_total[5m])) by (key_id)

# 不健康的 Key
provider_key_health == 0
```

## 最佳实践

### 1. 配额规划

```
总需求 RPM: 1000
单 Key 限制: 500 RPM

需要 Key 数量: ceil(1000 / 500) = 2
建议 Key 数量: 3 (预留 50% 冗余)
```

### 2. 权重分配

```yaml
# 按账户成本分配
keys:
  - key_id: enterprise    # 折扣账户
    weight: 60
  - key_id: standard_1
    weight: 20
  - key_id: standard_2
    weight: 20
```

### 3. 故障隔离

```yaml
# 快速隔离异常 Key
health_check:
  failure_threshold: 2     # 2 次失败即标记
  success_threshold: 3     # 3 次成功才恢复
  unhealthy_timeout: 600   # 10 分钟后重试
```

## 下一步

- [重试与降级](./retry-fallback.md) - 故障处理策略
- [路由配置](./routing.md) - 多 Provider 路由
- [指标系统](../observability/metrics.md) - 监控 Key 状态
