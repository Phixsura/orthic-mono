# 可观测性配置

本指南介绍如何配置 Orthic Gateway 的 Prometheus 指标和 OpenTelemetry 分布式追踪。

## Prometheus 指标

### 启用指标

```yaml
metrics:
  enabled: true
  port: 9090  # 指标暴露端口
```

### 访问指标

```bash
curl http://localhost:9090/metrics
```

### 可用指标

#### 请求指标

| 指标名 | 类型 | 标签 | 描述 |
|--------|------|------|------|
| `orthic_gateway_requests_total` | Counter | provider, model, status | 请求总数 |
| `orthic_gateway_request_duration_seconds` | Histogram | provider, model | 请求延迟分布 |
| `orthic_request_tokens_input` | Counter | provider, model | 输入 Token 总数 |
| `orthic_request_tokens_output` | Counter | provider, model | 输出 Token 总数 |

#### Provider 指标

| 指标名 | 类型 | 标签 | 描述 |
|--------|------|------|------|
| `orthic_provider_requests_total` | Counter | provider | Provider 请求总数 |
| `orthic_gateway_provider_errors_total` | Counter | provider, error_type | Provider 错误数 |
| `orthic_provider_latency_seconds` | Histogram | provider | Provider 响应延迟 |

#### 配额指标

| 指标名 | 类型 | 标签 | 描述 |
|--------|------|------|------|
| `orthic_gateway_quota_usage_rpm` | Gauge | endpoint_id | RPM 配额使用率 (0-1) |
| `orthic_gateway_quota_usage_tpm` | Gauge | endpoint_id | TPM 配额使用率 (0-1) |
| `orthic_gateway_quota_usage_rpd` | Gauge | endpoint_id | RPD 配额使用率 (0-1) |
| `orthic_gateway_quota_usage_tpd` | Gauge | endpoint_id | TPD 配额使用率 (0-1) |
| `orthic_quota_exceeded_total` | Counter | endpoint_id, quota_type | 配额超限次数 |

#### 信用指标

| 指标名 | 类型 | 标签 | 描述 |
|--------|------|------|------|
| `orthic_credit_balance` | Gauge | organization_id | 当前信用余额（分） |
| `orthic_credit_consumed_total` | Counter | organization_id | 累计消耗金额（分） |

#### 连接指标

| 指标名 | 类型 | 描述 |
|--------|------|------|
| `orthic_active_connections` | Gauge | 当前活跃连接数 |
| `orthic_stream_connections` | Gauge | 当前流式连接数 |

### Grafana Dashboard

推荐的 Dashboard 面板：

```json
{
  "panels": [
    {
      "title": "Request Rate",
      "expr": "rate(orthic_gateway_requests_total[5m])"
    },
    {
      "title": "P99 Latency",
      "expr": "histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m]))"
    },
    {
      "title": "Error Rate by Provider",
      "expr": "rate(orthic_gateway_provider_errors_total[5m])"
    },
    {
      "title": "Quota Usage",
      "expr": "orthic_gateway_quota_usage_rpm"
    }
  ]
}
```

### 告警规则示例

```yaml
groups:
  - name: orthic
    rules:
      # 高错误率告警
      - alert: HighErrorRate
        expr: rate(orthic_gateway_provider_errors_total[5m]) > 0.1
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "High error rate on {{ $labels.provider }}"

      # 配额即将耗尽
      - alert: QuotaNearlyExhausted
        expr: orthic_gateway_quota_usage_rpm > 0.9
        for: 1m
        labels:
          severity: warning
        annotations:
          summary: "Quota nearly exhausted for {{ $labels.endpoint_id }}"

      # 信用余额低
      - alert: LowCreditBalance
        expr: orthic_credit_balance < 1000  # < $10
        for: 5m
        labels:
          severity: critical
        annotations:
          summary: "Low credit balance for {{ $labels.organization_id }}"

      # 高延迟
      - alert: HighLatency
        expr: histogram_quantile(0.99, rate(orthic_gateway_request_duration_seconds_bucket[5m])) > 5
        for: 5m
        labels:
          severity: warning
        annotations:
          summary: "P99 latency > 5s on {{ $labels.provider }}"
```

## OpenTelemetry 分布式追踪

### 启用追踪

需要使用 `otel` feature 编译：

```bash
cargo build --release --features otel
```

配置：

```yaml
tracing:
  enabled: true
  otlp_endpoint: "http://localhost:4317"  # OTLP gRPC endpoint
  sample_rate: 1.0  # 采样率 (0.0-1.0)
```

### 追踪上下文

每个请求包含以下 Span：

```
request (root)
├── auth
├── quota_check
├── forward_to_provider
│   └── http_request
└── billing
```

Span 属性：

| 属性 | 描述 |
|------|------|
| `logid` | 请求唯一标识 |
| `api_key_id` | API Key ID |
| `endpoint_id` | Endpoint ID |
| `provider` | Provider 名称 |
| `model` | 模型名称 |
| `input_tokens` | 输入 Token 数 |
| `output_tokens` | 输出 Token 数 |

### 与 Jaeger 集成

```yaml
# docker-compose.yml
services:
  jaeger:
    image: jaegertracing/all-in-one:1.50
    ports:
      - "16686:16686"  # UI
      - "4317:4317"    # OTLP gRPC

  orthic-gateway:
    image: orthic-gateway:latest
    environment:
      - ORTHIC__TRACING__ENABLED=true
      - ORTHIC__TRACING__OTLP_ENDPOINT=http://jaeger:4317
```

### Trace Context 传播

Orthic Gateway 自动传播 W3C Trace Context：

```
Request Headers:
  traceparent: 00-xxx-yyy-01
  tracestate: ...
```

上游 Provider 请求会携带相同的 trace context（如果 Provider 支持）。

## 日志关联

每个请求的 `logid` 会出现在：

1. **日志**：`logid=log_abc123`
2. **响应头**：`X-Log-Id: log_abc123`
3. **Span 属性**：`logid: log_abc123`
4. **审计日志**：`log_id: log_abc123`

通过 `logid` 可以关联：日志 ↔ Trace ↔ Metrics ↔ 审计

## 部署架构

### 推荐架构

```
┌─────────────────┐     ┌─────────────────┐
│  Orthic Gateway        │────▶│  Prometheus     │
│  :9090/metrics  │     │                 │
└─────────────────┘     └────────┬────────┘
        │                        │
        │ OTLP                   │
        ▼                        ▼
┌─────────────────┐     ┌─────────────────┐
│  Jaeger/Tempo   │     │  Grafana        │
│  :4317          │     │  Dashboard      │
└─────────────────┘     └─────────────────┘
```

### Kubernetes 配置

```yaml
apiVersion: v1
kind: Service
metadata:
  name: orthic-metrics
  annotations:
    prometheus.io/scrape: "true"
    prometheus.io/port: "9090"
spec:
  selector:
    app: orthic-gateway
  ports:
    - name: metrics
      port: 9090
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: orthic
spec:
  template:
    spec:
      containers:
        - name: orthic
          env:
            - name: ORTHIC__METRICS__ENABLED
              value: "true"
            - name: ORTHIC__METRICS__PORT
              value: "9090"
            - name: ORTHIC__TRACING__ENABLED
              value: "true"
            - name: ORTHIC__TRACING__OTLP_ENDPOINT
              value: "http://tempo.monitoring:4317"
```

## 配置参考

```yaml
# Prometheus 指标
metrics:
  enabled: true
  port: 9090

# OpenTelemetry 追踪
tracing:
  enabled: true
  otlp_endpoint: "http://localhost:4317"
  sample_rate: 1.0  # 生产环境建议 0.1-0.5

# 日志
logging:
  level: info
  format: json
```
