# 分布式追踪

> **追踪每个请求的完整旅程**

分布式追踪让你像看 X 光片一样，清晰地看到每个请求在系统中经过的每一步、花费的每一毫秒。当请求变慢或出错时，追踪能帮你快速定位问题所在。

---

## 追踪能帮你做什么？

| 场景 | 追踪能告诉你 |
|------|-------------|
| **请求变慢了** | 是认证慢、Provider 慢、还是网络慢？ |
| **请求失败了** | 在哪个环节失败的？错误详情是什么？ |
| **想优化性能** | 哪些环节可以并行？哪些是瓶颈？ |
| **对接监控** | 与 Jaeger、Tempo 等工具无缝集成 |

---

## 符合 OpenTelemetry GenAI 标准

Orthic 的追踪严格遵循 [OpenTelemetry GenAI 语义约定](https://opentelemetry.io/docs/specs/semconv/gen-ai/) (v1.37+)，这意味着：

- 与业界标准一致，便于理解
- 可与任何 OTLP 兼容的后端集成
- 未来可享受生态系统升级

---

## 快速开始

### 1. 启用追踪

```yaml
# config.yaml
tracing:
  enabled: true
  service_name: orthic-gateway
  otlp:
    endpoint: http://jaeger:4317
```

### 2. 发送带追踪上下文的请求

```bash
curl http://your-gateway/v1/chat/completions \
  -H "Authorization: Bearer sk-orth-xxx" \
  -H "traceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01" \
  -d '{
    "model": "gpt-4o",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

### 3. 在 Jaeger 中查看

打开 `http://jaeger:16686`，搜索 `orthic-gateway` 服务。

---

## 请求追踪结构

每个 LLM 请求会生成以下 Span 结构：

```
gen_ai.chat (根 Span - 整个请求的生命周期)
│
├── orthic.auth        (10ms)   认证 + 路由解析
├── orthic.guardrails  (20ms)   内容安全检查
├── orthic.quota       (5ms)    配额检查
├── orthic.budget      (3ms)    预算检查
├── orthic.forward     (800ms)  调用 Provider
│   └── http.request   (780ms)  实际 HTTP 请求
├── orthic.billing     (15ms)   计费处理
└── orthic.audit       (10ms)   审计日志
```

这样你就能一眼看出：**Provider 调用占了 800ms，是主要耗时**。

---

## GenAI Span 属性

根 Span (`gen_ai.chat`) 包含丰富的 LLM 相关属性：

### 标准 GenAI 属性

| 属性 | 说明 | 示例 |
|------|------|------|
| `gen_ai.system` | 系统标识 | `orthic` |
| `gen_ai.operation.name` | 操作类型 | `chat` |
| `gen_ai.request.model` | 请求的模型 | `gpt-4o` |
| `gen_ai.provider.name` | Provider 名称 | `openai` |

### Token 使用量

| 属性 | 说明 | 示例 |
|------|------|------|
| `gen_ai.usage.input_tokens` | 输入 Token | `150` |
| `gen_ai.usage.output_tokens` | 输出 Token | `200` |
| `gen_ai.usage.total_tokens` | 总 Token | `350` |

### 请求参数

| 属性 | 说明 | 示例 |
|------|------|------|
| `gen_ai.request.temperature` | Temperature | `0.7` |
| `gen_ai.request.max_tokens` | 最大输出 Token | `1024` |
| `gen_ai.response.finish_reason` | 完成原因 | `stop` |

### Orthic 自定义属性

| 属性 | 说明 | 示例 |
|------|------|------|
| `orthic.route_id` | Route ID | `route_prod_chat` |
| `orthic.route_name` | Route 名称 | `Production Chat` |
| `orthic.api_key_id` | API Key ID | `key_abc123` |
| `orthic.workspace_id` | 工作空间 ID | `ws_xyz` |
| `orthic.organization_id` | 组织 ID | `org_abc` |
| `orthic.provider_id` | Provider ID | `prov_123` |
| `orthic.cost_usd` | 成本（美元） | `0.015` |
| `orthic.streaming` | 是否流式 | `true` |
| `orthic.synthetic` | 是否合成测试 | `false` |
| `orthic.fallback_used` | 是否使用了降级 | `false` |

### 会话追踪属性

支持多轮对话场景下的链路关联：

| 属性 | 说明 | 示例 |
|------|------|------|
| `orthic.session_id` | 会话 ID | `sess_abc123` |
| `orthic.trace_id` | 原始 Trace ID | `abc123def456` |
| `orthic.parent_span_id` | 父 Span ID | `span12345` |
| `orthic.span_id` | 当前 Span ID | `span67890` |
| `orthic.span_index` | Span 序号 | `3` |

### 错误属性

当请求失败时，会记录错误信息：

| 属性 | 说明 | 示例 |
|------|------|------|
| `error` | 是否错误 | `true` |
| `error.type` | 错误类型 | `rate_limited` |
| `error.message` | 错误消息 | `Rate limit exceeded` |
| `http.status_code` | HTTP 状态码 | `429` |

---

## 传播追踪上下文

### W3C Trace Context（推荐）

使用标准 `traceparent` header 传递追踪上下文：

```
traceparent: {version}-{trace_id}-{parent_span_id}-{flags}
```

示例：

```bash
curl http://your-gateway/v1/chat/completions \
  -H "traceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01" \
  -H "Authorization: Bearer sk-orth-xxx" \
  -d '{...}'
```

格式说明：

| 字段 | 长度 | 说明 |
|------|------|------|
| version | 2 字符 | 版本号，固定为 `00` |
| trace_id | 32 字符 | 全局唯一的 Trace ID |
| parent_span_id | 16 字符 | 父 Span ID |
| flags | 2 字符 | 采样标志，`01` = 采样 |

### 为什么要传递上下文？

当你的应用已经使用 OpenTelemetry，传递 `traceparent` 可以：

1. **关联请求** — 你的应用 Span 和 Orthic Span 属于同一条 Trace
2. **端到端追踪** — 从用户点击到 LLM 响应的完整链路
3. **问题定位** — 快速找到慢请求的根源

```
你的应用 Span
└── Orthic Gateway Span (gen_ai.chat)
    └── Provider HTTP Span
```

### B3 格式（兼容）

如果你的系统使用 B3 格式：

```yaml
tracing:
  propagation:
    - w3c
    - b3
```

---

## 配置追踪

### 基础配置

```yaml
tracing:
  enabled: true
  service_name: orthic-gateway

  # OTLP 导出
  otlp:
    endpoint: http://jaeger:4317
    protocol: grpc  # grpc | http
```

### 采样策略

控制采样率以平衡观测能力和存储成本：

```yaml
tracing:
  sampling:
    strategy: probabilistic  # always | never | probabilistic
    rate: 0.1               # 采样 10%

    # 这些请求始终采样
    always_sample:
      - error: true          # 错误请求
      - latency_gt_ms: 5000  # 慢请求（>5秒）
```

| 策略 | 说明 | 适用场景 |
|------|------|----------|
| `always` | 全量采样 | 开发环境、低流量 |
| `probabilistic` | 按比例采样 | 生产环境 |
| `never` | 不采样 | 临时禁用 |

### 推荐采样配置

| 环境 | 采样率 | 说明 |
|------|--------|------|
| 开发 | 100% | 调试需要全量数据 |
| 测试 | 50% | 平衡调试和存储 |
| 生产 | 10% | 节省存储成本 |

---

## 集成监控后端

### Jaeger

最流行的开源追踪后端：

```yaml
tracing:
  otlp:
    endpoint: http://jaeger:4317
```

访问 UI: `http://jaeger:16686`

### Grafana Tempo

与 Grafana 深度集成：

```yaml
tracing:
  otlp:
    endpoint: http://tempo:4317
```

在 Grafana 中添加 Tempo 数据源。

### Zipkin

传统选择：

```yaml
tracing:
  exporter: zipkin
  zipkin:
    endpoint: http://zipkin:9411/api/v2/spans
```

---

## OTel Collector 配置

推荐使用 OpenTelemetry Collector 作为中间层：

```yaml
# otel-collector.yaml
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

  # 添加环境标签
  resource:
    attributes:
      - key: deployment.environment
        value: production
        action: insert

exporters:
  # 同时导出到 Jaeger 和 Tempo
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

好处：
- 统一接收端点
- 批量处理，减少网络开销
- 灵活路由到多个后端

---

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
  "trace_id": "4bf92f3577b34da6a3ce929d0e0e4736",
  "span_id": "00f067aa0ba902b7",
  "route_id": "route_xxx",
  "latency_ms": 1200
}
```

### Grafana 关联

在 Grafana 中配置 Loki 到 Tempo 的关联：

```yaml
# Loki 数据源配置
datasources:
  - name: Loki
    derivedFields:
      - name: TraceID
        matcherRegex: '"trace_id":"(\w+)"'
        url: '$${__value.raw}'
        datasourceUid: tempo
```

这样可以从日志一键跳转到对应的追踪。

---

## 查询追踪

### 按 Trace ID 查询

```bash
# Jaeger
curl "http://jaeger:16686/api/traces/{trace_id}"

# Tempo
curl "http://tempo:3200/api/traces/{trace_id}"
```

### 按条件查询

```bash
# 查找慢请求（Jaeger）
curl "http://jaeger:16686/api/traces?service=orthic-gateway&minDuration=5s"

# 查找特定 Route
curl "http://jaeger:16686/api/traces?service=orthic-gateway&tags={\"orthic.route_id\":\"route_xxx\"}"

# 查找错误请求
curl "http://jaeger:16686/api/traces?service=orthic-gateway&tags={\"error\":\"true\"}"

# 查找特定模型
curl "http://jaeger:16686/api/traces?service=orthic-gateway&tags={\"gen_ai.request.model\":\"gpt-4o\"}"
```

---

## 性能优化

### 控制开销

```yaml
tracing:
  # 限制属性数量
  max_attributes: 50

  # 限制事件数量
  max_events: 10

  # 不记录请求/响应内容（减少传输量）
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

---

## 常见问题

### Q: 追踪会影响请求延迟吗？

A: 影响极小（< 1ms）。追踪数据是异步批量导出的，不会阻塞请求处理。

### Q: 采样率设多少合适？

A: 取决于流量和存储预算：
- 低流量（< 100 QPS）: 100%
- 中流量（100-1000 QPS）: 10-50%
- 高流量（> 1000 QPS）: 1-10%

错误请求建议始终采样。

### Q: 如何关联我的应用和 Orthic 的追踪？

A: 在请求中传递 `traceparent` header。你的应用生成 Trace ID，Orthic 作为子 Span 加入同一条 Trace。

### Q: GenAI 语义约定有什么好处？

A:
- 与 OpenTelemetry 生态一致
- 追踪工具原生支持（未来会有 LLM 专用视图）
- 便于与其他 GenAI 应用的追踪对比

### Q: 会话追踪属性是用来做什么的？

A: 用于多轮对话场景。通过 `session_id` 可以关联同一个会话的所有请求，通过 `span_index` 可以看到对话的顺序。

---

## 下一步

- [审计日志](./logging.md) — 记录请求详情
- [指标系统](./metrics.md) — 监控关键指标
- [预算控制](./budget.md) — 控制支出
