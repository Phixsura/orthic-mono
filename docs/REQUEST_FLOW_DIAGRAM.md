# Airlock Gateway 完整请求链路流程图

---

## 一、架构总览

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                 │
│                                              ┌──────────────────┐                                               │
│                                              │   CLIENT         │                                               │
│                                              │                  │                                               │
│                                              │  POST /v1/chat/  │                                               │
│                                              │  completions     │                                               │
│                                              │                  │                                               │
│                                              │  Authorization:  │                                               │
│                                              │  Bearer ak_xxx   │                                               │
│                                              └────────┬─────────┘                                               │
│                                                       │                                                         │
│                                                       ▼                                                         │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │                                        GATEWAY PROCESS                                                   │   │
│  │                                                                                                          │   │
│  │   ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐               │   │
│  │   │  TCP    │───▶│  HTTP   │───▶│ Gateway │───▶│  Proxy  │───▶│Enterprise───▶│ Forward │               │   │
│  │   │ Accept  │    │ Parse   │    │ Service │    │ Service │    │  Hooks  │    │ Service │               │   │
│  │   └─────────┘    └─────────┘    └─────────┘    └─────────┘    └─────────┘    └─────────┘               │   │
│  │                                                                                    │                     │   │
│  └────────────────────────────────────────────────────────────────────────────────────┼─────────────────────┘   │
│                                                                                       │                         │
│                                                                                       ▼ gRPC (Unix Socket)      │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │                                        SIDECAR PROCESS                                                   │   │
│  │                                                                                                          │   │
│  │   ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐    ┌─────────┐               │   │
│  │   │ Receive │───▶│ Decrypt │───▶│ Build   │───▶│  Add    │───▶│  HTTP   │───▶│ Return  │               │   │
│  │   │  gRPC   │    │   Key   │    │ Request │    │ Auth Hdr│    │ Forward │    │Response │               │   │
│  │   └─────────┘    └─────────┘    └─────────┘    └─────────┘    └─────────┘    └─────────┘               │   │
│  │                                                                    │                                     │   │
│  │   🔒 明文 API Key 仅在此进程内存中存在                               │                                     │   │
│  └────────────────────────────────────────────────────────────────────┼─────────────────────────────────────┘   │
│                                                                       │                                         │
│                                                                       ▼ HTTPS                                   │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │                                     UPSTREAM PROVIDER                                                    │   │
│  │                                                                                                          │   │
│  │                              OpenAI / Anthropic / Azure / Google / etc.                                  │   │
│  │                                                                                                          │   │
│  │                              https://api.openai.com/v1/chat/completions                                  │   │
│  │                              Authorization: Bearer sk-xxx (明文)                                         │   │
│  │                                                                                                          │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 二、Pipeline 阶段划分

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                 │
│  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ PHASE 1: PRE_REQUEST (认证阶段)                                                                            │ │
│  │                                                                                                            │ │
│  │  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐  │ │
│  │  │ 提取     │──▶│ 计算     │──▶│ 查询     │──▶│ 验证     │──▶│ 解析     │──▶│ 查询     │──▶│ 权限     │  │ │
│  │  │ API Key  │   │ 哈希     │   │ 缓存     │   │ Key状态  │   │ 请求体   │   │ Route    │   │ 检查     │  │ │
│  │  └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘  │ │
│  │                                                                                                            │ │
│  │  输出: ApiKeyRecord + RouteRecord + RouteConfig                                                            │ │
│  └───────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                          │                                                      │
│                                                          ▼                                                      │
│  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ PHASE 2: PRE_FORWARD (转发准备)                                                                            │ │
│  │                                                                                                            │ │
│  │  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐  │ │
│  │  │ 查询     │──▶│ 查询     │──▶│ 过滤     │──▶│ 策略     │──▶│ RPM      │──▶│ TPM      │──▶│ 缓存     │  │ │
│  │  │ Provider │   │ 所有Key  │   │ 健康Key  │   │ 选择Key  │   │ 检查     │   │ 检查     │   │ 查找     │  │ │
│  │  └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘  │ │
│  │                                                                                                            │ │
│  │  输出: ProviderRecord + ProviderKey + QuotaPass                                                            │ │
│  └───────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                          │                                                      │
│                                                          ▼                                                      │
│  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ PHASE 3: FORWARD (请求转发)                                                                                │ │
│  │                                                                                                            │ │
│  │  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐  │ │
│  │  │ 检查     │──▶│ 构建     │──▶│ 序列化   │──▶│ gRPC     │──▶│ 等待     │──▶│ 解析     │──▶│ 错误     │  │ │
│  │  │ Sidecar  │   │ URL      │   │ 请求体   │   │ 调用     │   │ 响应     │   │ 结果     │   │ 处理     │  │ │
│  │  └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘  │ │
│  │                                                                                                            │ │
│  │  输出: ChatResponse / ChatStream                                                                           │ │
│  └───────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                          │                                                      │
│                                                          ▼                                                      │
│  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────┐ │
│  │ PHASE 4: POST_RESPONSE (响应处理)                                                                          │ │
│  │                                                                                                            │ │
│  │  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐  │ │
│  │  │ 解析     │──▶│ 更新     │──▶│ 计算     │──▶│ 记录     │──▶│ 更新     │──▶│ 存储     │──▶│ 返回     │  │ │
│  │  │ Usage    │   │ TPM配额  │   │ 费用     │   │ Billing  │   │ Metrics  │   │ ChatLog  │   │ 响应     │  │ │
│  │  └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘  │ │
│  │                                                                                                            │ │
│  │  输出: HTTP Response + Headers                                                                             │ │
│  └───────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 三、完整步骤详情表

### 3.1 HTTP 接入阶段 (步骤 1-10)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 1 | 启动 | main | 安装 TLS Provider | - | rustls provider | - | 使用 ring 加密库 |
| 2 | 启动 | main | 加载配置 | 环境变量/文件 | Config 结构体 | - | 优先级: env > file > default |
| 3 | 启动 | main | 初始化遥测 | Config.tracing | tracing subscriber | - | 支持 OpenTelemetry |
| 4 | 启动 | main | 启动 Metrics 服务器 | Config.metrics | HTTP /metrics | - | Prometheus 格式 |
| 5 | 启动 | main | 创建数据库连接池 | database.url | DbPool | PostgreSQL | 最大连接数可配置 |
| 6 | 启动 | main | 创建 Redis 连接 | redis.url | QuotaChecker | Redis | 支持 Sentinel/Cluster |
| 7 | 启动 | main | 创建 GatewayCache | Store + redis | GatewayCache | Redis | 带 Pub/Sub 失效 |
| 8 | 启动 | main | 初始化加密服务 | encryption config | EncryptionService | - | AES-256-GCM |
| 9 | 启动 | main | 初始化 Sidecar | sidecar.address | OptionalSidecar | - | Unix Socket gRPC |
| 10 | 启动 | main | 创建 GatewayService | 所有依赖 | GatewayService | - | 组装完成 |

### 3.2 TCP/HTTP 处理阶段 (步骤 11-20)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 11 | 网络 | GatewayServer | 绑定 TCP 端口 | server.addr | TcpListener | - | 默认 0.0.0.0:8080 |
| 12 | 网络 | GatewayServer | 进入主循环 | - | - | - | 无限循环 |
| 13 | 网络 | GatewayServer | 接受 TCP 连接 | TcpListener | TcpStream | - | 异步 accept |
| 14 | 网络 | GatewayServer | 更新连接计数 | +1 | active_connections | Prometheus | 指标: airlock_active_connections |
| 15 | 网络 | GatewayServer | 启动异步任务 | TcpStream | tokio::spawn | - | 每连接一个 task |
| 16 | HTTP | Hyper | HTTP/1.1 解析 | TcpStream | Request<Incoming> | - | 支持 keep-alive |
| 17 | HTTP | GatewayService | 生成 LogId | - | LogId (UUID) | - | 请求追踪标识 |
| 18 | HTTP | GatewayService | 创建追踪 Span | LogId | tracing::Span | - | OpenTelemetry 集成 |
| 19 | HTTP | GatewayService | 提取请求元数据 | Request | path, method, ip | - | 用于日志和路由 |
| 20 | HTTP | GatewayService | 记录请求开始 | 元数据 | 日志 | - | INFO/DEBUG 级别 |

### 3.3 路由分发阶段 (步骤 21-25)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 21 | 路由 | GatewayService | 判断请求路径 | path | 路由分支 | - | 多路由支持 |
| 22 | 路由 | GatewayService | /health → 健康检查 | - | 200 OK | - | DEBUG 级别日志 |
| 23 | 路由 | GatewayService | /v1/models → 模型列表 | Authorization | ModelList | PostgreSQL | 需要认证 |
| 24 | 路由 | GatewayService | /v1/feedback → 反馈 | body | 201 Created | PostgreSQL | B2B2C 场景 |
| 25 | 路由 | GatewayService | /v1/chat/completions → 代理 | Request | 转发处理 | - | ⭐ 主要路径 |

### 3.4 API Key 认证阶段 (步骤 26-35)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 26 | 认证 | GatewayService | 提取 Authorization 头 | Request.headers | "Bearer ak_xxx" | - | 标准 Bearer Token |
| 27 | 认证 | GatewayService | 去除 "Bearer " 前缀 | "Bearer ak_xxx" | "ak_xxx" | - | 提取纯 Key |
| 28 | 认证 | GatewayService | 注入 ApiKeyExtension | api_key | Request.extensions | - | 供后续使用 |
| 29 | 认证 | ProxyService | 调用 pre_request 钩子 | Request | Result<Context> | - | 进入认证流程 |
| 30 | 认证 | EnterpriseHooks | 获取 ApiKeyExtension | Request.extensions | api_key string | - | 从扩展提取 |
| 31 | 认证 | EnterpriseHooks | 计算 SHA-256 哈希 | "ak_xxx" | "a1b2c3d4..." (64字符) | - | 安全存储 |
| 32 | 认证 | GatewayCache | 查询 Redis 缓存 | key_hash | ApiKeyRecord? | Redis | TTL 5分钟 |
| 33 | 认证 | GatewayCache | 缓存未命中→查DB | key_hash | ApiKeyRecord | PostgreSQL | api_keys 表 |
| 34 | 认证 | GatewayCache | 写入 Redis 缓存 | ApiKeyRecord | - | Redis | 下次命中 |
| 35 | 认证 | EnterpriseHooks | 验证 Key 状态 | ApiKeyRecord | Pass/Reject | - | enabled + expires_at |

### 3.5 Route 解析阶段 (步骤 36-42)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 36 | Route | EnterpriseHooks | 读取请求体 | Request.body | bytes | - | 异步读取 |
| 37 | Route | EnterpriseHooks | 解析 JSON | bytes | ChatRequest | - | serde_json |
| 38 | Route | EnterpriseHooks | 提取 model 字段 | ChatRequest | "gpt-4o" | - | 用于路由查找 |
| 39 | Route | GatewayCache | 查询 Route 缓存 | workspace_id + name | RouteRecord? | Redis | TTL 5分钟 |
| 40 | Route | GatewayCache | 缓存未命中→查DB | workspace_id + name | RouteRecord | PostgreSQL | routes 表 |
| 41 | Route | EnterpriseHooks | 验证 Route 权限 | allowed_route_ids | Pass/Reject | - | API Key 权限列表 |
| 42 | Route | EnterpriseHooks | 解析 Route 配置 | route.config (JSON) | RouteConfig | - | YAML→JSON→Struct |

### 3.6 Provider 查询阶段 (步骤 43-47)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 43 | Provider | EnterpriseHooks | 进入 pre_forward | RouteAuthContext | - | - | 阶段切换 |
| 44 | Provider | GatewayCache | 查询 Provider 缓存 | route.provider_id | ProviderRecord? | Redis | TTL 5分钟 |
| 45 | Provider | GatewayCache | 缓存未命中→查DB | provider_id | ProviderRecord | PostgreSQL | providers 表 |
| 46 | Provider | EnterpriseHooks | 验证 Provider 状态 | ProviderRecord | Pass/Reject | - | enabled 检查 |
| 47 | Provider | EnterpriseHooks | 存储到上下文 | ProviderRecord | RouteAuthContext | - | 供后续使用 |

### 3.7 ProviderKey 选择阶段 (步骤 48-55)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 48 | Key选择 | ProviderKeyHandler | 查询所有 Key | provider_id | Vec<ProviderKey> | PostgreSQL | provider_keys 表 |
| 49 | Key选择 | ProviderKeyHandler | 过滤 enabled | Vec<ProviderKey> | Vec<ProviderKey> | - | 移除禁用的 |
| 50 | Key选择 | ProviderKeyHandler | 过滤 Healthy | Vec<ProviderKey> | Vec<ProviderKey> | - | 仅保留健康的 |
| 51 | Key选择 | ProviderKeyHandler | 降级到 Degraded | 如果 Healthy 为空 | Vec<ProviderKey> | - | 优雅降级 |
| 52 | Key选择 | ProviderKeySelector | 获取选择策略 | RouteConfig | KeySelectionMode | - | 从配置读取 |
| 53 | Key选择 | ProviderKeySelector | 执行策略选择 | Vec<ProviderKey> + Mode | ProviderKey | - | 见策略详情 |
| 54 | Key选择 | EnterpriseHooks | 存储选中的 Key | ProviderKey | RouteAuthContext | - | 供后续使用 |
| 55 | Key选择 | EnterpriseHooks | 构建 ResolvedTarget | provider + model + url | ResolvedTarget | - | 最终目标 |

### 3.8 Quota 检查阶段 (步骤 56-62)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 56 | 配额 | QuotaChecker | 计算时间窗口 | 当前时间 | 分钟级窗口 | - | timestamp / 60 |
| 57 | 配额 | QuotaChecker | 构建 RPM Key | entity_type + id + window | "quota:api_key:ak_xxx:rpm:123456" | - | Redis Key 格式 |
| 58 | 配额 | QuotaChecker | 查询当前 RPM | rpm_key | 当前计数 | Redis | GET 操作 |
| 59 | 配额 | QuotaChecker | 比较 RPM 限制 | 当前计数 vs 限制 | Pass/Reject | - | 超限返回 429 |
| 60 | 配额 | QuotaChecker | 构建 TPM Key | entity_type + id + window | "quota:api_key:ak_xxx:tpm:123456" | - | Redis Key 格式 |
| 61 | 配额 | QuotaChecker | 查询当前 TPM | tpm_key | 当前计数 | Redis | GET 操作 |
| 62 | 配额 | QuotaChecker | 预增 RPM 计数 | rpm_key | 新计数 | Redis | INCR + EXPIRE 60s |

### 3.9 缓存查找阶段 (步骤 63-66)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 63 | 缓存 | CacheHandler | 检查缓存配置 | RouteConfig.cache | enabled? | - | 是否启用缓存 |
| 64 | 缓存 | CacheHandler | 生成缓存 Key | 请求体 + ignore_keys | cache_key (SHA-256) | - | 去除忽略字段后哈希 |
| 65 | 缓存 | CacheHandler | 查询缓存 | cache_key | CachedResponse? | Redis | TTL 由配置决定 |
| 66 | 缓存 | CacheHandler | 缓存命中→直接返回 | CachedResponse | HTTP Response | - | 跳过转发阶段 |

### 3.10 请求转发阶段 (步骤 67-75)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 67 | 转发 | ForwardService | 检查 stream 参数 | ChatRequest.stream | 流式/非流式 | - | 决定转发方式 |
| 68 | 转发 | ForwardService | 检查 Sidecar 状态 | OptionalSidecar | available? | - | 健康检查 |
| 69 | 转发 | ForwardService | 构建目标 URL | provider.base_url + path | 完整 URL | - | 拼接路径 |
| 70 | 转发 | ForwardService | 序列化请求体 | ChatRequest | JSON bytes | - | serde_json |
| 71 | 转发 | ForwardService | 构建请求头 | - | Content-Type, Accept | - | 标准头 |
| 72 | 转发 | ForwardService | 添加 Provider 特定头 | provider_type | anthropic-version 等 | - | Anthropic 需要 |
| 73 | 转发 | SidecarClient | 构建 gRPC 请求 | encrypted_key + url + body | ForwardRequestInput | - | Protobuf 消息 |
| 74 | 转发 | SidecarClient | 发送 gRPC 调用 | ForwardRequestInput | gRPC Response | Unix Socket | /var/run/sidecar.sock |
| 75 | 转发 | ForwardService | 等待响应 | - | ForwardResponse | - | 超时可配置 |

### 3.11 Sidecar 处理阶段 (步骤 76-85)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 76 | Sidecar | SidecarService | 接收 gRPC 请求 | ForwardRequestInput | - | - | Tonic 服务器 |
| 77 | Sidecar | SidecarService | 提取加密 Key | encrypted_api_key | bytes | - | 从请求中 |
| 78 | Sidecar | SidecarService | 分离 nonce | encrypted[0..12] | nonce (12 bytes) | - | AES-GCM 格式 |
| 79 | Sidecar | SidecarService | 分离密文 | encrypted[12..] | ciphertext + tag | - | 包含认证标签 |
| 80 | Sidecar | SidecarService | AES-256-GCM 解密 | master_key + nonce + ciphertext | plaintext | - | 🔒 明文 Key 产生 |
| 81 | Sidecar | SidecarService | 构建 HTTP 请求 | url + method | reqwest::RequestBuilder | - | reqwest 客户端 |
| 82 | Sidecar | SidecarService | 添加原始请求头 | input.headers | RequestBuilder | - | Content-Type 等 |
| 83 | Sidecar | SidecarService | 添加 Authorization | "Bearer " + plaintext_key | RequestBuilder | - | ⚠️ 关键: 明文 Key |
| 84 | Sidecar | SidecarService | 发送 HTTP 请求 | RequestBuilder + body | Response | - | HTTPS 到 Provider |
| 85 | Sidecar | SidecarService | 等待 Provider 响应 | - | HTTP Response | - | 可能超时 |

### 3.12 响应处理阶段 (步骤 86-95)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 86 | 响应 | SidecarService | 读取响应状态 | HTTP Response | status_code | - | 200/400/500 等 |
| 87 | 响应 | SidecarService | 读取响应头 | HTTP Response | headers map | - | 用于透传 |
| 88 | 响应 | SidecarService | 读取响应体 | HTTP Response | body bytes | - | 完整读取 |
| 89 | 响应 | SidecarService | 构建 gRPC 响应 | status + headers + body | ForwardRequestOutput | - | Protobuf 消息 |
| 90 | 响应 | SidecarService | 返回 gRPC 响应 | ForwardRequestOutput | - | - | 🔒 明文 Key 销毁 |
| 91 | 响应 | ForwardService | 接收 gRPC 响应 | ForwardResponse | - | - | 回到 Gateway |
| 92 | 响应 | ForwardService | 检查状态码 | status_code | Pass/Error | - | 非 2xx 为错误 |
| 93 | 响应 | ForwardService | 解析错误响应 | body | OrthicError | - | Provider 错误格式 |
| 94 | 响应 | ForwardService | 解析成功响应 | body | ChatResponse | - | serde_json |
| 95 | 响应 | ForwardService | 返回结果 | ChatResponse | - | - | 进入 post_response |

### 3.13 后处理阶段 (步骤 96-109)

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 存储 | 说明 |
|:----:|:----:|:----:|------|------|------|:----:|------|
| 96 | 后处理 | EnterpriseHooks | 提取 Usage | ChatResponse.usage | prompt_tokens, completion_tokens | - | Token 使用量 |
| 97 | 后处理 | EnterpriseHooks | 计算 total_tokens | prompt + completion | total_tokens | - | 求和 |
| 98 | 后处理 | QuotaChecker | 更新 TPM 计数 | total_tokens | 新计数 | Redis | INCRBY + EXPIRE |
| 99 | 后处理 | EnterpriseHooks | 获取定价信息 | provider_type + model | price_per_1k | - | 内置定价表 |
| 100 | 后处理 | EnterpriseHooks | 计算费用 | tokens * price | cost (USD) | - | 精确计算 |
| 101 | 后处理 | BillingStore | 记录计费 | BillingRecord | - | PostgreSQL | billing_records 表 |
| 102 | 后处理 | Metrics | 更新请求指标 | workspace, route, model | - | Prometheus | airlock_requests_total |
| 103 | 后处理 | Metrics | 更新 Token 指标 | total_tokens | - | Prometheus | airlock_tokens_total |
| 104 | 后处理 | Metrics | 更新延迟指标 | duration_ms | - | Prometheus | airlock_latency_histogram |
| 105 | 后处理 | ChatLogStore | 存储 Chat Log | 请求+响应 | - | PostgreSQL | chat_logs 表 (可选) |
| 106 | 后处理 | CacheHandler | 存储响应缓存 | cache_key + response | - | Redis | TTL 由配置决定 |
| 107 | 后处理 | GatewayService | 添加 X-Log-Id 头 | logid | Response.headers | - | 请求追踪 |
| 108 | 后处理 | GatewayService | 添加 CORS 头 | - | Response.headers | - | Access-Control-* |
| 109 | 后处理 | GatewayService | 返回 HTTP 响应 | Response | - | - | ✅ 完成 |

---

## 四、流式处理流程

### 4.1 流式请求特殊步骤

| 步骤 | 阶段 | 模块 | 操作 | 输入 | 输出 | 说明 |
|:----:|:----:|:----:|------|------|------|------|
| S1 | 转发 | ForwardService | 检测 stream=true | ChatRequest | - | 切换流式模式 |
| S2 | 转发 | SidecarClient | 调用 ForwardStreamRequest | gRPC 请求 | stream StreamChunk | 流式 RPC |
| S3 | Sidecar | SidecarService | 发送流式 HTTP | reqwest | Response stream | SSE 格式 |
| S4 | Sidecar | SidecarService | 创建 Channel | - | (tx, rx) | mpsc channel |
| S5 | Sidecar | SidecarService | 启动后台任务 | - | tokio::spawn | 处理流 |
| S6 | Sidecar | SidecarService | 读取 SSE 块 | bytes_stream | chunk | 逐块读取 |
| S7 | Sidecar | SidecarService | 解析 "data: " | chunk | event data | SSE 格式 |
| S8 | Sidecar | SidecarService | 发送到 Channel | event | tx.send() | 异步发送 |
| S9 | Sidecar | SidecarService | 检测 "[DONE]" | event | is_done=true | 结束标记 |
| S10 | 响应 | ForwardService | 转换为 ChatStream | ReceiverStream | ChatStream | 返回流 |

### 4.2 SSE 数据格式

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              SSE 数据流格式                                  │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Provider 返回:                                                             │
│  ┌─────────────────────────────────────────────────────────────────────┐   │
│  │ data: {"id":"chatcmpl-xxx","object":"chat.completion.chunk",...}    │   │
│  │                                                                      │   │
│  │ data: {"id":"chatcmpl-xxx","object":"chat.completion.chunk",...}    │   │
│  │                                                                      │   │
│  │ data: {"id":"chatcmpl-xxx","object":"chat.completion.chunk",...}    │   │
│  │                                                                      │   │
│  │ data: [DONE]                                                         │   │
│  └─────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│  每行以 "data: " 开头                                                       │
│  事件之间用空行 (\n\n) 分隔                                                 │
│  "[DONE]" 标记流结束                                                        │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## 五、ProviderKey 选择策略详情

### 5.1 策略对比表

| 策略 | 算法 | 适用场景 | 配置参数 | 状态维护 |
|------|------|----------|----------|----------|
| **Weighted** | 加权随机 | 多 Key 负载均衡 | weight (int) | 无 |
| **RoundRobin** | 轮询 | 均匀分布请求 | 无 | AtomicUsize 计数器 |
| **Fallback** | 优先级 | 主备切换 | priority (int) | 无 |
| **LeastCost** | 最低成本 | 成本优化 | cost_per_1k_tokens (f64) | 无 |
| **Random** | 随机 | 简单场景 | 无 | 无 |

### 5.2 选择流程图

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                         ProviderKey 选择流程                                                     │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│  输入: provider_id                                                                                              │
│       │                                                                                                         │
│       ▼                                                                                                         │
│  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐                   │
│  │  查询所有 Key   │────▶│ 过滤 enabled    │────▶│ 过滤 Healthy    │────▶│  是否有 Key?   │                   │
│  │  (PostgreSQL)  │     │  = true         │     │  status         │     │                 │                   │
│  └─────────────────┘     └─────────────────┘     └─────────────────┘     └────────┬────────┘                   │
│                                                                                   │                             │
│                                                         ┌────────────────────────┴────────────────────────┐    │
│                                                         │                                                  │    │
│                                                         ▼ 是                                               ▼ 否 │
│                                                  ┌─────────────────┐                              ┌─────────────┐
│                                                  │  获取选择策略   │                              │ 尝试 Degraded│
│                                                  │ (RouteConfig)   │                              │    Key      │
│                                                  └────────┬────────┘                              └──────┬──────┘
│                                                           │                                              │      │
│          ┌────────────────┬────────────────┬──────────────┼──────────────┬────────────────┐              │      │
│          │                │                │              │              │                │              │      │
│          ▼                ▼                ▼              ▼              ▼                │              ▼      │
│   ┌────────────┐   ┌────────────┐   ┌────────────┐ ┌────────────┐ ┌────────────┐         │       ┌────────────┐│
│   │  Weighted  │   │ RoundRobin │   │  Fallback  │ │ LeastCost  │ │   Random   │         │       │   Error    ││
│   │            │   │            │   │            │ │            │ │            │         │       │ No Keys    ││
│   │ 计算总权重 │   │ 计数器+1   │   │ 按priority │ │ 按cost排序 │ │ 随机选择   │         │       │ Available  ││
│   │ 随机选择   │   │ 取模选择   │   │ 排序,取首  │ │ 取最小     │ │            │         │       │            ││
│   └─────┬──────┘   └─────┬──────┘   └─────┬──────┘ └─────┬──────┘ └─────┬──────┘         │       └────────────┘│
│         │                │                │              │              │                │                      │
│         └────────────────┴────────────────┴──────────────┴──────────────┘                │                      │
│                                            │                                             │                      │
│                                            ▼                                             │                      │
│                                   ┌─────────────────┐                                    │                      │
│                                   │  返回选中 Key   │◀───────────────────────────────────┘                      │
│                                   │  (ProviderKey)  │                                                           │
│                                   └─────────────────┘                                                           │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 六、Quota 配额检查流程

### 6.1 检查层级

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                           Quota 检查层级                                                         │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│  检查顺序 (全部通过才放行):                                                                                      │
│                                                                                                                 │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Level 1: Workspace                                                                                       │   │
│  │ ┌─────────────┐                                                                                          │   │
│  │ │ workspace_id│ ───▶ quota:workspace:{workspace_id}:rpm:{window}                                        │   │
│  │ │             │ ───▶ quota:workspace:{workspace_id}:tpm:{window}                                        │   │
│  │ └─────────────┘                                                                                          │   │
│  │ 限制: rpm=100000, tpm=500000000                                                                          │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                          │                                                      │
│                                                          ▼ Pass                                                 │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Level 2: Route                                                                                           │   │
│  │ ┌─────────────┐                                                                                          │   │
│  │ │   route_id  │ ───▶ quota:route:{route_id}:rpm:{window}                                                │   │
│  │ │             │ ───▶ quota:route:{route_id}:tpm:{window}                                                │   │
│  │ └─────────────┘                                                                                          │   │
│  │ 限制: rpm=10000, tpm=50000000                                                                            │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                          │                                                      │
│                                                          ▼ Pass                                                 │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Level 3: API Key                                                                                         │   │
│  │ ┌─────────────┐                                                                                          │   │
│  │ │  api_key_id │ ───▶ quota:api_key:{api_key_id}:rpm:{window}                                            │   │
│  │ │             │ ───▶ quota:api_key:{api_key_id}:tpm:{window}                                            │   │
│  │ └─────────────┘                                                                                          │   │
│  │ 限制: rpm=1000, tpm=5000000                                                                              │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                          │                                                      │
│                                                          ▼ Pass                                                 │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Level 4: IP Address (可选)                                                                               │   │
│  │ ┌─────────────┐                                                                                          │   │
│  │ │  client_ip  │ ───▶ quota:ip:{client_ip}:rpm:{window}                                                  │   │
│  │ │             │ ───▶ quota:ip:{client_ip}:tpm:{window}                                                  │   │
│  │ └─────────────┘                                                                                          │   │
│  │ 限制: rpm=100, tpm=500000                                                                                │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                          │                                                      │
│                                                          ▼ Pass                                                 │
│                                                 ┌─────────────────┐                                             │
│                                                 │    继续转发      │                                             │
│                                                 └─────────────────┘                                             │
│                                                                                                                 │
│  任一层级失败 ───▶ 返回 429 Too Many Requests + Retry-After 头                                                  │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 6.2 Redis Key 格式

| 层级 | Key 格式 | 示例 | TTL |
|------|----------|------|-----|
| Workspace RPM | `quota:workspace:{id}:rpm:{window}` | `quota:workspace:ws_abc:rpm:28534567` | 60s |
| Workspace TPM | `quota:workspace:{id}:tpm:{window}` | `quota:workspace:ws_abc:tpm:28534567` | 60s |
| Route RPM | `quota:route:{id}:rpm:{window}` | `quota:route:route_xyz:rpm:28534567` | 60s |
| Route TPM | `quota:route:{id}:tpm:{window}` | `quota:route:route_xyz:tpm:28534567` | 60s |
| API Key RPM | `quota:api_key:{id}:rpm:{window}` | `quota:api_key:ak_123:rpm:28534567` | 60s |
| API Key TPM | `quota:api_key:{id}:tpm:{window}` | `quota:api_key:ak_123:tpm:28534567` | 60s |
| IP RPM | `quota:ip:{ip}:rpm:{window}` | `quota:ip:1.2.3.4:rpm:28534567` | 60s |
| IP TPM | `quota:ip:{ip}:tpm:{window}` | `quota:ip:1.2.3.4:tpm:28534567` | 60s |

---

## 七、数据实体关系图

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                              实体关系图 (ERD)                                                     │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│                                                                                                                 │
│    ┌──────────────────┐                                                                                         │
│    │    Workspace     │                                                                                         │
│    ├──────────────────┤                                                                                         │
│    │ id (PK)          │                                                                                         │
│    │ name             │                                                                                         │
│    │ created_at       │                                                                                         │
│    └────────┬─────────┘                                                                                         │
│             │                                                                                                   │
│             │ 1:N                                                                                               │
│             │                                                                                                   │
│    ┌────────┴─────────────────────────────────────────────────┐                                                 │
│    │                          │                               │                                                 │
│    ▼                          ▼                               ▼                                                 │
│   ┌──────────────────┐    ┌──────────────────┐    ┌──────────────────┐                                          │
│   │     ApiKey       │    │      Route       │    │    Provider      │                                          │
│   ├──────────────────┤    ├──────────────────┤    ├──────────────────┤                                          │
│   │ id (PK)          │    │ id (PK)          │    │ id (PK)          │                                          │
│   │ workspace_id (FK)│    │ workspace_id (FK)│    │ workspace_id (FK)│                                          │
│   │ key_hash         │    │ name             │    │ name             │                                          │
│   │ name             │    │ provider_id (FK) │───▶│ provider_type    │                                          │
│   │ enabled          │    │ config (JSONB)   │    │ base_url         │                                          │
│   │ expires_at       │    │ enabled          │    │ enabled          │                                          │
│   │ allowed_route_ids│───▶│ created_at       │    │ config (JSONB)   │                                          │
│   │ created_at       │    │ updated_at       │    │ created_at       │                                          │
│   └──────────────────┘    └──────────────────┘    └────────┬─────────┘                                          │
│                                                            │                                                    │
│                                                            │ 1:N                                                │
│                                                            │                                                    │
│                                                            ▼                                                    │
│                                                   ┌──────────────────┐                                          │
│                                                   │   ProviderKey    │                                          │
│                                                   ├──────────────────┤                                          │
│                                                   │ id (PK)          │                                          │
│                                                   │ provider_id (FK) │                                          │
│                                                   │ name             │                                          │
│                                                   │ encrypted_key    │◀──── AES-256-GCM 加密                    │
│                                                   │ key_hash         │                                          │
│                                                   │ weight           │◀──── Weighted 策略                       │
│                                                   │ priority         │◀──── Fallback 策略                       │
│                                                   │ cost_per_1k      │◀──── LeastCost 策略                      │
│                                                   │ health_status    │◀──── Healthy/Degraded/Unhealthy          │
│                                                   │ enabled          │                                          │
│                                                   │ quota_limits     │◀──── 单 Key 配额限制                     │
│                                                   │ last_used_at     │                                          │
│                                                   │ last_error       │                                          │
│                                                   │ created_at       │                                          │
│                                                   └──────────────────┘                                          │
│                                                                                                                 │
│                                                                                                                 │
│   关联表:                                                                                                        │
│                                                                                                                 │
│   ┌──────────────────┐    ┌──────────────────┐    ┌──────────────────┐                                          │
│   │  BillingRecord   │    │     ChatLog      │    │   CacheEntry     │                                          │
│   ├──────────────────┤    ├──────────────────┤    ├──────────────────┤                                          │
│   │ id (PK)          │    │ id (PK)          │    │ key (PK)         │                                          │
│   │ workspace_id (FK)│    │ workspace_id (FK)│    │ value            │                                          │
│   │ api_key_id (FK)  │    │ api_key_id (FK)  │    │ ttl              │                                          │
│   │ route_id (FK)    │    │ route_id (FK)    │    │ created_at       │                                          │
│   │ provider_id (FK) │    │ request (JSONB)  │    └──────────────────┘                                          │
│   │ provider_key_id  │    │ response (JSONB) │           Redis                                                  │
│   │ model            │    │ created_at       │                                                                  │
│   │ prompt_tokens    │    └──────────────────┘                                                                  │
│   │ completion_tokens│           PostgreSQL                                                                     │
│   │ total_tokens     │                                                                                          │
│   │ cost             │                                                                                          │
│   │ created_at       │                                                                                          │
│   └──────────────────┘                                                                                          │
│          PostgreSQL                                                                                             │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 八、Sidecar 安全边界

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                           Sidecar 安全模式对比                                                   │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Legacy 模式 (Sidecar 禁用)                                                                               │   │
│  │                                                                                                          │   │
│  │   Gateway Process                                                                                        │   │
│  │   ┌────────────────────────────────────────────────────────────────────────────────┐                     │   │
│  │   │                                                                                │                     │   │
│  │   │  1. 从 DB 获取 encrypted_key                                                   │                     │   │
│  │   │  2. 使用 master_key 解密 ──▶ plaintext_key ⚠️ 明文在 Gateway 内存              │                     │   │
│  │   │  3. 构建 HTTP 请求, 添加 Authorization: Bearer {plaintext_key}                 │                     │   │
│  │   │  4. 发送请求到 Provider                                                        │                     │   │
│  │   │                                                                                │                     │   │
│  │   └────────────────────────────────────────────────────────────────────────────────┘                     │   │
│  │                                                                                                          │   │
│  │   风险: 明文 Key 在 Gateway 进程中, 如果 Gateway 被攻破, Key 可能泄露                                     │   │
│  │                                                                                                          │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                                                                                 │
│                                                                                                                 │
│  ┌─────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Sidecar 模式 (推荐)                                                                                      │   │
│  │                                                                                                          │   │
│  │   Gateway Process                           Sidecar Process                                              │   │
│  │   ┌──────────────────────────┐              ┌──────────────────────────────────────────┐                 │   │
│  │   │                          │   gRPC       │                                          │                 │   │
│  │   │  1. 获取 encrypted_key   │──────────────▶  2. 解密 ──▶ plaintext_key              │                 │   │
│  │   │  2. 构建请求 (无明文Key) │              │  3. 添加 Authorization 头               │                 │   │
│  │   │  3. 发送到 Sidecar       │◀─────────────│  4. 转发到 Provider                     │                 │   │
│  │   │  4. 接收响应             │   响应       │  5. 返回响应                            │                 │   │
│  │   │                          │              │                                          │                 │   │
│  │   │  ❌ 无明文 Key           │              │  ✅ 明文 Key 仅在此                      │                 │   │
│  │   │                          │              │                                          │                 │   │
│  │   └──────────────────────────┘              └──────────────────────────────────────────┘                 │   │
│  │                                                        │                                                 │   │
│  │                                                        │ HTTPS                                           │   │
│  │                                                        ▼                                                 │   │
│  │                                             ┌──────────────────────────────────────────┐                 │   │
│  │                                             │         Provider API                      │                 │   │
│  │                                             │   Authorization: Bearer sk-xxx (明文)    │                 │   │
│  │                                             └──────────────────────────────────────────┘                 │   │
│  │                                                                                                          │   │
│  │   优势:                                                                                                  │   │
│  │   • 明文 Key 隔离在独立进程                                                                              │   │
│  │   • Sidecar 可以单独加固 (更小的攻击面)                                                                  │   │
│  │   • Gateway 被攻破不会泄露明文 Key                                                                       │   │
│  │   • Sidecar 可以运行在 TEE (可信执行环境) 中                                                             │   │
│  │                                                                                                          │   │
│  └─────────────────────────────────────────────────────────────────────────────────────────────────────────┘   │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 九、加密格式详解

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                          AES-256-GCM 加密格式                                                    │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│  加密输入:                                                                                                       │
│  ┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐    │
│  │  plaintext_key = "sk-proj-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"                                    │    │
│  │  master_key    = [32 bytes from env/KMS]                                                               │    │
│  │  nonce         = [12 bytes random]                                                                     │    │
│  └────────────────────────────────────────────────────────────────────────────────────────────────────────┘    │
│                                                                                                                 │
│  加密输出 (encrypted_key):                                                                                       │
│  ┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐    │
│  │                                                                                                        │    │
│  │  ┌─────────────┬────────────────────────────────────────────────────────────────┬─────────────────┐   │    │
│  │  │   Nonce     │                        Ciphertext                              │       Tag       │   │    │
│  │  │  12 bytes   │                     variable length                            │    16 bytes     │   │    │
│  │  │             │                                                                │                 │   │    │
│  │  │  随机生成    │                  加密后的 plaintext_key                         │   认证标签      │   │    │
│  │  │             │                                                                │   防止篡改      │   │    │
│  │  └─────────────┴────────────────────────────────────────────────────────────────┴─────────────────┘   │    │
│  │                                                                                                        │    │
│  │  总长度 = 12 + len(plaintext_key) + 16 bytes                                                          │    │
│  │  示例: "sk-proj-xxx" (51字符) ──▶ 12 + 51 + 16 = 79 bytes                                             │    │
│  │                                                                                                        │    │
│  └────────────────────────────────────────────────────────────────────────────────────────────────────────┘    │
│                                                                                                                 │
│  解密流程:                                                                                                       │
│  ┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐    │
│  │                                                                                                        │    │
│  │  1. 分离 nonce:      encrypted_key[0..12]                                                             │    │
│  │  2. 分离密文+tag:    encrypted_key[12..]                                                              │    │
│  │  3. 验证 tag:        使用 master_key 计算, 与 tag 比较                                                │    │
│  │  4. 解密:            使用 master_key + nonce 解密 ciphertext                                          │    │
│  │  5. 输出:            plaintext_key                                                                    │    │
│  │                                                                                                        │    │
│  └────────────────────────────────────────────────────────────────────────────────────────────────────────┘    │
│                                                                                                                 │
│  Master Key 来源:                                                                                                │
│  ┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐    │
│  │                                                                                                        │    │
│  │  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐                                  │    │
│  │  │   环境变量       │  或 │   配置文件       │  或 │   KMS 服务       │                                  │    │
│  │  │  MASTER_KEY     │     │  master_key.pem │     │  AWS KMS / GCP  │                                  │    │
│  │  └─────────────────┘     └─────────────────┘     └─────────────────┘                                  │    │
│  │                                                                                                        │    │
│  │  优先级: KMS > 环境变量 > 配置文件                                                                      │    │
│  │                                                                                                        │    │
│  └────────────────────────────────────────────────────────────────────────────────────────────────────────┘    │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 十、错误处理流程

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                             错误处理链路                                                         │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│  错误类型:                                                                                                       │
│                                                                                                                 │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 认证错误 (4xx)                                                                                            │  │
│  │                                                                                                           │  │
│  │  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐            │  │
│  │  │ 401 Unauthorized│     │ 401 Unauthorized│     │ 403 Forbidden   │     │ 404 Not Found   │            │  │
│  │  │                 │     │                 │     │                 │     │                 │            │  │
│  │  │ Missing API Key │     │ Invalid API Key │     │ No Permission   │     │ Model Not Found │            │  │
│  │  │                 │     │ Key Disabled    │     │ to Route        │     │ Route Disabled  │            │  │
│  │  │                 │     │ Key Expired     │     │                 │     │                 │            │  │
│  │  └─────────────────┘     └─────────────────┘     └─────────────────┘     └─────────────────┘            │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 限流错误 (429)                                                                                            │  │
│  │                                                                                                           │  │
│  │  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐            │  │
│  │  │ 429 Rate Limited│     │ 429 Rate Limited│     │ 429 Rate Limited│     │ 429 Rate Limited│            │  │
│  │  │                 │     │                 │     │                 │     │                 │            │  │
│  │  │ Workspace RPM   │     │ Route RPM/TPM   │     │ API Key RPM/TPM │     │ IP RPM/TPM      │            │  │
│  │  │ Exceeded        │     │ Exceeded        │     │ Exceeded        │     │ Exceeded        │            │  │
│  │  │                 │     │                 │     │                 │     │                 │            │  │
│  │  │ Retry-After: 60 │     │ Retry-After: 60 │     │ Retry-After: 60 │     │ Retry-After: 60 │            │  │
│  │  └─────────────────┘     └─────────────────┘     └─────────────────┘     └─────────────────┘            │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ Provider 错误 (透传)                                                                                      │  │
│  │                                                                                                           │  │
│  │  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐            │  │
│  │  │ 400 Bad Request │     │ 401 Auth Error  │     │ 429 Rate Limited│     │ 500/502/503     │            │  │
│  │  │                 │     │                 │     │                 │     │                 │            │  │
│  │  │ Invalid Request │     │ Provider Key    │     │ Provider Quota  │     │ Provider Down   │            │  │
│  │  │ Format          │     │ Invalid/Expired │     │ Exceeded        │     │ Temporarily     │            │  │
│  │  │                 │     │                 │     │                 │     │                 │            │  │
│  │  │ 透传原始错误     │     │ 更新 Key 健康状态│     │ 触发重试逻辑    │     │ 触发 Fallback   │            │  │
│  │  └─────────────────┘     └─────────────────┘     └─────────────────┘     └─────────────────┘            │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 内部错误 (5xx)                                                                                            │  │
│  │                                                                                                           │  │
│  │  ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐            │  │
│  │  │ 500 Internal    │     │ 502 Bad Gateway │     │ 503 Unavailable │     │ 504 Timeout     │            │  │
│  │  │                 │     │                 │     │                 │     │                 │            │  │
│  │  │ DB Connection   │     │ Sidecar Error   │     │ No Healthy Keys │     │ Provider Timeout│            │  │
│  │  │ Redis Error     │     │ gRPC Error      │     │ Service Down    │     │ Sidecar Timeout │            │  │
│  │  │ Encryption Fail │     │ Decryption Fail │     │                 │     │                 │            │  │
│  │  └─────────────────┘     └─────────────────┘     └─────────────────┘     └─────────────────┘            │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  错误响应格式 (OpenAI 兼容):                                                                                     │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │                                                                                                           │  │
│  │  {                                                                                                        │  │
│  │    "error": {                                                                                             │  │
│  │      "message": "Rate limit exceeded for API key",                                                        │  │
│  │      "type": "rate_limit_error",                                                                          │  │
│  │      "code": "rate_limit_exceeded",                                                                       │  │
│  │      "param": null                                                                                        │  │
│  │    }                                                                                                      │  │
│  │  }                                                                                                        │  │
│  │                                                                                                           │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 十一、指标与监控

```
┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                          Prometheus 指标列表                                                     │
├─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                                 │
│  请求指标:                                                                                                       │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 指标名                              类型        标签                           说明                       │  │
│  │────────────────────────────────────────────────────────────────────────────────────────────────────────  │  │
│  │ airlock_requests_total             Counter    workspace, route, provider,     总请求数                   │  │
│  │                                               model, status                                              │  │
│  │ airlock_request_duration_seconds   Histogram  workspace, route, provider      请求延迟分布               │  │
│  │ airlock_active_connections         Gauge      service                         当前活跃连接数              │  │
│  │ airlock_cache_hits_total           Counter    workspace, route                缓存命中次数                │  │
│  │ airlock_cache_misses_total         Counter    workspace, route                缓存未命中次数              │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  Token 指标:                                                                                                     │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 指标名                              类型        标签                           说明                       │  │
│  │────────────────────────────────────────────────────────────────────────────────────────────────────────  │  │
│  │ airlock_tokens_total               Counter    workspace, route, provider,     总 Token 数                │  │
│  │                                               model, type (prompt/completion)                            │  │
│  │ airlock_cost_usd_total             Counter    workspace, route, provider,     总费用 (USD)               │  │
│  │                                               model                                                      │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  配额指标:                                                                                                       │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 指标名                              类型        标签                           说明                       │  │
│  │────────────────────────────────────────────────────────────────────────────────────────────────────────  │  │
│  │ airlock_quota_exceeded_total       Counter    entity_type, entity_id,         配额超限次数               │  │
│  │                                               limit_type (rpm/tpm)                                       │  │
│  │ airlock_quota_usage_ratio          Gauge      entity_type, entity_id,         当前配额使用率              │  │
│  │                                               limit_type                                                 │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  Provider Key 指标:                                                                                              │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 指标名                              类型        标签                           说明                       │  │
│  │────────────────────────────────────────────────────────────────────────────────────────────────────────  │  │
│  │ airlock_provider_key_health        Gauge      provider_id, key_id, status     Key 健康状态 (0/1)          │  │
│  │ airlock_provider_key_errors_total  Counter    provider_id, key_id, error_type Key 错误次数               │  │
│  │ airlock_provider_key_usage_total   Counter    provider_id, key_id             Key 使用次数               │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
│  Sidecar 指标:                                                                                                   │
│  ┌──────────────────────────────────────────────────────────────────────────────────────────────────────────┐  │
│  │ 指标名                              类型        标签                           说明                       │  │
│  │────────────────────────────────────────────────────────────────────────────────────────────────────────  │  │
│  │ airlock_sidecar_requests_total     Counter    status                          Sidecar 请求数             │  │
│  │ airlock_sidecar_latency_seconds    Histogram  -                               Sidecar 延迟               │  │
│  │ airlock_sidecar_health             Gauge      -                               Sidecar 健康状态           │  │
│  │ airlock_decryption_total           Counter    status                          解密操作次数               │  │
│  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘  │
│                                                                                                                 │
└─────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 十二、文件索引

| 分类 | 文件路径 | 核心职责 |
|------|----------|----------|
| **入口** | `crates/airlock-gateway/src/main.rs` | 服务启动、依赖初始化 |
| **HTTP层** | `crates/airlock-gateway/src/gateway.rs` | HTTP 处理、路由分发 |
| **代理核心** | `crates/airlock-core/src/proxy.rs` | ProxyService 框架 |
| **企业钩子** | `crates/airlock-gateway/src/hooks.rs` | 认证、配额、计费 |
| **转发逻辑** | `crates/airlock-gateway/src/hooks/forward.rs` | Provider 请求转发 |
| **配额检查** | `crates/airlock-gateway/src/quota/checker.rs` | 限流逻辑 |
| **Key选择** | `crates/airlock-gateway/src/provider_key/selector.rs` | 多 Key 选择策略 |
| **Sidecar客户端** | `crates/airlock-gateway/src/sidecar/client.rs` | gRPC 客户端 |
| **Sidecar服务** | `crates/decryption-sidecar/src/service.rs` | 解密 + 代理转发 |
| **缓存层** | `crates/orthic-storage/src/gateway_cache.rs` | Redis 缓存 |
| **计费存储** | `crates/orthic-storage/src/billing.rs` | 计费记录 |
| **路由配置** | `crates/orthic-route-protocol/src/config.rs` | Route 配置解析 |

---

> **文档版本**: v3.0 | **总步骤数**: 109 | **更新时间**: 2026-01-17
