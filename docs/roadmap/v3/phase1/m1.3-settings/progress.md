# orthic-settings 开发进度

> Phase 1 / Milestone 1.3 / 数据库驱动的 Settings 配置系统

## 当前状态: **✅ PII 集成完成 + 端点级配置**

---

## 进度追踪

### 设计阶段 (已完成)

| 任务 | 状态 | 备注 |
|------|------|------|
| 数据模型设计 | ✅ | 3 表: definitions, values, audit_log |
| 作用域层级设计 | ✅ | **Global → Tenant (简洁 2 层)** |
| Rust API 设计 | ✅ | SettingsStore trait, Settings struct |
| 缓存机制设计 | ✅ | RwLock + TTL |
| 热更新机制设计 | ✅ | Redis Pub/Sub + Polling |
| 内置配置项定义 | ✅ | 4 分类, 17 配置项 |
| 业界调研 | ✅ | Apollo, etcd, AWS AppConfig, LaunchDarkly, OpenFeature |
| 复杂场景方案 | ✅ | API Key 配额 + Feature Flags |

### 开发阶段 (已完成)

| 任务 | 状态 | 备注 |
|------|------|------|
| 创建 crate 骨架 | ✅ | `crates/orthic-settings/` |
| 实现核心类型 | ✅ | `types.rs`: Scope, SettingValue, SettingDefinition, ValueType |
| 实现错误类型 | ✅ | `error.rs`: SettingsError with error codes |
| 实现 SettingsStore trait | ✅ | `store.rs`: trait + SettingsStoreExt helpers |
| 实现 PostgreSQL Store | ✅ | `pg_store.rs`: CRUD + 分层合并 |
| 实现内存缓存 | ✅ | `cache.rs`: CachedSettingsStore + CacheStats |
| 实现热更新订阅 | ✅ | `subscriber.rs`: SettingsReloader |
| 添加 Redis feature | ✅ | feature-gated Redis Pub/Sub |
| 创建迁移脚本 | ✅ | `005_settings.sql` |
| 单元测试 | ✅ | 19 unit tests + 5 doc tests |

### 集成阶段 (已完成)

| 任务 | 状态 | 备注 |
|------|------|------|
| Gateway 集成 | ✅ | GatewayService + ManagementApi |
| API 端点 | ✅ | `/api/v1/settings/*` 完整 CRUD |
| 集成测试 | ✅ | 16 个用户故事测试 |
| HTTP API 测试 | ✅ | 所有端点已验证 |
| PII 集成 | ✅ | 动态读取 `pii.action` 配置 |
| Endpoint pii_action | ✅ | 端点级 PII 配置覆盖 |
| PiiDetector 完整链路 | ✅ | main→GatewayService→Hooks→Pipeline→Filter |

---

## 已创建/修改文件

| 文件 | 说明 |
|------|------|
| `crates/orthic-settings/Cargo.toml` | 依赖配置 (sqlx, serde, tokio, redis可选) |
| `crates/orthic-settings/src/lib.rs` | 公共 API 导出 |
| `crates/orthic-settings/src/types.rs` | 核心类型定义 |
| `crates/orthic-settings/src/error.rs` | 错误类型和错误码 |
| `crates/orthic-settings/src/store.rs` | SettingsStore trait |
| `crates/orthic-settings/src/pg_store.rs` | PostgreSQL 实现 |
| `crates/orthic-settings/src/cache.rs` | 内存缓存层 |
| `crates/orthic-settings/src/subscriber.rs` | 热更新机制 |
| `crates/orthic-storage/migrations/005_settings.sql` | 数据库迁移 |
| `crates/airlock-gateway/Cargo.toml` | 添加 orthic-settings 依赖 |
| `crates/airlock-gateway/src/api/types.rs` | Settings API 类型 |
| `crates/airlock-gateway/src/api/handlers.rs` | Settings API 处理器 |
| `crates/airlock-gateway/src/gateway.rs` | 集成 settings store |
| `crates/airlock-gateway/src/main.rs` | 初始化 CachedSettingsStore |
| `crates/airlock-gateway/tests/settings_test.rs` | 集成测试 |
| `crates/airlock-gateway/src/hooks.rs` | EnterpriseHooks 传递 settings |
| `crates/airlock-gateway/src/pipeline/mod.rs` | 导出 SettingsStoreType |
| `crates/airlock-gateway/src/pipeline/pipeline_processor.rs` | PipelineProcessor 集成 settings |
| `crates/airlock-gateway/src/pipeline/handlers/filter.rs` | FilterHandler 动态读取 pii.action |

---

## Settings API 端点

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/api/v1/settings/definitions` | 列出所有设置定义 |
| GET | `/api/v1/settings/definitions/{key}` | 获取单个定义 |
| GET | `/api/v1/settings/values?key=xxx&scope=...` | 获取设置值 (支持继承) |
| PUT | `/api/v1/settings/values?key=xxx&scope=...` | 设置值 |
| DELETE | `/api/v1/settings/values?key=xxx&scope=...` | 删除值 |
| GET | `/api/v1/settings/values/source?key=xxx&scope=...` | 获取值及继承链 |
| POST | `/api/v1/settings/batch?scope=...` | 批量获取设置 |
| GET | `/api/v1/settings/audit?key=xxx&limit=N` | 查询审计日志 |

---

## 测试结果

### 单元测试 (orthic-settings)

```
running 19 tests
test cache::tests::test_cache_config ... ok
test cache::tests::test_cache_entry_expiration ... ok
test cache::tests::test_cache_stats ... ok
test cache::tests::test_cache_key ... ok
test error::tests::test_error_codes ... ok
test error::tests::test_error_display ... ok
test pg_store::tests::test_change_action ... ok
test pg_store::tests::test_scope_chain ... ok
test store::tests::test_list_options ... ok
test store::tests::test_set_options ... ok
test subscriber::tests::test_reloader_config ... ok
test tests::test_scope_chain ... ok
test tests::test_scope_display ... ok
test tests::test_setting_value_from ... ok
test types::tests::test_scope_chain ... ok
test types::tests::test_scope_from_db ... ok
test types::tests::test_setting_value_conversions ... ok
test types::tests::test_setting_value_type_matching ... ok
test types::tests::test_value_type_parsing ... ok

test result: ok. 19 passed; 0 failed; 0 ignored
```

### 集成测试 (airlock-gateway)

```
running 16 tests
test us1_list_definitions::test_list_all_definitions ... ok
test us1_list_definitions::test_list_definitions_by_category ... ok
test us2_get_definition::test_get_definition_by_key ... ok
test us2_get_definition::test_get_definition_not_found ... ok
test us3_set_setting::test_set_tenant_setting ... ok
test us3_set_setting::test_set_invalid_enum_value ... ok
test us3_set_setting::test_set_at_disallowed_scope ... ok
test us4_get_with_inheritance::test_get_merged_uses_default ... ok
test us4_get_with_inheritance::test_tenant_override_precedence ... ok
test us5_inheritance_chain::test_get_with_source ... ok
test us6_delete_setting::test_delete_tenant_override ... ok
test us6_delete_setting::test_delete_non_existent ... ok
test us7_batch_get::test_batch_get_settings ... ok
test us8_audit_log::test_audit_log_records_changes ... ok
test us8_audit_log::test_audit_log_records_delete ... ok
test performance::test_cache_performance ... ok

test result: ok. 16 passed; 0 failed; 0 ignored
```

### HTTP API 测试

| 测试 | 结果 |
|------|------|
| 列出所有定义 | ✅ 返回 17 个定义 |
| 获取单个定义 | ✅ 返回 pii.action 定义 |
| 获取默认值 | ✅ 返回 "log_only" |
| 设置值 | ✅ 设置为 "block" |
| 获取设置后的值 | ✅ 返回 "block" |
| 获取继承链 | ✅ 显示 tenant→global 继承链 |
| 批量获取 | ✅ 返回多个设置值 |
| 删除值 | ✅ 删除成功 |
| 验证删除 | ✅ 恢复为默认值 |
| 无效枚举值 | ✅ 返回 400 + 具体错误 |
| 不允许的 scope | ✅ 返回 400 + 具体错误 |
| 查询审计日志 | ✅ 返回变更记录 |

---

## 技术要点

### 1. 分层覆盖算法 (2 层)

```rust
async fn get_merged(&self, key: &str, scope: &Scope) -> Result<SettingValue> {
    // 构建作用域链: Tenant → Global (最多 2 层)
    let chain = scope.chain();

    // 从高优先级到低优先级查找
    for s in chain {
        if let Some(value) = self.get_raw(key, &s).await? {
            return Ok(value);
        }
    }

    // 返回默认值
    self.get_definition(key).await?
        .map(|def| def.default_value)
        .ok_or(SettingsError::NotFound(key.to_string()))
}
```

### 2. 缓存统计 (可观测性)

```rust
pub struct CacheStats {
    pub hits: AtomicU64,
    pub misses: AtomicU64,
    pub size: AtomicU64,
    pub evictions: AtomicU64,
    pub invalidations: AtomicU64,
}

impl CacheStats {
    pub fn hit_rate(&self) -> f64 {
        let hits = self.hits.load(Ordering::Relaxed);
        let misses = self.misses.load(Ordering::Relaxed);
        let total = hits + misses;
        if total == 0 { 0.0 } else { (hits as f64 / total as f64) * 100.0 }
    }
}
```

### 3. 热更新机制

```rust
// Polling 模式 (默认)
let reloader = Arc::new(SettingsReloader::new(
    cached_store.clone(),
    ReloaderConfig::with_polling_interval(Duration::from_secs(60)),
));
reloader.clone().spawn_polling();

// Redis Pub/Sub 模式 (可选)
#[cfg(feature = "redis")]
reloader.clone().spawn_redis_listener(redis_client);
```

### 4. PII 配置动态读取

```rust
/// FilterHandler 动态读取 pii.action
async fn effective_pii_mode(&self, ctx: &PipelineContext) -> Option<FilterMode> {
    // 从 settings 读取 (如果可用)
    if let Some(settings) = &self.settings {
        if let Some(auth) = ctx.auth() {
            let tenant_id = &auth.api_key.owner_id;
            let scope = Scope::Tenant(tenant_id.clone());

            // 读取 pii.action 设置，默认 "log_only"
            let action: String = settings
                .get_or("pii.action", &scope, "log_only".to_string())
                .await;

            // 转换为 FilterMode
            match FilterMode::from_settings_value(&action) {
                Some(mode) if mode.is_disabled() => return None,
                Some(mode) => return Some(mode),
                None => { /* 回退到静态配置 */ }
            }
        }
    }
    // 回退到静态配置
    self.config.pii_mode
}
```

**支持的 pii.action 值:**
- `block` - 阻止请求
- `mask` - 脱敏处理
- `log_only` - 仅记录 (默认)
- `disabled` - 禁用检测

### 5. PII 配置优先级 (3 层)

```
endpoint.pii_action > settings["pii.action"] > config.pii_mode
     (端点级)             (租户级)           (静态配置)
```

1. **endpoint.pii_action** - 最高优先级，直接在 endpoint 表设置
2. **settings["pii.action"]** - 租户级设置 (organization_id 优先于 owner_id)
3. **config.pii_mode** - 静态配置默认值

### 6. PiiDetector 完整链路

修复了 PiiDetector 未正确传递的问题。依赖注入链路:

```
main.rs
  └── PiiDetector::new(pii_rule_store)
        │
        ▼
GatewayService::with_all_options(..., pii_detector)
  └── EnterpriseHooks::with_all_options(..., pii_detector)
        └── PipelineProcessor::with_all_options(..., pii_detector)
              └── FilterHandler::with_full_config(..., pii_detector)
```

**修改的文件:**
- `main.rs`: 捕获 `Arc<dyn PiiDetection>` 并传递给 GatewayService
- `gateway.rs`: 添加 `pii_detector` 参数到 `with_all_options`
- `hooks.rs`: 添加 `pii_detector` 参数并传递给 PipelineProcessor

**测试验证:**
```bash
# 无 PII 请求 - 成功
curl -X POST http://localhost:8080/v1/chat/completions \
  -d '{"messages":[{"role":"user","content":"Hi"}]}'
# → {"choices":[...]}

# 包含 email 的请求 - 被阻止
curl -X POST http://localhost:8080/v1/chat/completions \
  -d '{"messages":[{"role":"user","content":"My email is john@example.com"}]}'
# → {"error":{"code":1010002,"message":"Request blocked: PII detected"}}

# 服务器日志确认
# PII detected pii_types=["email"] count=1 mode=Block
```

---

## 使用示例

```rust
use orthic_settings::{
    PgSettingsStore, CachedSettingsStore, SettingsReloader,
    CacheConfig, ReloaderConfig,
    Scope, SettingValue, SetOptions, SettingsStoreExt,
};
use sqlx::PgPool;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. 创建存储层
    let pool = PgPool::connect("postgres://localhost/mydb").await?;
    let pg_store = PgSettingsStore::new(pool);
    let cached_store = Arc::new(CachedSettingsStore::new(pg_store, CacheConfig::default()));

    // 2. 启动热更新
    let reloader = Arc::new(SettingsReloader::new(
        cached_store.clone(),
        ReloaderConfig::default(),
    ));
    reloader.clone().spawn_polling();

    // 3. 读取配置 (带作用域继承)
    let pii_action: String = cached_store
        .get("pii.action", &Scope::Tenant("acme".into()))
        .await?;
    println!("PII Action: {}", pii_action);

    // 4. 写入配置 (带审计)
    cached_store.set(
        "pii.action",
        &Scope::Tenant("acme".into()),
        SettingValue::String("mask".into()),
        SetOptions::with_actor("admin"),
    ).await?;

    // 5. 查看缓存统计
    let stats = cached_store.stats().snapshot();
    println!("Cache hit rate: {:.1}%", stats.hit_rate());

    Ok(())
}
```

---

## 下一步

1. ~~**PII 集成** - 在 PiiDetector 中读取 `pii.action` 配置控制检测行为~~ ✅ 已完成
2. ~~**Endpoint pii_action** - 端点级 PII 配置覆盖~~ ✅ 已完成
3. ~~**PiiDetector 链路修复** - 完整依赖注入链路~~ ✅ 已完成
4. **Quota 集成** - 读取 `quota.*` 配置控制默认限额
5. **Filter 扩展** - 支持 `filter.injection_action` 和 `filter.sensitive_action` 动态配置
6. **UI 集成** - 前端 Settings 管理界面

---

*最后更新: 2025-12-23*
