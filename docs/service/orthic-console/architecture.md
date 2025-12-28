# orthic-console 架构设计

## 概述

orthic-console 是 Orthic 平台的统一管理控制台后端服务，提供 API Key 管理、用量统计、计费账单等功能。作为 Dashboard 的核心后端，与 orthic-user (认证服务) 和 airlock-gateway (LLM 代理) 协同工作。

## 服务职责边界

### orthic-console 负责
- API Key 全生命周期管理
- Provider/Endpoint 配置管理
- 用量统计与分析
- 计费账单与额度管理
- Webhook 事件通知

> **注意**: 上述管理 API 原在 airlock-gateway 中实现，现迁移至 orthic-console。
> gateway 只负责代理，不再包含管理功能。

### orthic-user 负责
- 用户认证 (登录/登出/MFA)
- RBAC 权限管理
- SSO (OIDC/SAML)
- 组织/团队管理
- 用户资料管理

### airlock-gateway 负责 (纯代理)
- LLM 请求代理转发
- API Key 验证 (只读)
- 配额执行 (只读配置，写入计数)
- 用量记录写入
- 实时流式传输

> **设计原则**: gateway 专注于高性能代理，不处理管理逻辑。
> 所有管理操作通过 orthic-console 完成。

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         Dashboard (Web Frontend)                             │
│                                                                              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐ │
│  │    登录页    │  │  API Keys    │  │   用量统计   │  │    计费账单      │ │
│  └──────────────┘  └──────────────┘  └──────────────┘  └──────────────────┘ │
└─────────────────────────────────────────────────────────────────────────────┘
        │                    │                  │                  │
        ▼                    └──────────────────┴──────────────────┘
┌───────────────────┐                           │
│   orthic-user     │                           ▼
│   (HTTP:3001)     │               ┌───────────────────────┐
│   (gRPC:50051)    │               │   orthic-console      │
│                   │◄──────────────│     (HTTP:3002)       │
│  认证/RBAC/SSO    │  验证 Token   │                       │
│  组织/用户管理    │               │  API Key/用量/计费    │
└───────────────────┘               └───────────────────────┘
                                              │
                                              │ 共享数据库
                                              ▼
                                    ┌───────────────────┐
                                    │    PostgreSQL     │
                                    │                   │
                                    │  api_keys         │
                                    │  endpoints        │
                                    │  providers        │
                                    │  usage_records    │
                                    │  credits          │
                                    └───────────────────┘
                                              ▲
                                              │ 读取配置
                                              │ 写入用量
                                    ┌───────────────────────┐
                                    │   airlock-gateway     │
                                    │     (HTTP:8080)       │
                                    │                       │
                                    │  LLM 请求代理         │
                                    │  配额执行             │
                                    └───────────────────────┘
```

## 核心模块

### 1. API Key 管理模块

负责 API Key 的完整生命周期管理。

```
┌─────────────────────────────────────────────────────────────┐
│                    API Key 管理模块                          │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐ │
│  │   创建      │  │   列表      │  │   撤销/轮换         │ │
│  │             │  │             │  │                     │ │
│  │ - 生成密钥  │  │ - 分页查询  │  │ - 立即撤销          │ │
│  │ - 设置权限  │  │ - 筛选过滤  │  │ - 定时过期          │ │
│  │ - 绑定端点  │  │ - 用量预览  │  │ - 密钥轮换          │ │
│  └─────────────┘  └─────────────┘  └─────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

**密钥格式**:
```
sk-air-{random_32_chars}
例如: sk-air-2gW_fg8xloGeQA_DqsGfkBjFXTRk-4Sl
```

**存储策略**:
- 只存储密钥哈希 (Argon2)
- 首次创建时显示完整密钥
- 前缀用于快速查找

### 2. Provider/Endpoint 管理模块

配置 LLM 提供商和模型端点。

```
┌─────────────────────────────────────────────────────────────┐
│                  Provider/Endpoint 管理                      │
│                                                             │
│  Provider (提供商)                                          │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  id: pv_xxx                                          │   │
│  │  name: "OpenAI"                                      │   │
│  │  type: openai | anthropic | deepseek | custom        │   │
│  │  base_url: "https://api.openai.com/v1"              │   │
│  │  source: platform | byok (自带密钥)                   │   │
│  │  api_key: (加密存储, BYOK 模式)                       │   │
│  └─────────────────────────────────────────────────────┘   │
│                           │                                 │
│                           │ 1:N                             │
│                           ▼                                 │
│  Endpoint (端点)                                            │
│  ┌─────────────────────────────────────────────────────┐   │
│  │  id: ep_xxx                                          │   │
│  │  name: "GPT-4o"                                      │   │
│  │  model: "gpt-4o-2024-08-06"                         │   │
│  │  provider_id: pv_xxx                                 │   │
│  │  rpm_limit: 60                                       │   │
│  │  tpm_limit: 100000                                   │   │
│  │  input_price: 2.50  ($/M tokens)                    │   │
│  │  output_price: 10.00                                 │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

### 3. 用量统计模块

收集和分析 API 使用数据。

```
┌─────────────────────────────────────────────────────────────┐
│                      用量统计模块                            │
│                                                             │
│  数据来源: airlock-gateway 写入 usage_records 表            │
│                                                             │
│  统计维度:                                                  │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐ │
│  │  时间维度   │  │  资源维度   │  │   聚合维度          │ │
│  │             │  │             │  │                     │ │
│  │ - 分钟/小时 │  │ - API Key   │  │ - 请求数            │ │
│  │ - 日/周/月  │  │ - Endpoint  │  │ - Token 数          │ │
│  │ - 自定义    │  │ - Provider  │  │ - 延迟统计          │ │
│  │             │  │ - Model     │  │ - 错误率            │ │
│  └─────────────┘  └─────────────┘  └─────────────────────┘ │
│                                                             │
│  预聚合策略:                                                │
│  - 实时: 分钟级数据, 保留 7 天                              │
│  - 定时: 小时级聚合, 保留 90 天                             │
│  - 归档: 日级数据, 保留 2 年                                │
└─────────────────────────────────────────────────────────────┘
```

### 4. 计费账单模块

处理额度和账单管理。

```
┌─────────────────────────────────────────────────────────────┐
│                      计费账单模块                            │
│                                                             │
│  计费模式:                                                  │
│  ┌──────────────────────────────────────────────────────┐  │
│  │  预付费 (Credit)                                      │  │
│  │  - 用户充值额度                                        │  │
│  │  - 每次请求扣减                                        │  │
│  │  - 余额不足时拒绝请求                                  │  │
│  └──────────────────────────────────────────────────────┘  │
│                                                             │
│  ┌──────────────────────────────────────────────────────┐  │
│  │  后付费 (Postpaid)                                    │  │
│  │  - 按月结算                                            │  │
│  │  - 生成月度账单                                        │  │
│  │  - 支持账期和信用额度                                  │  │
│  └──────────────────────────────────────────────────────┘  │
│                                                             │
│  价格计算:                                                  │
│  cost = (input_tokens * input_price + output_tokens * output_price) / 1M │
│                                                             │
│  账单内容:                                                  │
│  - 账单周期                                                 │
│  - 按端点/模型分项                                          │
│  - Token 用量明细                                           │
│  - 费用汇总                                                 │
└─────────────────────────────────────────────────────────────┘
```

### 5. Webhook 事件模块

事件通知和集成。

```
┌─────────────────────────────────────────────────────────────┐
│                      Webhook 模块                            │
│                                                             │
│  支持的事件类型:                                             │
│  ┌──────────────────────────────────────────────────────┐  │
│  │  api_key.created      - API Key 创建                  │  │
│  │  api_key.revoked      - API Key 撤销                  │  │
│  │  quota.exceeded       - 配额超限                       │  │
│  │  credit.low           - 余额不足警告                   │  │
│  │  credit.depleted      - 余额耗尽                       │  │
│  │  usage.threshold      - 用量达到阈值                   │  │
│  └──────────────────────────────────────────────────────┘  │
│                                                             │
│  Webhook 配置:                                              │
│  - URL: https://example.com/webhook                         │
│  - Secret: HMAC 签名密钥                                    │
│  - Events: 订阅的事件类型                                   │
│  - Retry: 重试策略 (最多 3 次, 指数退避)                    │
└─────────────────────────────────────────────────────────────┘
```

## 服务架构

### 分层设计

```
┌─────────────────────────────────────────────────────────────┐
│                      HTTP 路由层                             │
│                                                             │
│  /api/keys/*     → API Key 处理器                           │
│  /api/endpoints/* → Endpoint 处理器                         │
│  /api/providers/* → Provider 处理器                         │
│  /api/usage/*    → 用量处理器                               │
│  /api/billing/*  → 计费处理器                               │
│  /api/webhooks/* → Webhook 处理器                           │
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                      中间件层                                │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐ │
│  │   认证      │  │   日志      │  │   错误处理          │ │
│  │             │  │             │  │                     │ │
│  │ JWT 验证    │  │ 请求追踪    │  │ 统一错误响应        │ │
│  │ Session检查 │  │ 审计日志    │  │ 错误码规范          │ │
│  └─────────────┘  └─────────────┘  └─────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                      服务层                                  │
│                                                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐ │
│  │ KeyService  │  │UsageService │  │ BillingService      │ │
│  │             │  │             │  │                     │ │
│  │ - create    │  │ - query     │  │ - getCredits        │ │
│  │ - list      │  │ - aggregate │  │ - recharge          │ │
│  │ - revoke    │  │ - export    │  │ - generateInvoice   │ │
│  └─────────────┘  └─────────────┘  └─────────────────────┘ │
│                                                             │
│  ┌─────────────────────┐  ┌─────────────────────────────┐  │
│  │  EndpointService    │  │  WebhookService             │  │
│  │                     │  │                             │  │
│  │ - create/update     │  │ - configure                 │  │
│  │ - list/delete       │  │ - dispatch                  │  │
│  └─────────────────────┘  └─────────────────────────────┘  │
└─────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────┐
│                      存储层                                  │
│                                                             │
│  ┌─────────────────────────────────────────────────────┐   │
│  │                orthic-storage                        │   │
│  │                                                      │   │
│  │  使用 airlock-gateway 相同的数据库和表结构           │   │
│  │  共享: api_keys, endpoints, providers, usage_records │   │
│  └─────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
```

### 与 orthic-user 集成

console 通过 gRPC 调用 orthic-user 验证用户身份:

```rust
// 认证中间件
async fn auth_middleware(req: Request) -> Result<Request, Error> {
    // 1. 从 Cookie/Header 获取 JWT
    let token = extract_token(&req)?;

    // 2. 调用 orthic-user 验证 (或本地验证公钥)
    let claims = jwt_service.verify(&token)?;

    // 3. 注入用户上下文
    req.extensions_mut().insert(UserContext {
        user_id: claims.sub,
        org_id: claims.org_id,
        roles: claims.roles,
    });

    Ok(req)
}
```

### 与 airlock-gateway 数据共享

console 和 gateway 共享同一个数据库:

```
┌─────────────────┐           ┌─────────────────┐
│ orthic-console  │           │ airlock-gateway │
│                 │           │                 │
│  写入:          │           │  读取:          │
│  - api_keys     │──────────▶│  - api_keys     │
│  - endpoints    │           │  - endpoints    │
│  - providers    │           │  - providers    │
│                 │           │                 │
│  读取:          │◀──────────│  写入:          │
│  - usage_records│           │  - usage_records│
│  - credits      │           │  - credit消费   │
└─────────────────┘           └─────────────────┘
           │                           │
           └───────────┬───────────────┘
                       ▼
              ┌─────────────────┐
              │   PostgreSQL    │
              └─────────────────┘
```

## 目录结构

```
crates/orthic-console/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── main.rs              # 服务入口
│   ├── config.rs            # 配置管理
│   │
│   ├── api/                 # HTTP 处理器
│   │   ├── mod.rs
│   │   ├── keys.rs          # API Key 管理
│   │   ├── endpoints.rs     # Endpoint 管理
│   │   ├── providers.rs     # Provider 管理
│   │   ├── usage.rs         # 用量查询
│   │   ├── billing.rs       # 计费管理
│   │   └── webhooks.rs      # Webhook 配置
│   │
│   ├── service/             # 业务服务
│   │   ├── mod.rs
│   │   ├── key_service.rs
│   │   ├── endpoint_service.rs
│   │   ├── provider_service.rs
│   │   ├── usage_service.rs
│   │   ├── billing_service.rs
│   │   └── webhook_service.rs
│   │
│   ├── middleware/          # 中间件
│   │   ├── mod.rs
│   │   ├── auth.rs          # 认证
│   │   └── logging.rs       # 日志
│   │
│   ├── dto/                 # 数据传输对象
│   │   ├── mod.rs
│   │   ├── key.rs
│   │   ├── endpoint.rs
│   │   ├── usage.rs
│   │   └── billing.rs
│   │
│   └── error.rs             # 错误定义
│
├── config/
│   ├── console.development.yaml
│   └── console.release.yaml
│
└── tests/
    └── integration/
```

## 依赖关系

```
orthic-console
├── orthic-storage      # 数据存储 (共享 gateway 的表)
├── orthic-common       # 公共类型
├── orthic-telemetry    # 可观测性
├── orthic-settings     # 配置管理
│
├── axum                # HTTP 框架
├── sqlx                # 数据库
├── tokio               # 异步运行时
├── serde               # 序列化
└── jsonwebtoken        # JWT 验证
```

## 配置项

```yaml
# config/console.development.yaml
env: development

server:
  host: "0.0.0.0"
  port: 3002

database:
  url: "postgres://localhost:5432/airlock"
  max_connections: 20

jwt:
  # 使用 orthic-user 的公钥验证
  public_key_path: "/path/to/public.pem"
  # 或使用共享 secret
  secret: "shared-secret-with-orthic-user"

# orthic-user gRPC 连接 (可选，用于实时验证)
user_service:
  endpoint: "http://localhost:50051"

webhook:
  enabled: true
  retry_count: 3
  retry_delay_ms: 1000
```

## 安全考虑

### 1. API Key 安全
- 密钥使用 Argon2 哈希存储
- 仅在创建时返回完整密钥
- 支持密钥轮换

### 2. 认证安全
- 所有 API 需要 JWT 认证
- 支持 Session + CSRF 保护
- 请求频率限制

### 3. 数据隔离
- 多租户数据隔离
- 组织级别的资源隔离
- API Key 只能访问授权的端点

### 4. 审计日志
- 所有管理操作记录
- 敏感操作二次确认
- 日志不可篡改

## 扩展性

### 产品扩展
orthic-console 设计为统一控制台，未来可扩展:

```
orthic-console
├── Airlock (LLM Gateway)    # 当前实现
│   ├── API Keys
│   ├── Endpoints
│   └── Usage/Billing
│
├── Helix (未来)
│   └── ...
│
└── Nexus (未来)
    └── ...
```

### 功能扩展
- 告警配置
- 自定义报表
- 数据导出
- 团队协作
