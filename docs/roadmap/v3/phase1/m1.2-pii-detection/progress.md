# PII 检测开发进度

> Phase 1 / Milestone 1.2 / PII 检测与自定义扩展

## 当前状态: **✅ 全部完成**

---

## 进度追踪

### 已完成

| 任务 | 状态 | 备注 |
|------|------|------|
| 创建 `004_pii_rules.sql` 迁移文件 | ✅ | 16 条内置规则 |
| 实现 `PiiRule` 模型 | ✅ | `orthic-storage/src/models.rs` |
| 实现 `PiiRuleChangeset` (Builder 模式) | ✅ | 支持链式调用 |
| 实现 `PiiRuleStore` | ✅ | CRUD + 按类别查询 |
| 实现 `LuhnValidator` (信用卡) | ✅ | 13-19 位卡号校验 |
| 实现 `IdCardCnValidator` (身份证) | ✅ | 18 位 + 校验码 |
| 实现 `IbanValidator` (国际银行账号) | ✅ | mod 97 校验 |
| 实现 `PiiDetector` | ✅ | RegexSet + RwLock |
| 实现脱敏逻辑 | ✅ | partial/replace/redact/hash |
| 实现模式占位符解析 | ✅ | `{first3}`, `{last4}`, `{domain}` |
| 添加 `redis-reload` feature | ✅ | 可选的 Redis Pub/Sub |
| 实现轮询热更新 | ✅ | `spawn_polling_reload()` |
| 实现 Redis Pub/Sub 热更新 | ✅ | feature-gated |
| 添加 `FilterConfig` 配置 | ✅ | `orthic-config` |
| 重构 `FilterHandler` | ✅ | 使用 `PiiDetection` trait |
| 添加 PII 规则管理 API | ✅ | 6 个端点 |
| Gateway 集成 `PiiRuleStore` | ✅ | `ManagementApi` 构造 |
| 单元测试 | ✅ | 38 个测试通过 |

### 待完成

| 任务 | 状态 | 备注 |
|------|------|------|
| 性能基准测试 | ⏳ | criterion benchmarks (可选) |
| 集成测试 | ⏳ | 需要数据库环境 (可选) |

### 正则表达式修复

| 规则 | 原模式 | 修复后 | 原因 |
|------|--------|--------|------|
| phone_cn | `(?<!\d)1[3-9]\d{9}(?!\d)` | `\b1[3-9]\d{9}\b` | Rust regex 不支持 look-around |
| credit_card | `(?<!\d)(?:\d[ -]*?){13,19}(?!\d)` | `\b\d(?:[ -]*\d){12,18}\b` | 同上 |
| bank_card_cn | `(?<!\d)6[02]\d{14,17}(?!\d)` | `\b6[02]\d{14,17}\b` | 同上 |
| ipv4 | `(?<![0-9])...(?![0-9])` | `\b...\b` | 同上 |
| ssn_us | `(?!000\|666\|9\d{2})\d{3}...` | `\b\d{3}-\d{2}-\d{4}\b` | 同上 |

### 热更新集成 (已完成)

| 任务 | 状态 | 备注 |
|------|------|------|
| ManagementApi Redis 支持 | ✅ | `with_redis()`, `with_encryption_and_redis()` |
| API 发布 Redis 通知 | ✅ | create/update/delete 后自动 PUBLISH |
| Gateway 启动集成 | ✅ | main.rs 创建 PiiDetector |
| Redis Pub/Sub 热更新 | ✅ | `spawn_reload_listener()` (feature-gated) |
| Polling 热更新备选 | ✅ | `spawn_polling_reload()` (60s 间隔) |

### 热更新流程

```
API create/update/delete PII Rule
           │
           ▼
    ┌──────────────┐
    │  PostgreSQL  │  (持久化)
    │   pii_rules  │
    └──────┬───────┘
           │
           ▼
    ┌──────────────┐
    │    Redis     │  PUBLISH pii:reload
    │   Pub/Sub    │  {"action": "created", "rule_id": 1, ...}
    └──────┬───────┘
           │
     ┌─────┴─────┬─────────┐
     ▼           ▼         ▼
  ┌──────┐  ┌──────┐  ┌──────┐
  │ GW-1 │  │ GW-2 │  │ GW-N │  (SUBSCRIBE pii:reload)
  └──┬───┘  └──┬───┘  └──┬───┘
     │         │         │
     ▼         ▼         ▼
  reload()  reload()  reload()   (从 PostgreSQL 重新加载)
```

---

## 文件清单

### 新增文件

| 路径 | 说明 |
|------|------|
| `crates/orthic-storage/migrations/004_pii_rules.sql` | PII 规则表 + 16 条内置规则 |
| `crates/orthic-storage/src/pii_rule.rs` | PiiRuleStore 实现 |
| `crates/airlock-gateway/src/filter/validators.rs` | 内置验证器 (Luhn, IdCard, IBAN) |

### 修改文件

| 路径 | 变更 |
|------|------|
| `crates/orthic-storage/src/models.rs` | 添加 PiiRule, PiiRuleChangeset |
| `crates/orthic-storage/src/lib.rs` | 导出 PiiRuleStore |
| `crates/orthic-storage/src/error.rs` | 添加 InvalidOperation variant |
| `crates/orthic-storage/Cargo.toml` | 添加 rust_decimal 依赖 |
| `crates/orthic-config/src/lib.rs` | 添加 FilterConfig, PiiConfig |
| `crates/airlock-gateway/src/filter/pii.rs` | 重写为数据库驱动 |
| `crates/airlock-gateway/src/filter/mod.rs` | 导出新类型 |
| `crates/airlock-gateway/src/pipeline/handlers/filter.rs` | 使用 PiiDetection trait |
| `crates/airlock-gateway/src/api/handlers.rs` | 添加 PII rules API |
| `crates/airlock-gateway/src/api/types.rs` | 添加 PII API 类型 |
| `crates/airlock-gateway/src/gateway.rs` | 集成 PiiRuleStore |
| `crates/airlock-gateway/Cargo.toml` | 添加 redis-reload feature |

---

## API 端点

### PII 规则管理

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/api/v1/pii-rules` | 列出规则 |
| POST | `/api/v1/pii-rules` | 创建自定义规则 |
| GET | `/api/v1/pii-rules/{id}` | 获取规则详情 |
| PUT | `/api/v1/pii-rules/{id}` | 更新规则 |
| DELETE | `/api/v1/pii-rules/{id}` | 删除规则 (内置不可删) |
| POST | `/api/v1/pii-rules/reload` | 触发热加载 |

### 查询参数

- `GET /api/v1/pii-rules?category=contact` - 按类别过滤
- `GET /api/v1/pii-rules?include_disabled=true` - 包含禁用规则

---

## 配置

### orthic-config

```yaml
filter:
  pii:
    action: log_only          # disabled/log_only/block/mask
    reload_interval_secs: 60  # 轮询间隔
  injection_action: block     # 注入检测
  sensitive_action: disabled  # 敏感词过滤
```

### Cargo.toml

```toml
[features]
default = []
redis-reload = ["futures-util"]
```

---

## 内置规则 (16 种)

| 分类 | 规则名 | 验证器 |
|------|--------|--------|
| contact | email | - |
| contact | phone_cn | - |
| contact | phone_intl | - |
| identity | id_card_cn | id_card_cn |
| identity | passport | - |
| identity | ssn_us | - |
| identity | license_plate_cn | - |
| financial | credit_card | luhn |
| financial | bank_card_cn | luhn |
| financial | iban | iban |
| network | ipv4 | - |
| network | ipv6 | - |
| network | mac_address | - |
| credential | aws_key | - |
| credential | private_key | - |
| credential | jwt_token | - |

---

## 测试结果

```
running 38 tests
test filter::validators::tests::test_luhn_valid ... ok
test filter::validators::tests::test_luhn_invalid ... ok
test filter::validators::tests::test_id_card_cn_valid ... ok
test filter::validators::tests::test_id_card_cn_invalid ... ok
test filter::validators::tests::test_iban_valid ... ok
test filter::validators::tests::test_iban_invalid ... ok
test filter::pii::tests::test_partial_mask_with_pattern ... ok
test filter::pii::tests::test_partial_mask_phone ... ok
test filter::pii::tests::test_default_partial_mask ... ok
... (38 tests passed)
```

---

## 使用示例

### 创建自定义规则

```bash
curl -X POST /api/v1/pii-rules \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "name": "employee_id",
    "display_name": "员工工号",
    "pattern": "EMP-\\d{6}",
    "category": "identity",
    "mask_mode": "partial",
    "mask_pattern": "EMP-******"
  }'
```

### 列出所有启用规则

```bash
curl /api/v1/pii-rules -H "Authorization: Bearer $TOKEN"
```

### 按类别查询

```bash
curl "/api/v1/pii-rules?category=financial" -H "Authorization: Bearer $TOKEN"
```

---

## 验证结果

### 功能验证 (curl 测试)

```bash
# 1. 启动 Gateway (enterprise mode)
AIRLOCK_MODE=enterprise \
AIRLOCK_DATABASE__URL="postgres://localhost:5432/airlock" \
AIRLOCK_REDIS__URL="redis://localhost:6379" \
./target/release/airlock

# 日志输出:
# INFO PII rules loaded count=16
# INFO PII detector started with polling hot-reload

# 2. 创建自定义规则
curl -X POST http://localhost:8080/api/v1/pii-rules \
  -H "X-Owner-Id: test" -H "Content-Type: application/json" \
  -d '{"name": "test_rule", "pattern": "TEST-\\d{4}", "category": "identity"}'
# 日志: created PII rule rule_id=18 name=test_rule
# 日志: published PII reload notification action="created"

# 3. 热更新自动触发 (60秒轮询)
# 日志: PII rules updated at ..., reloading...
# 日志: PII rules loaded count=17
```

### 所有 API 端点验证通过

| 方法 | 路径 | 状态 |
|------|------|------|
| GET | `/api/v1/pii-rules` | ✅ 200 |
| POST | `/api/v1/pii-rules` | ✅ 201 |
| GET | `/api/v1/pii-rules/{id}` | ✅ 200 |
| PUT | `/api/v1/pii-rules/{id}` | ✅ 200 |
| DELETE | `/api/v1/pii-rules/{id}` | ✅ 204 |
| POST | `/api/v1/pii-rules/reload` | ✅ 200 |

---

## 下一步 (可选优化)

1. **性能测试** - 添加 criterion benchmarks
2. **集成测试** - 使用真实数据库的端到端测试
3. **启用 Redis Pub/Sub 热更新** - 编译时添加 `--features redis-reload`

---

*最后更新: 2025-12-22*
