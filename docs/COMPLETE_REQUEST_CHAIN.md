# Airlock Gateway 完整请求链路文档

> 版本: v3.0 | 更新时间: 2026-01-17 | 作者: Claude

---

## 目录

1. [架构总览](#1-架构总览)
2. [HTTP 接入层](#2-http-接入层)
3. [请求路由分发](#3-请求路由分发)
4. [API Key 认证](#4-api-key-认证)
5. [Route 解析](#5-route-解析)
6. [Provider 查询](#6-provider-查询)
7. [ProviderKey 选择](#7-providerkey-选择)
8. [Quota 配额检查](#8-quota-配额检查)
9. [请求转发 (Sidecar 模式)](#9-请求转发-sidecar-模式)
10. [Sidecar 内部处理](#10-sidecar-内部处理)
11. [流式响应处理](#11-流式响应处理)
12. [响应后处理](#12-响应后处理)
13. [完整代码路径表](#13-完整代码路径表)
14. [数据结构定义](#14-数据结构定义)

---

## 1. 架构总览

### 1.1 系统架构图

```
                                    ┌─────────────────────────────────────────────────────────────┐
                                    │                     CLIENT REQUEST                           │
                                    │              POST /v1/chat/completions                       │
                                    │              Authorization: Bearer ak_xxx                    │
                                    │              X-Session-Id: sess_abc (可选)                   │
                                    └──────────────────────────┬──────────────────────────────────┘
                                                               │
                                                               ▼
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                          GATEWAY SERVER (main.rs)                                                 │
│  ┌────────────────┐    ┌────────────────┐    ┌────────────────┐    ┌────────────────┐    ┌────────────────┐     │
│  │  TCP Listener  │───▶│  HTTP Parser   │───▶│ GatewayService │───▶│  ProxyService  │───▶│EnterpriseHooks │     │
│  │  (Tokio)       │    │  (Hyper)       │    │  (gateway.rs)  │    │ (airlock-core) │    │   (hooks.rs)   │     │
│  └────────────────┘    └────────────────┘    └────────────────┘    └────────────────┘    └────────────────┘     │
│         :482                 :501                 :150                   :80                   :150              │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
                                                               │
                                                               ▼
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                          PIPELINE PHASES                                                          │
│                                                                                                                   │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ PRE_REQUEST (认证阶段)                                                                                       │ │
│  │ ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐                    │ │
│  │ │ 1.提取ApiKey │─▶│ 2.哈希验证   │─▶│ 3.查询缓存   │─▶│ 4.解析Route  │─▶│ 5.权限检查   │                    │ │
│  │ └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘                    │ │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                               │                                                   │
│                                                               ▼                                                   │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ PRE_FORWARD (转发准备)                                                                                       │ │
│  │ ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐                    │ │
│  │ │ 6.查Provider │─▶│ 7.选ProvKey  │─▶│ 8.检查Quota  │─▶│ 9.检查Cache  │─▶│10.构建Context│                    │ │
│  │ └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘                    │ │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                               │                                                   │
│                                                               ▼                                                   │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ FORWARD (请求转发)                                                                                           │ │
│  │ ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐                                      │ │
│  │ │11.检查Sidecar│─▶│12.gRPC调用   │─▶│13.等待响应   │─▶│14.解析结果   │                                      │ │
│  │ └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘                                      │ │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
                                                               │
                                                               ▼ Unix Socket (gRPC)
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                          SIDECAR PROCESS (decryption-sidecar)                                     │
│                                                                                                                   │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐     │
│  │15.接收gRPC   │─▶│16.解密Key    │─▶│17.构建请求   │─▶│18.添加Header │─▶│19.HTTP转发   │─▶│20.返回响应   │     │
│  │   请求       │  │ AES-256-GCM  │  │  (reqwest)   │  │Authorization │  │到Provider    │  │  给Gateway   │     │
│  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────┘     │
│       :341             :156              :380              :400              :420              :450               │
│                                                                                                                   │
│  🔒 安全边界: 明文 API Key 仅在此进程内存中存在                                                                    │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
                                                               │
                                                               ▼ HTTPS
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                          UPSTREAM PROVIDER (OpenAI/Anthropic/...)                                 │
│                                                                                                                   │
│                                    https://api.openai.com/v1/chat/completions                                     │
│                                    Authorization: Bearer sk-xxx (明文)                                            │
│                                                                                                                   │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 1.2 关键组件说明

| 组件 | Crate | 职责 | 关键文件 |
|------|-------|------|----------|
| **Gateway Server** | `airlock-gateway` | HTTP 服务入口 | `main.rs`, `gateway.rs` |
| **ProxyService** | `airlock-core` | 请求代理框架 | `proxy.rs`, `server/service.rs` |
| **EnterpriseHooks** | `airlock-gateway` | 企业功能钩子 | `hooks.rs`, `hooks/*.rs` |
| **GatewayCache** | `orthic-storage` | Redis 缓存层 | `gateway_cache.rs` |
| **QuotaChecker** | `airlock-gateway` | 配额限流 | `quota/checker.rs` |
| **ProviderKeySelector** | `airlock-gateway` | 多 Key 选择 | `provider_key/selector.rs` |
| **Sidecar** | `decryption-sidecar` | 安全解密代理 | `service.rs` |
| **BillingStore** | `orthic-storage` | 计费存储 | `billing.rs` |

---

## 2. HTTP 接入层

### 2.1 服务启动流程

**文件**: `crates/airlock-gateway/src/main.rs`

```rust
// main.rs:25-62 - 程序入口
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // [步骤 1] 安装 TLS 加密提供者
    // 行号: 28-30
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    // [步骤 2] 加载配置 (优先级: 环境变量 > 配置文件 > 默认值)
    // 行号: 33-36
    let config = airlock_gateway::config::load_from_args().unwrap_or_else(|e| {
        eprintln!("config error: {e}, using defaults");
        Config::default()
    });

    // [步骤 3] 初始化遥测 (日志 + OpenTelemetry)
    // 行号: 39
    let otel_enabled = init_telemetry(&config).await;

    // [步骤 4] 启动 Prometheus 指标服务器
    // 行号: 44-50
    if config.metrics.enabled {
        orthic_telemetry::metrics::init_metrics(&metrics_addr)?;
    }

    // [步骤 5] 解析监听地址
    // 行号: 52
    let addr: SocketAddr = config.server.addr().parse()?;

    // [步骤 6] 运行主服务
    // 行号: 54
    let result = run(config, addr).await;
}
```

### 2.2 服务初始化流程

**文件**: `crates/airlock-gateway/src/main.rs`

```rust
// main.rs:98-236 - run 函数
async fn run(config: Config, addr: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {

    // ============================================
    // 数据库连接
    // ============================================

    // [步骤 7] 创建 PostgreSQL 连接池
    // 行号: 103-114
    let db_url = &config.database.url;
    let pool = orthic_storage::create_pool(Some(db_url)).await?;
    info_!("database pool created");

    // [步骤 8] 创建存储实例
    // 行号: 116-117
    let store = Store::new(pool.clone());
    let billing = BillingStore::new(pool.clone());

    // ============================================
    // Redis 连接
    // ============================================

    // [步骤 9] 创建 QuotaChecker (根据算法选择)
    // 行号: 126-151
    let quota = match config.quota.algorithm {
        RateLimitAlgorithm::FixedWindow => {
            QuotaChecker::connect(redis_url).await?
        }
        RateLimitAlgorithm::TokenBucket => {
            QuotaChecker::connect_with_bucket(redis_url).await?
        }
    };

    // [步骤 10] 创建 GatewayCache (带 Redis Pub/Sub)
    // 行号: 155-161
    let gateway_cache = Arc::new(GatewayCache::new(store, redis_url).await?);
    gateway_cache.start_invalidation_subscriber(redis_url);

    // ============================================
    // 加密服务
    // ============================================

    // [步骤 11] 初始化加密服务
    // 行号: 164-182
    let encryption = if config.encryption.enabled {
        Some(Arc::new(init_encryption(&config, pool.clone()).await?))
    } else {
        None
    };

    // ============================================
    // Sidecar 初始化 (关键!)
    // ============================================

    // [步骤 12] 初始化 Sidecar 客户端
    // 行号: 194-219
    let sidecar = if config.sidecar.enabled {
        let sidecar_config = config.sidecar.to_sidecar_config();
        let client = SidecarClient::new(sidecar_config);

        match client.connect().await {
            Ok(()) => {
                info_!(address = %config.sidecar.address, "sidecar connected");
                OptionalSidecar::with_client(client)
            }
            Err(e) => {
                warn_!(error = %e, "sidecar connection failed - fallback mode");
                OptionalSidecar::disabled()
            }
        }
    } else {
        OptionalSidecar::disabled()
    };

    // ============================================
    // 创建 Gateway 服务
    // ============================================

    // [步骤 13] 创建 GatewayService (带 Sidecar)
    // 行号: 222-230
    let service = GatewayService::with_sidecar(
        gateway_cache,
        quota,
        billing,
        encryption,
        &config.http_client,
        pool,
        sidecar,  // <-- Sidecar 注入点
    );

    // [步骤 14] 创建并启动 GatewayServer
    // 行号: 231-234
    let server = GatewayServer::new(addr, service);
    info_!(addr = %addr, "airlock starting");
    server.run().await?;
}
```

### 2.3 TCP 连接处理

**文件**: `crates/airlock-gateway/src/gateway.rs`

```rust
// gateway.rs:474-510 - GatewayServer::run
impl GatewayServer {
    pub async fn run(self) -> std::io::Result<()> {
        use hyper::server::conn::http1;
        use hyper::service::service_fn;
        use hyper_util::rt::TokioIo;
        use tokio::net::TcpListener;

        // [步骤 15] 绑定 TCP 端口
        // 行号: 482
        let listener = TcpListener::bind(self.addr).await?;
        info_!(addr = %self.addr, "gateway server started");

        // [步骤 16] 主循环: 接受连接
        // 行号: 485-509
        loop {
            // [步骤 17] 接受新连接
            // 行号: 486
            let (stream, _) = listener.accept().await?;
            let io = TokioIo::new(stream);
            let svc = self.service.clone();
            let active_conns = self.active_connections.clone();

            // [步骤 18] 更新活跃连接计数 (Prometheus 指标)
            // 行号: 492-493
            let count = active_conns.fetch_add(1, Ordering::Relaxed) + 1;
            orthic_telemetry::metrics::set_active_connections("gateway", count as i64);

            // [步骤 19] 异步处理连接
            // 行号: 495-508
            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    let svc = svc.clone();
                    async move { svc.handle(req).await }
                });

                // [步骤 20] HTTP/1.1 协议处理
                // 行号: 501
                if let Err(e) = http1::Builder::new()
                    .serve_connection(io, svc)
                    .await
                {
                    error_!(error = %e, "connection error");
                }

                // [步骤 21] 连接结束, 递减计数
                // 行号: 506-507
                let count = active_conns.fetch_sub(1, Ordering::Relaxed) - 1;
                orthic_telemetry::metrics::set_active_connections("gateway", count);
            });
        }
    }
}
```

---

## 3. 请求路由分发

### 3.1 主请求处理入口

**文件**: `crates/airlock-gateway/src/gateway.rs`

```rust
// gateway.rs:150-290 - GatewayService::handle
impl GatewayService {
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, Infallible> {

        // [步骤 22] 生成请求唯一标识
        // 行号: 154
        let logid = LogId::new();

        // [步骤 23] 创建追踪 Span
        // 行号: 155
        let span = info_span_!("request", logid = %logid);

        // [步骤 24] 记录开始时间
        // 行号: 156
        let start = Instant::now();

        // [步骤 25] 提取请求元数据
        // 行号: 158-173
        let path = req.uri().path().to_string();
        let method = req.method().clone();
        let is_health = is_health_check(&path);
        let client_ip = extract_client_ip(req.headers());
        let user_agent = req.headers()
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_string();

        // [步骤 26] 记录请求开始日志
        // 行号: 176-194
        if is_health {
            debug_!(logid = %logid, method = %method, path = %path, "request started");
        } else {
            info_!(logid = %logid, method = %method, path = %path,
                   client_ip = %client_ip, "request started");
        }

        // [步骤 27] 路由分发
        // 行号: 196-218
        let mut response = async {
            // 路由 1: OpenAPI 文档
            #[cfg(feature = "openapi")]
            if method == Method::GET && path == "/api-docs/openapi.json" {
                return self.handle_openapi_json();
            }

            // 路由 2: 模型列表
            if method == Method::GET && path == "/v1/models" {
                return self.handle_list_models(&req).await;
            }

            // 路由 3: 反馈提交
            if method == Method::POST && path == "/v1/feedback" {
                return self.feedback_handler.handle(req, &logid).await;
            }

            // 路由 4: Chat Completions (主要路径) ⭐
            // 行号: 215
            self.handle_proxy_request(req).await
        }
        .instrument(span)
        .await;

        // [步骤 28] 计算请求耗时
        // 行号: 221
        let duration_ms = start.elapsed().as_millis() as u64;

        // [步骤 29] 添加响应头
        // 行号: 276-287
        if let Ok(v) = HeaderValue::from_str(logid.as_str()) {
            response.headers_mut().insert("X-Log-Id", v);
        }
        response.headers_mut().insert(
            "Access-Control-Allow-Origin",
            HeaderValue::from_static("*")
        );

        Ok(response)
    }
}
```

### 3.2 代理请求处理

**文件**: `crates/airlock-gateway/src/gateway.rs`

```rust
// gateway.rs:308-333 - handle_proxy_request
impl GatewayService {
    async fn handle_proxy_request(
        &self,
        mut req: Request<hyper::body::Incoming>,
    ) -> Response<BoxBody> {

        // [步骤 30] 从 Authorization 头提取 API Key
        // 行号: 313-318
        let api_key = req.headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_string());

        // [步骤 31] 将 API Key 注入请求扩展
        // 行号: 321-323
        if let Some(key) = api_key {
            req.extensions_mut().insert(ApiKeyExtension(key));
        }

        // [步骤 32] 委托给 ProxyService 处理
        // 行号: 326
        self.proxy.handle(req).await.unwrap_or_else(|_| {
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(airlock_core::server::full("internal error"))
                .unwrap()
        })
    }
}
```

---

## 4. API Key 认证

### 4.1 ProxyService 入口

**文件**: `crates/airlock-core/src/proxy.rs`

```rust
// proxy.rs:~80 - ProxyService::handle
impl<H: Hooks> ProxyService<H> {
    pub async fn handle(
        &self,
        req: Request<hyper::body::Incoming>,
    ) -> Result<Response<BoxBody>, Infallible> {

        // [步骤 33] 调用 pre_request 钩子 (认证阶段)
        let auth_result = self.hooks.pre_request(&req).await;

        match auth_result {
            Ok(context) => {
                // 继续处理...
            }
            Err(e) => {
                // 返回认证错误响应
                return Ok(e.into_response());
            }
        }
    }
}
```

### 4.2 认证钩子实现

**文件**: `crates/airlock-gateway/src/hooks.rs`

```rust
// hooks.rs:~150-280 - EnterpriseHooks::pre_request
impl Hooks for EnterpriseHooks {
    async fn pre_request(
        &self,
        req: &Request<hyper::body::Incoming>,
    ) -> Result<RouteAuthContext, OrthicError> {

        // ============================================
        // 阶段 1: API Key 提取与验证
        // ============================================

        // [步骤 34] 从扩展中获取 API Key
        // 行号: ~160
        let api_key = req.extensions()
            .get::<ApiKeyExtension>()
            .map(|ext| ext.0.clone())
            .ok_or_else(|| OrthicError::unauthorized("Missing API key"))?;

        // [步骤 35] 计算 API Key 哈希 (SHA-256)
        // 行号: ~165
        let key_hash = hash_key(&api_key);

        // 哈希算法说明:
        // - 使用 SHA-256
        // - 输入: 原始 API Key 字符串
        // - 输出: 64 字符的十六进制字符串
        // - 示例: "ak_live_xxx" -> "a1b2c3d4..."

        // [步骤 36] 从缓存查询 API Key 记录
        // 行号: ~170
        let api_key_record = self.gateway_cache
            .get_api_key_by_hash(&key_hash)
            .await
            .map_err(|_| OrthicError::unauthorized("Invalid API key"))?;

        // [步骤 37] 验证 API Key 状态
        // 行号: ~175-185
        if !api_key_record.enabled {
            return Err(OrthicError::unauthorized("API key is disabled"));
        }

        if let Some(expires_at) = api_key_record.expires_at {
            if expires_at < chrono::Utc::now() {
                return Err(OrthicError::unauthorized("API key has expired"));
            }
        }

        // ============================================
        // 阶段 2: Route 解析
        // ============================================

        // [步骤 38] 解析请求体获取 model 参数
        // 行号: ~190
        let body = hyper::body::to_bytes(req.body()).await?;
        let request: ChatRequest = serde_json::from_slice(&body)?;
        let model_name = &request.model;

        // [步骤 39] 通过 model 名称查询 Route
        // 行号: ~195
        let route = self.gateway_cache
            .get_route_by_name(&api_key_record.workspace_id, model_name)
            .await
            .map_err(|_| OrthicError::not_found(&format!("Model '{}' not found", model_name)))?;

        // [步骤 40] 验证 Route 权限
        // 行号: ~200-210
        if let Some(ref allowed_ids) = api_key_record.allowed_route_ids {
            if !allowed_ids.contains(&route.id) {
                return Err(OrthicError::forbidden(
                    "API key does not have access to this model"
                ));
            }
        }

        // [步骤 41] 验证 Route 状态
        // 行号: ~215
        if !route.enabled {
            return Err(OrthicError::not_found("Model is disabled"));
        }

        // [步骤 42] 解析 Route 配置 (YAML -> Struct)
        // 行号: ~220
        let parsed_config: RouteConfig = serde_json::from_value(route.config.clone())?;

        // ... 继续 pre_forward 阶段
    }
}
```

### 4.3 GatewayCache 查询流程

**文件**: `crates/orthic-storage/src/gateway_cache.rs`

```rust
// gateway_cache.rs - 缓存查询逻辑
impl GatewayCache {

    // [步骤 36-详细] 获取 API Key (带缓存)
    pub async fn get_api_key_by_hash(&self, key_hash: &str) -> Result<ApiKeyRecord> {

        // 1. 尝试从 Redis 缓存获取
        let cache_key = format!("api_key:{}", key_hash);
        if let Some(cached) = self.redis.get::<String>(&cache_key).await? {
            if let Ok(record) = serde_json::from_str(&cached) {
                return Ok(record);
            }
        }

        // 2. 缓存未命中, 查询数据库
        let record = self.store.get_api_key_by_hash(key_hash).await?;

        // 3. 写入缓存 (TTL 5分钟)
        let json = serde_json::to_string(&record)?;
        self.redis.set_ex(&cache_key, &json, 300).await?;

        Ok(record)
    }

    // [步骤 39-详细] 获取 Route (带缓存)
    pub async fn get_route_by_name(
        &self,
        workspace_id: &str,
        name: &str
    ) -> Result<RouteRecord> {

        let cache_key = format!("route:{}:{}", workspace_id, name);

        // 同上: 先查缓存, 再查数据库
        // ...
    }
}
```

---

## 5. Route 解析

### 5.1 Route 数据结构

**文件**: `crates/orthic-storage/src/models/route.rs`

```rust
// 数据库中的 Route 记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteRecord {
    pub id: String,                    // 唯一标识: "route_abc123"
    pub workspace_id: String,          // 所属工作空间
    pub name: String,                  // 模型别名: "gpt-4o"
    pub provider_id: String,           // 关联的 Provider
    pub enabled: bool,                 // 是否启用
    pub config: serde_json::Value,     // YAML 配置 (JSON 存储)
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### 5.2 Route 配置解析

**文件**: `crates/orthic-route-protocol/src/config.rs`

```rust
// Route 配置结构 (从 YAML 解析)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    /// 目标配置
    pub target: TargetConfig,

    /// 缓存配置
    #[serde(default)]
    pub cache: CacheConfig,

    /// 配额配置
    #[serde(default)]
    pub quota: QuotaConfig,

    /// 安全护栏
    #[serde(default)]
    pub guardrails: GuardrailsConfig,

    /// 提示词模板
    #[serde(default)]
    pub prompt: Option<PromptConfig>,

    /// 重试配置
    #[serde(default)]
    pub retry: RetryConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetConfig {
    /// Provider 类型: "openai", "anthropic", "azure", etc.
    pub provider: String,

    /// 目标模型: "gpt-4o", "claude-3-opus", etc.
    pub model: String,

    /// 覆盖 base_url (可选)
    pub base_url: Option<String>,
}
```

### 5.3 配置示例

```yaml
# Route 配置示例 (存储在 route.config 字段)
target:
  provider: openai
  model: gpt-4o

cache:
  enabled: true
  ttl: 3600
  exact:
    enabled: true
    ignore_keys: ["request_id", "timestamp"]

quota:
  requests_per_minute: 1000
  tokens_per_minute: 100000

guardrails:
  input:
    max_tokens: 128000
    blocked_topics: ["harmful_content"]
  output:
    max_tokens: 4096

retry:
  max_attempts: 3
  backoff_ms: 1000
```

---

## 6. Provider 查询

### 6.1 Provider 查询流程

**文件**: `crates/airlock-gateway/src/hooks.rs`

```rust
// hooks.rs:~230-250 - Provider 查询
impl EnterpriseHooks {
    async fn pre_forward(&self, ctx: &mut RouteAuthContext) -> Result<(), OrthicError> {

        // [步骤 43] 根据 Route.provider_id 查询 Provider
        // 行号: ~235
        let provider = self.gateway_cache
            .get_provider(&ctx.route.provider_id)
            .await
            .map_err(|_| OrthicError::internal("Provider not found"))?;

        // [步骤 44] 验证 Provider 状态
        // 行号: ~240
        if !provider.enabled {
            return Err(OrthicError::service_unavailable("Provider is disabled"));
        }

        // [步骤 45] 存储到上下文
        ctx.provider = provider;

        // 继续 ProviderKey 选择...
    }
}
```

### 6.2 Provider 数据结构

**文件**: `crates/orthic-storage/src/models/provider.rs`

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRecord {
    pub id: String,              // "provider_openai_prod"
    pub workspace_id: String,    // 所属工作空间
    pub name: String,            // 显示名称: "OpenAI Production"
    pub provider_type: String,   // "openai", "anthropic", "azure"
    pub base_url: String,        // "https://api.openai.com"
    pub enabled: bool,
    pub config: serde_json::Value, // 额外配置
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

---

## 7. ProviderKey 选择

### 7.1 ProviderKey 数据结构

**文件**: `crates/orthic-storage/src/models/provider_key.rs`

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderKey {
    pub id: String,                    // "pk_key1"
    pub provider_id: String,           // 关联的 Provider
    pub name: String,                  // 显示名称
    pub encrypted_key: Vec<u8>,        // AES-256-GCM 加密的 API Key
    pub key_hash: String,              // 用于去重
    pub weight: i32,                   // 权重 (Weighted 策略)
    pub priority: i32,                 // 优先级 (Fallback 策略)
    pub cost_per_1k_tokens: f64,       // 成本 (LeastCost 策略)
    pub health_status: HealthStatus,   // Healthy/Degraded/Unhealthy
    pub enabled: bool,
    pub quota_limits: Option<KeyQuotaLimits>, // 单 Key 配额
    pub last_used_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HealthStatus {
    Healthy,    // 正常
    Degraded,   // 降级 (偶发错误)
    Unhealthy,  // 不健康 (持续错误)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KeySelectionMode {
    Weighted,    // 按权重随机
    RoundRobin,  // 轮询
    Fallback,    // 优先级顺序
    LeastCost,   // 最低成本
    Random,      // 随机
}
```

### 7.2 选择流程

**文件**: `crates/airlock-gateway/src/provider_key/handler.rs`

```rust
// handler.rs - ProviderKey 选择流程
impl ProviderKeyHandler {

    // [步骤 46] 获取 Provider 的所有 Key
    pub async fn select_key(
        &self,
        provider_id: &str,
        selection_mode: KeySelectionMode,
    ) -> Result<ProviderKey, OrthicError> {

        // 1. 查询所有 Key
        let all_keys = self.store
            .list_provider_keys(provider_id)
            .await?;

        // 2. 过滤: 只保留 enabled 且 Healthy 的 Key
        // [步骤 47]
        let healthy_keys: Vec<_> = all_keys
            .into_iter()
            .filter(|k| k.enabled && k.health_status == HealthStatus::Healthy)
            .collect();

        if healthy_keys.is_empty() {
            // 降级: 尝试 Degraded 状态的 Key
            let degraded_keys: Vec<_> = all_keys
                .into_iter()
                .filter(|k| k.enabled && k.health_status == HealthStatus::Degraded)
                .collect();

            if degraded_keys.is_empty() {
                return Err(OrthicError::service_unavailable(
                    "No available provider keys"
                ));
            }

            return self.selector.select(&degraded_keys, selection_mode);
        }

        // 3. 根据策略选择
        // [步骤 48]
        self.selector.select(&healthy_keys, selection_mode)
    }
}
```

### 7.3 选择策略实现

**文件**: `crates/airlock-gateway/src/provider_key/selector.rs`

```rust
// selector.rs - 选择策略
impl ProviderKeySelector {

    pub fn select(
        &self,
        keys: &[ProviderKey],
        mode: KeySelectionMode,
    ) -> Result<ProviderKey, OrthicError> {

        match mode {
            // ============================================
            // 策略 1: Weighted (加权随机)
            // ============================================
            KeySelectionMode::Weighted => {
                // 计算总权重
                let total_weight: i32 = keys.iter().map(|k| k.weight).sum();

                // 生成随机数
                let mut rng = rand::thread_rng();
                let random = rng.gen_range(0..total_weight);

                // 累加选择
                let mut cumulative = 0;
                for key in keys {
                    cumulative += key.weight;
                    if random < cumulative {
                        return Ok(key.clone());
                    }
                }

                Ok(keys[0].clone())
            }

            // ============================================
            // 策略 2: RoundRobin (轮询)
            // ============================================
            KeySelectionMode::RoundRobin => {
                // 使用 AtomicUsize 维护计数器
                let index = self.round_robin_counter
                    .fetch_add(1, Ordering::Relaxed);
                let selected = &keys[index % keys.len()];
                Ok(selected.clone())
            }

            // ============================================
            // 策略 3: Fallback (优先级)
            // ============================================
            KeySelectionMode::Fallback => {
                // 按 priority 排序, 选择最高优先级
                let mut sorted = keys.to_vec();
                sorted.sort_by(|a, b| a.priority.cmp(&b.priority));
                Ok(sorted[0].clone())
            }

            // ============================================
            // 策略 4: LeastCost (最低成本)
            // ============================================
            KeySelectionMode::LeastCost => {
                // 选择 cost_per_1k_tokens 最低的
                let selected = keys
                    .iter()
                    .min_by(|a, b| {
                        a.cost_per_1k_tokens
                            .partial_cmp(&b.cost_per_1k_tokens)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .ok_or_else(|| OrthicError::internal("No keys available"))?;
                Ok(selected.clone())
            }

            // ============================================
            // 策略 5: Random (随机)
            // ============================================
            KeySelectionMode::Random => {
                let mut rng = rand::thread_rng();
                let index = rng.gen_range(0..keys.len());
                Ok(keys[index].clone())
            }
        }
    }
}
```

---

## 8. Quota 配额检查

### 8.1 配额检查流程

**文件**: `crates/airlock-gateway/src/quota/checker.rs`

```rust
// checker.rs - QuotaChecker
impl QuotaChecker {

    // [步骤 49] 检查配额
    pub async fn check(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        limits: &QuotaLimits,
    ) -> Result<(), OrthicError> {

        // 获取当前分钟的时间窗口
        let window = Self::current_minute_window();

        // 构建 Redis Key
        let rpm_key = format!("quota:{}:{}:rpm:{}", entity_type, entity_id, window);
        let tpm_key = format!("quota:{}:{}:tpm:{}", entity_type, entity_id, window);

        // [步骤 50] 检查 RPM (Requests Per Minute)
        let current_rpm: i64 = self.redis.get(&rpm_key).await?.unwrap_or(0);
        if current_rpm >= limits.requests_per_minute as i64 {
            return Err(OrthicError::rate_limited(
                "Request rate limit exceeded",
                Some(60), // 重试时间
            ));
        }

        // [步骤 51] 检查 TPM (Tokens Per Minute)
        let current_tpm: i64 = self.redis.get(&tpm_key).await?.unwrap_or(0);
        if current_tpm >= limits.tokens_per_minute as i64 {
            return Err(OrthicError::rate_limited(
                "Token rate limit exceeded",
                Some(60),
            ));
        }

        // [步骤 52] 预增加 RPM 计数
        self.redis.incr(&rpm_key, 1).await?;
        self.redis.expire(&rpm_key, 60).await?;

        Ok(())
    }

    // [步骤 53] 请求完成后更新 TPM
    pub async fn record_tokens(
        &self,
        entity_type: EntityType,
        entity_id: &str,
        tokens: i64,
    ) -> Result<(), OrthicError> {
        let window = Self::current_minute_window();
        let tpm_key = format!("quota:{}:{}:tpm:{}", entity_type, entity_id, window);

        self.redis.incr(&tpm_key, tokens).await?;
        self.redis.expire(&tpm_key, 60).await?;

        Ok(())
    }
}
```

### 8.2 限流算法

```rust
// 固定窗口算法 (FixedWindow)
impl FixedWindowLimiter {
    fn current_minute_window() -> i64 {
        chrono::Utc::now().timestamp() / 60
    }
}

// 令牌桶算法 (TokenBucket)
impl TokenBucketLimiter {
    async fn check(&self, key: &str, limit: i64, refill_rate: i64) -> Result<bool> {
        // Lua 脚本实现原子操作
        let script = r#"
            local key = KEYS[1]
            local limit = tonumber(ARGV[1])
            local refill_rate = tonumber(ARGV[2])
            local now = tonumber(ARGV[3])

            local bucket = redis.call('HMGET', key, 'tokens', 'last_refill')
            local tokens = tonumber(bucket[1]) or limit
            local last_refill = tonumber(bucket[2]) or now

            -- 计算补充的令牌
            local elapsed = now - last_refill
            local refill = math.floor(elapsed * refill_rate / 1000)
            tokens = math.min(limit, tokens + refill)

            if tokens > 0 then
                tokens = tokens - 1
                redis.call('HMSET', key, 'tokens', tokens, 'last_refill', now)
                redis.call('EXPIRE', key, 120)
                return 1
            else
                return 0
            end
        "#;

        let result: i64 = self.redis.eval(script, &[key], &[limit, refill_rate, now]).await?;
        Ok(result == 1)
    }
}
```

---

## 9. 请求转发 (Sidecar 模式)

### 9.1 转发决策

**文件**: `crates/airlock-gateway/src/hooks/forward.rs`

```rust
// forward.rs:~100-150 - forward_chat
impl ForwardService {

    // [步骤 54] Chat 转发入口 (非流式)
    pub async fn forward_chat(
        &self,
        ctx: &RouteAuthContext,
        request: &ChatRequest,
    ) -> Result<ChatResponse, OrthicError> {

        // [步骤 55] 检查 Sidecar 是否可用
        if self.sidecar.is_available() {
            // 优先使用 Sidecar 代理模式
            match self.forward_via_sidecar(ctx, request).await {
                Ok(response) => return Ok(response),
                Err(e) => {
                    // Sidecar 失败, 降级到 Legacy 模式
                    warn_!(error = %e, "sidecar forward failed, fallback to legacy");
                }
            }
        }

        // Legacy 模式: Gateway 直接解密并转发
        self.forward_legacy(ctx, request).await
    }

    // [步骤 56] Chat 转发入口 (流式)
    pub async fn forward_chat_stream(
        &self,
        ctx: &RouteAuthContext,
        request: &ChatRequest,
    ) -> Result<ChatStream, OrthicError> {

        if self.sidecar.is_available() {
            match self.forward_stream_via_sidecar(ctx, request).await {
                Ok(stream) => return Ok(stream),
                Err(e) => {
                    warn_!(error = %e, "sidecar stream failed, fallback to legacy");
                }
            }
        }

        self.forward_stream_legacy(ctx, request).await
    }
}
```

### 9.2 Sidecar 代理转发

**文件**: `crates/airlock-gateway/src/hooks/forward.rs`

```rust
// forward.rs:273-339 - forward_via_sidecar
impl ForwardService {

    // [步骤 57] 通过 Sidecar 转发 (非流式)
    async fn forward_via_sidecar(
        &self,
        ctx: &RouteAuthContext,
        request: &ChatRequest,
    ) -> Result<ChatResponse, OrthicError> {

        // [步骤 58] 构建目标 URL
        let url = format!(
            "{}/v1/chat/completions",
            ctx.provider.base_url.trim_end_matches('/')
        );

        // [步骤 59] 序列化请求体
        let body = serde_json::to_vec(request)?;

        // [步骤 60] 构建请求头
        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "application/json".to_string());
        headers.insert("Accept".to_string(), "application/json".to_string());

        // 添加 Provider 特定头
        if ctx.provider.provider_type == "anthropic" {
            headers.insert(
                "anthropic-version".to_string(),
                "2023-06-01".to_string()
            );
        }

        // [步骤 61] 调用 Sidecar gRPC
        let response = self.sidecar
            .forward_request(
                &ctx.provider_key.encrypted_key, // 加密的 Key
                &url,
                "POST",
                headers,
                body,
            )
            .await?;

        // [步骤 62] 检查响应状态
        if response.status != 200 {
            return Err(self.parse_provider_error(response.status, &response.body));
        }

        // [步骤 63] 解析响应
        let chat_response: ChatResponse = serde_json::from_slice(&response.body)?;

        Ok(chat_response)
    }
}
```

### 9.3 SidecarClient 实现

**文件**: `crates/airlock-gateway/src/sidecar/client.rs`

```rust
// client.rs:324-395 - forward_request
impl SidecarClient {

    // [步骤 64] gRPC 转发请求
    pub async fn forward_request(
        &self,
        encrypted_key: &[u8],
        url: &str,
        method: &str,
        headers: HashMap<String, String>,
        body: Vec<u8>,
    ) -> Result<ForwardResponse, SidecarError> {

        // [步骤 65] 获取 gRPC 客户端
        let mut client = self.get_client().await?;

        // [步骤 66] 构建 gRPC 请求
        let request = tonic::Request::new(ForwardRequestInput {
            encrypted_api_key: encrypted_key.to_vec(),
            url: url.to_string(),
            method: method.to_string(),
            headers,
            body,
        });

        // [步骤 67] 发送 gRPC 调用
        let response = client
            .forward_request(request)
            .await
            .map_err(|e| SidecarError::GrpcError(e.to_string()))?;

        // [步骤 68] 解析响应
        let output = response.into_inner();

        Ok(ForwardResponse {
            status: output.status_code as u16,
            headers: output.headers,
            body: output.body,
        })
    }
}
```

---

## 10. Sidecar 内部处理

### 10.1 gRPC 服务实现

**文件**: `crates/decryption-sidecar/src/service.rs`

```rust
// service.rs:341-458 - forward_request
impl DecryptionSidecar for SidecarService {

    // [步骤 69] 接收 gRPC 请求
    async fn forward_request(
        &self,
        request: Request<ForwardRequestInput>,
    ) -> Result<Response<ForwardRequestOutput>, Status> {

        let input = request.into_inner();

        // [步骤 70] 解密 API Key
        let plaintext_key = self.decrypt_api_key(&input.encrypted_api_key)
            .map_err(|e| Status::internal(format!("Decryption failed: {}", e)))?;

        // [步骤 71] 构建 HTTP 请求
        let mut req_builder = self.http_client
            .request(
                reqwest::Method::from_bytes(input.method.as_bytes()).unwrap(),
                &input.url,
            );

        // [步骤 72] 添加原始请求头
        for (key, value) in &input.headers {
            req_builder = req_builder.header(key, value);
        }

        // [步骤 73] 添加 Authorization 头 (明文 Key)
        // ⚠️ 关键: 明文 Key 仅在此处使用, 从不传出 Sidecar 进程
        req_builder = req_builder.header(
            "Authorization",
            format!("Bearer {}", plaintext_key)
        );

        // [步骤 74] 添加请求体
        req_builder = req_builder.body(input.body);

        // [步骤 75] 发送 HTTP 请求到 Provider
        let response = req_builder
            .send()
            .await
            .map_err(|e| Status::unavailable(format!("HTTP error: {}", e)))?;

        // [步骤 76] 读取响应状态和头
        let status_code = response.status().as_u16() as i32;
        let headers: HashMap<String, String> = response
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                v.to_str().ok().map(|v| (k.to_string(), v.to_string()))
            })
            .collect();

        // [步骤 77] 读取响应体
        let body = response
            .bytes()
            .await
            .map_err(|e| Status::internal(format!("Body read error: {}", e)))?
            .to_vec();

        // [步骤 78] 返回 gRPC 响应
        Ok(Response::new(ForwardRequestOutput {
            status_code,
            headers,
            body,
        }))
    }
}
```

### 10.2 解密实现

**文件**: `crates/decryption-sidecar/src/service.rs`

```rust
// service.rs:156-185 - decrypt_api_key
impl SidecarService {

    // [步骤 70-详细] AES-256-GCM 解密
    fn decrypt_api_key(&self, encrypted_key: &[u8]) -> Result<String, DecryptionError> {
        use aes_gcm::{Aes256Gcm, Nonce, KeyInit, aead::Aead};

        // 验证最小长度 (12 bytes nonce + 16 bytes tag + data)
        if encrypted_key.len() < 28 {
            return Err(DecryptionError::InvalidLength);
        }

        // 分离 nonce 和密文
        // 格式: [nonce (12 bytes)][ciphertext][tag (16 bytes)]
        let nonce = Nonce::from_slice(&encrypted_key[..12]);
        let ciphertext = &encrypted_key[12..];

        // 使用 Master Key 创建 cipher
        let cipher = Aes256Gcm::new(&self.master_key);

        // 解密
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| DecryptionError::DecryptFailed)?;

        // 转换为字符串
        String::from_utf8(plaintext)
            .map_err(|_| DecryptionError::InvalidUtf8)
    }
}
```

### 10.3 加密格式说明

```
┌─────────────────────────────────────────────────────────────────┐
│                    Encrypted Key Format                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌──────────┬────────────────────────────────┬──────────────┐   │
│  │  Nonce   │         Ciphertext             │     Tag      │   │
│  │ 12 bytes │       variable length          │   16 bytes   │   │
│  └──────────┴────────────────────────────────┴──────────────┘   │
│                                                                  │
│  算法: AES-256-GCM                                               │
│  密钥: 从环境变量或 KMS 获取的 32 字节 Master Key                  │
│  Nonce: 加密时随机生成                                           │
│  Tag: 认证标签, 防止篡改                                         │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

---

## 11. 流式响应处理

### 11.1 流式 gRPC 调用

**文件**: `crates/airlock-gateway/src/sidecar/client.rs`

```rust
// client.rs:412-494 - forward_stream_request
impl SidecarClient {

    // [步骤 79] 流式 gRPC 转发
    pub async fn forward_stream_request(
        &self,
        encrypted_key: &[u8],
        url: &str,
        method: &str,
        headers: HashMap<String, String>,
        body: Vec<u8>,
    ) -> Result<ForwardStream, SidecarError> {

        let mut client = self.get_client().await?;

        // 构建请求
        let request = tonic::Request::new(ForwardStreamRequestInput {
            encrypted_api_key: encrypted_key.to_vec(),
            url: url.to_string(),
            method: method.to_string(),
            headers,
            body,
        });

        // [步骤 80] 发起流式 gRPC 调用
        let response = client
            .forward_stream_request(request)
            .await
            .map_err(|e| SidecarError::GrpcError(e.to_string()))?;

        // [步骤 81] 获取响应流
        let stream = response.into_inner();

        Ok(ForwardStream::new(stream))
    }
}
```

### 11.2 Sidecar 流式处理

**文件**: `crates/decryption-sidecar/src/service.rs`

```rust
// service.rs:466-613 - forward_stream_request
impl DecryptionSidecar for SidecarService {

    type ForwardStreamRequestStream = ReceiverStream<Result<StreamChunk, Status>>;

    // [步骤 82] 流式转发请求
    async fn forward_stream_request(
        &self,
        request: Request<ForwardStreamRequestInput>,
    ) -> Result<Response<Self::ForwardStreamRequestStream>, Status> {

        let input = request.into_inner();

        // [步骤 83] 解密 API Key
        let plaintext_key = self.decrypt_api_key(&input.encrypted_api_key)
            .map_err(|e| Status::internal(format!("Decryption failed: {}", e)))?;

        // [步骤 84] 构建 HTTP 请求
        let mut req_builder = self.http_client
            .request(
                reqwest::Method::from_bytes(input.method.as_bytes()).unwrap(),
                &input.url,
            );

        for (key, value) in &input.headers {
            req_builder = req_builder.header(key, value);
        }

        // [步骤 85] 添加 Authorization (明文 Key)
        req_builder = req_builder.header(
            "Authorization",
            format!("Bearer {}", plaintext_key)
        );
        req_builder = req_builder.body(input.body);

        // [步骤 86] 发送请求
        let response = req_builder
            .send()
            .await
            .map_err(|e| Status::unavailable(format!("HTTP error: {}", e)))?;

        // [步骤 87] 检查响应状态
        let status = response.status();
        if !status.is_success() {
            let body = response.bytes().await.unwrap_or_default();
            return Err(Status::new(
                self.map_http_status_to_grpc(status),
                format!("Provider error: {}", String::from_utf8_lossy(&body)),
            ));
        }

        // [步骤 88] 创建 Channel 用于流式传输
        let (tx, rx) = tokio::sync::mpsc::channel(32);

        // [步骤 89] 获取 SSE 字节流
        let mut byte_stream = response.bytes_stream();

        // [步骤 90] 启动后台任务处理流
        tokio::spawn(async move {
            let mut buffer = Vec::new();

            while let Some(chunk_result) = byte_stream.next().await {
                match chunk_result {
                    Ok(chunk) => {
                        buffer.extend_from_slice(&chunk);

                        // [步骤 91] 解析 SSE 事件
                        while let Some(event) = Self::extract_sse_event(&mut buffer) {
                            // [步骤 92] 发送 chunk 到 channel
                            if tx.send(Ok(StreamChunk {
                                data: event.into_bytes(),
                                is_done: false,
                            })).await.is_err() {
                                return; // 接收端已关闭
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(Status::internal(e.to_string()))).await;
                        return;
                    }
                }
            }

            // [步骤 93] 发送结束标记
            let _ = tx.send(Ok(StreamChunk {
                data: Vec::new(),
                is_done: true,
            })).await;
        });

        // [步骤 94] 返回 ReceiverStream
        Ok(Response::new(ReceiverStream::new(rx)))
    }
}
```

### 11.3 SSE 格式解析

```
┌─────────────────────────────────────────────────────────────────┐
│                    SSE (Server-Sent Events) 格式                 │
├─────────────────────────────────────────────────────────────────┤
│                                                                  │
│  HTTP 响应头:                                                    │
│  Content-Type: text/event-stream                                 │
│  Transfer-Encoding: chunked                                      │
│                                                                  │
│  数据格式:                                                       │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │ data: {"id":"chatcmpl-xxx","choices":[...]}               ││
│  │                                                            ││
│  │ data: {"id":"chatcmpl-xxx","choices":[...]}               ││
│  │                                                            ││
│  │ data: [DONE]                                              ││
│  └─────────────────────────────────────────────────────────────┘│
│                                                                  │
│  每个事件以 "data: " 开头                                        │
│  事件之间用空行分隔                                              │
│  "[DONE]" 标记流结束                                            │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

---

## 12. 响应后处理

### 12.1 post_response 钩子

**文件**: `crates/airlock-gateway/src/hooks.rs`

```rust
// hooks.rs:~400-500 - post_response
impl Hooks for EnterpriseHooks {

    async fn post_response(
        &self,
        ctx: &RouteAuthContext,
        response: &ChatResponse,
    ) -> Result<(), OrthicError> {

        // ============================================
        // 阶段 1: 解析使用量
        // ============================================

        // [步骤 95] 提取 token 使用量
        let usage = response.usage.as_ref();
        let prompt_tokens = usage.map(|u| u.prompt_tokens).unwrap_or(0);
        let completion_tokens = usage.map(|u| u.completion_tokens).unwrap_or(0);
        let total_tokens = prompt_tokens + completion_tokens;

        // ============================================
        // 阶段 2: 更新配额计数
        // ============================================

        // [步骤 96] 更新 TPM (Tokens Per Minute)
        self.quota_checker
            .record_tokens(
                EntityType::ApiKey,
                &ctx.api_key.id,
                total_tokens as i64,
            )
            .await?;

        // ============================================
        // 阶段 3: 计费记录
        // ============================================

        // [步骤 97] 计算费用
        let cost = self.calculate_cost(
            &ctx.provider.provider_type,
            &ctx.resolved_target.model,
            prompt_tokens,
            completion_tokens,
        );

        // [步骤 98] 写入计费记录
        self.billing_store
            .record_usage(BillingRecord {
                id: uuid::Uuid::new_v4().to_string(),
                workspace_id: ctx.api_key.workspace_id.clone(),
                api_key_id: ctx.api_key.id.clone(),
                route_id: ctx.route.id.clone(),
                provider_id: ctx.provider.id.clone(),
                provider_key_id: ctx.provider_key.id.clone(),
                model: ctx.resolved_target.model.clone(),
                prompt_tokens,
                completion_tokens,
                total_tokens,
                cost,
                created_at: chrono::Utc::now(),
            })
            .await?;

        // ============================================
        // 阶段 4: 更新指标
        // ============================================

        // [步骤 99] 更新 Prometheus 指标
        orthic_telemetry::metrics::record_request(
            &ctx.api_key.workspace_id,
            &ctx.route.name,
            &ctx.provider.provider_type,
            &ctx.resolved_target.model,
            total_tokens as i64,
            cost,
        );

        // ============================================
        // 阶段 5: Chat Log 记录
        // ============================================

        // [步骤 100] 保存 Chat Log (可选)
        if ctx.parsed_config.logging.enabled {
            self.chat_log_store
                .insert(ChatLog {
                    id: uuid::Uuid::new_v4().to_string(),
                    workspace_id: ctx.api_key.workspace_id.clone(),
                    api_key_id: ctx.api_key.id.clone(),
                    route_id: ctx.route.id.clone(),
                    // ... 其他字段
                })
                .await?;
        }

        Ok(())
    }
}
```

### 12.2 费用计算

```rust
// hooks.rs - 费用计算
impl EnterpriseHooks {
    fn calculate_cost(
        &self,
        provider: &str,
        model: &str,
        prompt_tokens: i32,
        completion_tokens: i32,
    ) -> f64 {
        // 定价表 (每 1K tokens)
        let (prompt_price, completion_price) = match (provider, model) {
            // OpenAI
            ("openai", "gpt-4o") => (0.0025, 0.01),
            ("openai", "gpt-4o-mini") => (0.00015, 0.0006),
            ("openai", "gpt-4-turbo") => (0.01, 0.03),
            ("openai", "gpt-3.5-turbo") => (0.0005, 0.0015),

            // Anthropic
            ("anthropic", "claude-3-opus") => (0.015, 0.075),
            ("anthropic", "claude-3-sonnet") => (0.003, 0.015),
            ("anthropic", "claude-3-haiku") => (0.00025, 0.00125),

            // 默认
            _ => (0.001, 0.002),
        };

        let prompt_cost = (prompt_tokens as f64 / 1000.0) * prompt_price;
        let completion_cost = (completion_tokens as f64 / 1000.0) * completion_price;

        prompt_cost + completion_cost
    }
}
```

---

## 13. 完整代码路径表

### 13.1 Phase 1: HTTP 接入 (步骤 1-21)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 1 | `main.rs` | `main()` | 28-30 | 安装 TLS Provider |
| 2 | `main.rs` | `main()` | 33-36 | 加载配置 |
| 3 | `main.rs` | `main()` | 39 | 初始化遥测 |
| 4 | `main.rs` | `main()` | 44-50 | 启动 Metrics 服务器 |
| 5 | `main.rs` | `main()` | 52 | 解析监听地址 |
| 6 | `main.rs` | `main()` | 54 | 调用 run() |
| 7 | `main.rs` | `run()` | 103-114 | 创建数据库连接池 |
| 8 | `main.rs` | `run()` | 116-117 | 创建 Store/BillingStore |
| 9 | `main.rs` | `run()` | 126-151 | 创建 QuotaChecker |
| 10 | `main.rs` | `run()` | 155-161 | 创建 GatewayCache |
| 11 | `main.rs` | `run()` | 164-182 | 初始化加密服务 |
| 12 | `main.rs` | `run()` | 194-219 | 初始化 Sidecar |
| 13 | `main.rs` | `run()` | 222-230 | 创建 GatewayService |
| 14 | `main.rs` | `run()` | 231-234 | 启动 GatewayServer |
| 15 | `gateway.rs` | `GatewayServer::run()` | 482 | 绑定 TCP 端口 |
| 16 | `gateway.rs` | `GatewayServer::run()` | 485 | 进入主循环 |
| 17 | `gateway.rs` | `GatewayServer::run()` | 486 | 接受 TCP 连接 |
| 18 | `gateway.rs` | `GatewayServer::run()` | 492-493 | 更新连接计数 |
| 19 | `gateway.rs` | `GatewayServer::run()` | 495 | 启动异步任务 |
| 20 | `gateway.rs` | `GatewayServer::run()` | 501 | HTTP/1.1 处理 |
| 21 | `gateway.rs` | `GatewayServer::run()` | 506-507 | 递减连接计数 |

### 13.2 Phase 2: 请求路由 (步骤 22-33)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 22 | `gateway.rs` | `handle()` | 154 | 生成 LogId |
| 23 | `gateway.rs` | `handle()` | 155 | 创建追踪 Span |
| 24 | `gateway.rs` | `handle()` | 156 | 记录开始时间 |
| 25 | `gateway.rs` | `handle()` | 158-173 | 提取请求元数据 |
| 26 | `gateway.rs` | `handle()` | 176-194 | 记录请求日志 |
| 27 | `gateway.rs` | `handle()` | 196-218 | 路由分发 |
| 28 | `gateway.rs` | `handle()` | 221 | 计算请求耗时 |
| 29 | `gateway.rs` | `handle()` | 276-287 | 添加响应头 |
| 30 | `gateway.rs` | `handle_proxy_request()` | 313-318 | 提取 API Key |
| 31 | `gateway.rs` | `handle_proxy_request()` | 321-323 | 注入 ApiKeyExtension |
| 32 | `gateway.rs` | `handle_proxy_request()` | 326 | 委托 ProxyService |
| 33 | `airlock-core/proxy.rs` | `handle()` | ~80 | 调用 pre_request 钩子 |

### 13.3 Phase 3: 认证授权 (步骤 34-42)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 34 | `hooks.rs` | `pre_request()` | ~160 | 获取 API Key |
| 35 | `hooks.rs` | `pre_request()` | ~165 | 计算 Key 哈希 |
| 36 | `hooks.rs` | `pre_request()` | ~170 | 查询缓存 |
| 37 | `hooks.rs` | `pre_request()` | ~175-185 | 验证 Key 状态 |
| 38 | `hooks.rs` | `pre_request()` | ~190 | 解析请求体获取 model |
| 39 | `hooks.rs` | `pre_request()` | ~195 | 查询 Route |
| 40 | `hooks.rs` | `pre_request()` | ~200-210 | 验证 Route 权限 |
| 41 | `hooks.rs` | `pre_request()` | ~215 | 验证 Route 状态 |
| 42 | `hooks.rs` | `pre_request()` | ~220 | 解析 Route 配置 |

### 13.4 Phase 4: Provider/Key 选择 (步骤 43-53)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 43 | `hooks.rs` | `pre_forward()` | ~235 | 查询 Provider |
| 44 | `hooks.rs` | `pre_forward()` | ~240 | 验证 Provider 状态 |
| 45 | `hooks.rs` | `pre_forward()` | ~245 | 存储到上下文 |
| 46 | `provider_key/handler.rs` | `select_key()` | ~30 | 查询所有 Key |
| 47 | `provider_key/handler.rs` | `select_key()` | ~40 | 过滤 Healthy Key |
| 48 | `provider_key/selector.rs` | `select()` | ~60 | 根据策略选择 |
| 49 | `quota/checker.rs` | `check()` | ~100 | 配额检查入口 |
| 50 | `quota/checker.rs` | `check()` | ~110 | 检查 RPM |
| 51 | `quota/checker.rs` | `check()` | ~120 | 检查 TPM |
| 52 | `quota/checker.rs` | `check()` | ~130 | 预增加 RPM |
| 53 | `quota/checker.rs` | `record_tokens()` | ~150 | (预留) 更新 TPM |

### 13.5 Phase 5: Sidecar 转发 (步骤 54-68)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 54 | `hooks/forward.rs` | `forward_chat()` | ~100 | 转发入口 |
| 55 | `hooks/forward.rs` | `forward_chat()` | ~110 | 检查 Sidecar |
| 56 | `hooks/forward.rs` | `forward_chat_stream()` | ~150 | 流式转发入口 |
| 57 | `hooks/forward.rs` | `forward_via_sidecar()` | 273 | Sidecar 代理入口 |
| 58 | `hooks/forward.rs` | `forward_via_sidecar()` | ~280 | 构建目标 URL |
| 59 | `hooks/forward.rs` | `forward_via_sidecar()` | ~285 | 序列化请求体 |
| 60 | `hooks/forward.rs` | `forward_via_sidecar()` | ~290 | 构建请求头 |
| 61 | `hooks/forward.rs` | `forward_via_sidecar()` | ~310 | 调用 gRPC |
| 62 | `hooks/forward.rs` | `forward_via_sidecar()` | ~320 | 检查响应状态 |
| 63 | `hooks/forward.rs` | `forward_via_sidecar()` | ~330 | 解析响应 |
| 64 | `sidecar/client.rs` | `forward_request()` | 324 | gRPC 调用入口 |
| 65 | `sidecar/client.rs` | `forward_request()` | ~340 | 获取 gRPC 客户端 |
| 66 | `sidecar/client.rs` | `forward_request()` | ~350 | 构建 gRPC 请求 |
| 67 | `sidecar/client.rs` | `forward_request()` | ~360 | 发送 gRPC |
| 68 | `sidecar/client.rs` | `forward_request()` | ~380 | 解析 gRPC 响应 |

### 13.6 Phase 6: Sidecar 处理 (步骤 69-78)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 69 | `sidecar/service.rs` | `forward_request()` | 341 | 接收 gRPC 请求 |
| 70 | `sidecar/service.rs` | `decrypt_api_key()` | 156 | 解密 API Key |
| 71 | `sidecar/service.rs` | `forward_request()` | ~380 | 构建 HTTP 请求 |
| 72 | `sidecar/service.rs` | `forward_request()` | ~390 | 添加原始头 |
| 73 | `sidecar/service.rs` | `forward_request()` | ~400 | 添加 Authorization |
| 74 | `sidecar/service.rs` | `forward_request()` | ~410 | 添加请求体 |
| 75 | `sidecar/service.rs` | `forward_request()` | ~420 | 发送 HTTP 请求 |
| 76 | `sidecar/service.rs` | `forward_request()` | ~430 | 读取响应状态/头 |
| 77 | `sidecar/service.rs` | `forward_request()` | ~440 | 读取响应体 |
| 78 | `sidecar/service.rs` | `forward_request()` | ~450 | 返回 gRPC 响应 |

### 13.7 Phase 7: 流式处理 (步骤 79-94)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 79 | `sidecar/client.rs` | `forward_stream_request()` | 412 | 流式 gRPC 入口 |
| 80 | `sidecar/client.rs` | `forward_stream_request()` | ~440 | 发起流式调用 |
| 81 | `sidecar/client.rs` | `forward_stream_request()` | ~460 | 获取响应流 |
| 82 | `sidecar/service.rs` | `forward_stream_request()` | 466 | Sidecar 流式入口 |
| 83 | `sidecar/service.rs` | `forward_stream_request()` | ~480 | 解密 Key |
| 84 | `sidecar/service.rs` | `forward_stream_request()` | ~490 | 构建 HTTP 请求 |
| 85 | `sidecar/service.rs` | `forward_stream_request()` | ~510 | 添加 Authorization |
| 86 | `sidecar/service.rs` | `forward_stream_request()` | ~520 | 发送请求 |
| 87 | `sidecar/service.rs` | `forward_stream_request()` | ~530 | 检查响应状态 |
| 88 | `sidecar/service.rs` | `forward_stream_request()` | ~550 | 创建 Channel |
| 89 | `sidecar/service.rs` | `forward_stream_request()` | ~560 | 获取 SSE 流 |
| 90 | `sidecar/service.rs` | `forward_stream_request()` | ~570 | 启动后台任务 |
| 91 | `sidecar/service.rs` | `forward_stream_request()` | ~580 | 解析 SSE 事件 |
| 92 | `sidecar/service.rs` | `forward_stream_request()` | ~590 | 发送 Chunk |
| 93 | `sidecar/service.rs` | `forward_stream_request()` | ~600 | 发送结束标记 |
| 94 | `sidecar/service.rs` | `forward_stream_request()` | ~610 | 返回 ReceiverStream |

### 13.8 Phase 8: 响应后处理 (步骤 95-100)

| 步骤 | 文件 | 函数 | 行号 | 说明 |
|:----:|------|------|:----:|------|
| 95 | `hooks.rs` | `post_response()` | ~410 | 提取 token 使用量 |
| 96 | `hooks.rs` | `post_response()` | ~420 | 更新 TPM 配额 |
| 97 | `hooks.rs` | `post_response()` | ~430 | 计算费用 |
| 98 | `hooks.rs` | `post_response()` | ~440 | 写入计费记录 |
| 99 | `hooks.rs` | `post_response()` | ~460 | 更新 Prometheus |
| 100 | `hooks.rs` | `post_response()` | ~480 | 保存 Chat Log |

---

## 14. 数据结构定义

### 14.1 RouteAuthContext (请求上下文)

```rust
/// 请求认证上下文 - 贯穿整个处理流程
pub struct RouteAuthContext {
    /// 认证的 API Key 记录
    pub api_key: ApiKeyRecord,

    /// 匹配的 Route 记录
    pub route: RouteRecord,

    /// 解析后的 Route 配置
    pub parsed_config: RouteConfig,

    /// Provider 记录
    pub provider: ProviderRecord,

    /// 选中的 ProviderKey
    pub provider_key: ProviderKey,

    /// 解析后的目标 (provider + model + base_url)
    pub resolved_target: ResolvedTarget,
}
```

### 14.2 实体关系图

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                     Entity Relationship                                          │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                  │
│  ┌────────────────┐     1:N     ┌────────────────┐     N:1     ┌────────────────┐              │
│  │   Workspace    │────────────▶│    ApiKey      │────────────▶│   Workspace    │              │
│  │                │             │                │             │                │              │
│  │ id             │             │ id             │             │                │              │
│  │ name           │             │ key_hash       │             │                │              │
│  │ created_at     │             │ workspace_id   │             │                │              │
│  └────────────────┘             │ allowed_route_ids            │                │              │
│         │                       │ enabled        │             └────────────────┘              │
│         │ 1:N                   │ expires_at     │                                             │
│         ▼                       └────────────────┘                                             │
│  ┌────────────────┐                    │                                                       │
│  │    Route       │                    │ M:N (via allowed_route_ids)                          │
│  │                │◀───────────────────┘                                                       │
│  │ id             │                                                                            │
│  │ workspace_id   │                                                                            │
│  │ name           │────────────────────┐                                                       │
│  │ provider_id    │                    │                                                       │
│  │ config (YAML)  │                    │ N:1                                                   │
│  │ enabled        │                    ▼                                                       │
│  └────────────────┘             ┌────────────────┐     1:N     ┌────────────────┐              │
│                                 │   Provider     │────────────▶│  ProviderKey   │              │
│                                 │                │             │                │              │
│                                 │ id             │             │ id             │              │
│                                 │ workspace_id   │             │ provider_id    │              │
│                                 │ name           │             │ encrypted_key  │              │
│                                 │ provider_type  │             │ weight         │              │
│                                 │ base_url       │             │ priority       │              │
│                                 │ enabled        │             │ health_status  │              │
│                                 └────────────────┘             │ quota_limits   │              │
│                                                                │ enabled        │              │
│                                                                └────────────────┘              │
│                                                                                                  │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 14.3 Proto 定义

```protobuf
// sidecar.proto

service DecryptionSidecar {
    // 解密 API Key
    rpc Decrypt(DecryptRequest) returns (DecryptResponse);

    // 代理转发 (非流式)
    rpc ForwardRequest(ForwardRequestInput) returns (ForwardRequestOutput);

    // 代理转发 (流式)
    rpc ForwardStreamRequest(ForwardStreamRequestInput) returns (stream StreamChunk);
}

message ForwardRequestInput {
    bytes encrypted_api_key = 1;     // 加密的 API Key
    string url = 2;                   // 目标 URL
    string method = 3;                // HTTP 方法
    map<string, string> headers = 4;  // 请求头
    bytes body = 5;                   // 请求体
}

message ForwardRequestOutput {
    int32 status_code = 1;            // HTTP 状态码
    map<string, string> headers = 2;  // 响应头
    bytes body = 3;                   // 响应体
}

message StreamChunk {
    bytes data = 1;                   // SSE 数据块
    bool is_done = 2;                 // 是否结束
}
```

---

## 附录 A: 配置示例

### A.1 Gateway 配置 (config.yaml)

```yaml
# 服务器配置
server:
  host: "0.0.0.0"
  port: 8080

# 数据库配置
database:
  url: "postgres://user:pass@localhost:5432/airlock"
  max_connections: 20

# Redis 配置
redis:
  url: "redis://localhost:6379"

# 加密配置
encryption:
  enabled: true
  master_key_source: env  # env | file | kms
  master_key_env: "MASTER_KEY"
  dek_strategy: per_workspace

# Sidecar 配置
sidecar:
  enabled: true
  address: "/var/run/airlock/sidecar.sock"
  timeout_ms: 30000

# 配额配置
quota:
  algorithm: token_bucket  # fixed_window | token_bucket
  token_bucket:
    burst_divisor: 4

# 遥测配置
tracing:
  enabled: true
  otlp_endpoint: "http://localhost:4317"
  sample_rate: 0.1
  service_name: "airlock-gateway"

# 指标配置
metrics:
  enabled: true
  port: 9090
```

### A.2 Route 配置示例

```yaml
# GPT-4o 路由配置
target:
  provider: openai
  model: gpt-4o

cache:
  enabled: true
  ttl: 3600
  exact:
    enabled: true
    ignore_keys:
      - request_id
      - timestamp
      - metadata.trace_id

quota:
  requests_per_minute: 1000
  tokens_per_minute: 100000
  policy:
    workspace:
      rpm: 100000
      tpm: 500000000
    route:
      rpm: 10000
      tpm: 50000000
    api_key:
      rpm: 1000
      tpm: 5000000

guardrails:
  input:
    max_tokens: 128000
    injection:
      enabled: true
      mode: block
      threshold: 0.7
  output:
    max_tokens: 4096

retry:
  max_attempts: 3
  backoff_ms: 1000
  retry_on:
    - 429
    - 500
    - 502
    - 503
```

---

> **文档结束** | 总步骤数: 100 | 涉及文件数: 15+
