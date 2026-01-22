# Orthic Gateway OpenTelemetry 集成设计

本文档描述 Orthic Gateway 的 OpenTelemetry (OTLP) 集成方案，包括 Spans、Metrics 的上报，以及与现有 PostgreSQL 存储的协同设计。

## 目录

1. [设计目标](#设计目标)
2. [架构概览](#架构概览)
3. [数据流设计](#数据流设计)
4. [Spans 设计](#spans-设计)
5. [Metrics 设计](#metrics-设计)
6. [存储策略](#存储策略)
7. [OTel Collector 配置](#otel-collector-配置)
8. [Gateway 实现](#gateway-实现)
9. [Console API 集成](#console-api-集成)
10. [部署配置](#部署配置)
11. [Dashboard 查询](#dashboard-查询)

---

## 设计目标

### 核心需求

1. **完整可观测性**: Spans (分布式追踪) + Metrics (指标) + Logs (日志)
2. **实时性**: P50/P99 延迟、QPS 等实时指标从 Prometheus 查询
3. **历史分析**: 详细请求日志存储在 PostgreSQL，支持复杂查询
4. **合成流量隔离**: Synthetic Traffic 只上报 OTLP，不写入数据库

### 设计原则

- **遵循 OpenTelemetry GenAI 语义约定** (v1.37+)
- **数据采集与存储分离**，避免厂商锁定
- **标签驱动**，通过标签区分真实/合成流量

---

## 架构概览

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           Orthic Gateway                                    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   ┌─────────────────┐              ┌─────────────────┐                      │
│   │  Real Traffic   │              │ Synthetic Traffic│                      │
│   │  (用户请求)      │              │  (Mock 流量)     │                      │
│   └────────┬────────┘              └────────┬────────┘                      │
│            │                                │                                │
│            ▼                                ▼                                │
│   ┌──────────────────────────────────────────────────────────────────────┐  │
│   │                         Gateway Pipeline                              │  │
│   │  Auth → Quota → Billing → Forward → Usage & Telemetry                │  │
│   └──────────────────────────────────────────────────────────────────────┘  │
│            │                                │                                │
│            ▼                                ▼                                │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                    Telemetry Layer                                   │   │
│   │                                                                      │   │
│   │   Real Traffic:                    Synthetic Traffic:                │   │
│   │   ├─ OTLP Spans ────────────────►  ├─ OTLP Spans ─────────────────► │   │
│   │   ├─ OTLP Metrics ──────────────►  ├─ OTLP Metrics ───────────────► │   │
│   │   └─ PostgreSQL (usage_records) ✓  └─ PostgreSQL ✗ (不写入!)        │   │
│   │                                                                      │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                              │                                               │
└──────────────────────────────┼───────────────────────────────────────────────┘
                               │ OTLP (gRPC :4317)
                               ▼
              ┌────────────────────────────────────────┐
              │       OpenTelemetry Collector          │
              │                                        │
              │  Receivers:  otlp (grpc, http)        │
              │  Processors: batch, memory_limiter    │
              │  Exporters:  prometheus, otlp/jaeger  │
              └────────────────┬───────────────────────┘
                               │
          ┌────────────────────┼────────────────────┐
          ▼                    ▼                    ▼
┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐
│   Prometheus    │  │  Jaeger/Tempo   │  │   PostgreSQL    │
│   (Metrics)     │  │   (Traces)      │  │   (Logs/Audit)  │
│                 │  │                 │  │                 │
│ - Real + Synth  │  │ - Real + Synth  │  │ - Real Only!    │
│ - P50/P99/P999  │  │ - Request Spans │  │ - usage_records │
│ - QPS/Counters  │  │ - Full Context  │  │ - chat_logs     │
│ - Gauges        │  │                 │  │ - audit_logs    │
└─────────────────┘  └─────────────────┘  └─────────────────┘
          │                    │                    │
          └────────────────────┼────────────────────┘
                               ▼
                    ┌─────────────────────┐
                    │    Console API      │
                    │                     │
                    │  - PromQL 查询      │
                    │  - SQL 查询         │
                    └──────────┬──────────┘
                               │
                               ▼
                    ┌─────────────────────┐
                    │    Dashboard        │
                    │   (React 前端)      │
                    └─────────────────────┘
```

---

## 数据流设计

### 三种信号的职责

| 信号类型 | 存储系统 | 数据内容 | 保留期 | 查询方式 |
|---------|---------|---------|-------|---------|
| **Metrics** | Prometheus | Counters, Histograms, Gauges | 15-30 天 | PromQL |
| **Traces** | Jaeger/Tempo | Spans with attributes | 7-14 天 | TraceQL / API |
| **Logs** | PostgreSQL | 完整请求/响应详情 | 90 天+ | SQL |

### 真实流量 vs 合成流量

| 数据类型 | Real Traffic | Synthetic Traffic |
|---------|--------------|-------------------|
| **OTLP Spans** | ✅ 上报 | ✅ 上报 (标签: `synthetic=true`) |
| **OTLP Metrics** | ✅ 上报 | ✅ 上报 (标签: `synthetic=true`) |
| **PostgreSQL** | ✅ 写入 | ❌ **不写入** |

**设计理由**:
- 合成流量用于验证系统健康，需要在 Prometheus 中可见
- 合成流量不应污染真实的业务数据统计
- 通过标签可以在 Dashboard 中灵活筛选

---

## Spans 设计

### OpenTelemetry GenAI 语义约定

遵循 [OpenTelemetry GenAI Semantic Conventions](https://opentelemetry.io/docs/specs/semconv/gen-ai/) v1.37+。

### Span 结构

```
Trace: orthic_request_{trace_id}
│
├── Span: gen_ai.chat (Root Span)
│   ├── Attributes:
│   │   ├── gen_ai.system: "orthic"
│   │   ├── gen_ai.request.model: "gpt-4"
│   │   ├── gen_ai.provider.name: "openai"
│   │   ├── gen_ai.operation.name: "chat"
│   │   ├── gen_ai.request.temperature: 0.7
│   │   ├── gen_ai.request.max_tokens: 1000
│   │   ├── gen_ai.usage.input_tokens: 150
│   │   ├── gen_ai.usage.output_tokens: 300
│   │   ├── gen_ai.response.finish_reason: "stop"
│   │   │
│   │   ├── orthic.route_id: "rt_xxx"
│   │   ├── orthic.api_key_id: "key_xxx"
│   │   ├── orthic.workspace_id: "ws_xxx"
│   │   ├── orthic.organization_id: "org_xxx"
│   │   ├── orthic.provider_id: "prv_xxx"
│   │   ├── orthic.synthetic: false
│   │   ├── orthic.streaming: true
│   │   └── orthic.fallback_used: false
│   │
│   ├── Events:
│   │   ├── gen_ai.content.prompt (输入内容)
│   │   └── gen_ai.content.completion (输出内容)
│   │
│   └── Child Spans:
│       ├── Span: orthic.pipeline.auth
│       ├── Span: orthic.pipeline.quota_check
│       ├── Span: orthic.pipeline.billing
│       ├── Span: orthic.provider.request (Provider 调用)
│       │   ├── http.method: "POST"
│       │   ├── http.url: "https://api.openai.com/v1/chat/completions"
│       │   ├── http.status_code: 200
│       │   └── Duration: 1.2s
│       └── Span: orthic.pipeline.usage_record
```

### Span Attributes 定义

#### GenAI 标准属性 (必须)

| 属性名 | 类型 | 说明 | 示例 |
|-------|------|------|------|
| `gen_ai.system` | string | 系统标识 | `"orthic"` |
| `gen_ai.request.model` | string | 请求模型 | `"gpt-4"` |
| `gen_ai.provider.name` | string | Provider 名称 | `"openai"` |
| `gen_ai.operation.name` | string | 操作类型 | `"chat"` |
| `gen_ai.request.temperature` | float | 温度参数 | `0.7` |
| `gen_ai.request.max_tokens` | int | 最大 Token | `1000` |
| `gen_ai.usage.input_tokens` | int | 输入 Token | `150` |
| `gen_ai.usage.output_tokens` | int | 输出 Token | `300` |
| `gen_ai.usage.total_tokens` | int | 总 Token | `450` |
| `gen_ai.response.finish_reason` | string | 结束原因 | `"stop"` |

#### Orthic Gateway 自定义属性

| 属性名 | 类型 | 说明 | 示例 |
|-------|------|------|------|
| `orthic.route_id` | string | 路由 ID | `"rt_xxx"` |
| `orthic.api_key_id` | string | API Key ID | `"key_xxx"` |
| `orthic.workspace_id` | string | 工作区 ID | `"ws_xxx"` |
| `orthic.organization_id` | string | 组织 ID | `"org_xxx"` |
| `orthic.provider_id` | string | Provider ID | `"prv_xxx"` |
| `orthic.synthetic` | bool | 是否合成流量 | `false` |
| `orthic.streaming` | bool | 是否流式 | `true` |
| `orthic.fallback_used` | bool | 是否使用 Fallback | `false` |
| `orthic.cost_usd` | float | 成本 (USD) | `0.0045` |

#### 错误属性 (当发生错误时)

| 属性名 | 类型 | 说明 | 示例 |
|-------|------|------|------|
| `error` | bool | 是否错误 | `true` |
| `error.type` | string | 错误类型 | `"rate_limit"` |
| `error.message` | string | 错误信息 | `"Rate limit exceeded"` |
| `http.status_code` | int | HTTP 状态码 | `429` |

---

## Metrics 设计

### 指标命名规范

遵循 Prometheus 命名约定 + GenAI 语义:

```
{namespace}_{subsystem}_{metric}_{unit}
```

示例: `orthic_gateway_request_duration_seconds`

### 核心指标定义

#### 1. 请求指标 (Request Metrics)

| 指标名 | 类型 | 标签 | 说明 |
|-------|------|------|------|
| `orthic_gateway_requests_total` | Counter | provider, model, status, route_id, api_key_id, synthetic | 请求总数 |
| `orthic_gateway_request_duration_seconds` | Histogram | provider, model, route_id, synthetic | 请求延迟分布 |
| `orthic_request_tokens_input_total` | Counter | provider, model, route_id, synthetic | 输入 Token 总数 |
| `orthic_request_tokens_output_total` | Counter | provider, model, route_id, synthetic | 输出 Token 总数 |

#### 2. Provider 指标

| 指标名 | 类型 | 标签 | 说明 |
|-------|------|------|------|
| `orthic_provider_requests_total` | Counter | provider, model, status | Provider 请求数 |
| `orthic_gateway_provider_errors_total` | Counter | provider, error_type | Provider 错误数 |
| `orthic_provider_latency_seconds` | Histogram | provider, model | Provider 响应延迟 |

#### 3. 配额指标 (Quota Metrics)

| 指标名 | 类型 | 标签 | 说明 |
|-------|------|------|------|
| `orthic_gateway_quota_usage_ratio` | Gauge | route_id, quota_type | 配额使用率 (0-1) |
| `orthic_quota_exceeded_total` | Counter | route_id, quota_type | 配额超限次数 |
| `orthic_quota_remaining` | Gauge | route_id, quota_type | 剩余配额 |

#### 4. 成本指标 (Cost Metrics)

| 指标名 | 类型 | 标签 | 说明 |
|-------|------|------|------|
| `orthic_cost_usd_total` | Counter | provider, model, route_id, workspace_id | 累计成本 (USD) |
| `orthic_credit_balance_usd` | Gauge | organization_id | 信用余额 (USD) |
| `orthic_credit_consumed_usd_total` | Counter | organization_id | 信用消耗 (USD) |

#### 5. 连接指标 (Connection Metrics)

| 指标名 | 类型 | 标签 | 说明 |
|-------|------|------|------|
| `orthic_active_connections` | Gauge | - | 活跃连接数 |
| `orthic_stream_connections` | Gauge | - | 流式连接数 |

### Histogram Buckets

```rust
// 请求延迟分桶 (秒)
const LATENCY_BUCKETS: &[f64] = &[
    0.05,   // 50ms
    0.1,    // 100ms
    0.25,   // 250ms
    0.5,    // 500ms
    1.0,    // 1s
    2.5,    // 2.5s
    5.0,    // 5s
    10.0,   // 10s
    30.0,   // 30s
];
```

### 关键标签

| 标签名 | 说明 | 值示例 |
|-------|------|-------|
| `provider` | Provider 类型 | `openai`, `anthropic`, `deepseek` |
| `model` | 模型名称 | `gpt-4`, `claude-3-opus` |
| `status` | 请求状态 | `success`, `error` |
| `error_type` | 错误类型 | `timeout`, `rate_limit`, `auth`, `server_error` |
| `route_id` | 路由 ID | `rt_xxx` |
| `api_key_id` | API Key ID | `key_xxx` |
| `workspace_id` | 工作区 ID | `ws_xxx` |
| `quota_type` | 配额类型 | `rpm`, `tpm`, `rpd`, `tpd` |
| `synthetic` | 合成流量标识 | `true`, `false` |

---

## 存储策略

### 数据保留策略

| 存储系统 | 数据类型 | 保留期 | 存储估算 |
|---------|---------|-------|---------|
| Prometheus | Metrics | 15 天 | ~5GB / 1M 请求 |
| Jaeger/Tempo | Traces | 7 天 | ~10GB / 1M 请求 |
| PostgreSQL | Logs | 90 天 | ~50GB / 1M 请求 |

### PostgreSQL 表结构

```sql
-- usage_records: 只存储真实流量
CREATE TABLE usage_records (
    id BIGSERIAL PRIMARY KEY,
    api_key_id VARCHAR(32) NOT NULL,
    route_id VARCHAR(32) NOT NULL,
    provider_id VARCHAR(32) NOT NULL,
    workspace_id VARCHAR(64) NOT NULL,
    model VARCHAR(255) NOT NULL,
    input_tokens INT NOT NULL DEFAULT 0,
    output_tokens INT NOT NULL DEFAULT 0,
    total_tokens INT NOT NULL DEFAULT 0,
    latency_ms INT,
    status VARCHAR(32) NOT NULL,
    error_code VARCHAR(64),
    provider_cost BIGINT DEFAULT 0,
    service_fee BIGINT DEFAULT 0,
    total_cost BIGINT DEFAULT 0,
    is_streaming BOOLEAN DEFAULT false,
    -- 注意: 没有 is_synthetic 列，因为只存储真实流量
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 索引
CREATE INDEX idx_usage_workspace ON usage_records(workspace_id, created_at);
CREATE INDEX idx_usage_route ON usage_records(route_id, created_at);
CREATE INDEX idx_usage_api_key ON usage_records(api_key_id, created_at);
```

---

## OTel Collector 配置

### 完整配置文件

```yaml
# config/otel-collector.yaml

receivers:
  otlp:
    protocols:
      grpc:
        endpoint: 0.0.0.0:4317
      http:
        endpoint: 0.0.0.0:4318

processors:
  # 内存限制
  memory_limiter:
    check_interval: 1s
    limit_mib: 1024
    spike_limit_mib: 256

  # 批处理
  batch:
    timeout: 1s
    send_batch_size: 1024
    send_batch_max_size: 2048

  # 属性处理 (可选: 脱敏)
  attributes:
    actions:
      # 移除敏感的 prompt 内容 (生产环境)
      - key: gen_ai.content.prompt
        action: delete
      - key: gen_ai.content.completion
        action: delete

  # 采样 (可选: 降低存储成本)
  probabilistic_sampler:
    sampling_percentage: 100  # 开发环境 100%，生产环境可降低

exporters:
  # Prometheus (Metrics)
  prometheus:
    endpoint: "0.0.0.0:8889"
    namespace: orthic
    const_labels:
      environment: production
    resource_to_telemetry_conversion:
      enabled: true

  # Jaeger (Traces)
  otlp/jaeger:
    endpoint: jaeger:4317
    tls:
      insecure: true

  # Debug (开发环境)
  debug:
    verbosity: detailed

extensions:
  health_check:
    endpoint: 0.0.0.0:13133
  pprof:
    endpoint: 0.0.0.0:1888

service:
  extensions: [health_check, pprof]

  pipelines:
    metrics:
      receivers: [otlp]
      processors: [memory_limiter, batch]
      exporters: [prometheus]

    traces:
      receivers: [otlp]
      processors: [memory_limiter, batch, attributes]
      exporters: [otlp/jaeger]
```

---

## Gateway 实现

### Cargo.toml 依赖

```toml
[dependencies]
# OpenTelemetry
opentelemetry = { version = "0.27", features = ["metrics", "trace"] }
opentelemetry_sdk = { version = "0.27", features = ["rt-tokio"] }
opentelemetry-otlp = { version = "0.27", features = ["grpc-tonic", "metrics"] }
opentelemetry-semantic-conventions = "0.27"
tracing-opentelemetry = "0.28"
```

### 初始化代码

```rust
// src/telemetry/init.rs

use opentelemetry::trace::TracerProvider;
use opentelemetry_otlp::{WithExportConfig, WithTonicConfig};
use opentelemetry_sdk::{
    metrics::{MeterProviderBuilder, PeriodicReader},
    runtime,
    trace::{BatchSpanProcessor, TracerProvider as SdkTracerProvider},
    Resource,
};
use opentelemetry::KeyValue;

pub struct TelemetryConfig {
    pub service_name: String,
    pub otlp_endpoint: String,
    pub environment: String,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            service_name: "orthic-gateway".to_string(),
            otlp_endpoint: "http://localhost:4317".to_string(),
            environment: "development".to_string(),
        }
    }
}

pub async fn init_telemetry(config: &TelemetryConfig) -> Result<(), Box<dyn std::error::Error>> {
    // 资源属性
    let resource = Resource::new(vec![
        KeyValue::new("service.name", config.service_name.clone()),
        KeyValue::new("service.version", env!("CARGO_PKG_VERSION")),
        KeyValue::new("deployment.environment", config.environment.clone()),
    ]);

    // 初始化 Tracer
    init_tracer(&config.otlp_endpoint, resource.clone()).await?;

    // 初始化 Meter
    init_meter(&config.otlp_endpoint, resource).await?;

    Ok(())
}

async fn init_tracer(endpoint: &str, resource: Resource) -> Result<(), Box<dyn std::error::Error>> {
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .build()?;

    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter, runtime::Tokio)
        .with_resource(resource)
        .build();

    opentelemetry::global::set_tracer_provider(provider);

    Ok(())
}

async fn init_meter(endpoint: &str, resource: Resource) -> Result<(), Box<dyn std::error::Error>> {
    let exporter = opentelemetry_otlp::MetricExporter::builder()
        .with_tonic()
        .with_endpoint(endpoint)
        .build()?;

    let reader = PeriodicReader::builder(exporter, runtime::Tokio)
        .with_interval(std::time::Duration::from_secs(10))
        .build();

    let provider = MeterProviderBuilder::default()
        .with_reader(reader)
        .with_resource(resource)
        .build();

    opentelemetry::global::set_meter_provider(provider);

    Ok(())
}

pub fn shutdown_telemetry() {
    opentelemetry::global::shutdown_tracer_provider();
}
```

### Span 记录

```rust
// src/telemetry/spans.rs

use opentelemetry::{
    global,
    trace::{Span, SpanKind, Status, Tracer},
    KeyValue,
};

pub struct RequestSpan {
    span: BoxedSpan,
}

impl RequestSpan {
    pub fn start(ctx: &RequestContext) -> Self {
        let tracer = global::tracer("orthic-gateway");

        let span = tracer
            .span_builder("gen_ai.chat")
            .with_kind(SpanKind::Server)
            .with_attributes(vec![
                // GenAI 标准属性
                KeyValue::new("gen_ai.system", "orthic"),
                KeyValue::new("gen_ai.request.model", ctx.model.clone()),
                KeyValue::new("gen_ai.provider.name", ctx.provider.clone()),
                KeyValue::new("gen_ai.operation.name", "chat"),

                // Orthic Gateway 自定义属性
                KeyValue::new("orthic.route_id", ctx.route_id.clone()),
                KeyValue::new("orthic.api_key_id", ctx.api_key_id.clone()),
                KeyValue::new("orthic.workspace_id", ctx.workspace_id.clone()),
                KeyValue::new("orthic.synthetic", ctx.is_synthetic),
                KeyValue::new("orthic.streaming", ctx.is_streaming),
            ])
            .start(&tracer);

        Self { span }
    }

    pub fn set_tokens(&mut self, input: i32, output: i32) {
        self.span.set_attribute(KeyValue::new("gen_ai.usage.input_tokens", input as i64));
        self.span.set_attribute(KeyValue::new("gen_ai.usage.output_tokens", output as i64));
        self.span.set_attribute(KeyValue::new("gen_ai.usage.total_tokens", (input + output) as i64));
    }

    pub fn set_error(&mut self, error_type: &str, message: &str) {
        self.span.set_status(Status::error(message.to_string()));
        self.span.set_attribute(KeyValue::new("error", true));
        self.span.set_attribute(KeyValue::new("error.type", error_type.to_string()));
        self.span.set_attribute(KeyValue::new("error.message", message.to_string()));
    }

    pub fn end(self) {
        self.span.end();
    }
}
```

### Metrics 记录

```rust
// src/telemetry/metrics.rs

use opentelemetry::{
    global,
    metrics::{Counter, Histogram, Meter, UpDownCounter},
    KeyValue,
};
use std::sync::OnceLock;

static METER: OnceLock<Meter> = OnceLock::new();

fn meter() -> &'static Meter {
    METER.get_or_init(|| global::meter("orthic-gateway"))
}

pub struct GatewayMetrics {
    pub requests_total: Counter<u64>,
    pub request_duration: Histogram<f64>,
    pub tokens_input: Counter<u64>,
    pub tokens_output: Counter<u64>,
    pub provider_errors: Counter<u64>,
    pub active_connections: UpDownCounter<i64>,
}

impl GatewayMetrics {
    pub fn new() -> Self {
        let meter = meter();

        Self {
            requests_total: meter
                .u64_counter("orthic_gateway_requests_total")
                .with_description("Total number of requests")
                .build(),

            request_duration: meter
                .f64_histogram("orthic_gateway_request_duration_seconds")
                .with_description("Request duration in seconds")
                .build(),

            tokens_input: meter
                .u64_counter("orthic_request_tokens_input_total")
                .with_description("Total input tokens")
                .build(),

            tokens_output: meter
                .u64_counter("orthic_request_tokens_output_total")
                .with_description("Total output tokens")
                .build(),

            provider_errors: meter
                .u64_counter("orthic_gateway_provider_errors_total")
                .with_description("Total provider errors")
                .build(),

            active_connections: meter
                .i64_up_down_counter("orthic_active_connections")
                .with_description("Current active connections")
                .build(),
        }
    }

    pub fn record_request(&self, ctx: &RequestContext, duration_ms: u64, success: bool) {
        let labels = &[
            KeyValue::new("provider", ctx.provider.clone()),
            KeyValue::new("model", ctx.model.clone()),
            KeyValue::new("status", if success { "success" } else { "error" }),
            KeyValue::new("route_id", ctx.route_id.clone()),
            KeyValue::new("synthetic", ctx.is_synthetic.to_string()),
        ];

        self.requests_total.add(1, labels);
        self.request_duration.record(duration_ms as f64 / 1000.0, labels);
    }

    pub fn record_tokens(&self, ctx: &RequestContext, input: u32, output: u32) {
        let labels = &[
            KeyValue::new("provider", ctx.provider.clone()),
            KeyValue::new("model", ctx.model.clone()),
            KeyValue::new("route_id", ctx.route_id.clone()),
            KeyValue::new("synthetic", ctx.is_synthetic.to_string()),
        ];

        self.tokens_input.add(input as u64, labels);
        self.tokens_output.add(output as u64, labels);
    }
}
```

### Usage Handler 修改

```rust
// src/pipeline/handlers/usage.rs

impl UsageHandler {
    pub async fn handle(&self, ctx: &mut RequestContext) -> Result<()> {
        let start = Instant::now();

        // 1. 创建 Span (所有流量)
        let mut span = RequestSpan::start(ctx);

        // 2. 等待请求完成...
        let result = self.process_request(ctx).await;

        // 3. 记录 Span 属性
        span.set_tokens(ctx.input_tokens, ctx.output_tokens);
        if let Err(ref e) = result {
            span.set_error(&e.error_type(), &e.message());
        }
        span.end();

        // 4. 记录 Metrics (所有流量)
        let duration_ms = start.elapsed().as_millis() as u64;
        self.metrics.record_request(ctx, duration_ms, result.is_ok());
        self.metrics.record_tokens(ctx, ctx.input_tokens as u32, ctx.output_tokens as u32);

        // 5. 只有真实流量才写入 PostgreSQL
        if !ctx.is_synthetic {
            self.store.record_usage(ctx).await?;
        }

        result
    }
}
```

---

## Console API 集成

### Prometheus 客户端

```rust
// crates/orthic-console/src/service/prometheus.rs

use reqwest::Client;
use serde::Deserialize;

pub struct PrometheusClient {
    base_url: String,
    client: Client,
}

#[derive(Debug, Deserialize)]
struct PrometheusResponse<T> {
    status: String,
    data: T,
}

#[derive(Debug, Deserialize)]
struct QueryResult {
    result_type: String,
    result: Vec<MetricResult>,
}

#[derive(Debug, Deserialize)]
struct MetricResult {
    metric: HashMap<String, String>,
    value: (f64, String),  // (timestamp, value)
}

impl PrometheusClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
            client: Client::new(),
        }
    }

    /// 执行即时查询
    pub async fn query(&self, query: &str) -> Result<Vec<MetricResult>> {
        let url = format!("{}/api/v1/query", self.base_url);
        let response: PrometheusResponse<QueryResult> = self.client
            .get(&url)
            .query(&[("query", query)])
            .send()
            .await?
            .json()
            .await?;

        Ok(response.data.result)
    }

    /// 获取 P50 延迟
    pub async fn get_p50_latency(&self, synthetic: bool) -> Result<f64> {
        let filter = if synthetic { "" } else { r#",synthetic="false""# };
        let query = format!(
            r#"histogram_quantile(0.5, sum(rate(orthic_gateway_request_duration_seconds_bucket{{{}}}[5m])) by (le))"#,
            filter
        );
        self.query_single_value(&query).await
    }

    /// 获取 P99 延迟
    pub async fn get_p99_latency(&self, synthetic: bool) -> Result<f64> {
        let filter = if synthetic { "" } else { r#"synthetic="false""# };
        let query = format!(
            r#"histogram_quantile(0.99, sum(rate(orthic_gateway_request_duration_seconds_bucket{{{}}}[5m])) by (le))"#,
            filter
        );
        self.query_single_value(&query).await
    }

    /// 获取 QPS
    pub async fn get_qps(&self, synthetic: bool) -> Result<f64> {
        let filter = if synthetic { "" } else { r#"synthetic="false""# };
        let query = format!(
            r#"sum(rate(orthic_gateway_requests_total{{{}}}[5m]))"#,
            filter
        );
        self.query_single_value(&query).await
    }

    /// 获取成功率
    pub async fn get_success_rate(&self, synthetic: bool) -> Result<f64> {
        let filter = if synthetic { "" } else { r#"synthetic="false""# };
        let query = format!(
            r#"sum(rate(orthic_gateway_requests_total{{status="success",{}}}[5m])) / sum(rate(orthic_gateway_requests_total{{{}}}[5m]))"#,
            filter, filter
        );
        self.query_single_value(&query).await
    }

    async fn query_single_value(&self, query: &str) -> Result<f64> {
        let results = self.query(query).await?;
        results.first()
            .and_then(|r| r.value.1.parse::<f64>().ok())
            .ok_or_else(|| anyhow::anyhow!("No result"))
    }
}
```

### 合并查询服务

```rust
// crates/orthic-console/src/service/metrics.rs

pub struct MetricsService {
    prometheus: PrometheusClient,
    store: Store,
}

/// 实时指标 (来自 Prometheus)
#[derive(Debug, Serialize)]
pub struct RealtimeMetrics {
    pub qps: f64,
    pub success_rate: f64,
    pub p50_latency_ms: f64,
    pub p99_latency_ms: f64,
    pub active_connections: i64,
}

/// 历史统计 (来自 PostgreSQL)
#[derive(Debug, Serialize)]
pub struct HistoricalMetrics {
    pub total_requests: i64,
    pub total_tokens: i64,
    pub total_cost: i64,
    pub avg_latency_ms: f64,
}

/// 合并的完整指标
#[derive(Debug, Serialize)]
pub struct FullMetrics {
    pub realtime: RealtimeMetrics,
    pub historical: HistoricalMetrics,
}

impl MetricsService {
    pub async fn get_full_metrics(
        &self,
        workspace_id: &str,
        include_synthetic: bool,
    ) -> Result<FullMetrics> {
        // 并行查询 Prometheus 和 PostgreSQL
        let (realtime, historical) = tokio::try_join!(
            self.get_realtime_metrics(include_synthetic),
            self.get_historical_metrics(workspace_id),
        )?;

        Ok(FullMetrics { realtime, historical })
    }

    async fn get_realtime_metrics(&self, include_synthetic: bool) -> Result<RealtimeMetrics> {
        let (qps, success_rate, p50, p99) = tokio::try_join!(
            self.prometheus.get_qps(include_synthetic),
            self.prometheus.get_success_rate(include_synthetic),
            self.prometheus.get_p50_latency(include_synthetic),
            self.prometheus.get_p99_latency(include_synthetic),
        )?;

        Ok(RealtimeMetrics {
            qps,
            success_rate: success_rate * 100.0,
            p50_latency_ms: p50 * 1000.0,
            p99_latency_ms: p99 * 1000.0,
            active_connections: 0, // TODO: 从 Prometheus 查询
        })
    }

    async fn get_historical_metrics(&self, workspace_id: &str) -> Result<HistoricalMetrics> {
        // 从 PostgreSQL 查询 (只有真实流量)
        let row = sqlx::query_as!(
            HistoricalRow,
            r#"
            SELECT
                COUNT(*) as total_requests,
                COALESCE(SUM(total_tokens), 0) as total_tokens,
                COALESCE(SUM(total_cost), 0) as total_cost,
                COALESCE(AVG(latency_ms), 0) as avg_latency_ms
            FROM usage_records
            WHERE workspace_id = $1
            "#,
            workspace_id
        )
        .fetch_one(self.store.pool())
        .await?;

        Ok(HistoricalMetrics {
            total_requests: row.total_requests.unwrap_or(0),
            total_tokens: row.total_tokens.unwrap_or(0),
            total_cost: row.total_cost.unwrap_or(0),
            avg_latency_ms: row.avg_latency_ms.unwrap_or(0.0),
        })
    }
}
```

---

## 部署配置

### Docker Compose

```yaml
# deploy/docker/docker-compose.yaml

services:
  # Orthic Gateway
  gateway:
    image: orthic/gateway:latest
    environment:
      OTEL_EXPORTER_OTLP_ENDPOINT: http://otel-collector:4317
      OTEL_SERVICE_NAME: orthic-gateway
    ports:
      - "8080:8080"
    depends_on:
      - otel-collector

  # OpenTelemetry Collector
  otel-collector:
    image: otel/opentelemetry-collector-contrib:0.96.0
    command: ["--config=/etc/otel-collector-config.yaml"]
    volumes:
      - ./config/otel-collector.yaml:/etc/otel-collector-config.yaml
    ports:
      - "4317:4317"   # OTLP gRPC
      - "4318:4318"   # OTLP HTTP
      - "8889:8889"   # Prometheus metrics
      - "13133:13133" # Health check
    depends_on:
      - prometheus
      - jaeger

  # Prometheus
  prometheus:
    image: prom/prometheus:v2.50.0
    command:
      - '--config.file=/etc/prometheus/prometheus.yml'
      - '--storage.tsdb.path=/prometheus'
      - '--storage.tsdb.retention.time=15d'
    volumes:
      - ./config/prometheus.yml:/etc/prometheus/prometheus.yml
      - prometheus-data:/prometheus
    ports:
      - "9090:9090"

  # Jaeger
  jaeger:
    image: jaegertracing/all-in-one:1.54
    environment:
      COLLECTOR_OTLP_ENABLED: true
    ports:
      - "16686:16686"  # Jaeger UI
      - "4317"         # OTLP gRPC (internal)

volumes:
  prometheus-data:
```

### Prometheus 配置

```yaml
# config/prometheus.yml

global:
  scrape_interval: 15s
  evaluation_interval: 15s

scrape_configs:
  - job_name: 'otel-collector'
    static_configs:
      - targets: ['otel-collector:8889']
```

### Helm Values

```yaml
# deploy/helm/orthic/values.yaml

gateway:
  telemetry:
    enabled: true
    otlp:
      endpoint: "otel-collector:4317"
      insecure: true

otelCollector:
  enabled: true
  image: otel/opentelemetry-collector-contrib
  tag: "0.96.0"
  resources:
    limits:
      memory: 1Gi
    requests:
      memory: 256Mi

prometheus:
  enabled: true
  retention: 15d
  resources:
    limits:
      memory: 2Gi

jaeger:
  enabled: true
  collector:
    otlp:
      enabled: true
```

---

## Dashboard 查询

### PromQL 示例

```promql
# 只看真实流量 (排除合成流量)
sum(rate(orthic_gateway_requests_total{synthetic="false"}[5m]))

# 只看合成流量 (用于验证系统)
sum(rate(orthic_gateway_requests_total{synthetic="true"}[5m]))

# 看全部流量
sum(rate(orthic_gateway_requests_total[5m]))

# P99 延迟 (真实流量)
histogram_quantile(0.99,
  sum(rate(orthic_gateway_request_duration_seconds_bucket{synthetic="false"}[5m])) by (le)
)

# 按 Provider 分组的成功率
sum by (provider)(rate(orthic_gateway_requests_total{status="success",synthetic="false"}[5m]))
/
sum by (provider)(rate(orthic_gateway_requests_total{synthetic="false"}[5m]))

# 按 Route 分组的 Token 消耗
sum by (route_id)(increase(orthic_request_tokens_input_total{synthetic="false"}[1h]))

# 错误类型分布
sum by (error_type)(rate(orthic_gateway_provider_errors_total[5m]))

# 配额使用率
orthic_gateway_quota_usage_ratio{route_id="rt_xxx"}
```

### 前端筛选器

```typescript
// Dashboard Filter
interface MetricsFilter {
  timeRange: '1h' | '24h' | '7d' | '30d';
  includeSynthetic: boolean;  // 是否包含合成流量
  routeId?: string;
  providerId?: string;
  apiKeyId?: string;
}
```

---

## 附录

### A. 完整指标对照表

| # | 指标 | 来源 | 查询方式 |
|---|------|------|---------|
| 1 | 总请求数 | Prometheus | `sum(orthic_gateway_requests_total)` |
| 2 | QPS | Prometheus | `sum(rate(orthic_gateway_requests_total[5m]))` |
| 3 | 成功率 | Prometheus | `sum(rate(...{status="success"})) / sum(rate(...))` |
| 4 | P50 延迟 | Prometheus | `histogram_quantile(0.5, ...)` |
| 5 | P99 延迟 | Prometheus | `histogram_quantile(0.99, ...)` |
| 6 | 总 Token | PostgreSQL | `SUM(total_tokens)` |
| 7 | 总成本 | PostgreSQL | `SUM(total_cost)` |
| 8 | 活跃连接 | Prometheus | `orthic_active_connections` |
| ... | ... | ... | ... |

### B. 错误类型映射

| error_type | HTTP Status | 说明 |
|------------|-------------|------|
| `auth` | 401, 403 | 认证/授权错误 |
| `rate_limit` | 429 | Provider 限流 |
| `timeout` | 504, timeout | 超时 |
| `server_error` | 500, 502, 503 | 服务器错误 |
| `invalid_request` | 400 | 请求格式错误 |
| `quota_exceeded` | 429 | Orthic Gateway 配额超限 |

### C. 参考资料

- [OpenTelemetry GenAI Semantic Conventions](https://opentelemetry.io/docs/specs/semconv/gen-ai/)
- [Prometheus Naming Best Practices](https://prometheus.io/docs/practices/naming/)
- [OpenTelemetry Collector Documentation](https://opentelemetry.io/docs/collector/)
- [Jaeger Documentation](https://www.jaegertracing.io/docs/)
