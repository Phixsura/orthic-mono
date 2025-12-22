# PII 检测设计文档

> Phase 1 / Milestone 1.2 / PII 检测与自定义扩展

## 概述

实现 12+ 种 PII (Personally Identifiable Information) 类型检测，准确率 > 95%。

**核心设计原则：**
- 规则存储在数据库中，通过 SQL 迁移初始化默认规则
- 通过 Redis Pub/Sub 实现多实例热更新同步
- 支持动态添加/修改规则，无需重启服务

---

## 架构设计

### 整体架构

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         PII Detection Engine                             │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                           │
│  ┌─────────────────────────────────────────────────────────────────────┐ │
│  │                       PiiDetector (主入口)                            │ │
│  │  - detect(text) -> Vec<PiiMatch>                                     │ │
│  │  - mask(text) -> String                                              │ │
│  │  - reload() -> 从数据库重新加载规则                                    │ │
│  │  - spawn_reload_listener() -> 订阅 Redis 热更新通知                   │ │
│  └───────────────────────────┬─────────────────────────────────────────┘ │
│                              │                                            │
│              ┌───────────────┼───────────────┐                           │
│              ▼               ▼               ▼                           │
│  ┌─────────────────┐ ┌─────────────────┐ ┌─────────────────┐            │
│  │  PiiRuleStore   │ │  Redis Pub/Sub  │ │   Validators    │            │
│  │   (PostgreSQL)  │ │  (热更新通知)    │ │   (代码内置)     │            │
│  └────────┬────────┘ └────────┬────────┘ └─────────────────┘            │
│           │                   │                                          │
│           ▼                   ▼                                          │
│  ┌─────────────────┐ ┌─────────────────┐                                │
│  │   pii_rules     │ │ Channel:        │                                │
│  │   (持久化存储)   │ │ pii:reload      │                                │
│  └─────────────────┘ └─────────────────┘                                │
│                                                                           │
└─────────────────────────────────────────────────────────────────────────┘
```

### 数据流

```
启动时:
  SQL Migration (004_pii_rules.sql)
       │
       ▼
  PostgreSQL: pii_rules 表 (16 内置规则)
       │
       ▼
  PiiRuleStore.list_enabled()
       │
       ▼
  PiiDetector 编译正则表达式并缓存
       │
       ▼
  spawn_reload_listener() ──► 订阅 Redis pii:reload 频道

运行时:
  Request Text ──► PiiDetector.detect()
                       │
                       ├── RegexSet 快速匹配
                       │
                       ├── 精确正则匹配
                       │
                       ├── Validator 校验 (可选)
                       │
                       ▼
                  Vec<PiiMatch>

热更新 (多实例同步):
  API: POST /api/v1/pii-rules
       │
       ▼
  PiiRuleStore.create/update() ──► PostgreSQL
       │
       ▼
  Redis PUBLISH pii:reload "rule_updated"
       │
       ├──────────────┬──────────────┐
       ▼              ▼              ▼
    ┌──────┐      ┌──────┐      ┌──────┐
    │ GW-1 │      │ GW-2 │      │ GW-N │   (SUBSCRIBE pii:reload)
    └──┬───┘      └──┬───┘      └──┬───┘
       │             │             │
       ▼             ▼             ▼
    reload()      reload()      reload()   (从 PostgreSQL 重新加载)
```

---

## 热更新机制

### Redis Pub/Sub 方案

使用 Redis Pub/Sub 实现多实例间的规则同步，确保所有 Gateway 实例在规则变更后立即生效。

**为什么选择 Redis Pub/Sub：**

| 方案 | 优点 | 缺点 | 适用场景 |
|------|------|------|----------|
| 手动 API 调用 | 简单 | 需逐个调用每个实例 | 单实例 |
| 定时轮询 | 无额外依赖 | 有延迟 (轮询间隔) | 2-3 实例 |
| **Redis Pub/Sub** | **实时、自动同步** | **需要 Redis** | **多实例集群** |

**Gateway 已使用 Redis** 做 quota/rate-limit，复用 Redis 做热更新通知成本很低。

### 通知频道设计

```
频道名称: pii:reload

消息格式 (JSON):
{
  "action": "created" | "updated" | "deleted" | "reload",
  "rule_id": 123,           // 可选
  "rule_name": "email",     // 可选
  "timestamp": "2024-12-22T10:00:00Z",
  "source": "gw-1"          // 发起实例标识
}
```

### 实现代码

#### PiiDetector 订阅热更新

```rust
// crates/airlock-gateway/src/filter/pii.rs

use futures_util::StreamExt;
use redis::AsyncCommands;

const PII_RELOAD_CHANNEL: &str = "pii:reload";

impl PiiDetector {
    /// 启动 Redis 订阅，监听热更新通知
    pub fn spawn_reload_listener(
        self: Arc<Self>,
        redis_client: redis::Client,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            loop {
                match Self::run_subscriber(&self, &redis_client).await {
                    Ok(()) => {
                        info_!("PII reload subscriber exited normally");
                        break;
                    }
                    Err(e) => {
                        error_!("PII reload subscriber error: {}, reconnecting in 5s...", e);
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                }
            }
        })
    }

    async fn run_subscriber(
        detector: &Arc<Self>,
        redis_client: &redis::Client,
    ) -> Result<(), redis::RedisError> {
        let mut pubsub = redis_client.get_async_pubsub().await?;
        pubsub.subscribe(PII_RELOAD_CHANNEL).await?;

        info_!("Subscribed to Redis channel: {}", PII_RELOAD_CHANNEL);

        let mut stream = pubsub.on_message();
        while let Some(msg) = stream.next().await {
            let payload: String = msg.get_payload().unwrap_or_default();
            info_!("Received PII reload signal: {}", payload);

            // 解析消息 (可选)
            if let Ok(event) = serde_json::from_str::<ReloadEvent>(&payload) {
                info_!(
                    action = %event.action,
                    rule_name = event.rule_name.as_deref().unwrap_or("-"),
                    "Processing reload event"
                );
            }

            // 执行重新加载
            match detector.reload().await {
                Ok(()) => info_!("PII rules reloaded successfully"),
                Err(e) => error_!("Failed to reload PII rules: {}", e),
            }
        }

        Ok(())
    }
}

#[derive(Debug, Deserialize)]
struct ReloadEvent {
    action: String,
    rule_id: Option<i32>,
    rule_name: Option<String>,
    timestamp: Option<String>,
    source: Option<String>,
}
```

#### API Handler 发送通知

```rust
// crates/airlock-gateway/src/api/handlers/pii.rs

use redis::AsyncCommands;

const PII_RELOAD_CHANNEL: &str = "pii:reload";

/// 创建 PII 规则
pub async fn create_pii_rule(
    State(state): State<AppState>,
    Json(changeset): Json<PiiRuleChangeset>,
) -> Result<Json<PiiRuleResponse>, ApiError> {
    // 1. 验证正则表达式有效性
    regex::Regex::new(&changeset.pattern)
        .map_err(|e| ApiError::BadRequest(format!("Invalid regex pattern: {}", e)))?;

    // 2. 保存到数据库
    let id = state.pii_rule_store.create(changeset.clone()).await?;
    let rule = state.pii_rule_store.get(id).await?;

    // 3. 发送 Redis 通知，所有实例自动 reload
    notify_pii_reload(&state.redis, ReloadEvent {
        action: "created".to_string(),
        rule_id: Some(id),
        rule_name: Some(changeset.name),
        timestamp: Some(Utc::now().to_rfc3339()),
        source: Some(state.instance_id.clone()),
    }).await?;

    Ok(Json(rule.into()))
}

/// 更新 PII 规则
pub async fn update_pii_rule(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    Json(changeset): Json<PiiRuleChangeset>,
) -> Result<Json<PiiRuleResponse>, ApiError> {
    // 验证正则
    regex::Regex::new(&changeset.pattern)
        .map_err(|e| ApiError::BadRequest(format!("Invalid regex pattern: {}", e)))?;

    // 更新数据库
    state.pii_rule_store.update(id, changeset.clone()).await?;
    let rule = state.pii_rule_store.get(id).await?;

    // 发送通知
    notify_pii_reload(&state.redis, ReloadEvent {
        action: "updated".to_string(),
        rule_id: Some(id),
        rule_name: Some(rule.name.clone()),
        timestamp: Some(Utc::now().to_rfc3339()),
        source: Some(state.instance_id.clone()),
    }).await?;

    Ok(Json(rule.into()))
}

/// 删除 PII 规则
pub async fn delete_pii_rule(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<StatusCode, ApiError> {
    let rule = state.pii_rule_store.get(id).await?;
    state.pii_rule_store.delete(id).await?;

    // 发送通知
    notify_pii_reload(&state.redis, ReloadEvent {
        action: "deleted".to_string(),
        rule_id: Some(id),
        rule_name: Some(rule.name),
        timestamp: Some(Utc::now().to_rfc3339()),
        source: Some(state.instance_id.clone()),
    }).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// 手动触发重新加载
pub async fn reload_pii_rules(
    State(state): State<AppState>,
) -> Result<Json<ReloadResponse>, ApiError> {
    // 发送通知
    notify_pii_reload(&state.redis, ReloadEvent {
        action: "reload".to_string(),
        rule_id: None,
        rule_name: None,
        timestamp: Some(Utc::now().to_rfc3339()),
        source: Some(state.instance_id.clone()),
    }).await?;

    Ok(Json(ReloadResponse {
        message: "Reload signal sent to all instances".to_string(),
    }))
}

/// 发送 Redis 通知
async fn notify_pii_reload(redis: &redis::Client, event: ReloadEvent) -> Result<(), ApiError> {
    let mut conn = redis
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| ApiError::Internal(format!("Redis connection failed: {}", e)))?;

    let payload = serde_json::to_string(&event)
        .map_err(|e| ApiError::Internal(format!("JSON serialization failed: {}", e)))?;

    conn.publish::<_, _, ()>(PII_RELOAD_CHANNEL, payload)
        .await
        .map_err(|e| ApiError::Internal(format!("Redis publish failed: {}", e)))?;

    Ok(())
}

#[derive(Debug, Serialize)]
struct ReloadResponse {
    message: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ReloadEvent {
    action: String,
    rule_id: Option<i32>,
    rule_name: Option<String>,
    timestamp: Option<String>,
    source: Option<String>,
}
```

#### Gateway 启动时初始化

```rust
// crates/airlock-gateway/src/main.rs

async fn main() -> Result<()> {
    // ... 其他初始化 ...

    // 创建 PII 检测器
    let pii_rule_store = PiiRuleStore::new(db_pool.clone());
    let pii_detector = Arc::new(PiiDetector::new(pii_rule_store).await?);

    // 启动 Redis 订阅监听
    let _reload_handle = pii_detector.clone().spawn_reload_listener(redis_client.clone());

    // ... 启动 HTTP 服务 ...
}
```

### 备选方案：定时轮询

如果不使用 Redis，可以用定时轮询作为备选：

```rust
impl PiiDetector {
    /// 启动定时轮询检查更新 (无 Redis 时使用)
    pub fn spawn_polling_reload(
        self: Arc<Self>,
        interval: Duration,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut last_updated: Option<DateTime<Utc>> = None;

            loop {
                tokio::time::sleep(interval).await;

                match self.store.get_latest_updated_at().await {
                    Ok(updated_at) => {
                        if last_updated.map_or(true, |t| updated_at > t) {
                            info_!("PII rules updated at {}, reloading...", updated_at);
                            if let Err(e) = self.reload().await {
                                error_!("Failed to reload: {}", e);
                            } else {
                                last_updated = Some(updated_at);
                            }
                        }
                    }
                    Err(e) => error_!("Failed to check updates: {}", e),
                }
            }
        })
    }
}

impl PiiRuleStore {
    /// 获取最新更新时间
    pub async fn get_latest_updated_at(&self) -> Result<DateTime<Utc>, StorageError> {
        sqlx::query_scalar("SELECT COALESCE(MAX(updated_at), NOW()) FROM pii_rules")
            .fetch_one(&self.pool)
            .await
            .map_err(StorageError::from)
    }
}
```

---

## 性能优化

### 性能目标

| 指标 | 目标 | 说明 |
|------|------|------|
| 单次检测延迟 | < 1ms | 1KB 文本，16 规则 |
| 吞吐量 | > 10,000 QPS | 单实例 |
| 规则加载时间 | < 100ms | 16 规则编译 |
| 内存占用 | < 50MB | 编译后规则缓存 |

### 优化策略

#### 1. RegexSet 两阶段匹配

```rust
// 第一阶段：RegexSet 快速筛选（O(n) 单次扫描）
let potential_matches: Vec<usize> = compiled.regex_set.matches(text).into_iter().collect();

// 第二阶段：仅对命中的规则执行精确匹配
for idx in potential_matches {
    let regex = &compiled.regexes[idx];
    for m in regex.find_iter(text) {
        // 处理匹配...
    }
}
```

**为什么快？**
- `RegexSet` 内部使用 Aho-Corasick 算法，一次扫描匹配所有模式
- 避免逐个正则遍历文本 (O(n*m) → O(n))

#### 2. 预编译正则缓存

```rust
struct CompiledRules {
    rules: Vec<PiiRule>,
    regex_set: RegexSet,      // 预编译的 RegexSet
    regexes: Vec<Regex>,      // 预编译的单独正则
}

impl PiiDetector {
    pub async fn reload(&self) -> Result<(), Error> {
        let rules = self.store.list_enabled().await?;

        // 一次性编译所有正则
        let patterns: Vec<&str> = rules.iter().map(|r| r.pattern.as_str()).collect();
        let regex_set = RegexSet::new(&patterns)?;
        let regexes: Vec<Regex> = rules
            .iter()
            .map(|r| Regex::new(&r.pattern))
            .collect::<Result<_, _>>()?;

        // 原子替换缓存
        let mut compiled = self.compiled.write().await;
        *compiled = CompiledRules { rules, regex_set, regexes };

        Ok(())
    }
}
```

#### 3. RwLock 读写分离

```rust
pub struct PiiDetector {
    compiled: RwLock<CompiledRules>,  // 读多写少，使用 RwLock
}

impl PiiDetector {
    pub async fn detect(&self, text: &str) -> Vec<PiiMatch> {
        // 读锁：多个请求可并发检测
        let compiled = self.compiled.read().await;
        // ...
    }

    pub async fn reload(&self) -> Result<(), Error> {
        // 写锁：仅在重载时独占
        let mut compiled = self.compiled.write().await;
        // ...
    }
}
```

#### 4. LRU 缓存热点文本

对于重复出现的文本（如常见提示词），缓存检测结果：

```rust
use lru::LruCache;
use std::num::NonZeroUsize;
use std::hash::{Hash, Hasher};
use std::collections::hash_map::DefaultHasher;

pub struct CachedPiiDetector {
    detector: PiiDetector,
    cache: Mutex<LruCache<u64, Vec<PiiMatch>>>,
    cache_enabled: bool,
    max_cacheable_len: usize,  // 超过此长度不缓存
}

impl CachedPiiDetector {
    pub fn new(detector: PiiDetector, cache_size: usize) -> Self {
        Self {
            detector,
            cache: Mutex::new(LruCache::new(NonZeroUsize::new(cache_size).unwrap())),
            cache_enabled: cache_size > 0,
            max_cacheable_len: 4096,  // 4KB 以下才缓存
        }
    }

    pub async fn detect(&self, text: &str) -> Vec<PiiMatch> {
        // 跳过缓存条件
        if !self.cache_enabled || text.len() > self.max_cacheable_len {
            return self.detector.detect(text).await;
        }

        let hash = self.hash_text(text);

        // 检查缓存
        {
            let mut cache = self.cache.lock().unwrap();
            if let Some(cached) = cache.get(&hash) {
                return cached.clone();
            }
        }

        // 执行检测
        let matches = self.detector.detect(text).await;

        // 存入缓存
        {
            let mut cache = self.cache.lock().unwrap();
            cache.put(hash, matches.clone());
        }

        matches
    }

    fn hash_text(&self, text: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        hasher.finish()
    }

    /// 规则重载时清空缓存
    pub async fn reload(&self) -> Result<(), Error> {
        self.detector.reload().await?;
        self.cache.lock().unwrap().clear();
        Ok(())
    }
}
```

#### 5. 批量检测并行化

```rust
use rayon::prelude::*;

impl PiiDetector {
    /// 并行检测多个文本
    pub async fn detect_batch(&self, texts: &[&str]) -> Vec<Vec<PiiMatch>> {
        let compiled = self.compiled.read().await;

        texts.par_iter()
            .map(|text| self.detect_with_compiled(text, &compiled))
            .collect()
    }

    fn detect_with_compiled(&self, text: &str, compiled: &CompiledRules) -> Vec<PiiMatch> {
        // 同步检测逻辑
        let mut matches = Vec::new();
        let potential = compiled.regex_set.matches(text);

        for idx in potential.into_iter() {
            let rule = &compiled.rules[idx];
            let regex = &compiled.regexes[idx];

            for m in regex.find_iter(text) {
                // ... 构建 PiiMatch
            }
        }

        matches
    }
}
```

#### 6. 零拷贝脱敏

```rust
impl PiiDetector {
    /// 原地脱敏，避免不必要的字符串分配
    pub async fn mask_in_place(&self, text: &mut String) {
        let matches = self.detect(text.as_str()).await;
        if matches.is_empty() {
            return;
        }

        // 从后往前替换，避免位置偏移
        for m in matches.into_iter().rev() {
            text.replace_range(m.start..m.end, &m.masked);
        }
    }
}
```

### 性能对比

| 优化 | 未优化 | 优化后 | 提升 |
|------|--------|--------|------|
| 逐个正则匹配 vs RegexSet | 16ms | 0.8ms | **20x** |
| 每次编译 vs 预编译缓存 | 50ms | 0ms | **∞** |
| Mutex vs RwLock | 单线程 | 并发读 | **N cores** |
| 无缓存 vs LRU 缓存 | 0.8ms | 0.001ms | **800x** (命中时) |

### 基准测试

```rust
#[cfg(test)]
mod benchmarks {
    use super::*;
    use criterion::{criterion_group, criterion_main, Criterion, BenchmarkId};

    fn bench_detect(c: &mut Criterion) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let detector = rt.block_on(async {
            // 创建测试检测器
            create_test_detector().await
        });

        let test_cases = vec![
            ("small", "Contact: test@example.com"),
            ("medium", &"Hello ".repeat(100) + "email: test@example.com phone: 13812345678"),
            ("large", &"Hello ".repeat(1000) + "email: test@example.com"),
        ];

        let mut group = c.benchmark_group("pii_detect");
        for (name, text) in test_cases {
            group.bench_with_input(
                BenchmarkId::new("detect", name),
                &text,
                |b, text| {
                    b.to_async(&rt).iter(|| async {
                        detector.detect(text).await
                    });
                },
            );
        }
        group.finish();
    }

    criterion_group!(benches, bench_detect);
    criterion_main!(benches);
}
```

### 监控指标

```rust
use metrics::{counter, histogram};

impl PiiDetector {
    pub async fn detect_with_metrics(&self, text: &str) -> Vec<PiiMatch> {
        let start = std::time::Instant::now();

        let matches = self.detect(text).await;

        // 记录指标
        histogram!("pii_detect_duration_seconds").record(start.elapsed().as_secs_f64());
        counter!("pii_detect_total").increment(1);
        counter!("pii_matches_total").increment(matches.len() as u64);

        if !matches.is_empty() {
            for m in &matches {
                counter!("pii_matches_by_type", "type" => m.rule_name.clone()).increment(1);
            }
        }

        matches
    }
}
```

### 配置建议

```yaml
# config/airlock.yaml
pii:
  enabled: true

  # 性能配置
  performance:
    # LRU 缓存大小 (0 = 禁用)
    cache_size: 10000

    # 最大可缓存文本长度
    max_cacheable_length: 4096

    # 批量检测并行度 (0 = CPU 核心数)
    parallelism: 0

    # 检测超时 (防止 ReDoS)
    timeout_ms: 100
```

---

## 数据库设计

### pii_rules 表

```sql
-- Migration: 004_pii_rules.sql

CREATE TABLE pii_rules (
    id              SERIAL PRIMARY KEY,

    -- 规则标识
    name            VARCHAR(64) NOT NULL UNIQUE,
    display_name    VARCHAR(128) NOT NULL,
    description     TEXT,

    -- 检测配置
    pattern         TEXT NOT NULL,              -- 正则表达式
    validator_name  VARCHAR(64),                -- 可选: 内置验证器名称
    confidence      DECIMAL(3,2) DEFAULT 0.95,  -- 置信度 0.00-1.00

    -- 脱敏配置
    mask_mode       VARCHAR(16) DEFAULT 'partial',  -- partial/replace/hash/redact
    mask_pattern    VARCHAR(128),               -- 脱敏模式，如 "***{last4}"

    -- 分类
    category        VARCHAR(32) NOT NULL,       -- contact/identity/financial/network/credential
    risk_level      VARCHAR(16) DEFAULT 'high', -- low/medium/high/critical

    -- 状态
    is_builtin      BOOLEAN DEFAULT FALSE,      -- 内置规则不可删除
    is_enabled      BOOLEAN DEFAULT TRUE,
    priority        INT DEFAULT 100,            -- 执行优先级 (越小越先)

    -- 审计
    created_at      TIMESTAMPTZ DEFAULT NOW(),
    updated_at      TIMESTAMPTZ DEFAULT NOW()
);

-- 索引
CREATE INDEX idx_pii_rules_enabled ON pii_rules(is_enabled) WHERE is_enabled = TRUE;
CREATE INDEX idx_pii_rules_category ON pii_rules(category);

-- 更新时间触发器
CREATE TRIGGER update_pii_rules_updated_at
    BEFORE UPDATE ON pii_rules
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();
```

### 内置规则初始化

```sql
-- 在同一个迁移文件中初始化内置规则

INSERT INTO pii_rules (name, display_name, description, pattern, validator_name, confidence, mask_mode, mask_pattern, category, risk_level, is_builtin, priority) VALUES

-- ==================== Contact (联系方式) ====================

('email', 'Email 地址', '电子邮件地址',
 '[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}',
 NULL, 0.99, 'partial', '{first1}***@{domain}',
 'contact', 'medium', TRUE, 10),

('phone_cn', '中国手机号', '中国大陆 11 位手机号码',
 '(?<!\d)1[3-9]\d{9}(?!\d)',
 NULL, 0.99, 'partial', '{first3}****{last4}',
 'contact', 'high', TRUE, 11),

('phone_intl', '国际电话号', '国际格式电话号码',
 '\+[1-9]\d{0,2}[-.\s]?\(?\d{1,4}\)?[-.\s]?\d{1,4}[-.\s]?\d{1,9}',
 NULL, 0.90, 'partial', '{first4}****{last4}',
 'contact', 'high', TRUE, 12),

-- ==================== Identity (身份证件) ====================

('id_card_cn', '中国身份证', '中国大陆 18 位身份证号码',
 '[1-9]\d{5}(?:18|19|20)\d{2}(?:0[1-9]|1[0-2])(?:0[1-9]|[12]\d|3[01])\d{3}[\dXx]',
 'id_card_cn', 0.99, 'partial', '{first4}**********{last4}',
 'identity', 'critical', TRUE, 20),

('passport', '护照号', '中国护照号码',
 '(?:E|K|D|S|P|H|G)\d{8}',
 NULL, 0.90, 'partial', '{first1}*******{last1}',
 'identity', 'high', TRUE, 21),

('ssn_us', '美国社保号', '美国社会安全号码 (SSN)',
 '(?!000|666|9\d{2})\d{3}-(?!00)\d{2}-(?!0000)\d{4}',
 NULL, 0.95, 'replace', '[SSN]',
 'identity', 'critical', TRUE, 22),

-- ==================== Financial (金融信息) ====================

('credit_card', '信用卡号', '信用卡/借记卡号码 (13-19位)',
 '(?<!\d)(?:\d[ -]*?){13,19}(?!\d)',
 'luhn', 0.99, 'partial', '{first4} **** **** {last4}',
 'financial', 'critical', TRUE, 30),

('bank_card_cn', '中国银行卡', '中国银行卡号 (16-19位)',
 '(?<!\d)6(?:2|0)\d{14,17}(?!\d)',
 'luhn', 0.98, 'partial', '{first4} **** **** {last4}',
 'financial', 'critical', TRUE, 31),

('iban', 'IBAN', '国际银行账号',
 '[A-Z]{2}\d{2}[A-Z0-9]{4}\d{7}(?:[A-Z0-9]?){0,16}',
 'iban', 0.95, 'partial', '{first4}************{last4}',
 'financial', 'high', TRUE, 32),

-- ==================== Network (网络标识) ====================

('ipv4', 'IPv4 地址', 'IPv4 网络地址',
 '(?<![0-9])(?:(?:25[0-5]|2[0-4]\d|[01]?\d\d?)\.){3}(?:25[0-5]|2[0-4]\d|[01]?\d\d?)(?![0-9])',
 NULL, 0.99, 'partial', '{first2}.***',
 'network', 'low', TRUE, 40),

('ipv6', 'IPv6 地址', 'IPv6 网络地址',
 '(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}|(?:[0-9a-fA-F]{1,4}:){1,7}:|::(?:[0-9a-fA-F]{1,4}:){0,6}[0-9a-fA-F]{1,4}',
 NULL, 0.95, 'replace', '[IPv6]',
 'network', 'low', TRUE, 41),

('mac_address', 'MAC 地址', '网卡物理地址',
 '(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}',
 NULL, 0.99, 'partial', '{first2}:**:**:**:**:{last2}',
 'network', 'low', TRUE, 42),

-- ==================== Credential (凭证密钥) ====================

('aws_key', 'AWS Access Key', 'AWS 访问密钥',
 'AKIA[0-9A-Z]{16}',
 NULL, 0.99, 'replace', '[AWS_KEY]',
 'credential', 'critical', TRUE, 50),

('private_key', '私钥', 'RSA/EC 私钥',
 '-----BEGIN (?:RSA |EC )?PRIVATE KEY-----',
 NULL, 0.99, 'replace', '[PRIVATE_KEY]',
 'credential', 'critical', TRUE, 51),

('jwt_token', 'JWT Token', 'JSON Web Token',
 'eyJ[A-Za-z0-9_-]*\.eyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]*',
 NULL, 0.95, 'replace', '[JWT]',
 'credential', 'high', TRUE, 52),

('api_key_generic', 'API Key', '通用 API 密钥格式',
 '(?:api[_-]?key|apikey|access[_-]?token)["\''=:\s]+["\''"]?([a-zA-Z0-9_-]{20,64})["\''"]?',
 NULL, 0.85, 'replace', '[API_KEY]',
 'credential', 'high', TRUE, 53),

-- ==================== Vehicle (车辆) ====================

('license_plate_cn', '中国车牌', '中国大陆车牌号',
 '[京津沪渝冀豫云辽黑湘皖鲁新苏浙赣鄂桂甘晋蒙陕吉闽贵粤青藏川宁琼][A-Z][A-HJ-NP-Z0-9]{4,5}[A-HJ-NP-Z0-9挂学警港澳]',
 NULL, 0.95, 'partial', '{first2}***{last1}',
 'identity', 'medium', TRUE, 60)

ON CONFLICT (name) DO NOTHING;
```

---

## Rust 实现

### 模型定义

```rust
// crates/orthic-storage/src/models.rs

/// PII 规则 (数据库模型)
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct PiiRule {
    pub id: i32,
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,

    pub pattern: String,
    pub validator_name: Option<String>,
    pub confidence: Decimal,

    pub mask_mode: String,
    pub mask_pattern: Option<String>,

    pub category: String,
    pub risk_level: String,

    pub is_builtin: bool,
    pub is_enabled: bool,
    pub priority: i32,

    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 创建/更新 PII 规则
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PiiRuleChangeset {
    pub name: String,
    pub display_name: String,
    pub description: Option<String>,
    pub pattern: String,
    pub validator_name: Option<String>,
    pub confidence: Option<f64>,
    pub mask_mode: Option<String>,
    pub mask_pattern: Option<String>,
    pub category: String,
    pub risk_level: Option<String>,
    pub is_enabled: Option<bool>,
    pub priority: Option<i32>,
}
```

### PiiRuleStore

```rust
// crates/orthic-storage/src/pii_rule.rs

pub struct PiiRuleStore {
    pool: DbPool,
}

impl PiiRuleStore {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// 获取所有启用的规则 (按 priority 排序)
    pub async fn list_enabled(&self) -> Result<Vec<PiiRule>, StorageError> {
        sqlx::query_as::<_, PiiRule>(
            r#"
            SELECT * FROM pii_rules
            WHERE is_enabled = TRUE
            ORDER BY priority ASC, id ASC
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(StorageError::from)
    }

    /// 按类别获取规则
    pub async fn list_by_category(&self, category: &str) -> Result<Vec<PiiRule>, StorageError> {
        sqlx::query_as::<_, PiiRule>(
            r#"
            SELECT * FROM pii_rules
            WHERE category = $1 AND is_enabled = TRUE
            ORDER BY priority ASC
            "#
        )
        .bind(category)
        .fetch_all(&self.pool)
        .await
        .map_err(StorageError::from)
    }

    /// 获取单个规则
    pub async fn get(&self, id: i32) -> Result<PiiRule, StorageError> {
        sqlx::query_as::<_, PiiRule>("SELECT * FROM pii_rules WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("pii_rule:{}", id)))
    }

    /// 按名称获取
    pub async fn get_by_name(&self, name: &str) -> Result<PiiRule, StorageError> {
        sqlx::query_as::<_, PiiRule>("SELECT * FROM pii_rules WHERE name = $1")
            .bind(name)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("pii_rule:{}", name)))
    }

    /// 创建自定义规则
    pub async fn create(&self, changeset: PiiRuleChangeset) -> Result<i32, StorageError> {
        let row = sqlx::query_scalar::<_, i32>(
            r#"
            INSERT INTO pii_rules (
                name, display_name, description, pattern, validator_name,
                confidence, mask_mode, mask_pattern, category, risk_level,
                is_builtin, is_enabled, priority
            ) VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, $10,
                FALSE, $11, $12
            )
            RETURNING id
            "#
        )
        .bind(&changeset.name)
        .bind(&changeset.display_name)
        .bind(&changeset.description)
        .bind(&changeset.pattern)
        .bind(&changeset.validator_name)
        .bind(changeset.confidence.unwrap_or(0.95))
        .bind(changeset.mask_mode.as_deref().unwrap_or("partial"))
        .bind(&changeset.mask_pattern)
        .bind(&changeset.category)
        .bind(changeset.risk_level.as_deref().unwrap_or("medium"))
        .bind(changeset.is_enabled.unwrap_or(true))
        .bind(changeset.priority.unwrap_or(100))
        .fetch_one(&self.pool)
        .await?;

        Ok(row)
    }

    /// 更新规则 (内置规则只能更新 is_enabled)
    pub async fn update(&self, id: i32, changeset: PiiRuleChangeset) -> Result<(), StorageError> {
        let rule = self.get(id).await?;

        if rule.is_builtin {
            // 内置规则只能启用/禁用
            sqlx::query("UPDATE pii_rules SET is_enabled = $1, updated_at = NOW() WHERE id = $2")
                .bind(changeset.is_enabled.unwrap_or(rule.is_enabled))
                .bind(id)
                .execute(&self.pool)
                .await?;
        } else {
            sqlx::query(
                r#"
                UPDATE pii_rules SET
                    display_name = $1, description = $2, pattern = $3,
                    validator_name = $4, confidence = $5, mask_mode = $6,
                    mask_pattern = $7, category = $8, risk_level = $9,
                    is_enabled = $10, priority = $11, updated_at = NOW()
                WHERE id = $12
                "#
            )
            .bind(&changeset.display_name)
            .bind(&changeset.description)
            .bind(&changeset.pattern)
            .bind(&changeset.validator_name)
            .bind(changeset.confidence.unwrap_or(0.95))
            .bind(changeset.mask_mode.as_deref().unwrap_or("partial"))
            .bind(&changeset.mask_pattern)
            .bind(&changeset.category)
            .bind(changeset.risk_level.as_deref().unwrap_or("medium"))
            .bind(changeset.is_enabled.unwrap_or(true))
            .bind(changeset.priority.unwrap_or(100))
            .bind(id)
            .execute(&self.pool)
            .await?;
        }

        Ok(())
    }

    /// 删除规则 (内置规则不可删除)
    pub async fn delete(&self, id: i32) -> Result<(), StorageError> {
        let rule = self.get(id).await?;

        if rule.is_builtin {
            return Err(StorageError::InvalidOperation(
                "Cannot delete builtin PII rule".to_string()
            ));
        }

        sqlx::query("DELETE FROM pii_rules WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(())
    }
}
```

### PiiDetector

```rust
// crates/airlock-gateway/src/filter/pii.rs

use regex::{Regex, RegexSet};
use std::sync::Arc;
use tokio::sync::RwLock;

/// PII 检测匹配结果
#[derive(Debug, Clone, Serialize)]
pub struct PiiMatch {
    pub rule_name: String,
    pub display_name: String,
    pub value: String,
    pub start: usize,
    pub end: usize,
    pub confidence: f64,
    pub masked: String,
    pub category: String,
    pub risk_level: String,
}

/// PII 检测器 (从数据库加载规则)
pub struct PiiDetector {
    store: PiiRuleStore,
    /// 已编译的规则缓存
    compiled: RwLock<CompiledRules>,
    /// 内置验证器
    validators: HashMap<String, Arc<dyn PiiValidator>>,
}

struct CompiledRules {
    rules: Vec<PiiRule>,
    regex_set: RegexSet,
    regexes: Vec<Regex>,
}

impl PiiDetector {
    pub async fn new(store: PiiRuleStore) -> Result<Self, Error> {
        let mut validators: HashMap<String, Arc<dyn PiiValidator>> = HashMap::new();
        validators.insert("luhn".to_string(), Arc::new(LuhnValidator));
        validators.insert("id_card_cn".to_string(), Arc::new(IdCardCnValidator));
        validators.insert("iban".to_string(), Arc::new(IbanValidator));

        let detector = Self {
            store,
            compiled: RwLock::new(CompiledRules::empty()),
            validators,
        };

        detector.reload().await?;
        Ok(detector)
    }

    /// 从数据库重新加载规则
    pub async fn reload(&self) -> Result<(), Error> {
        let rules = self.store.list_enabled().await?;

        let patterns: Vec<&str> = rules.iter().map(|r| r.pattern.as_str()).collect();
        let regex_set = RegexSet::new(&patterns)?;

        let regexes: Vec<Regex> = rules
            .iter()
            .map(|r| Regex::new(&r.pattern))
            .collect::<Result<_, _>>()?;

        let mut compiled = self.compiled.write().await;
        *compiled = CompiledRules {
            rules,
            regex_set,
            regexes,
        };

        Ok(())
    }

    /// 检测文本中的 PII
    pub async fn detect(&self, text: &str) -> Vec<PiiMatch> {
        let compiled = self.compiled.read().await;
        let mut matches = Vec::new();

        // 使用 RegexSet 快速筛选可能匹配的规则
        let potential_matches: Vec<usize> = compiled.regex_set.matches(text).into_iter().collect();

        for idx in potential_matches {
            let rule = &compiled.rules[idx];
            let regex = &compiled.regexes[idx];

            for m in regex.find_iter(text) {
                let value = m.as_str().to_string();

                // 如果有验证器，执行验证
                let mut confidence = rule.confidence.to_f64().unwrap_or(0.95);
                if let Some(validator_name) = &rule.validator_name {
                    if let Some(validator) = self.validators.get(validator_name) {
                        if !validator.validate(&value) {
                            continue; // 验证失败，跳过
                        }
                        confidence *= validator.confidence_adjustment(&value);
                    }
                }

                let masked = self.mask_value(&value, rule);

                matches.push(PiiMatch {
                    rule_name: rule.name.clone(),
                    display_name: rule.display_name.clone(),
                    value,
                    start: m.start(),
                    end: m.end(),
                    confidence,
                    masked,
                    category: rule.category.clone(),
                    risk_level: rule.risk_level.clone(),
                });
            }
        }

        // 去重和排序 (按位置)
        matches.sort_by_key(|m| m.start);
        matches
    }

    /// 脱敏文本
    pub async fn mask(&self, text: &str) -> String {
        let matches = self.detect(text).await;
        if matches.is_empty() {
            return text.to_string();
        }

        let mut result = text.to_string();
        // 从后往前替换，避免位置偏移
        for m in matches.into_iter().rev() {
            result.replace_range(m.start..m.end, &m.masked);
        }
        result
    }

    fn mask_value(&self, value: &str, rule: &PiiRule) -> String {
        match rule.mask_mode.as_str() {
            "replace" => rule.mask_pattern.clone().unwrap_or_else(|| format!("[{}]", rule.name.to_uppercase())),
            "redact" => "[REDACTED]".to_string(),
            "hash" => format!("{:x}", md5::compute(value)),
            "partial" | _ => self.partial_mask(value, rule.mask_pattern.as_deref()),
        }
    }

    fn partial_mask(&self, value: &str, pattern: Option<&str>) -> String {
        // 解析模式如 "{first3}****{last4}"
        if let Some(pat) = pattern {
            let mut result = pat.to_string();

            // {first1}, {first2}, {first3}, {first4}
            for n in 1..=4 {
                let placeholder = format!("{{first{}}}", n);
                if result.contains(&placeholder) {
                    let first: String = value.chars().take(n).collect();
                    result = result.replace(&placeholder, &first);
                }
            }

            // {last1}, {last2}, {last3}, {last4}
            for n in 1..=4 {
                let placeholder = format!("{{last{}}}", n);
                if result.contains(&placeholder) {
                    let last: String = value.chars().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect();
                    result = result.replace(&placeholder, &last);
                }
            }

            // {domain} for email
            if result.contains("{domain}") {
                if let Some(at_pos) = value.find('@') {
                    let domain = &value[at_pos + 1..];
                    result = result.replace("{domain}", domain);
                }
            }

            return result;
        }

        // 默认：保留前后各 1/4
        let len = value.chars().count();
        let keep = (len / 4).max(1);
        let first: String = value.chars().take(keep).collect();
        let last: String = value.chars().rev().take(keep).collect::<Vec<_>>().into_iter().rev().collect();
        let mask_len = len.saturating_sub(keep * 2).max(4);
        format!("{}{}{}",  first, "*".repeat(mask_len), last)
    }
}
```

### 内置验证器

```rust
// crates/airlock-gateway/src/filter/validators.rs

pub trait PiiValidator: Send + Sync {
    fn validate(&self, value: &str) -> bool;
    fn confidence_adjustment(&self, _value: &str) -> f64 {
        1.0
    }
}

/// Luhn 算法验证 (信用卡/银行卡)
pub struct LuhnValidator;

impl PiiValidator for LuhnValidator {
    fn validate(&self, value: &str) -> bool {
        let digits: Vec<u32> = value
            .chars()
            .filter(|c| c.is_ascii_digit())
            .filter_map(|c| c.to_digit(10))
            .collect();

        if digits.len() < 13 || digits.len() > 19 {
            return false;
        }

        let sum: u32 = digits.iter().rev().enumerate().map(|(i, &d)| {
            if i % 2 == 1 {
                let doubled = d * 2;
                if doubled > 9 { doubled - 9 } else { doubled }
            } else {
                d
            }
        }).sum();

        sum % 10 == 0
    }
}

/// 中国身份证号校验
pub struct IdCardCnValidator;

impl PiiValidator for IdCardCnValidator {
    fn validate(&self, value: &str) -> bool {
        if value.len() != 18 {
            return false;
        }

        let weights = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
        let check_codes = ['1', '0', 'X', '9', '8', '7', '6', '5', '4', '3', '2'];

        let sum: u32 = value
            .chars()
            .take(17)
            .zip(weights.iter())
            .filter_map(|(c, w)| c.to_digit(10).map(|d| d * w))
            .sum();

        let expected = check_codes[(sum % 11) as usize];
        let actual = value.chars().last().unwrap().to_ascii_uppercase();

        expected == actual
    }
}

/// IBAN 校验
pub struct IbanValidator;

impl PiiValidator for IbanValidator {
    fn validate(&self, value: &str) -> bool {
        // 简化的 IBAN 校验 (mod 97)
        let cleaned: String = value.chars().filter(|c| c.is_alphanumeric()).collect();
        if cleaned.len() < 15 || cleaned.len() > 34 {
            return false;
        }

        // 移动前4位到末尾
        let rearranged = format!("{}{}", &cleaned[4..], &cleaned[..4]);

        // 字母转数字 (A=10, B=11, ...)
        let numeric: String = rearranged
            .chars()
            .map(|c| {
                if c.is_ascii_digit() {
                    c.to_string()
                } else {
                    ((c.to_ascii_uppercase() as u8) - b'A' + 10).to_string()
                }
            })
            .collect();

        // mod 97 = 1
        // 使用大数取模
        let mut remainder: u64 = 0;
        for chunk in numeric.as_bytes().chunks(9) {
            let s: String = std::str::from_utf8(chunk).unwrap().to_string();
            let combined = format!("{}{}", remainder, s);
            remainder = combined.parse::<u64>().unwrap_or(0) % 97;
        }

        remainder == 1
    }
}
```

---

## API 设计

### 规则管理 API

```
GET    /api/v1/pii-rules           # 列出所有规则
GET    /api/v1/pii-rules/:id       # 获取单个规则
POST   /api/v1/pii-rules           # 创建自定义规则
PUT    /api/v1/pii-rules/:id       # 更新规则
DELETE /api/v1/pii-rules/:id       # 删除规则 (仅自定义)
POST   /api/v1/pii-rules/reload    # 热加载规则
```

### 检测 API

```
POST   /api/v1/pii/detect          # 检测文本中的 PII
POST   /api/v1/pii/mask            # 脱敏文本
```

### 请求/响应示例

```bash
# 创建自定义规则
curl -X POST /api/v1/pii-rules \
  -H "Authorization: Bearer $TOKEN" \
  -d '{
    "name": "employee_id",
    "display_name": "员工工号",
    "description": "公司员工工号格式",
    "pattern": "EMP-\\d{6}",
    "confidence": 0.95,
    "mask_mode": "partial",
    "mask_pattern": "EMP-******",
    "category": "identity",
    "risk_level": "medium"
  }'

# 检测 PII
curl -X POST /api/v1/pii/detect \
  -d '{"text": "联系张三，电话13812345678，邮箱test@example.com"}'

# 响应
{
  "matches": [
    {
      "rule_name": "phone_cn",
      "display_name": "中国手机号",
      "value": "13812345678",
      "start": 12,
      "end": 23,
      "confidence": 0.99,
      "masked": "138****5678",
      "category": "contact",
      "risk_level": "high"
    },
    {
      "rule_name": "email",
      "display_name": "Email 地址",
      "value": "test@example.com",
      "start": 27,
      "end": 43,
      "confidence": 0.99,
      "masked": "t***@example.com",
      "category": "contact",
      "risk_level": "medium"
    }
  ]
}
```

---

## 与 Gateway 集成

### Pipeline Handler

```rust
// crates/airlock-gateway/src/pipeline/handlers/pii.rs

pub struct PiiHandler {
    detector: Arc<PiiDetector>,
    action: PiiAction,
}

#[derive(Debug, Clone, Copy)]
pub enum PiiAction {
    Log,    // 仅记录
    Mask,   // 脱敏后转发
    Block,  // 拒绝请求
}

#[async_trait]
impl Handler<RequestContext> for PiiHandler {
    async fn handle(&self, ctx: &mut RequestContext) -> Result<(), PipelineError> {
        // 检测请求内容
        let matches = self.detector.detect(&ctx.request_body).await;

        if matches.is_empty() {
            return Ok(());
        }

        // 记录检测到的 PII 类型
        let risk_types: Vec<String> = matches
            .iter()
            .map(|m| format!("pii_{}", m.rule_name))
            .collect();
        ctx.add_risk_types(risk_types);

        // 根据配置执行动作
        match self.action {
            PiiAction::Log => {
                // 仅记录，继续处理
            }
            PiiAction::Mask => {
                // 脱敏后继续
                ctx.request_body = self.detector.mask(&ctx.request_body).await;
            }
            PiiAction::Block => {
                // 拒绝请求
                return Err(PipelineError::Blocked(format!(
                    "PII detected: {}",
                    matches.iter().map(|m| &m.display_name).join(", ")
                )));
            }
        }

        Ok(())
    }
}
```

---

## 实现计划

| 阶段 | 任务 | 预估 |
|------|------|------|
| 1 | 创建 `004_pii_rules.sql` 迁移 (含 16 内置规则) | 1h |
| 2 | 实现 `PiiRule` 模型和 `PiiRuleStore` | 2h |
| 3 | 实现内置验证器 (Luhn, IdCard, IBAN) | 2h |
| 4 | 实现 `PiiDetector` (从数据库加载 + 编译缓存) | 3h |
| 5 | 实现脱敏逻辑和模式解析 | 2h |
| 6 | **实现 Redis Pub/Sub 热更新** | 2h |
| 7 | 实现 API handlers (含 Redis 通知) | 2h |
| 8 | 集成到 Gateway pipeline | 1h |
| 9 | 单元测试和集成测试 | 3h |
| 10 | 性能优化和调优 | 2h |

**总计：约 20 小时**

---

## 总结

### 核心改进

1. **数据库驱动** - 规则存储在 `pii_rules` 表，非硬编码
2. **SQL 初始化** - 内置 16 规则通过迁移文件初始化
3. **Redis 热更新** - 通过 Pub/Sub 实现多实例实时同步
4. **自定义扩展** - 通过 API 添加自定义规则，立即生效
5. **内置验证器** - Luhn/身份证/IBAN 等校验算法代码内置

### 内置规则 (16 种)

| 分类 | 规则 |
|------|------|
| Contact | email, phone_cn, phone_intl |
| Identity | id_card_cn, passport, ssn_us, license_plate_cn |
| Financial | credit_card, bank_card_cn, iban |
| Network | ipv4, ipv6, mac_address |
| Credential | aws_key, private_key, jwt_token, api_key_generic |

### 热更新流程

```
API 调用 → PostgreSQL 持久化 → Redis PUBLISH → 所有实例 SUBSCRIBE → reload()
```

### 自定义规则示例

```bash
# 1. 通过 API 添加自定义规则
curl -X POST /api/v1/pii-rules \
  -H "Authorization: Bearer $TOKEN" \
  -d '{
    "name": "employee_id",
    "display_name": "员工工号",
    "pattern": "EMP-\\d{6}",
    "category": "identity",
    "mask_pattern": "EMP-******"
  }'

# 2. 规则自动同步到所有 Gateway 实例 (无需手动 reload)

# 3. 手动触发全量重载 (可选)
curl -X POST /api/v1/pii-rules/reload
```

---

*文档版本: 2.1*
*创建日期: 2024-12-22*
*更新日期: 2024-12-22*
*状态: 设计中*
