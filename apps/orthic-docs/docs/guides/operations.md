# 运维与监控指南

本指南帮助运维人员日常管理和监控 Orthic Gateway。

---

## 健康检查

### 端点说明

Orthic Gateway 提供以下健康检查端点：

| 端点 | 用途 | 返回值 |
|------|------|--------|
| `/health` | 基础存活检查 | `200 OK` |
| `/health/ready` | 就绪检查（含依赖） | `200 OK` / `503 Service Unavailable` |
| `/health/live` | 存活检查 | `200 OK` |

### 存活检查 (Liveness)

```bash
curl http://gateway:8080/health/live
```

返回示例：
```json
{
  "status": "healthy"
}
```

用途：Kubernetes liveness probe，检测进程是否正常运行。

### 就绪检查 (Readiness)

```bash
curl http://gateway:8080/health/ready
```

返回示例：
```json
{
  "status": "ready",
  "checks": {
    "database": "ok",
    "redis": "ok"
  }
}
```

异常返回：
```json
{
  "status": "not_ready",
  "checks": {
    "database": "ok",
    "redis": "error: connection refused"
  }
}
```

用途：Kubernetes readiness probe，确保服务可以接收流量。

### Kubernetes 配置示例

```yaml
livenessProbe:
  httpGet:
    path: /health/live
    port: 8080
  initialDelaySeconds: 5
  periodSeconds: 10
  failureThreshold: 3

readinessProbe:
  httpGet:
    path: /health/ready
    port: 8080
  initialDelaySeconds: 10
  periodSeconds: 5
  failureThreshold: 3
```

---

## 监控告警配置

### Prometheus 告警规则

将以下规则添加到 Prometheus Alertmanager：

```yaml
groups:
  - name: orthic-gateway
    rules:
      # 服务不可用
      - alert: OrthicGatewayDown
        expr: up{job="orthic-gateway"} == 0
        for: 1m
        labels:
          severity: critical
        annotations:
          summary: "Orthic Gateway 实例宕机"
          description: "实例 {{ $labels.instance }} 已不可用超过 1 分钟"

      # 高错误率
      - alert: OrthicHighErrorRate
        expr: |
          sum(rate(orthic_errors_total[5m]))
          /
          sum(rate(orthic_gateway_requests_total[5m]))
          > 0.05
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "错误率超过 5%"
          description: "当前错误率: {{ $value | humanizePercentage }}"

      # 高 P99 延迟
      - alert: OrthicHighLatency
        expr: |
          histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m]))
          > 10
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "P99 延迟超过 10 秒"
          description: "当前 P99 延迟: {{ $value | humanizeDuration }}"

      # 配额即将耗尽
      - alert: OrthicQuotaLow
        expr: |
          (orthic_quota_remaining / orthic_quota_limit) < 0.1
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "配额剩余不足 10%"
          description: "Route {{ $labels.route_id }} 配额剩余 {{ $value | humanizePercentage }}"

      # 信用余额不足
      - alert: OrthicLowCredit
        expr: orthic_credit_balance < 100
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "信用余额不足"
          description: "当前余额: ${{ $value }}"

      # 数据库连接池耗尽
      - alert: OrthicDbPoolExhausted
        expr: |
          orthic_db_pool_available / orthic_db_pool_size < 0.1
        for: 2m
        labels:
          severity: critical
        annotations:
          summary: "数据库连接池即将耗尽"
          description: "可用连接: {{ $value | humanizePercentage }}"

      # Redis 连接失败
      - alert: OrthicRedisError
        expr: increase(orthic_redis_errors_total[5m]) > 10
        for: 2m
        labels:
          severity: warning
        annotations:
          summary: "Redis 连接异常"
          description: "5 分钟内错误数: {{ $value }}"

      # Provider 不可用
      - alert: OrthicProviderUnhealthy
        expr: orthic_provider_healthy == 0
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "Provider 不可用"
          description: "Provider {{ $labels.provider }} 健康检查失败"
```

### 通知渠道配置

#### Slack 通知

```yaml
# alertmanager.yml
receivers:
  - name: 'slack-notifications'
    slack_configs:
      - api_url: 'https://hooks.slack.com/services/xxx'
        channel: '#orthic-alerts'
        title: '{{ .GroupLabels.alertname }}'
        text: '{{ .CommonAnnotations.description }}'

route:
  receiver: 'slack-notifications'
  group_by: ['alertname']
  group_wait: 30s
  group_interval: 5m
  repeat_interval: 4h
```

#### 企业微信通知

```yaml
receivers:
  - name: 'wechat-notifications'
    webhook_configs:
      - url: 'https://qyapi.weixin.qq.com/cgi-bin/webhook/send?key=xxx'
        send_resolved: true
```

#### 钉钉通知

```yaml
receivers:
  - name: 'dingtalk-notifications'
    webhook_configs:
      - url: 'https://oapi.dingtalk.com/robot/send?access_token=xxx'
        send_resolved: true
```

---

## 日志收集

### 结构化日志格式

Orthic 输出 JSON 格式日志，包含以下字段：

```json
{
  "timestamp": "2024-01-15T10:30:00.123Z",
  "level": "info",
  "target": "orthic_gateway::pipeline",
  "message": "Request completed",
  "log_id": "log_abc123",
  "trace_id": "4bf92f3577b34da6a3ce929d0e0e4736",
  "span_id": "00f067aa0ba902b7",
  "route_id": "rt_xxx",
  "api_key_id": "key_xxx",
  "latency_ms": 1234,
  "status": "success"
}
```

### 对接 ELK Stack

#### Filebeat 配置

```yaml
# filebeat.yml
filebeat.inputs:
  - type: container
    paths:
      - /var/lib/docker/containers/*/*.log
    processors:
      - add_kubernetes_metadata: ~
      - decode_json_fields:
          fields: ["message"]
          target: ""
          overwrite_keys: true

output.elasticsearch:
  hosts: ["elasticsearch:9200"]
  index: "orthic-logs-%{+yyyy.MM.dd}"

setup.kibana:
  host: "kibana:5601"
```

#### Elasticsearch Index Template

```json
{
  "index_patterns": ["orthic-logs-*"],
  "mappings": {
    "properties": {
      "timestamp": { "type": "date" },
      "level": { "type": "keyword" },
      "log_id": { "type": "keyword" },
      "trace_id": { "type": "keyword" },
      "route_id": { "type": "keyword" },
      "api_key_id": { "type": "keyword" },
      "latency_ms": { "type": "integer" },
      "status": { "type": "keyword" },
      "input_tokens": { "type": "integer" },
      "output_tokens": { "type": "integer" }
    }
  }
}
```

### 对接 Loki

#### Promtail 配置

```yaml
# promtail.yml
server:
  http_listen_port: 9080

positions:
  filename: /tmp/positions.yaml

clients:
  - url: http://loki:3100/loki/api/v1/push

scrape_configs:
  - job_name: orthic
    kubernetes_sd_configs:
      - role: pod
    relabel_configs:
      - source_labels: [__meta_kubernetes_pod_label_app]
        regex: orthic-gateway
        action: keep
    pipeline_stages:
      - json:
          expressions:
            level: level
            log_id: log_id
            route_id: route_id
      - labels:
          level:
          route_id:
```

### 关键日志字段说明

| 字段 | 描述 | 用途 |
|------|------|------|
| `log_id` | 唯一请求标识 | 关联单个请求的所有日志 |
| `trace_id` | 分布式追踪 ID | 跨服务追踪 |
| `route_id` | Route 标识 | 按 Route 分析 |
| `api_key_id` | API Key 标识 | 按客户端分析 |
| `latency_ms` | 请求延迟 | 性能分析 |
| `status` | 请求状态 | 成功/失败分析 |
| `error_code` | 错误码 | 错误分类 |

---

## 性能调优

### 连接池配置

#### 数据库连接池

```yaml
database:
  # 根据实例数和并发量调整
  # 建议: max_connections = (CPU * 2) + 有效磁盘数
  max_connections: 20
  min_connections: 5

  # 连接空闲超时
  idle_timeout: 600

  # 连接获取超时
  acquire_timeout: 30
```

调优建议：
- 多实例部署时，总连接数 = 单实例 max_connections × 实例数
- PostgreSQL 默认 max_connections = 100，确保不超过
- 监控 `orthic_db_pool_available` 指标

#### Redis 连接池

```yaml
redis:
  pool_size: 10

  # 超时配置
  connect_timeout: 5
  read_timeout: 5
  write_timeout: 5
```

调优建议：
- Redis 单线程，pool_size 无需过大
- 集群模式下每个节点一个连接池

### 缓存配置

```yaml
cache:
  l1:
    # 本地缓存容量，根据内存调整
    max_capacity: 10000
    # 本地缓存 TTL
    ttl_seconds: 300

  l2:
    enabled: true
    # Redis 缓存 TTL
    ttl_seconds: 3600
```

调优建议：
- L1 缓存命中率目标：> 80%
- 监控 `orthic_cache_hit_ratio` 指标
- 内存充足时可增大 `max_capacity`

### 工作线程配置

```yaml
server:
  # 默认等于 CPU 核数
  workers: 4
```

调优建议：
- CPU 密集型场景：workers = CPU 核数
- IO 密集型场景：workers = CPU 核数 × 2
- 监控 CPU 使用率，避免过度配置

---

## 日常运维操作

### 配置热更新

Route 配置修改后自动生效，无需重启：

1. 通过 Web Console 修改配置
2. 系统自动通过 Redis Pub/Sub 通知所有实例
3. 各实例清除本地缓存
4. 下一个请求自动加载新配置

验证配置生效：
```bash
# 检查 Redis Pub/Sub 消息
redis-cli SUBSCRIBE orthic:invalidate
```

### 优雅关闭

发送 SIGTERM 信号后，Gateway 会：

1. 停止接收新请求
2. 等待进行中的请求完成（最多 30 秒）
3. 关闭数据库和 Redis 连接
4. 退出进程

Kubernetes 配置：
```yaml
terminationGracePeriodSeconds: 30
lifecycle:
  preStop:
    exec:
      command: ["sleep", "5"]  # 等待负载均衡摘除
```

### 扩缩容

#### 水平扩容

```bash
# Kubernetes
kubectl scale deployment orthic-gateway --replicas=5

# Docker Compose
docker-compose up -d --scale gateway=5
```

扩容检查：
- 新实例就绪检查通过
- 负载均衡正确分发流量
- 监控各实例指标分布

#### 垂直扩容

调整资源限制：
```yaml
resources:
  requests:
    cpu: "1"
    memory: "2Gi"
  limits:
    cpu: "2"
    memory: "4Gi"
```

### 备份与恢复

#### 数据库备份

```bash
# PostgreSQL 备份
pg_dump -h localhost -U orthic -d orthic -F c -f orthic_backup.dump

# 恢复
pg_restore -h localhost -U orthic -d orthic orthic_backup.dump
```

#### 配置导出

通过 Web Console 导出 Route 配置：

1. 进入 **Settings > Export**
2. 选择要导出的内容（Route、Provider 等）
3. 下载 JSON 文件

---

## 监控 Dashboard

### 关键指标面板

| 面板 | 指标 | 告警阈值 |
|------|------|----------|
| QPS | `rate(orthic_gateway_requests_total[1m])` | - |
| 成功率 | `success / total` | < 95% |
| P50 延迟 | `histogram_quantile(0.5, ...)` | > 2s |
| P99 延迟 | `histogram_quantile(0.99, ...)` | > 10s |
| 错误率 | `errors / total` | > 5% |
| Token/分钟 | `rate(orthic_tokens_total[1m])` | - |
| 成本/小时 | `increase(orthic_gateway_cost_total[1h])` | 超预算 |

### Grafana Dashboard 导入

1. 登录 Grafana
2. 点击 **+ > Import**
3. 上传 Dashboard JSON 或输入 Dashboard ID
4. 选择 Prometheus 数据源
5. 点击 **Import**

---

## 下一步

- [故障排查指南](./troubleshooting.md) - 常见问题诊断
- [安全最佳实践](./security-best-practices.md) - 生产环境安全加固
- [容量规划](./capacity-planning.md) - 资源规划建议
