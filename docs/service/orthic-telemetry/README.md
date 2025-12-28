# orthic-telemetry

Telemetry: Logging, Metrics, Tracing - 可观测性

## 简介

orthic-telemetry 提供 Orthic 平台的可观测性基础设施，包括日志记录、指标收集、分布式追踪等功能。

## 核心功能

| 功能 | 说明 |
|------|------|
| 日志初始化 | 标准/JSON 格式日志 |
| 日志宏 | 带 `where_` 字段的日志宏 |
| Span 宏 | 带位置信息的 span |
| Prometheus 指标 | 请求/Token/延迟指标 |
| OpenTelemetry | 分布式追踪 (可选) |

## 日志初始化

```rust
use orthic_telemetry::{init, init_json};

// 标准格式
orthic_telemetry::init();

// JSON 格式 (生产环境)
orthic_telemetry::init_json();
```

日志级别通过 `RUST_LOG` 环境变量控制：

```bash
RUST_LOG=info cargo run
RUST_LOG=debug,airlock_gateway=trace cargo run
```

## 日志宏

带 `where_` 字段的日志宏，自动注入源码位置：

```rust
use orthic_telemetry::{trace_, debug_, info_, warn_, error_};

fn process_request() {
    info_!("application started");
    // 输出: where_="src/main.rs:5" application started

    info_!(user_id = 123, "user logged in");
    // 输出: where_="src/main.rs:8" user_id=123 user logged in

    warn_!(retry = 3, "connection unstable");
    // 输出: where_="src/main.rs:11" retry=3 connection unstable

    error_!(code = "E001", "operation failed");
    // 输出: where_="src/main.rs:14" code="E001" operation failed
}
```

### 可用日志宏

| 宏 | 级别 | 说明 |
|------|------|------|
| `trace_!` | TRACE | 详细追踪 |
| `debug_!` | DEBUG | 调试信息 |
| `info_!` | INFO | 一般信息 |
| `warn_!` | WARN | 警告 |
| `error_!` | ERROR | 错误 |

### 使用示例

```rust
// 简单消息
info_!("server started on port {}", port);

// 带字段
info_!(
    request_id = %req_id,
    user_id = user.id,
    "processing request"
);

// 错误日志
error_!(
    error = %err,
    code = err.code(),
    "request failed"
);
```

## Span 宏

创建带 `where_` 字段的 span：

```rust
use orthic_telemetry::{info_span_, debug_span_, trace_span_};

fn handle_request(request_id: &str) {
    let _guard = info_span_!("handle_request", request_id = %request_id);

    // span 内的所有日志都会带上 span 上下文
    info_!("processing");

    {
        let _inner = debug_span_!("parse_body");
        debug_!("parsing JSON");
    }
}
```

### 可用 Span 宏

| 宏 | 级别 |
|------|------|
| `trace_span_!` | TRACE |
| `debug_span_!` | DEBUG |
| `info_span_!` | INFO |
| `warn_span_!` | WARN |
| `error_span_!` | ERROR |
| `span_!` | 自定义级别 |

## `where_` 宏

获取当前源码位置：

```rust
use orthic_telemetry::where_;

let location = where_!();
// "crates/airlock-core/src/server/service.rs:42"
```

## Prometheus 指标

```rust
use orthic_telemetry::metrics;

// 初始化指标服务器
metrics::init_metrics("0.0.0.0:9090")?;

// 记录请求
metrics::record_request("openai", "gpt-4", 150, true);
//                      provider   model  latency_ms  success

// 记录 Token 使用
metrics::record_tokens("openai", "gpt-4", 100, 50);
//                     provider   model  input output
```

### 可用指标

| 指标 | 类型 | 说明 |
|------|------|------|
| `airlock_requests_total` | Counter | 请求总数 |
| `airlock_request_duration_seconds` | Histogram | 请求延迟 |
| `airlock_tokens_total` | Counter | Token 总数 |
| `airlock_active_requests` | Gauge | 活跃请求数 |

### 指标标签

| 标签 | 说明 |
|------|------|
| `provider` | LLM 提供商 |
| `model` | 模型名称 |
| `status` | success/error |
| `token_type` | input/output |

## OpenTelemetry (可选)

启用 `otel` feature 后支持分布式追踪：

```rust
use orthic_telemetry::otel;

// 初始化 OTLP 导出器
otel::init_tracer("airlock-gateway", "http://localhost:4317")?;

// 之后的 span 会自动导出到 OTLP 后端
```

## 模块结构

```
orthic-telemetry/
├── src/
│   ├── lib.rs              # 库入口和初始化
│   ├── macros.rs           # 日志/span 宏
│   ├── metrics.rs          # Prometheus 指标
│   └── otel.rs             # OpenTelemetry
│
└── Cargo.toml
```

## 公开 API

```rust
// 初始化
pub fn init();
pub fn init_json();

// 宏 (通过 #[macro_export])
pub macro where_!();
pub macro trace_!();
pub macro debug_!();
pub macro info_!();
pub macro warn_!();
pub macro error_!();
pub macro span_!();
pub macro info_span_!();
pub macro debug_span_!();
pub macro trace_span_!();
pub macro warn_span_!();
pub macro error_span_!();

// 指标
pub mod metrics;

// OpenTelemetry (需要 otel feature)
pub mod otel;
```

## 日志输出示例

### 标准格式

```
2024-01-15T10:30:45.123Z  INFO airlock_gateway::server: where_="crates/airlock-gateway/src/server.rs:42" server started on port 8080
2024-01-15T10:30:46.456Z  INFO airlock_gateway::handler: where_="crates/airlock-gateway/src/handler.rs:89" request_id="req_abc123" processing request
2024-01-15T10:30:46.789Z WARN airlock_gateway::quota: where_="crates/airlock-gateway/src/quota.rs:56" user_id="usr_123" usage=95% quota warning
```

### JSON 格式

```json
{"timestamp":"2024-01-15T10:30:45.123Z","level":"INFO","target":"airlock_gateway::server","where_":"crates/airlock-gateway/src/server.rs:42","message":"server started on port 8080"}
{"timestamp":"2024-01-15T10:30:46.456Z","level":"INFO","target":"airlock_gateway::handler","where_":"crates/airlock-gateway/src/handler.rs:89","request_id":"req_abc123","message":"processing request"}
```

## Features

| Feature | 说明 |
|---------|------|
| `otel` | OpenTelemetry 分布式追踪支持 |

## 依赖关系

```
orthic-telemetry
├── tracing              # 日志框架
├── tracing-subscriber   # 日志订阅
├── prometheus           # 指标收集 (可选)
└── opentelemetry        # 分布式追踪 (可选)
```

## 相关服务

| Crate | 说明 |
|-------|------|
| 所有服务 | 都使用 orthic-telemetry |
