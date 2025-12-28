# HTTP 连接池设计

## 1. 当前状态

```rust
// forwarder.rs
let client = Client::builder(TokioExecutor::new()).build(connector);
```

使用 hyper 默认配置，存在的问题：
- 没有限制最大连接数
- 空闲连接超时使用默认值
- 没有针对下游 Provider 的连接配置

## 2. 目标

优化与下游 LLM Provider（OpenAI、Anthropic 等）的 HTTP 连接：

1. **连接复用**：减少 TCP/TLS 握手开销
2. **并发控制**：限制到单个 Provider 的最大连接数
3. **HTTP/2 多路复用**：单连接多请求
4. **健康连接管理**：及时清理失效连接

## 3. 配置方案

### 3.1 连接池配置结构

```yaml
# airlock.yaml
http_client:
  # 连接池设置
  pool:
    max_idle_per_host: 32       # 每个 host 最大空闲连接
    idle_timeout_secs: 90       # 空闲连接超时

  # 超时设置
  timeout:
    connect_ms: 10000           # 连接超时 10s
    request_ms: 60000           # 请求超时 60s (LLM 响应较慢)

  # HTTP/2 设置
  http2:
    enabled: true               # 启用 HTTP/2
    keep_alive_interval_secs: 20  # Keep-alive 间隔
    keep_alive_timeout_secs: 20   # Keep-alive 超时
    max_concurrent_streams: 100   # 单连接最大并发流
```

### 3.2 Rust 配置结构

```rust
/// HTTP 客户端配置
#[derive(Debug, Clone, Deserialize)]
pub struct HttpClientConfig {
    #[serde(default)]
    pub pool: PoolConfig,
    #[serde(default)]
    pub timeout: TimeoutConfig,
    #[serde(default)]
    pub http2: Http2Config,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PoolConfig {
    #[serde(default = "default_max_idle_per_host")]
    pub max_idle_per_host: usize,  // default: 32
    #[serde(default = "default_idle_timeout")]
    pub idle_timeout_secs: u64,     // default: 90
}

#[derive(Debug, Clone, Deserialize)]
pub struct TimeoutConfig {
    #[serde(default = "default_connect_timeout")]
    pub connect_ms: u64,            // default: 10000
    #[serde(default = "default_request_timeout")]
    pub request_ms: u64,            // default: 60000
}

#[derive(Debug, Clone, Deserialize)]
pub struct Http2Config {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_keep_alive_interval")]
    pub keep_alive_interval_secs: u64,  // default: 20
    #[serde(default = "default_keep_alive_timeout")]
    pub keep_alive_timeout_secs: u64,   // default: 20
    #[serde(default = "default_max_concurrent_streams")]
    pub max_concurrent_streams: u32,    // default: 100
}
```

## 4. 实现方案

### 4.1 改造 DynamicForwarder

```rust
impl DynamicForwarder {
    pub fn with_config(config: &HttpClientConfig) -> Self {
        let mut http_connector = HttpConnector::new();
        http_connector.set_connect_timeout(Some(Duration::from_millis(config.timeout.connect_ms)));

        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()
            .expect("native roots")
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(http_connector);

        let mut builder = Client::builder(TokioExecutor::new());

        // 连接池配置
        builder
            .pool_max_idle_per_host(config.pool.max_idle_per_host)
            .pool_idle_timeout(Duration::from_secs(config.pool.idle_timeout_secs));

        // HTTP/2 配置
        if config.http2.enabled {
            builder
                .http2_keep_alive_interval(Duration::from_secs(config.http2.keep_alive_interval_secs))
                .http2_keep_alive_timeout(Duration::from_secs(config.http2.keep_alive_timeout_secs));
        }

        let client = builder.build(connector);

        Self {
            client: Arc::new(client),
            request_timeout: Duration::from_millis(config.timeout.request_ms),
        }
    }
}
```

### 4.2 连接池 Metrics

```rust
// 新增指标
pub mod names {
    pub const POOL_CONNECTIONS_ACTIVE: &str = "airlock_http_pool_connections_active";
    pub const POOL_CONNECTIONS_IDLE: &str = "airlock_http_pool_connections_idle";
    pub const POOL_CONNECTIONS_CREATED: &str = "airlock_http_pool_connections_created_total";
    pub const POOL_CONNECTIONS_CLOSED: &str = "airlock_http_pool_connections_closed_total";
}
```

## 5. HTTP/2 vs HTTP/1.1

### 对于 LLM Provider 的选择：

| 特性 | HTTP/1.1 | HTTP/2 |
|-----|----------|--------|
| 多路复用 | 否（需多连接） | 是（单连接多流） |
| 头部压缩 | 否 | 是 (HPACK) |
| 流式响应 | 支持 | 支持 |
| OpenAI 支持 | 是 | 是 |
| Anthropic 支持 | 是 | 是 |

**推荐**：优先 HTTP/2，可显著减少连接数。

### HTTP/2 多路复用示意

```
HTTP/1.1 (需要多连接):
┌─────────┐     ┌─────────┐     ┌─────────┐
│ Conn 1  │     │ Conn 2  │     │ Conn 3  │
│ Req A   │     │ Req B   │     │ Req C   │
└────┬────┘     └────┬────┘     └────┬────┘
     │               │               │
     └───────────────┼───────────────┘
                     ▼
              ┌─────────────┐
              │  Provider   │
              └─────────────┘

HTTP/2 (单连接多路复用):
┌─────────────────────────────────────┐
│           Single Connection          │
│  ┌───────┐ ┌───────┐ ┌───────┐      │
│  │Stream1│ │Stream2│ │Stream3│ ...  │
│  │ Req A │ │ Req B │ │ Req C │      │
│  └───────┘ └───────┘ └───────┘      │
└──────────────────┬──────────────────┘
                   ▼
            ┌─────────────┐
            │  Provider   │
            └─────────────┘
```

## 6. 与多 Provider 的关系

两者是**不同层面**的优化：

```
┌─────────────────────────────────────────────────────────┐
│                     Request                             │
│                        │                                │
│                        ▼                                │
│  ┌──────────────────────────────────────────────────┐  │
│  │       Layer 1: 多 Provider 负载均衡               │  │
│  │       (业务层 - 高可用、故障转移)                   │  │
│  │                                                    │  │
│  │   Provider A ◄──┬──► Provider B ◄──┬──► Provider C │  │
│  └─────────────────┼──────────────────┼──────────────┘  │
│                    │                  │                 │
│                    ▼                  ▼                 │
│  ┌──────────────────────────────────────────────────┐  │
│  │       Layer 2: HTTP 连接池                        │  │
│  │       (传输层 - 性能优化)                          │  │
│  │                                                    │  │
│  │   ┌────────────────┐    ┌────────────────┐        │  │
│  │   │ Pool to Host A │    │ Pool to Host B │        │  │
│  │   │ [conn1,conn2..]│    │ [conn1,conn2..]│        │  │
│  │   └────────────────┘    └────────────────┘        │  │
│  └──────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────┘
```

### 什么时候需要多 Provider？

| 场景 | 需要多 Provider | 连接池足够 |
|-----|----------------|-----------|
| 提高单个 Provider 吞吐 | ❌ | ✅ |
| 避免单个 API Key 限流 | ✅ (多 Key) | ❌ |
| Provider 故障转移 | ✅ | ❌ |
| 多云容灾 | ✅ | ❌ |
| 成本优化（选便宜的） | ✅ | ❌ |

## 7. 实现优先级

**Phase 1: 连接池优化（本设计）** ← 先做这个
- 配置化连接池参数
- 启用 HTTP/2
- 添加连接池 Metrics

**Phase 2: 多 Provider（可选）**
- 仅在需要高可用/多 Key 时实现

## 8. 默认配置推荐

```yaml
http_client:
  pool:
    max_idle_per_host: 32
    idle_timeout_secs: 90
  timeout:
    connect_ms: 10000
    request_ms: 120000   # LLM 可能很慢，2分钟
  http2:
    enabled: true
    keep_alive_interval_secs: 20
    keep_alive_timeout_secs: 20
    max_concurrent_streams: 100
```

对于高并发场景（>1000 QPS），可调整：
```yaml
http_client:
  pool:
    max_idle_per_host: 100
  http2:
    max_concurrent_streams: 250
```
