# 分布式追踪

本文档介绍 Orthic Gateway 的 OpenTelemetry 分布式追踪功能。

## 概述

分布式追踪帮助你：
- 追踪请求在系统中的完整路径
- 定位性能瓶颈
- 调试复杂问题
- 分析依赖关系

## 架构

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│     Gateway     │────▶│  OTel Collector │────▶│     Jaeger      │
│  (Trace SDK)    │     │                 │     │   / Zipkin      │
└─────────────────┘     └─────────────────┘     └─────────────────┘
```

## 配置

### 启用追踪

```yaml
tracing:
  enabled: true
  service_name: orthic-gateway

  otlp:
    endpoint: http://collector:4317
    protocol: grpc  # grpc | http
```

### 采样策略

```yaml
tracing:
  sampling:
    strategy: probabilistic  # always | never | probabilistic | rate_limiting
    rate: 0.1               # 10% 采样

    # 总是采样的条件
    always_sample:
      - error: true          # 错误请求
      - latency_gt_ms: 5000  # 慢请求
```

## Span 结构

### 请求 Span

```
orthic.request
├── orthic.auth          # 认证
├── orthic.guardrails    # 内容检测
├── orthic.quota         # 配额检查
├── orthic.forward       # Provider 转发
│   └── http.request     # HTTP 请求
└── orthic.audit         # 审计日志
```

### Span 属性

遵循 [OpenTelemetry GenAI 语义约定](https://opentelemetry.io/docs/specs/semconv/gen-ai/)：

| 属性 | 描述 |
|------|------|
| `gen_ai.system` | Provider (openai, anthropic) |
| `gen_ai.request.model` | 请求模型 |
| `gen_ai.response.model` | 响应模型 |
| `gen_ai.usage.input_tokens` | 输入 Token |
| `gen_ai.usage.output_tokens` | 输出 Token |
| `gen_ai.request.temperature` | Temperature |
| `gen_ai.request.max_tokens` | Max Tokens |

自定义属性：

| 属性 | 描述 |
|------|------|
| `orthic.route_id` | Route ID |
| `orthic.api_key_id` | API Key ID |
| `orthic.cost_cents` | 成本（美分） |
| `orthic.stream` | 是否流式 |

## 传播上下文

### W3C Trace Context

```bash
curl http://gateway/v1/chat/completions \
  -H "traceparent: 00-xxx-yyy-01" \
  -H "Authorization: Bearer sk-air-xxx" \
  -d '{...}'
```

### B3 Format

```yaml
tracing:
  propagation:
    - w3c
    - b3
```

## Collector 配置

### OTel Collector 配置示例

```yaml
receivers:
  otlp:
    protocols:
      grpc:
        endpoint: 0.0.0.0:4317
      http:
        endpoint: 0.0.0.0:4318

processors:
  batch:
    timeout: 1s
    send_batch_size: 1000

  resource:
    attributes:
      - key: deployment.environment
        value: production
        action: insert

exporters:
  jaeger:
    endpoint: jaeger:14250
    tls:
      insecure: true

  otlp/tempo:
    endpoint: tempo:4317
    tls:
      insecure: true

service:
  pipelines:
    traces:
      receivers: [otlp]
      processors: [batch, resource]
      exporters: [jaeger, otlp/tempo]
```

## 后端集成

### Jaeger

```yaml
tracing:
  otlp:
    endpoint: http://jaeger:4317
```

访问 Jaeger UI：`http://jaeger:16686`

### Tempo + Grafana

```yaml
tracing:
  otlp:
    endpoint: http://tempo:4317
```

在 Grafana 中添加 Tempo 数据源查看追踪。

### Zipkin

```yaml
tracing:
  exporter: zipkin
  zipkin:
    endpoint: http://zipkin:9411/api/v2/spans
```

## 查询追踪

### 按 Trace ID 查询

```bash
# Jaeger API
curl "http://jaeger:16686/api/traces/{trace_id}"

# Tempo API
curl "http://tempo:3200/api/traces/{trace_id}"
```

### 按标签查询

```bash
# 查找慢请求
curl "http://jaeger:16686/api/traces?service=orthic-gateway&tags=latency_gt_5s"

# 查找错误请求
curl "http://jaeger:16686/api/traces?service=orthic-gateway&tags=error=true"
```

## 与日志关联

### 日志中包含 Trace ID

```yaml
logging:
  include_trace_id: true
```

日志输出：
```json
{
  "message": "Request completed",
  "trace_id": "abc123...",
  "span_id": "def456...",
  "route_id": "route_xxx"
}
```

### Grafana Loki 关联

在 Grafana 中配置日志和追踪的关联：

```yaml
datasources:
  - name: Loki
    derivedFields:
      - name: TraceID
        matcherRegex: '"trace_id":"(\w+)"'
        url: '$${__value.raw}'
        datasourceUid: tempo
```

## 性能考虑

### 开销控制

```yaml
tracing:
  # 限制属性数量
  max_attributes: 50

  # 限制事件数量
  max_events: 10

  # 禁用请求内容（减少传输量）
  include_content: false
```

### 批量导出

```yaml
tracing:
  batch:
    max_queue_size: 2048
    batch_timeout_ms: 5000
    max_export_batch_size: 512
```

## 下一步

- [指标系统](./metrics.md) - Prometheus 指标
- [审计日志](./logging.md) - 请求日志
- [部署配置](../../deployment/configuration.md) - 完整配置
