# orthic-storage

Orthic Storage Layer - 数据存储层

## 简介

orthic-storage 提供 PostgreSQL 数据库的存储抽象层，用于 Orthic Gateway API Gateway 的配置存储、用量记录、计费等数据管理。支持缓存、加密等企业级特性。

## 核心功能

| 功能 | 说明 |
|------|------|
| Provider 存储 | LLM 提供商配置 |
| Endpoint 存储 | 模型端点配置 |
| API Key 存储 | API 密钥管理 |
| 用量记录 | 请求和 Token 用量 |
| 计费存储 | 额度和费用管理 |
| 聊天日志 | 请求/响应记录 |
| 缓存层 | 带 TTL 的内存缓存 |
| 加密 | API Key 加密存储 |

## 数据架构

```
Provider (模型来源)
    ↓
Endpoint (模型入口，带配额)
    ↓
API Key (访问凭证)
```

## 核心类型

### Store

主存储接口：

```rust
use orthic_storage::{Store, DbPool};

let pool = create_pool("postgres://localhost/orthic").await?;
let store = Store::new(pool);

// Provider 操作
let providers = store.list_providers(Some("owner_123")).await?;
let provider = store.get_provider("pv_xxx").await?;
let provider = store.create_provider(changeset).await?;
store.delete_provider("pv_xxx").await?;

// Endpoint 操作
let endpoints = store.list_endpoints("owner_123").await?;
let endpoint = store.get_endpoint("ep_xxx").await?;
let endpoint = store.create_endpoint(changeset).await?;
store.update_endpoint("ep_xxx", Some(100), Some(10000), None).await?;

// API Key 操作
let keys = store.list_api_keys("owner_123").await?;
let key = store.get_api_key_by_hash(&hash).await?;
let key_with_secret = store.create_api_key(changeset).await?;
store.revoke_api_key("ak_xxx").await?;

// 用量记录
store.record_usage(usage_changeset).await?;
```

### CachedStore

带缓存的存储层：

```rust
use orthic_storage::{CachedStore, CacheConfig, Store};

let cache_config = CacheConfig {
    ttl_secs: 300,           // 5 分钟 TTL
    max_capacity: 10_000,    // 最大缓存条目
};

let cached_store = CachedStore::new(store, cache_config);

// 获取缓存统计
let metrics = cached_store.metrics();
println!("Hit rate: {:.2}%", metrics.hit_rate() * 100.0);
```

## 数据模型

### Provider

```rust
pub struct Provider {
    pub id: String,                    // pv_xxx
    pub name: String,
    pub provider_type: String,         // openai, anthropic, deepseek
    pub mode: String,                  // compatible, native, proxy
    pub base_url: String,
    pub api_key: Option<SecretString>, // 内存保护
    pub api_key_encrypted: Option<Vec<u8>>,
    pub api_key_nonce: Option<Vec<u8>>,
    pub source: String,                // platform, byok
    pub owner_id: Option<String>,
    pub owner_type: Option<String>,
    pub organization_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### Endpoint

```rust
pub struct Endpoint {
    pub id: String,                    // ep_xxx
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub rpm_limit: Option<i32>,        // 每分钟请求限制
    pub tpm_limit: Option<i32>,        // 每分钟 Token 限制
    pub rpd_limit: Option<i32>,        // 每天请求限制
    pub tpd_limit: Option<i32>,        // 每天 Token 限制
    pub tpm_limit_monthly: Option<i64>,
    pub rpm_limit_monthly: Option<i64>,
    pub fallback_endpoint_id: Option<String>,
    pub enabled: bool,
    pub pii_action: Option<String>,    // mask, block, allow
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### ApiKey

```rust
pub struct ApiKey {
    pub id: String,                    // ak_xxx
    pub key_hash: String,              // SHA256 哈希
    pub key_prefix: String,            // sk-air-xxxx
    pub name: String,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i32>,
    pub enabled: bool,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct ApiKeyWithSecret {
    pub key: ApiKey,
    pub secret: String,  // 仅创建时返回一次
}
```

### UsageRecord

```rust
pub struct UsageRecordChangeset {
    pub api_key_id: String,
    pub endpoint_id: String,
    pub provider_id: String,
    pub owner_id: String,
    pub model: String,
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
    pub latency_ms: Option<i32>,
    pub status: String,
    pub error_code: Option<String>,
    pub provider_cost: Option<Decimal>,
    pub service_fee: Option<Decimal>,
    pub total_cost: Option<Decimal>,
    pub is_byok: Option<bool>,
}
```

## ID 前缀规范

| 前缀 | 类型 | 示例 |
|------|------|------|
| `pv_` | Provider | `pv_abc123` |
| `ep_` | Endpoint | `ep_xyz789` |
| `ak_` | API Key | `ak_def456` |
| `org_` | Organization | `org_123abc` |
| `usr_` | User | `usr_456def` |

```rust
use orthic_storage::{gen_id, IdPrefix};

let provider_id = gen_id(IdPrefix::Provider);  // pv_xxx
let endpoint_id = gen_id(IdPrefix::Endpoint);  // ep_xxx
let api_key_id = gen_id(IdPrefix::ApiKey);     // ak_xxx
```

## API Key 安全

### 哈希存储

```rust
use orthic_storage::hash_key;

// 创建 API Key 时
let secret = gen_api_key();      // sk-air-xxx...
let hash = hash_key(&secret);    // SHA256 哈希
// 仅存储 hash，secret 仅返回一次

// 验证时
let input_hash = hash_key(&user_input);
let key = store.get_api_key_by_hash(&input_hash).await?;
```

### 加密存储 (Provider API Key)

Provider API Key 使用 `SecretString` 保护：

```rust
// 自动在 Drop 时清零
// Debug/Display 输出被遮蔽
// 需要显式调用才能获取明文
let plaintext = provider.api_key_plaintext();
```

## 计费模块

```rust
use orthic_storage::{BillingStore, BillingMode, TransactionType};

let billing = BillingStore::new(pool);

// 获取用户余额
let balance = billing.get_credit_balance("usr_xxx").await?;

// 扣费
billing.deduct_credits("usr_xxx", amount, "usage charge").await?;

// 充值
billing.add_credits("usr_xxx", amount, TransactionType::Recharge).await?;

// 用量汇总
let summary = billing.get_usage_summary("usr_xxx", start, end).await?;
```

## 聊天日志

```rust
use orthic_storage::{ChatLogStore, ChatLogQuery};

let chat_log = ChatLogStore::new(pool);

// 记录请求
chat_log.log_request(&request_data).await?;

// 查询日志
let query = ChatLogQuery {
    owner_id: Some("usr_xxx".into()),
    start_time: Some(start),
    end_time: Some(end),
    limit: Some(100),
    ..Default::default()
};
let logs = chat_log.query(query).await?;

// 统计
let stats = chat_log.get_stats("usr_xxx", StatsGroupBy::Day).await?;
```

## 数据库连接池

```rust
use orthic_storage::{create_pool, health_check, DbPool};

// 创建连接池
let pool = create_pool("postgres://localhost/orthic").await?;

// 健康检查
health_check(&pool).await?;
```

## 模块结构

```
orthic-storage/
├── src/
│   ├── lib.rs              # 库入口
│   ├── pool.rs             # 连接池
│   ├── store.rs            # 主存储接口
│   ├── cached.rs           # 缓存层
│   ├── error.rs            # 错误类型
│   ├── id.rs               # ID 生成
│   │
│   ├── models/             # 数据模型
│   │   ├── mod.rs
│   │   ├── provider.rs
│   │   ├── endpoint.rs
│   │   ├── api_key.rs
│   │   └── usage.rs
│   │
│   ├── billing/            # 计费
│   │   ├── mod.rs
│   │   └── store.rs
│   │
│   ├── chat_log.rs         # 聊天日志
│   ├── audit.rs            # 审计日志
│   ├── organization.rs     # 组织存储
│   ├── pii_rule.rs         # PII 规则
│   ├── webhook.rs          # Webhook 配置
│   │
│   └── encryption/         # 加密
│       ├── mod.rs
│       └── aes.rs
│
└── Cargo.toml
```

## 公开 API

```rust
// 连接池
pub use pool::{create_pool, health_check, DbPool};

// 存储
pub use store::Store;
pub use cached::{CacheConfig, CacheMetrics, CachedStore};

// 模型
pub use models::*;

// 计费
pub use billing::{BillingMode, BillingStore, TransactionType, UsageSummary};

// 日志
pub use chat_log::{ChatLogQuery, ChatLogStats, ChatLogStore};

// 其他
pub use id::{gen_id, hash_key, IdPrefix};
pub use error::StorageError;
pub mod encryption;
```

## 依赖关系

```
orthic-storage
├── sqlx             # PostgreSQL 驱动
├── secrecy          # 敏感数据保护
├── chrono           # 时间处理
├── rust_decimal     # 精确计费
├── serde            # 序列化
└── orthic-common    # 公共类型
```

## 相关服务

| Crate | 说明 |
|-------|------|
| orthic-gateway | 主要使用者 |
| orthic-console | API 管理使用 |
| orthic-settings | 配置存储 |
