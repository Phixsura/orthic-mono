# 容量规划指南

本指南帮助您规划 Orthic Gateway 的资源配置，确保系统在预期负载下稳定运行。

---

## 资源估算

### Gateway 实例

| 负载级别 | QPS | 实例配置 | 实例数 |
|----------|-----|----------|--------|
| 小型 | < 100 | 2 CPU / 4GB | 2 |
| 中型 | 100-500 | 4 CPU / 8GB | 3-5 |
| 大型 | 500-2000 | 8 CPU / 16GB | 5-10 |
| 超大型 | > 2000 | 8 CPU / 16GB | 10+ |

**计算公式**：

```
所需实例数 = 峰值 QPS / 单实例处理能力 × 1.5（冗余系数）

单实例处理能力参考：
- 2 CPU: ~50 QPS
- 4 CPU: ~150 QPS
- 8 CPU: ~400 QPS
```

### PostgreSQL

| 数据量 | 存储 | 内存 | CPU | 说明 |
|--------|------|------|-----|------|
| < 100GB | 200GB SSD | 8GB | 4 核 | 单实例 |
| 100-500GB | 1TB SSD | 32GB | 8 核 | 主从复制 |
| > 500GB | 2TB+ SSD | 64GB+ | 16 核 | 读写分离 |

**存储增长估算**：

```
每请求日志约 2KB（完整审计）
每日存储 = QPS × 86400 × 2KB × 压缩率(0.3)

示例：100 QPS
每日 = 100 × 86400 × 2KB × 0.3 ≈ 5GB/天
每月 ≈ 150GB
```

### Redis

| 缓存条目数 | 内存 | 部署模式 |
|------------|------|----------|
| < 10 万 | 2GB | 单实例 |
| 10-100 万 | 8GB | 主从 |
| > 100 万 | 32GB+ | 集群 |

**内存估算**：

```
Route 缓存: ~2KB/条目
API Key 缓存: ~1KB/条目
Provider 缓存: ~5KB/条目

示例：1000 Route + 10000 API Key
内存 ≈ 1000×2KB + 10000×1KB ≈ 12MB（加上 Redis 开销约 50MB）
```

---

## 场景化配置

### 开发/测试环境

```yaml
# 最小配置
resources:
  gateway:
    cpu: "500m"
    memory: "512Mi"
    replicas: 1

  database:
    storage: 10Gi
    memory: 1Gi

  redis:
    memory: 256Mi
```

适用场景：
- 开发调试
- CI/CD 测试
- 功能验证

### 生产环境 - 小型

**预期负载**：50-100 QPS，100 个 Route，1000 个 API Key

```yaml
resources:
  gateway:
    cpu: "2"
    memory: "4Gi"
    replicas: 2

  database:
    storage: 100Gi
    memory: 8Gi
    cpu: "4"
    replicas: 2  # 主从

  redis:
    memory: 2Gi
    replicas: 2  # 主从
```

### 生产环境 - 中型

**预期负载**：200-500 QPS，500 个 Route，5000 个 API Key

```yaml
resources:
  gateway:
    cpu: "4"
    memory: "8Gi"
    replicas: 4

  database:
    storage: 500Gi
    memory: 32Gi
    cpu: "8"
    replicas: 3  # 1 主 2 从 + 读写分离

  redis:
    memory: 8Gi
    replicas: 3  # 哨兵模式
```

### 生产环境 - 大型

**预期负载**：1000+ QPS，2000+ Route，50000+ API Key

```yaml
resources:
  gateway:
    cpu: "8"
    memory: "16Gi"
    replicas: 10
    hpa:
      minReplicas: 5
      maxReplicas: 20
      targetCPUUtilization: 70

  database:
    storage: 2Ti
    memory: 64Gi
    cpu: "16"
    replicas: 5  # 1 主 4 从
    read_replicas: 3

  redis:
    memory: 32Gi
    mode: cluster
    shards: 6
    replicas_per_shard: 2
```

---

## 连接池配置

### 数据库连接池

**公式**：

```
单实例 max_connections = min(
    PostgreSQL max_connections / Gateway 实例数,
    CPU 核数 × 4
)
```

**示例**：

| Gateway 实例数 | PG max_connections | 推荐 max_connections |
|----------------|--------------------|-----------------------|
| 2 | 100 | 20 |
| 5 | 200 | 30 |
| 10 | 500 | 40 |

```yaml
database:
  max_connections: 20
  min_connections: 5
  idle_timeout: 600
```

### Redis 连接池

```yaml
redis:
  pool_size: 10  # 每个实例
```

Redis 是单线程，不需要过大的连接池。

---

## 自动扩缩容

### Kubernetes HPA

```yaml
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: orthic-gateway-hpa
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: orthic-gateway
  minReplicas: 3
  maxReplicas: 20
  metrics:
    # CPU 利用率
    - type: Resource
      resource:
        name: cpu
        target:
          type: Utilization
          averageUtilization: 70

    # 内存利用率
    - type: Resource
      resource:
        name: memory
        target:
          type: Utilization
          averageUtilization: 80

    # 自定义指标：QPS
    - type: Pods
      pods:
        metric:
          name: orthic_requests_per_second
        target:
          type: AverageValue
          averageValue: "100"
  behavior:
    scaleUp:
      stabilizationWindowSeconds: 60
      policies:
        - type: Percent
          value: 100
          periodSeconds: 60
    scaleDown:
      stabilizationWindowSeconds: 300
      policies:
        - type: Percent
          value: 10
          periodSeconds: 60
```

### 扩容触发条件

| 指标 | 阈值 | 动作 |
|------|------|------|
| CPU | > 70% | 扩容 |
| 内存 | > 80% | 扩容 |
| QPS/实例 | > 150 | 扩容 |
| P99 延迟 | > 5s | 扩容 |

### 缩容保护

```yaml
behavior:
  scaleDown:
    stabilizationWindowSeconds: 300  # 5 分钟稳定期
    policies:
      - type: Percent
        value: 10  # 每次最多缩减 10%
        periodSeconds: 60
```

---

## 性能基准

### Gateway 性能参考

测试环境：4 CPU / 8GB 内存

| 场景 | QPS | P50 | P99 | 说明 |
|------|-----|-----|-----|------|
| 直通 | 500 | 5ms | 20ms | 无 Guardrails |
| 完整流程 | 200 | 15ms | 50ms | 含 PII 检测 |
| 流式响应 | 150 | - | - | SSE 连接 |

### Provider 响应时间参考

| Provider | 模型 | 首 Token | 完整响应 |
|----------|------|----------|----------|
| OpenAI | GPT-4o | 200ms | 2-10s |
| OpenAI | GPT-4o-mini | 100ms | 1-5s |
| Anthropic | Claude 3.5 Sonnet | 300ms | 3-15s |
| Anthropic | Claude 3 Haiku | 150ms | 1-5s |

**注意**：总延迟主要由 Provider 决定，Gateway 开销通常 < 50ms。

---

## 监控与调优

### 关键监控指标

```yaml
# 需要关注的指标
- orthic_gateway_requests_total          # 请求总数
- orthic_gateway_request_duration_seconds # 延迟分布
- orthic_errors_total            # 错误数
- orthic_db_pool_available       # 数据库连接池
- orthic_cache_hit_ratio         # 缓存命中率
- orthic_tokens_total            # Token 消耗
```

### 容量告警

```yaml
# 容量预警规则
groups:
  - name: capacity-alerts
    rules:
      # CPU 使用率高
      - alert: HighCPUUsage
        expr: |
          avg(rate(container_cpu_usage_seconds_total{pod=~"orthic-gateway.*"}[5m]))
          / avg(kube_pod_container_resource_limits{pod=~"orthic-gateway.*",resource="cpu"})
          > 0.8
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "CPU 使用率超过 80%，考虑扩容"

      # 内存使用率高
      - alert: HighMemoryUsage
        expr: |
          avg(container_memory_usage_bytes{pod=~"orthic-gateway.*"})
          / avg(kube_pod_container_resource_limits{pod=~"orthic-gateway.*",resource="memory"})
          > 0.85
        labels:
          severity: warning

      # 数据库存储即将满
      - alert: DatabaseStorageLow
        expr: |
          (pg_database_size_bytes / pg_tablespace_size_bytes) > 0.85
        labels:
          severity: warning
        annotations:
          summary: "数据库存储使用超过 85%"
```

### 周期性容量评估

建议每月进行容量评估：

1. **流量趋势**：过去 30 天 QPS 增长
2. **存储增长**：数据库和日志增长
3. **资源利用率**：平均 CPU/内存使用
4. **延迟趋势**：P99 延迟变化

```bash
# 生成容量报告
curl -G http://prometheus:9090/api/v1/query \
  --data-urlencode 'query=avg_over_time(orthic_gateway_requests_total[30d])' \
  | jq .
```

---

## 成本优化

### 资源优化建议

| 场景 | 优化方向 |
|------|----------|
| CPU 利用率 < 30% | 减少 CPU limit 或实例数 |
| 内存利用率 < 40% | 减少内存 limit |
| 缓存命中率 > 95% | 可减少 Redis 内存 |
| 数据库 IOPS 低 | 降低存储规格 |

### 分时扩缩容

针对有明显峰谷的业务：

```yaml
# 工作时间扩容
apiVersion: batch/v1
kind: CronJob
metadata:
  name: scale-up
spec:
  schedule: "0 9 * * 1-5"  # 周一至周五 9:00
  jobTemplate:
    spec:
      template:
        spec:
          containers:
            - name: kubectl
              command:
                - kubectl
                - scale
                - deployment/orthic-gateway
                - --replicas=10

---
# 非工作时间缩容
apiVersion: batch/v1
kind: CronJob
metadata:
  name: scale-down
spec:
  schedule: "0 21 * * 1-5"  # 周一至周五 21:00
  jobTemplate:
    spec:
      template:
        spec:
          containers:
            - name: kubectl
              command:
                - kubectl
                - scale
                - deployment/orthic-gateway
                - --replicas=3
```

---

## 下一步

- [Kubernetes 部署](../deployment/kubernetes.md) - 详细部署配置
- [运维监控](./operations.md) - 监控配置
- [配置参考](../deployment/configuration.md) - 配置调优
