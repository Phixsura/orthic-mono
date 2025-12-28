# orthic-settings

Database-driven Settings Configuration - 数据库驱动的配置系统

## 简介

orthic-settings 提供完整的应用配置管理解决方案，支持数据库持久化、多层作用域继承、热重载、缓存等企业级特性。

## 核心功能

| 功能 | 说明 |
|------|------|
| 数据库持久化 | 配置存储在 PostgreSQL |
| 作用域继承 | Global → Tenant 两层继承 |
| 热重载 | Redis Pub/Sub 或轮询 |
| 内存缓存 | 带 TTL 的缓存层 |
| 类型安全 | 强类型值和验证 |
| 审计日志 | 完整的变更记录 |

## 架构

```
┌─────────────────────────────────────────────────────────────┐
│                     Application Code                         │
└───────────────────────────┬─────────────────────────────────┘
                            │
                    ┌───────▼───────┐
                    │SettingsReloader│ ← Redis/Polling 热重载
                    └───────┬───────┘
                            │
                    ┌───────▼───────┐
                    │CachedSettings │ ← 带 TTL 的内存缓存
                    │    Store      │
                    └───────┬───────┘
                            │
                    ┌───────▼───────┐
                    │ PgSettingsStore│ ← PostgreSQL 持久化
                    └───────┬───────┘
                            │
                    ┌───────▼───────┐
                    │   PostgreSQL   │
                    │  - definitions │  配置定义
                    │  - values      │  配置值
                    │  - audit_log   │  审计日志
                    └───────────────┘
```

## 作用域继承

配置支持两层作用域：

1. **Tenant** - 租户/企业级别的覆盖
2. **Global** - 平台全局默认

查找顺序：

```
Tenant("acme")  →  Global  →  Definition Default
      ↑              ↑              ↑
 优先匹配        回退            最后手段
```

## 快速开始

```rust
use orthic_settings::{
    PgSettingsStore, CachedSettingsStore, CacheConfig,
    SettingsReloader, ReloaderConfig,
    Scope, SettingValue, SetOptions,
    SettingsStoreExt,
};
use sqlx::PgPool;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 连接数据库
    let pool = PgPool::connect("postgres://localhost/mydb").await?;

    // 创建存储
    let pg_store = PgSettingsStore::new(pool);
    let cached_store = Arc::new(CachedSettingsStore::new(
        pg_store,
        CacheConfig::default()
    ));

    // 启动热重载
    let reloader = Arc::new(SettingsReloader::new(
        cached_store.clone(),
        ReloaderConfig::default(),
    ));
    reloader.clone().spawn_polling();

    // 读取配置
    let pii_action: String = cached_store
        .get("pii.action", &Scope::Tenant("acme".into()))
        .await?;

    // 写入配置
    cached_store
        .set(
            "pii.action",
            &Scope::Tenant("acme".into()),
            SettingValue::String("mask".into()),
            SetOptions::with_actor("admin"),
        )
        .await?;

    Ok(())
}
```

## 核心类型

### Scope

作用域定义：

```rust
pub enum Scope {
    /// 全局默认
    Global,
    /// 租户级别
    Tenant(String),
}

impl Scope {
    /// 返回查找链
    pub fn chain(&self) -> Vec<Scope> {
        match self {
            Scope::Global => vec![Scope::Global],
            Scope::Tenant(id) => vec![
                Scope::Tenant(id.clone()),
                Scope::Global,
            ],
        }
    }
}
```

### SettingValue

配置值类型：

```rust
pub enum SettingValue {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Json(serde_json::Value),
}

impl SettingValue {
    pub fn as_str(&self) -> Option<&str>;
    pub fn as_i64(&self) -> Option<i64>;
    pub fn as_f64(&self) -> Option<f64>;
    pub fn as_bool(&self) -> Option<bool>;
}

// 类型转换
impl From<&str> for SettingValue;
impl From<i64> for SettingValue;
impl From<bool> for SettingValue;
```

### SettingDefinition

配置定义：

```rust
pub struct SettingDefinition {
    pub key: String,
    pub value_type: ValueType,
    pub default_value: Option<SettingValue>,
    pub description: Option<String>,
    pub allowed_scopes: Vec<Scope>,
    pub validation: Option<String>,  // 验证规则
    pub enum_values: Option<Vec<String>>,  // 枚举值
    pub read_only: bool,
}

pub enum ValueType {
    String,
    Integer,
    Float,
    Boolean,
    Json,
}
```

### SettingsStore Trait

存储接口：

```rust
#[async_trait]
pub trait SettingsStore: Send + Sync {
    /// 获取配置值
    async fn get_value(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<Option<SettingRecord>>;

    /// 设置配置值
    async fn set_value(
        &self,
        key: &str,
        scope: &Scope,
        value: SettingValue,
        options: SetOptions,
    ) -> Result<()>;

    /// 删除配置值
    async fn delete_value(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<()>;

    /// 列出配置
    async fn list(
        &self,
        scope: &Scope,
        options: ListOptions,
    ) -> Result<Vec<SettingRecord>>;

    /// 获取配置定义
    async fn get_definition(
        &self,
        key: &str,
    ) -> Result<Option<SettingDefinition>>;
}
```

### SettingsStoreExt

扩展方法：

```rust
#[async_trait]
pub trait SettingsStoreExt: SettingsStore {
    /// 获取配置，带作用域链查找
    async fn get<T: FromSettingValue>(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<T>;

    /// 获取配置，不存在时返回默认值
    async fn get_or_default<T: FromSettingValue + Default>(
        &self,
        key: &str,
        scope: &Scope,
    ) -> T;

    /// 设置配置
    async fn set(
        &self,
        key: &str,
        scope: &Scope,
        value: SettingValue,
        options: SetOptions,
    ) -> Result<()>;
}
```

## 缓存层

### CacheConfig

```rust
pub struct CacheConfig {
    /// 缓存 TTL (秒)
    pub ttl_secs: u64,
    /// 最大缓存条目数
    pub max_capacity: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            ttl_secs: 300,      // 5 分钟
            max_capacity: 10_000,
        }
    }
}
```

### CacheStats

```rust
pub struct CacheStatsSnapshot {
    pub hits: u64,
    pub misses: u64,
    pub entries: u64,
}

impl CacheStatsSnapshot {
    pub fn hit_rate(&self) -> f64 {
        if self.hits + self.misses == 0 {
            0.0
        } else {
            self.hits as f64 / (self.hits + self.misses) as f64
        }
    }
}
```

## 热重载

### ReloaderConfig

```rust
pub struct ReloaderConfig {
    /// 轮询间隔 (秒)
    pub poll_interval_secs: u64,
    /// Redis 频道名称
    pub redis_channel: String,
}

impl Default for ReloaderConfig {
    fn default() -> Self {
        Self {
            poll_interval_secs: 60,
            redis_channel: "settings:changed".into(),
        }
    }
}
```

### SettingsReloader

```rust
pub struct SettingsReloader {
    store: Arc<CachedSettingsStore>,
    config: ReloaderConfig,
}

impl SettingsReloader {
    pub fn new(
        store: Arc<CachedSettingsStore>,
        config: ReloaderConfig,
    ) -> Self;

    /// 启动轮询重载
    pub fn spawn_polling(self: Arc<Self>);

    /// 启动 Redis 订阅重载 (需要 redis feature)
    #[cfg(feature = "redis")]
    pub async fn spawn_redis(self: Arc<Self>, redis_url: &str);

    /// 注册变更回调
    pub fn on_change(&self, callback: ChangeCallback);
}
```

## 审计日志

```rust
pub struct AuditLogEntry {
    pub id: i64,
    pub key: String,
    pub scope: Scope,
    pub old_value: Option<SettingValue>,
    pub new_value: Option<SettingValue>,
    pub action: ChangeAction,
    pub actor: Option<String>,
    pub timestamp: DateTime<Utc>,
}

pub enum ChangeAction {
    Create,
    Update,
    Delete,
}
```

## 数据库表结构

```sql
-- 配置定义
CREATE TABLE setting_definitions (
    key VARCHAR(255) PRIMARY KEY,
    value_type VARCHAR(50) NOT NULL,
    default_value JSONB,
    description TEXT,
    allowed_scopes TEXT[] NOT NULL DEFAULT '{global}',
    validation TEXT,
    enum_values TEXT[],
    read_only BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- 配置值
CREATE TABLE setting_values (
    key VARCHAR(255) NOT NULL,
    scope VARCHAR(255) NOT NULL,
    value JSONB NOT NULL,
    updated_by VARCHAR(255),
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    PRIMARY KEY (key, scope)
);

-- 审计日志
CREATE TABLE setting_audit_log (
    id BIGSERIAL PRIMARY KEY,
    key VARCHAR(255) NOT NULL,
    scope VARCHAR(255) NOT NULL,
    old_value JSONB,
    new_value JSONB,
    action VARCHAR(50) NOT NULL,
    actor VARCHAR(255),
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);
```

## 模块结构

```
orthic-settings/
├── src/
│   ├── lib.rs              # 库入口
│   ├── types.rs            # 核心类型
│   ├── error.rs            # 错误类型
│   ├── store.rs            # Store trait
│   ├── pg_store.rs         # PostgreSQL 实现
│   ├── cache.rs            # 缓存层
│   └── subscriber.rs       # 热重载
│
└── Cargo.toml
```

## 公开 API

```rust
// 缓存
pub use cache::{CacheConfig, CacheStats, CacheStatsSnapshot, CachedSettingsStore};

// 错误
pub use error::{Result, SettingsError};

// 存储
pub use pg_store::PgSettingsStore;
pub use store::{AuditLogEntry, ListOptions, SetOptions, SettingsStore, SettingsStoreExt};

// 热重载
pub use subscriber::{ChangeCallback, ReloaderConfig, SettingsReloader};

// 类型
pub use types::{
    ChangeAction, InheritanceEntry, Scope, SettingChangedEvent,
    SettingDefinition, SettingRecord, SettingValue, SettingWithSource, ValueType,
};
```

## Features

| Feature | 说明 |
|---------|------|
| `redis` | Redis Pub/Sub 热重载支持 |

## 依赖关系

```
orthic-settings
├── sqlx             # PostgreSQL 驱动
├── moka             # 缓存
├── tokio            # 异步运行时
├── serde            # 序列化
├── chrono           # 时间处理
└── orthic-common    # 公共类型
```

## 相关服务

| Crate | 说明 |
|-------|------|
| airlock-gateway | 使用配置系统 |
| orthic-user | 使用配置系统 |
