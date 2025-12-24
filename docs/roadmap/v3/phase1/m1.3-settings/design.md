# orthic-settings 技术设计文档

> 通用的数据库驱动配置系统，支持热更新、多租户、简洁分层

## 概述

`orthic-settings` 是一个独立的 Rust crate，提供：

- **数据库持久化** - 配置存储在 PostgreSQL
- **热更新** - Redis Pub/Sub 或轮询方式实时同步
- **简洁分层** - Global → Tenant 两级优先级 (避免过度复杂)
- **类型安全** - 泛型 API，编译时类型检查
- **变更审计** - 完整的修改历史记录
- **Schema 验证** - JSON Schema 验证复杂配置

## 设计原则

基于真实场景分析，我们采用 **2 层 + Feature Flags** 的简化方案：

| 机制 | 职责 | 示例 |
|------|------|------|
| **Settings** | 平台/租户级配置 (2 层) | PII 策略、默认配额、安全设置 |
| **API Key** | 资源级配额控制 | 团队配额、项目限制 |
| **Feature Flags** | 动态实验 | A/B 测试、灰度发布、用户分群 |

### 为什么是 2 层而不是 4 层？

| 问题 | 4 层 (Global→Org→Team→User) | 2 层 (Global→Tenant) |
|------|------------------------------|----------------------|
| 查询复杂度 | 最多 4 次查询 | 最多 2 次查询 |
| 缓存失效 | 复杂的级联失效 | 简单的二级失效 |
| 调试难度 | 难以追踪值来源 | 来源清晰 |
| 认知负担 | 用户需理解复杂继承 | 直观易懂 |

**复杂场景处理**:
- 团队/项目配额 → API Key 的 `quota` 字段
- 用户级 A/B 测试 → Feature Flags + Targeting Rules
- 个人偏好 → 请求参数或 API Key 元数据

---

## User Stories (使用场景详解)

> 以下 User Story 帮助开发者理解何时使用 Settings，何时使用其他机制

### Story 1: PII 检测策略 (典型的 Settings 场景)

**背景**: 金融公司 Acme Corp 需要对所有 LLM 请求进行 PII 检测，如果发现敏感信息则脱敏处理。而创业公司 TechStart 只需要记录日志，不阻止请求。

**需求分析**:
- 这是**租户级别**的安全策略
- 影响租户下**所有** API Key 和用户
- 不需要更细粒度的控制

**解决方案**: 使用 Settings 的 2 层覆盖

```
平台默认 (Global):     pii.action = "log_only"   # 仅记录
     ↓
Acme Corp (Tenant):    pii.action = "mask"       # 覆盖为脱敏
TechStart (Tenant):    (未设置，继承 Global)       # 使用 log_only
```

**代码实现**:

```rust
// Gateway 处理请求时
async fn process_request(req: Request, ctx: &Context) -> Result<Response> {
    // 获取租户的 PII 策略 (自动合并: Tenant → Global → Default)
    let pii_action: String = settings
        .get("pii.action", &Scope::Tenant(ctx.tenant_id.clone()))
        .await
        .unwrap_or_else(|_| "log_only".to_string());

    // 根据策略处理
    match pii_action.as_str() {
        "disabled" => { /* 跳过检测 */ }
        "log_only" => {
            let matches = pii_detector.detect(&req.body).await;
            if !matches.is_empty() {
                info_!(pii_detected = true, count = matches.len());
            }
        }
        "mask" => {
            req.body = pii_detector.mask(&req.body).await;
        }
        "block" => {
            let matches = pii_detector.detect(&req.body).await;
            if !matches.is_empty() {
                return Err(Error::PiiDetected(matches));
            }
        }
        _ => {}
    }

    forward_request(req).await
}
```

**Dashboard API 设置**:

```bash
# Acme Corp 管理员登录后设置租户级 PII 策略
curl -X PUT "https://api.example.com/api/v1/settings/pii.action" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "scope": "tenant",
    "scope_id": "acme_corp",
    "value": "mask"
  }'

# 响应
{
  "key": "pii.action",
  "value": "mask",
  "scope": "tenant",
  "scope_id": "acme_corp",
  "previous_value": null,
  "effective_at": "2025-12-22T12:00:00Z"
}
```

---

### Story 2: 团队级 API 配额 (使用 API Key 而非 Settings)

**背景**: Acme Corp 有多个团队，每个团队有不同的 API 配额需求：
- AI 研发团队: 10000 RPM (大量调用)
- 客服团队: 100 RPM (偶尔使用)
- 测试团队: 无限制 (内部测试)

**需求分析**:
- 这是**资源级别**的配额控制
- 需要精细到团队/项目
- 不同 API Key 需要不同配额

**为什么不用 Settings**:
Settings 的 2 层设计是 Global → Tenant，无法表达团队级别。如果增加 Team 层：
- 查询变为 3 层
- 需要维护团队层级关系
- 引入不必要的复杂性

**解决方案**: 使用 API Key 的 `quota` 字段

```sql
-- API Keys 表已有 quota 字段
CREATE TABLE api_keys (
    id              VARCHAR(32) PRIMARY KEY,
    tenant_id       VARCHAR(64) NOT NULL,
    name            VARCHAR(128) NOT NULL,

    -- 团队信息 (可选)
    team_id         VARCHAR(64),
    project_id      VARCHAR(64),

    -- 配额覆盖 (NULL 表示使用租户默认)
    quota_rpm       INT,                    -- 覆盖 RPM
    quota_tpm       INT,                    -- 覆盖 TPM
    quota_rpd       INT,                    -- 覆盖 RPD

    -- 元数据 (存储其他团队特定配置)
    metadata        JSONB,

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

**配额解析逻辑**:

```rust
/// 获取 API Key 的有效配额
async fn get_effective_quota(api_key: &ApiKey, settings: &Settings) -> Quota {
    // 1. API Key 有覆盖值? 使用覆盖值
    // 2. 否则使用租户/全局默认值

    let rpm = api_key.quota_rpm.unwrap_or_else(|| {
        settings
            .get::<i64>("quota.rpm_default", &Scope::Tenant(api_key.tenant_id.clone()))
            .await
            .unwrap_or(60)
    });

    let tpm = api_key.quota_tpm.unwrap_or_else(|| {
        settings
            .get::<i64>("quota.tpm_default", &Scope::Tenant(api_key.tenant_id.clone()))
            .await
            .unwrap_or(100_000)
    });

    Quota { rpm, tpm, .. }
}
```

**创建团队 API Key**:

```bash
# 为 AI 研发团队创建高配额 API Key
curl -X POST "https://api.example.com/api/v1/api-keys" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "name": "AI Research Team",
    "team_id": "team_ai_research",
    "quota_rpm": 10000,
    "quota_tpm": 1000000
  }'

# 为客服团队创建标准配额 API Key (使用租户默认)
curl -X POST "https://api.example.com/api/v1/api-keys" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Customer Service Team",
    "team_id": "team_cs"
    # 不设置 quota_rpm，使用租户默认值
  }'
```

---

### Story 3: 用户级 A/B 测试 (使用 Feature Flags)

**背景**: 产品团队想测试新的 LLM prompt 模板，希望：
- 10% 的用户使用新模板
- 90% 的用户使用旧模板
- 可以按用户属性 (如 plan=pro) 定向测试

**需求分析**:
- 这是**用户级别**的动态实验
- 需要按用户 ID 进行一致性分桶
- 需要按用户属性进行定向

**为什么不用 Settings**:
- Settings 是**静态配置**，不支持按用户动态分流
- A/B 测试需要保证同一用户总是看到相同变体
- 需要 Targeting Rules 支持复杂条件

**解决方案**: 使用 Feature Flags

```rust
// 定义 Feature Flag
let flag = FeatureFlag {
    key: "prompt_template_v2",
    name: "New Prompt Template",

    // 变体定义
    variants: hashmap! {
        "control" => json!({"template": "You are a helpful assistant..."}),
        "treatment" => json!({"template": "You are an expert AI assistant..."}),
    },

    // 目标规则 (优先级高)
    targeting_rules: vec![
        // 规则 1: Pro 用户全部使用新模板
        TargetingRule {
            name: "pro_users",
            conditions: vec![
                Condition {
                    attribute: "plan",
                    operator: Operator::Equals,
                    value: json!("pro"),
                }
            ],
            variant: "treatment",
        },
    ],

    // 百分比分配 (对不匹配规则的用户)
    percentage_rollout: Some(PercentageRollout {
        bucket_by: "user_id",  // 按 user_id 哈希分桶
        variations: vec![
            ("control", 90),    // 90% 旧模板
            ("treatment", 10),  // 10% 新模板
        ],
    }),

    default_variant: "control",
};
```

**使用 Feature Flag**:

```rust
async fn get_prompt_template(ctx: &Context) -> String {
    // 构建评估上下文
    let eval_ctx = EvaluationContext::new()
        .with_user(&ctx.user_id)
        .with_attribute("plan", &ctx.user_plan)
        .with_attribute("tenant", &ctx.tenant_id);

    // 获取变体
    let variant: serde_json::Value = feature_flags
        .json_variation(
            "prompt_template_v2",
            &eval_ctx,
            json!({"template": "default"}),
        )
        .await;

    variant["template"].as_str().unwrap_or("default").to_string()
}
```

---

### Story 4: 开发者个人偏好 (不使用 Settings)

**背景**: 开发者调用 API 时想设置个人偏好：
- 响应格式 (JSON/Markdown)
- 日志级别 (debug/info)
- 超时时间

**需求分析**:
- 这是**请求级别**的临时偏好
- 不应该持久化
- 不同请求可能需要不同设置

**为什么不用 Settings**:
- Settings 用于**持久化的业务配置**
- 个人偏好是临时的、请求相关的
- 应该通过请求参数传递

**解决方案**: 请求参数或 API Key 元数据

```bash
# 方式 1: 请求参数
curl -X POST "https://api.example.com/v1/chat/completions" \
  -H "Authorization: Bearer $API_KEY" \
  -H "X-Response-Format: markdown" \
  -H "X-Debug: true" \
  -d '{"model": "gpt-4", "messages": [...]}'

# 方式 2: API Key 元数据 (持久化的偏好)
curl -X PATCH "https://api.example.com/api/v1/api-keys/sk_xxx" \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -d '{
    "metadata": {
      "default_response_format": "markdown",
      "default_timeout_ms": 30000
    }
  }'
```

---

### 决策流程图

```
                    ┌─────────────────────────┐
                    │  我需要配置什么？        │
                    └───────────┬─────────────┘
                                │
            ┌───────────────────┼───────────────────┐
            │                   │                   │
            ▼                   ▼                   ▼
    ┌───────────────┐   ┌───────────────┐   ┌───────────────┐
    │ 租户级业务策略 │   │ 资源级配额控制 │   │ 用户级动态实验 │
    │ (影响所有用户) │   │ (团队/项目)    │   │ (A/B/灰度)    │
    └───────┬───────┘   └───────┬───────┘   └───────┬───────┘
            │                   │                   │
            ▼                   ▼                   ▼
    ┌───────────────┐   ┌───────────────┐   ┌───────────────┐
    │   Settings    │   │   API Key     │   │ Feature Flags │
    │ Global→Tenant │   │ quota 字段    │   │ + Targeting   │
    └───────────────┘   └───────────────┘   └───────────────┘

    示例:                示例:                示例:
    • PII 策略          • 团队 RPM 配额      • 新功能灰度
    • 安全设置          • 项目 TPM 限制      • A/B 测试
    • 审计开关          • 测试环境无限制     • 用户分群
```

---

## 开发者指南

### 何时使用 Settings

✅ **适合 Settings 的场景**:
- 租户级安全策略 (PII 检测、注入防护)
- 租户级审计开关 (日志记录、请求追踪)
- 平台默认配额 (作为 API Key 的 fallback)
- 租户级计费设置 (货币、加价率)

❌ **不适合 Settings 的场景**:
- 团队/项目级配额 → 使用 **API Key quota**
- 用户级 A/B 测试 → 使用 **Feature Flags**
- 请求级偏好 → 使用 **请求参数**
- 临时覆盖 → 使用 **请求 Header**

### 配置键命名规范

```
{category}.{subcategory}.{name}

示例:
- pii.action              # PII 检测动作
- pii.categories_enabled  # 启用的 PII 类别
- quota.rpm_default       # 默认 RPM
- filter.injection_action # 注入检测动作
- audit.log_requests      # 是否记录请求
```

### 代码示例集

#### 1. 初始化 Settings

```rust
use orthic_settings::{Settings, SettingsConfig};

// 创建 Settings 实例
let settings = Settings::new(SettingsConfig {
    database_url: "postgres://localhost:5432/airlock",
    redis_url: Some("redis://localhost:6379"),
    cache_ttl_seconds: 300,  // 5 分钟缓存
}).await?;

// 启动热更新监听
let reloader = Arc::new(SettingsReloader::new(settings.clone()));
reloader.clone().spawn_redis_listener();  // Redis Pub/Sub
// 或者
reloader.clone().spawn_polling(Duration::from_secs(60));  // 轮询
```

#### 2. 读取配置

```rust
use orthic_settings::Scope;

// 读取全局配置
let global_value: String = settings
    .get("pii.action", &Scope::Global)
    .await?;

// 读取租户配置 (自动合并)
let tenant_value: String = settings
    .get("pii.action", &Scope::Tenant("acme_corp".into()))
    .await?;

// 带默认值读取
let value = settings
    .get_or("pii.action", &Scope::Tenant(tenant_id), "log_only".to_string())
    .await;

// 批量读取
let values = settings
    .get_batch(
        &["pii.action", "quota.rpm_default", "audit.log_requests"],
        &Scope::Tenant(tenant_id),
    )
    .await?;
```

#### 3. 写入配置

```rust
// 设置租户配置
settings
    .set(
        "pii.action",
        &Scope::Tenant("acme_corp".into()),
        "mask",
        Some("admin@acme.com"),  // 操作者
    )
    .await?;

// 删除租户覆盖 (回退到 Global)
settings
    .delete("pii.action", &Scope::Tenant("acme_corp".into()))
    .await?;
```

#### 4. 监听配置变更

```rust
// 订阅变更事件
let mut rx = reloader.subscribe();

tokio::spawn(async move {
    while let Ok(event) = rx.recv().await {
        match event.action {
            ChangeAction::Updated => {
                info_!(
                    "Config updated: {} = {:?} (scope: {:?})",
                    event.key, event.new_value, event.scope
                );

                // 根据配置变更执行操作
                if event.key == "pii.action" {
                    // 通知 PII 检测器重新加载
                    pii_detector.reload().await.ok();
                }
            }
            ChangeAction::Deleted => {
                info_!("Config deleted: {}", event.key);
            }
            _ => {}
        }
    }
});
```

#### 5. 在 Gateway 中集成

```rust
// crates/airlock-gateway/src/hooks.rs

pub struct EnterpriseHooks {
    settings: Arc<Settings>,
    // ...
}

#[async_trait]
impl Hooks for EnterpriseHooks {
    async fn pre_request(&self, ctx: &mut RequestContext) -> HookResult {
        let tenant_id = &ctx.api_key.tenant_id;
        let scope = Scope::Tenant(tenant_id.clone());

        // 获取 PII 配置
        let pii_action: String = self.settings
            .get_or("pii.action", &scope, "log_only".to_string())
            .await;

        // 获取审计配置
        let log_requests: bool = self.settings
            .get_or("audit.log_requests", &scope, true)
            .await;

        ctx.extensions.insert("pii_action", pii_action);
        ctx.extensions.insert("log_requests", log_requests);

        Ok(())
    }
}
```

---

## 架构设计

```
┌─────────────────────────────────────────────────────────────────┐
│                        orthic-settings                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐         │
│  │ SettingsDef │    │ SettingsVal │    │ SettingsLog │         │
│  │  (定义表)    │    │  (值表)      │    │  (审计表)    │         │
│  └──────┬──────┘    └──────┬──────┘    └──────┬──────┘         │
│         │                  │                  │                 │
│         └──────────────────┼──────────────────┘                 │
│                            │                                    │
│                    ┌───────▼───────┐                           │
│                    │ SettingsStore │  (数据访问层)              │
│                    └───────┬───────┘                           │
│                            │                                    │
│                    ┌───────▼───────┐                           │
│                    │ SettingsCache │  (内存缓存 + RwLock)       │
│                    └───────┬───────┘                           │
│                            │                                    │
│         ┌──────────────────┼──────────────────┐                │
│         │                  │                  │                 │
│  ┌──────▼──────┐   ┌──────▼──────┐   ┌──────▼──────┐          │
│  │ get<T>()   │   │ set<T>()   │   │ subscribe() │          │
│  │ get_merged()│   │ delete()   │   │ on_change() │          │
│  └─────────────┘   └─────────────┘   └─────────────┘          │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                       热更新机制                                 │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   写入流程:                                                      │
│   set() ──► PostgreSQL ──► NOTIFY settings_changed ──► Redis   │
│                                                    PUBLISH      │
│                                                                 │
│   读取流程 (多实例同步):                                          │
│   Redis SUBSCRIBE ──► on_message() ──► invalidate_cache()      │
│                                     ──► reload_from_db()       │
│                                                                 │
│   降级流程 (Redis 不可用):                                        │
│   Polling (60s) ──► check_updated_at() ──► reload_if_changed() │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

---

## 数据模型

### 1. settings_definitions (配置定义表)

存储所有可配置项的元数据，类似于"配置项注册表"。

```sql
CREATE TABLE settings_definitions (
    id              SERIAL PRIMARY KEY,

    -- 唯一标识
    key             VARCHAR(128) NOT NULL UNIQUE,  -- e.g., "pii.action", "quota.rpm_default"

    -- 元数据
    display_name    VARCHAR(256) NOT NULL,
    description     TEXT,
    category        VARCHAR(64) NOT NULL,          -- 分组: security, quota, filter, etc.

    -- 类型定义
    value_type      VARCHAR(32) NOT NULL,          -- string, int, float, bool, json, enum
    default_value   JSONB NOT NULL,                -- 默认值 (JSONB 统一存储)

    -- 验证规则
    validation      JSONB,                         -- JSON Schema 或简单约束
    enum_values     TEXT[],                        -- 枚举类型的可选值

    -- 作用域控制
    allowed_scopes  TEXT[] NOT NULL DEFAULT '{global}',  -- 允许覆盖的级别
    is_sensitive    BOOLEAN NOT NULL DEFAULT FALSE,      -- 敏感配置 (隐藏值)
    is_readonly     BOOLEAN NOT NULL DEFAULT FALSE,      -- 只读配置

    -- 状态
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,

    -- 审计
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 索引
CREATE INDEX idx_settings_def_category ON settings_definitions(category);
CREATE INDEX idx_settings_def_enabled ON settings_definitions(is_enabled) WHERE is_enabled = TRUE;
```

### 2. settings_values (配置值表)

存储实际的配置值，支持分层覆盖。

```sql
CREATE TABLE settings_values (
    id              SERIAL PRIMARY KEY,

    -- 关联配置定义
    setting_key     VARCHAR(128) NOT NULL REFERENCES settings_definitions(key),

    -- 作用域 (决定覆盖层级)
    scope           VARCHAR(32) NOT NULL,          -- global, tenant
    scope_id        VARCHAR(128),                  -- tenant_id (global 时为 NULL)

    -- 值
    value           JSONB NOT NULL,

    -- 审计
    created_by      VARCHAR(128),
    updated_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- 唯一约束: 同一作用域只能有一个值
    UNIQUE (setting_key, scope, scope_id)
);

-- 索引
CREATE INDEX idx_settings_val_key ON settings_values(setting_key);
CREATE INDEX idx_settings_val_scope ON settings_values(scope, scope_id);
CREATE INDEX idx_settings_val_updated ON settings_values(updated_at);
```

### 3. settings_audit_log (审计日志表)

记录所有配置变更历史。

```sql
CREATE TABLE settings_audit_log (
    id              BIGSERIAL PRIMARY KEY,

    -- 变更内容
    setting_key     VARCHAR(128) NOT NULL,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    action          VARCHAR(16) NOT NULL,          -- created, updated, deleted
    old_value       JSONB,
    new_value       JSONB,

    -- 操作者
    actor_id        VARCHAR(128),
    actor_type      VARCHAR(32),                   -- user, system, api

    -- 来源
    source_ip       INET,
    user_agent      TEXT,

    -- 时间
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 索引 (按时间范围查询)
CREATE INDEX idx_settings_audit_key ON settings_audit_log(setting_key);
CREATE INDEX idx_settings_audit_time ON settings_audit_log(created_at);
CREATE INDEX idx_settings_audit_actor ON settings_audit_log(actor_id);

-- 分区 (可选，按月分区)
-- CREATE TABLE settings_audit_log_2025_01 PARTITION OF settings_audit_log
--     FOR VALUES FROM ('2025-01-01') TO ('2025-02-01');
```

---

## 作用域层级

采用简洁的 2 层设计 (高优先级覆盖低优先级):

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│   优先级: Tenant > Global > Default                         │
│                                                             │
│   ┌──────────┐                                              │
│   │  Tenant  │  ← 租户级别覆盖 (tenant_id)                  │
│   └────┬─────┘                                              │
│        │ 继承                                                │
│   ┌────▼─────┐                                              │
│   │  Global  │  ← 全局配置 (平台默认)                        │
│   └────┬─────┘                                              │
│        │ 继承                                                │
│   ┌────▼─────┐                                              │
│   │ Default  │  ← 代码中定义的默认值                         │
│   └──────────┘                                              │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### 作用域解析示例

```rust
// 查询 Acme Corp 的 "pii.action" 配置
// 1. 查找 scope=tenant, tenant_id=acme_corp → 找到 "mask"
// 2. 返回 "mask"

// 如果 tenant 没有覆盖:
// 1. 查找 scope=tenant, tenant_id=techstart → 未找到
// 2. 查找 scope=global → 找到 "log_only"
// 3. 返回 "log_only"
```

### 复杂场景处理

| 需求 | 解决方案 | 说明 |
|------|----------|------|
| 团队级配额 | API Key `quota` | 每个 API Key 可设独立配额 |
| 用户级 A/B | Feature Flags | Targeting Rules 按用户属性匹配 |
| 项目级设置 | API Key `metadata` | JSON 元数据存储项目偏好 |

---

## Rust API 设计

### 核心类型

```rust
// crates/orthic-settings/src/lib.rs

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// 配置作用域 (简洁 2 层设计)
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Scope {
    /// 全局配置 (平台默认)
    Global,
    /// 租户配置 (企业/组织覆盖)
    Tenant(String),
}

impl Scope {
    /// 获取父作用域
    pub fn parent(&self) -> Option<Scope> {
        match self {
            Scope::Tenant(_) => Some(Scope::Global),
            Scope::Global => None,
        }
    }

    /// 构建作用域链 (最多 2 层)
    pub fn chain(&self) -> Vec<Scope> {
        match self {
            Scope::Global => vec![Scope::Global],
            Scope::Tenant(id) => vec![Scope::Tenant(id.clone()), Scope::Global],
        }
    }

    /// 从字符串解析
    pub fn parse(scope: &str, id: Option<&str>) -> Self {
        match (scope, id) {
            ("tenant", Some(id)) => Scope::Tenant(id.to_string()),
            _ => Scope::Global,
        }
    }
}

/// 配置值类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Json(serde_json::Value),
}

impl SettingValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            SettingValue::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            SettingValue::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            SettingValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// 尝试反序列化为具体类型
    pub fn try_into<T: DeserializeOwned>(self) -> Result<T, SettingsError> {
        let json = match self {
            SettingValue::Json(v) => v,
            other => serde_json::to_value(other)?,
        };
        serde_json::from_value(json).map_err(SettingsError::Deserialize)
    }
}

/// 配置定义
#[derive(Debug, Clone)]
pub struct SettingDefinition {
    pub key: String,
    pub display_name: String,
    pub description: Option<String>,
    pub category: String,
    pub value_type: ValueType,
    pub default_value: SettingValue,
    pub validation: Option<serde_json::Value>,
    pub allowed_scopes: Vec<String>,
    pub is_sensitive: bool,
    pub is_readonly: bool,
}

/// 值类型枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    String,
    Int,
    Float,
    Bool,
    Json,
    Enum,
}
```

### SettingsStore Trait

```rust
// crates/orthic-settings/src/store.rs

use async_trait::async_trait;

/// 配置存储抽象
#[async_trait]
pub trait SettingsStore: Send + Sync {
    /// 获取配置定义
    async fn get_definition(&self, key: &str) -> Result<Option<SettingDefinition>, SettingsError>;

    /// 列出所有配置定义
    async fn list_definitions(&self, category: Option<&str>) -> Result<Vec<SettingDefinition>, SettingsError>;

    /// 获取原始配置值 (不合并)
    async fn get_raw(&self, key: &str, scope: &Scope) -> Result<Option<SettingValue>, SettingsError>;

    /// 获取合并后的配置值 (按作用域链)
    async fn get_merged(&self, key: &str, scope: &Scope) -> Result<SettingValue, SettingsError>;

    /// 设置配置值
    async fn set(
        &self,
        key: &str,
        scope: &Scope,
        value: SettingValue,
        actor: Option<&str>,
    ) -> Result<(), SettingsError>;

    /// 删除配置值
    async fn delete(&self, key: &str, scope: &Scope) -> Result<bool, SettingsError>;

    /// 批量获取
    async fn get_batch(&self, keys: &[&str], scope: &Scope) -> Result<HashMap<String, SettingValue>, SettingsError>;

    /// 获取某作用域下所有配置
    async fn get_all_for_scope(&self, scope: &Scope) -> Result<HashMap<String, SettingValue>, SettingsError>;
}
```

### 类型安全的泛型 API

```rust
// crates/orthic-settings/src/typed.rs

/// 类型安全的配置访问
pub struct Settings {
    store: Arc<dyn SettingsStore>,
    cache: Arc<SettingsCache>,
}

impl Settings {
    /// 获取配置值，自动反序列化
    pub async fn get<T: DeserializeOwned + Default>(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<T, SettingsError> {
        // 先检查缓存
        if let Some(cached) = self.cache.get(key, scope).await {
            return cached.try_into();
        }

        // 从数据库获取
        let value = self.store.get_merged(key, scope).await?;

        // 写入缓存
        self.cache.set(key, scope, value.clone()).await;

        value.try_into()
    }

    /// 获取配置值，返回 Option (配置不存在时返回 None)
    pub async fn get_opt<T: DeserializeOwned>(
        &self,
        key: &str,
        scope: &Scope,
    ) -> Result<Option<T>, SettingsError> {
        match self.store.get_raw(key, scope).await? {
            Some(v) => Ok(Some(v.try_into()?)),
            None => Ok(None),
        }
    }

    /// 获取配置值，使用提供的默认值
    pub async fn get_or<T: DeserializeOwned>(
        &self,
        key: &str,
        scope: &Scope,
        default: T,
    ) -> T {
        self.get(key, scope).await.unwrap_or(default)
    }

    /// 设置配置值
    pub async fn set<T: Serialize>(
        &self,
        key: &str,
        scope: &Scope,
        value: T,
        actor: Option<&str>,
    ) -> Result<(), SettingsError> {
        let json = serde_json::to_value(value)?;
        let setting_value = SettingValue::Json(json);

        self.store.set(key, scope, setting_value, actor).await?;

        // 失效缓存
        self.cache.invalidate(key, scope).await;

        Ok(())
    }
}
```

### 配置定义宏 (编译时注册)

```rust
// crates/orthic-settings/src/macros.rs

/// 定义配置项
///
/// # Example
/// ```rust
/// define_settings! {
///     /// PII 检测动作
///     pii_action: String = "log_only" {
///         key: "pii.action",
///         category: "security",
///         allowed_scopes: [global, org],
///         validation: enum ["disabled", "log_only", "block", "mask"],
///     }
///
///     /// 默认 RPM 配额
///     quota_rpm_default: i64 = 60 {
///         key: "quota.rpm_default",
///         category: "quota",
///         allowed_scopes: [global, org, team],
///         validation: range 1..10000,
///     }
/// }
/// ```
#[macro_export]
macro_rules! define_settings {
    (
        $(
            $(#[$meta:meta])*
            $name:ident : $type:ty = $default:expr {
                key: $key:literal,
                category: $category:literal,
                $(allowed_scopes: [$($scope:ident),*],)?
                $(validation: $validation:tt,)?
            }
        )*
    ) => {
        pub struct SettingsRegistry;

        impl SettingsRegistry {
            $(
                pub const $name: &'static str = $key;
            )*

            /// 获取所有配置定义
            pub fn definitions() -> Vec<$crate::SettingDefinition> {
                vec![
                    $(
                        $crate::SettingDefinition {
                            key: $key.to_string(),
                            display_name: stringify!($name).to_string(),
                            description: None,
                            category: $category.to_string(),
                            value_type: $crate::ValueType::from_rust_type::<$type>(),
                            default_value: $crate::SettingValue::from($default),
                            validation: None,
                            allowed_scopes: vec!["global".to_string()],
                            is_sensitive: false,
                            is_readonly: false,
                        },
                    )*
                ]
            }
        }
    };
}
```

---

## 缓存与热更新

### SettingsCache

```rust
// crates/orthic-settings/src/cache.rs

use std::collections::HashMap;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};

/// 缓存键
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct CacheKey {
    key: String,
    scope: Scope,
}

/// 缓存条目
struct CacheEntry {
    value: SettingValue,
    cached_at: DateTime<Utc>,
    ttl_seconds: u64,
}

/// 内存缓存
pub struct SettingsCache {
    entries: RwLock<HashMap<CacheKey, CacheEntry>>,
    default_ttl: u64,
}

impl SettingsCache {
    pub fn new(default_ttl_seconds: u64) -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
            default_ttl: default_ttl_seconds,
        }
    }

    pub async fn get(&self, key: &str, scope: &Scope) -> Option<SettingValue> {
        let cache_key = CacheKey {
            key: key.to_string(),
            scope: scope.clone(),
        };

        let entries = self.entries.read().await;
        if let Some(entry) = entries.get(&cache_key) {
            // 检查 TTL
            let age = Utc::now().signed_duration_since(entry.cached_at);
            if age.num_seconds() < entry.ttl_seconds as i64 {
                return Some(entry.value.clone());
            }
        }
        None
    }

    pub async fn set(&self, key: &str, scope: &Scope, value: SettingValue) {
        let cache_key = CacheKey {
            key: key.to_string(),
            scope: scope.clone(),
        };

        let entry = CacheEntry {
            value,
            cached_at: Utc::now(),
            ttl_seconds: self.default_ttl,
        };

        let mut entries = self.entries.write().await;
        entries.insert(cache_key, entry);
    }

    pub async fn invalidate(&self, key: &str, scope: &Scope) {
        let cache_key = CacheKey {
            key: key.to_string(),
            scope: scope.clone(),
        };

        let mut entries = self.entries.write().await;
        entries.remove(&cache_key);
    }

    pub async fn invalidate_all(&self) {
        let mut entries = self.entries.write().await;
        entries.clear();
    }

    pub async fn invalidate_by_key(&self, key: &str) {
        let mut entries = self.entries.write().await;
        entries.retain(|k, _| k.key != key);
    }
}
```

### 热更新订阅

```rust
// crates/orthic-settings/src/subscriber.rs

use std::sync::Arc;
use tokio::sync::broadcast;

/// 配置变更事件
#[derive(Debug, Clone)]
pub struct SettingChangedEvent {
    pub key: String,
    pub scope: Scope,
    pub action: ChangeAction,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub enum ChangeAction {
    Created,
    Updated,
    Deleted,
}

/// 热更新管理器
pub struct SettingsReloader {
    settings: Arc<Settings>,
    event_tx: broadcast::Sender<SettingChangedEvent>,
}

impl SettingsReloader {
    pub fn new(settings: Arc<Settings>) -> Self {
        let (tx, _) = broadcast::channel(100);
        Self {
            settings,
            event_tx: tx,
        }
    }

    /// 订阅配置变更
    pub fn subscribe(&self) -> broadcast::Receiver<SettingChangedEvent> {
        self.event_tx.subscribe()
    }

    /// 启动 Redis Pub/Sub 监听
    #[cfg(feature = "redis")]
    pub fn spawn_redis_listener(
        self: Arc<Self>,
        redis_url: &str,
    ) -> tokio::task::JoinHandle<()> {
        const CHANNEL: &str = "settings:changed";

        let url = redis_url.to_string();
        tokio::spawn(async move {
            loop {
                if let Err(e) = self.run_redis_subscriber(&url, CHANNEL).await {
                    tracing::error!("Redis subscriber error: {}, reconnecting...", e);
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        })
    }

    #[cfg(feature = "redis")]
    async fn run_redis_subscriber(
        &self,
        redis_url: &str,
        channel: &str,
    ) -> Result<(), redis::RedisError> {
        use futures_util::StreamExt;

        let client = redis::Client::open(redis_url)?;
        let mut pubsub = client.get_async_pubsub().await?;
        pubsub.subscribe(channel).await?;

        let mut stream = pubsub.on_message();
        while let Some(msg) = stream.next().await {
            let payload: String = msg.get_payload().unwrap_or_default();

            if let Ok(event) = serde_json::from_str::<SettingChangedEvent>(&payload) {
                // 失效缓存
                self.settings.cache.invalidate_by_key(&event.key).await;

                // 广播事件
                let _ = self.event_tx.send(event);
            }
        }

        Ok(())
    }

    /// 启动轮询模式
    pub fn spawn_polling(
        self: Arc<Self>,
        interval: Duration,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut last_check = Utc::now();

            loop {
                tokio::time::sleep(interval).await;

                // 检查是否有更新
                match self.settings.store.get_updated_since(last_check).await {
                    Ok(changes) if !changes.is_empty() => {
                        for change in changes {
                            self.settings.cache.invalidate_by_key(&change.key).await;
                            let _ = self.event_tx.send(change);
                        }
                        last_check = Utc::now();
                    }
                    Err(e) => {
                        tracing::error!("Polling error: {}", e);
                    }
                    _ => {}
                }
            }
        })
    }
}
```

---

## 使用示例

### 1. 基础用法

```rust
use orthic_settings::{Settings, Scope, SettingValue};

// 创建 Settings 实例
let settings = Settings::new(pool.clone(), redis_url).await?;

// 获取全局配置 (平台默认)
let pii_action: String = settings
    .get("pii.action", &Scope::Global)
    .await?;

// 获取租户配置 (自动合并: Tenant → Global → Default)
let rpm_limit: i64 = settings
    .get("quota.rpm_default", &Scope::Tenant("acme_corp".into()))
    .await?;

// 设置租户覆盖值
settings
    .set("pii.action", &Scope::Tenant("acme_corp".into()), "mask", Some("admin"))
    .await?;
```

### 2. 批量操作

```rust
// 批量获取租户的多个配置
let keys = &["pii.action", "quota.rpm_default", "filter.injection_action"];
let values = settings.get_batch(keys, &Scope::Tenant("acme_corp".into())).await?;

// 获取租户的所有配置 (含继承的全局值)
let all_settings = settings
    .get_all_for_scope(&Scope::Tenant("acme_corp".into()))
    .await?;
```

### 3. 订阅变更

```rust
use orthic_settings::SettingsReloader;

let reloader = Arc::new(SettingsReloader::new(settings.clone()));

// 启动 Redis 监听
reloader.clone().spawn_redis_listener(redis_url);

// 订阅变更事件
let mut rx = reloader.subscribe();
tokio::spawn(async move {
    while let Ok(event) = rx.recv().await {
        println!("Setting changed: {} ({:?})", event.key, event.action);

        // 根据配置变更执行操作
        if event.key == "pii.action" {
            // 重新加载 PII 检测器配置
        }
    }
});
```

### 4. 与 Airlock Gateway 集成

```rust
// crates/airlock-gateway/src/main.rs

use orthic_settings::{Settings, Scope};

async fn run_enterprise(config: Config, addr: SocketAddr) -> Result<()> {
    // ... 初始化数据库和 Redis

    // 创建 Settings 实例
    let settings = Arc::new(
        Settings::new(pool.clone(), Some(&config.redis.url)).await?
    );

    // 启动热更新
    let reloader = Arc::new(SettingsReloader::new(settings.clone()));
    reloader.clone().spawn_redis_listener(&config.redis.url);

    // 在请求处理中使用
    let hooks = EnterpriseHooks::new(
        cached_store,
        quota,
        billing,
        settings.clone(),  // 传入 Settings
    );

    // ...
}

// 在 Hooks 中使用
impl Hooks for EnterpriseHooks {
    async fn on_request(&self, req: &Request) -> HookResult {
        // 获取该租户的 PII 配置 (2 层查找: Tenant → Global)
        let pii_action: String = self.settings
            .get("pii.action", &Scope::Tenant(tenant_id.clone()))
            .await
            .unwrap_or("log_only".to_string());

        match pii_action.as_str() {
            "disabled" => { /* 跳过 PII 检测 */ }
            "log_only" => { /* 仅记录 */ }
            "block" => { /* 阻止请求 */ }
            "mask" => { /* 脱敏处理 */ }
            _ => {}
        }

        Ok(())
    }
}
```

---

## 内置配置项

### Security 分类

| Key | Type | Default | Scopes | Description |
|-----|------|---------|--------|-------------|
| `pii.action` | enum | `log_only` | global, tenant | PII 检测动作 |
| `pii.categories_enabled` | json | `["*"]` | global, tenant | 启用的 PII 类别 |
| `filter.injection_action` | enum | `block` | global, tenant | 注入检测动作 |
| `filter.sensitive_action` | enum | `disabled` | global, tenant | 敏感词过滤动作 |

### Quota 分类

| Key | Type | Default | Scopes | Description |
|-----|------|---------|--------|-------------|
| `quota.rpm_default` | int | `60` | global, tenant | 默认 RPM 限制 |
| `quota.tpm_default` | int | `100000` | global, tenant | 默认 TPM 限制 |
| `quota.daily_limit_enabled` | bool | `false` | global, tenant | 启用日限制 |
| `quota.algorithm` | enum | `token_bucket` | global | 限流算法 |

> **注**: 团队/项目级配额通过 API Key 的 `quota` 字段控制，不在 Settings 中管理。

### Billing 分类

| Key | Type | Default | Scopes | Description |
|-----|------|---------|--------|-------------|
| `billing.enabled` | bool | `true` | global | 启用计费 |
| `billing.currency` | string | `USD` | global, tenant | 计费货币 |
| `billing.markup_rate` | float | `1.0` | global, tenant | 加价倍率 |

### Audit 分类

| Key | Type | Default | Scopes | Description |
|-----|------|---------|--------|-------------|
| `audit.log_requests` | bool | `true` | global, tenant | 记录请求日志 |
| `audit.log_retention_days` | int | `7` | global | 日志保留天数 |
| `audit.mask_sensitive` | bool | `true` | global | 审计日志脱敏 |

---

## 迁移脚本

```sql
-- migrations/005_settings.sql

-- 1. 创建配置定义表
CREATE TABLE settings_definitions (
    -- ... (见上文)
);

-- 2. 创建配置值表
CREATE TABLE settings_values (
    -- ... (见上文)
);

-- 3. 创建审计日志表
CREATE TABLE settings_audit_log (
    -- ... (见上文)
);

-- 4. 插入内置配置定义
INSERT INTO settings_definitions (key, display_name, description, category, value_type, default_value, allowed_scopes) VALUES
-- Security
('pii.action', 'PII Detection Action', 'Action to take when PII is detected', 'security', 'enum', '"log_only"', '{global,tenant}'),
('pii.categories_enabled', 'PII Categories', 'Enabled PII detection categories', 'security', 'json', '["*"]', '{global,tenant}'),
('filter.injection_action', 'Injection Detection', 'Action for injection attacks', 'security', 'enum', '"block"', '{global,tenant}'),

-- Quota
('quota.rpm_default', 'Default RPM', 'Default requests per minute limit', 'quota', 'int', '60', '{global,tenant}'),
('quota.tpm_default', 'Default TPM', 'Default tokens per minute limit', 'quota', 'int', '100000', '{global,tenant}'),
('quota.algorithm', 'Rate Limit Algorithm', 'Rate limiting algorithm', 'quota', 'enum', '"token_bucket"', '{global}'),

-- Billing
('billing.enabled', 'Enable Billing', 'Enable usage billing', 'billing', 'bool', 'true', '{global}'),
('billing.currency', 'Currency', 'Billing currency code', 'billing', 'string', '"USD"', '{global,tenant}'),

-- Audit
('audit.log_requests', 'Log Requests', 'Log all API requests', 'audit', 'bool', 'true', '{global,tenant}'),
('audit.log_retention_days', 'Log Retention', 'Days to retain audit logs', 'audit', 'int', '7', '{global}')

ON CONFLICT (key) DO NOTHING;

-- 5. 创建变更触发器 (用于 PostgreSQL NOTIFY)
CREATE OR REPLACE FUNCTION notify_settings_changed()
RETURNS TRIGGER AS $$
BEGIN
    PERFORM pg_notify('settings_changed', json_build_object(
        'key', COALESCE(NEW.setting_key, OLD.setting_key),
        'scope', COALESCE(NEW.scope, OLD.scope),
        'scope_id', COALESCE(NEW.scope_id, OLD.scope_id),
        'action', TG_OP
    )::text);
    RETURN COALESCE(NEW, OLD);
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER settings_values_changed
    AFTER INSERT OR UPDATE OR DELETE ON settings_values
    FOR EACH ROW
    EXECUTE FUNCTION notify_settings_changed();
```

---

## Crate 结构

```
crates/orthic-settings/
├── Cargo.toml
├── src/
│   ├── lib.rs           # 公共 API 导出
│   ├── types.rs         # 核心类型定义
│   ├── store.rs         # SettingsStore trait
│   ├── pg_store.rs      # PostgreSQL 实现
│   ├── cache.rs         # 内存缓存
│   ├── subscriber.rs    # 热更新订阅
│   ├── validation.rs    # 值验证
│   ├── macros.rs        # 配置定义宏
│   └── error.rs         # 错误类型
└── tests/
    ├── store_test.rs
    └── cache_test.rs
```

### Cargo.toml

```toml
[package]
name = "orthic-settings"
version = "0.1.0"
edition = "2021"

[features]
default = []
redis = ["redis", "futures-util"]

[dependencies]
sqlx = { version = "0.8", features = ["runtime-tokio", "postgres"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
tokio = { version = "1.0", features = ["sync", "time"] }
async-trait = "0.1"
chrono = { version = "0.4", features = ["serde"] }
thiserror = "1.0"
tracing = "0.1"

# Optional
redis = { version = "0.27", optional = true, features = ["aio", "tokio-comp"] }
futures-util = { version = "0.3", optional = true }
jsonschema = { version = "0.18", optional = true }
```

---

## 总结

`orthic-settings` 提供了一个完整的数据库驱动配置解决方案：

| 特性 | 实现 |
|------|------|
| **持久化** | PostgreSQL (JSONB 存储) |
| **缓存** | 内存 RwLock + TTL |
| **热更新** | Redis Pub/Sub + 轮询降级 |
| **分层覆盖** | Global → Tenant (简洁 2 层) |
| **类型安全** | 泛型 API + serde |
| **验证** | JSON Schema (可选) |
| **审计** | 完整变更历史 |
| **多租户** | 作用域隔离 |
| **复杂场景** | API Key 配额 + Feature Flags |

可被 Airlock Gateway、未来的 Dashboard API、以及其他 Orthic 服务复用。

---

## 业界调研与增强设计

> 参考: [Apollo](https://github.com/apolloconfig/apollo), [etcd](https://etcd.io/), [AWS AppConfig](https://aws.amazon.com/blogs/mt/using-aws-appconfig-feature-flags/), [OpenFeature](https://openfeature.dev/), [LaunchDarkly](https://launchdarkly.com/)

### 1. 版本控制与回滚 (参考 Apollo/GitOps)

Apollo 提供配置版本历史和一键回滚能力。我们增加版本化存储：

```sql
-- 增强 settings_values 表
ALTER TABLE settings_values ADD COLUMN version INT NOT NULL DEFAULT 1;
ALTER TABLE settings_values ADD COLUMN is_current BOOLEAN NOT NULL DEFAULT TRUE;

-- 创建版本历史视图
CREATE INDEX idx_settings_val_version ON settings_values(setting_key, scope, scope_id, version DESC);

-- 版本快照表 (用于批量回滚)
CREATE TABLE settings_snapshots (
    id              SERIAL PRIMARY KEY,
    name            VARCHAR(128) NOT NULL,
    description     TEXT,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    snapshot_data   JSONB NOT NULL,         -- {key: value, ...}

    created_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

```rust
/// 版本管理 API
impl Settings {
    /// 获取配置历史版本
    pub async fn get_history(
        &self,
        key: &str,
        scope: &Scope,
        limit: usize,
    ) -> Result<Vec<SettingVersion>, SettingsError>;

    /// 回滚到指定版本
    pub async fn rollback(
        &self,
        key: &str,
        scope: &Scope,
        version: i32,
        actor: Option<&str>,
    ) -> Result<(), SettingsError>;

    /// 创建快照
    pub async fn create_snapshot(
        &self,
        name: &str,
        scope: &Scope,
    ) -> Result<i32, SettingsError>;

    /// 从快照恢复
    pub async fn restore_snapshot(
        &self,
        snapshot_id: i32,
        actor: Option<&str>,
    ) -> Result<(), SettingsError>;
}
```

### 2. 灰度发布 (参考 Apollo/AWS AppConfig)

支持配置变更的渐进式发布，降低风险：

```sql
-- 灰度发布表
CREATE TABLE settings_releases (
    id              SERIAL PRIMARY KEY,

    setting_key     VARCHAR(128) NOT NULL,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    -- 发布配置
    new_value       JSONB NOT NULL,
    strategy        VARCHAR(32) NOT NULL,      -- immediate, linear, exponential

    -- 灰度规则
    target_percent  INT NOT NULL DEFAULT 100,  -- 目标百分比
    current_percent INT NOT NULL DEFAULT 0,    -- 当前百分比
    step_percent    INT NOT NULL DEFAULT 10,   -- 每步增加
    step_interval   INTERVAL DEFAULT '5 minutes',

    -- 目标选择
    target_rules    JSONB,                     -- 用户分组规则

    -- 状态
    status          VARCHAR(16) NOT NULL,      -- pending, in_progress, completed, rolled_back
    started_at      TIMESTAMPTZ,
    completed_at    TIMESTAMPTZ,

    created_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

```rust
/// 灰度发布策略
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ReleaseStrategy {
    /// 立即生效
    Immediate,
    /// 线性递增 (每 step_interval 增加 step_percent)
    Linear {
        step_percent: u8,
        step_interval: Duration,
    },
    /// 指数递增 (1% → 2% → 4% → 8% → ...)
    Exponential {
        initial_percent: u8,
        step_interval: Duration,
    },
    /// 手动控制
    Manual,
}

/// 目标规则 (决定哪些实例/用户收到新配置)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetRules {
    /// 按用户 ID 哈希 (0-99)
    pub user_hash_range: Option<(u8, u8)>,
    /// 按实例 ID 列表
    pub instance_ids: Option<Vec<String>>,
    /// 按用户属性
    pub user_attributes: Option<HashMap<String, serde_json::Value>>,
}

impl Settings {
    /// 创建灰度发布
    pub async fn create_release(
        &self,
        key: &str,
        scope: &Scope,
        new_value: SettingValue,
        strategy: ReleaseStrategy,
        target_rules: Option<TargetRules>,
        actor: Option<&str>,
    ) -> Result<i32, SettingsError>;

    /// 获取配置值 (考虑灰度)
    pub async fn get_with_context<T: DeserializeOwned>(
        &self,
        key: &str,
        scope: &Scope,
        context: &EvaluationContext,
    ) -> Result<T, SettingsError>;

    /// 手动推进灰度
    pub async fn advance_release(&self, release_id: i32) -> Result<(), SettingsError>;

    /// 回滚灰度发布
    pub async fn rollback_release(&self, release_id: i32) -> Result<(), SettingsError>;
}
```

### 3. 值验证器 (参考 AWS AppConfig)

AWS AppConfig 支持 JSON Schema 和 Lambda 验证器：

```rust
/// 验证器类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Validator {
    /// JSON Schema 验证
    JsonSchema {
        schema: serde_json::Value,
    },
    /// 范围验证 (数值)
    Range {
        min: Option<f64>,
        max: Option<f64>,
    },
    /// 枚举验证
    Enum {
        values: Vec<serde_json::Value>,
    },
    /// 正则表达式验证
    Regex {
        pattern: String,
    },
    /// 自定义验证函数
    Custom {
        validator_name: String,
    },
}

/// 验证结果
#[derive(Debug)]
pub struct ValidationResult {
    pub is_valid: bool,
    pub errors: Vec<ValidationError>,
    pub warnings: Vec<String>,
}

/// 自定义验证器 trait
#[async_trait]
pub trait CustomValidator: Send + Sync {
    async fn validate(
        &self,
        key: &str,
        value: &SettingValue,
        context: &ValidationContext,
    ) -> ValidationResult;
}

/// 验证器注册表
pub struct ValidatorRegistry {
    validators: HashMap<String, Arc<dyn CustomValidator>>,
}

impl ValidatorRegistry {
    pub fn register(&mut self, name: &str, validator: Arc<dyn CustomValidator>);

    pub async fn validate(
        &self,
        definition: &SettingDefinition,
        value: &SettingValue,
    ) -> ValidationResult;
}
```

### 4. Watch 机制 (参考 etcd)

etcd 的 Watch 机制提供实时配置监听：

```rust
/// Watch 事件
#[derive(Debug, Clone)]
pub struct WatchEvent {
    pub key: String,
    pub scope: Scope,
    pub event_type: WatchEventType,
    pub old_value: Option<SettingValue>,
    pub new_value: Option<SettingValue>,
    pub version: i64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub enum WatchEventType {
    Put,
    Delete,
}

/// Watch 过滤器
#[derive(Debug, Clone, Default)]
pub struct WatchFilter {
    /// 按 key 前缀过滤
    pub key_prefix: Option<String>,
    /// 按分类过滤
    pub category: Option<String>,
    /// 按作用域过滤
    pub scope: Option<Scope>,
}

impl Settings {
    /// 创建 Watch 流
    pub fn watch(&self, filter: WatchFilter) -> WatchStream {
        // 返回异步流
    }
}

/// Watch 流 (实现 Stream trait)
pub struct WatchStream {
    receiver: broadcast::Receiver<WatchEvent>,
    filter: WatchFilter,
}

impl Stream for WatchStream {
    type Item = WatchEvent;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        // 过滤并返回匹配的事件
    }
}

// 使用示例
let mut watch = settings.watch(WatchFilter {
    key_prefix: Some("pii.".to_string()),
    ..Default::default()
});

while let Some(event) = watch.next().await {
    match event.event_type {
        WatchEventType::Put => {
            println!("Config updated: {} = {:?}", event.key, event.new_value);
            // 触发相关组件重新加载
        }
        WatchEventType::Delete => {
            println!("Config deleted: {}", event.key);
        }
    }
}
```

### 5. Feature Flags 扩展 (参考 LaunchDarkly/OpenFeature)

支持复杂的 Feature Flag 场景：

```rust
/// Feature Flag 定义 (继承 SettingDefinition)
#[derive(Debug, Clone)]
pub struct FeatureFlag {
    pub key: String,
    pub name: String,
    pub description: Option<String>,

    /// 默认变体
    pub default_variant: String,

    /// 所有变体定义
    pub variants: HashMap<String, serde_json::Value>,

    /// 目标规则 (按顺序评估)
    pub targeting_rules: Vec<TargetingRule>,

    /// 百分比分配 (fallback)
    pub percentage_rollout: Option<PercentageRollout>,

    /// 标签
    pub tags: Vec<String>,

    /// 生命周期
    pub lifecycle: FlagLifecycle,
}

/// 目标规则
#[derive(Debug, Clone)]
pub struct TargetingRule {
    pub name: String,
    pub conditions: Vec<Condition>,
    pub variant: String,
}

/// 条件
#[derive(Debug, Clone)]
pub struct Condition {
    pub attribute: String,
    pub operator: Operator,
    pub value: serde_json::Value,
}

#[derive(Debug, Clone)]
pub enum Operator {
    Equals,
    NotEquals,
    Contains,
    StartsWith,
    EndsWith,
    In,
    NotIn,
    GreaterThan,
    LessThan,
    Matches,  // 正则
    SemverGreaterThan,
    SemverLessThan,
}

/// 百分比分配
#[derive(Debug, Clone)]
pub struct PercentageRollout {
    /// 用于哈希的属性 (如 user_id)
    pub bucket_by: String,
    /// 变体 -> 百分比
    pub variations: Vec<(String, u8)>,
}

/// Flag 生命周期
#[derive(Debug, Clone)]
pub struct FlagLifecycle {
    pub status: FlagStatus,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_evaluated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy)]
pub enum FlagStatus {
    Active,
    Inactive,
    Archived,
}

/// 评估上下文
#[derive(Debug, Clone, Default)]
pub struct EvaluationContext {
    pub user_id: Option<String>,
    pub attributes: HashMap<String, serde_json::Value>,
    pub custom: HashMap<String, serde_json::Value>,
}

impl EvaluationContext {
    pub fn new() -> Self { Default::default() }

    pub fn with_user(mut self, user_id: &str) -> Self {
        self.user_id = Some(user_id.to_string());
        self
    }

    pub fn with_attribute(mut self, key: &str, value: impl Into<serde_json::Value>) -> Self {
        self.attributes.insert(key.to_string(), value.into());
        self
    }
}

/// Feature Flag 客户端
pub struct FeatureFlagClient {
    settings: Arc<Settings>,
}

impl FeatureFlagClient {
    /// 获取 bool flag
    pub async fn bool_variation(
        &self,
        key: &str,
        context: &EvaluationContext,
        default: bool,
    ) -> bool;

    /// 获取 string flag
    pub async fn string_variation(
        &self,
        key: &str,
        context: &EvaluationContext,
        default: &str,
    ) -> String;

    /// 获取 JSON flag
    pub async fn json_variation<T: DeserializeOwned>(
        &self,
        key: &str,
        context: &EvaluationContext,
        default: T,
    ) -> T;

    /// 获取评估详情
    pub async fn variation_detail<T: DeserializeOwned>(
        &self,
        key: &str,
        context: &EvaluationContext,
        default: T,
    ) -> EvaluationDetail<T>;
}

/// 评估详情
#[derive(Debug)]
pub struct EvaluationDetail<T> {
    pub value: T,
    pub variant: String,
    pub reason: EvaluationReason,
}

#[derive(Debug)]
pub enum EvaluationReason {
    /// 匹配目标规则
    TargetMatch { rule_name: String },
    /// 百分比分配
    PercentageRollout,
    /// 使用默认值
    Default,
    /// Flag 未找到
    FlagNotFound,
    /// 评估错误
    Error { message: String },
}
```

### 6. OpenFeature 兼容性

[OpenFeature](https://openfeature.dev/) 是 CNCF 孵化项目，提供供应商中立的 Feature Flag API：

```rust
/// OpenFeature Provider 实现
/// 允许使用标准 OpenFeature SDK 访问 orthic-settings
pub struct OrthicSettingsProvider {
    settings: Arc<Settings>,
}

impl openfeature::Provider for OrthicSettingsProvider {
    fn metadata(&self) -> ProviderMetadata {
        ProviderMetadata {
            name: "orthic-settings".to_string(),
        }
    }

    async fn resolve_bool_value(
        &self,
        flag_key: &str,
        default_value: bool,
        evaluation_context: &EvaluationContext,
    ) -> Result<ResolutionDetails<bool>, Error> {
        // 委托给 FeatureFlagClient
    }

    // ... 其他方法
}

// 使用示例 (标准 OpenFeature API)
let provider = OrthicSettingsProvider::new(settings);
openfeature::set_provider(provider);

let client = openfeature::get_client();
let show_banner = client
    .get_bool_value("show_banner", false, &context)
    .await?;
```

### 7. 自动回滚 (参考 AWS AppConfig)

基于监控指标自动回滚配置变更：

```rust
/// 自动回滚配置
#[derive(Debug, Clone)]
pub struct AutoRollbackConfig {
    /// 是否启用
    pub enabled: bool,
    /// 监控窗口
    pub monitoring_window: Duration,
    /// 回滚触发条件
    pub triggers: Vec<RollbackTrigger>,
}

#[derive(Debug, Clone)]
pub enum RollbackTrigger {
    /// 错误率超过阈值
    ErrorRate {
        threshold_percent: f64,
        metric_name: String,
    },
    /// 延迟超过阈值
    Latency {
        threshold_ms: u64,
        percentile: f64,
        metric_name: String,
    },
    /// CloudWatch/Prometheus 告警
    Alarm {
        alarm_name: String,
    },
    /// 自定义 Lambda/Webhook
    Custom {
        endpoint: String,
    },
}

impl Settings {
    /// 设置配置 (带自动回滚)
    pub async fn set_with_rollback<T: Serialize>(
        &self,
        key: &str,
        scope: &Scope,
        value: T,
        rollback_config: AutoRollbackConfig,
        actor: Option<&str>,
    ) -> Result<ReleaseHandle, SettingsError>;
}

/// 发布句柄 (用于监控和手动操作)
pub struct ReleaseHandle {
    release_id: i32,
    settings: Arc<Settings>,
}

impl ReleaseHandle {
    /// 等待发布完成
    pub async fn wait(&self) -> Result<ReleaseResult, SettingsError>;

    /// 手动回滚
    pub async fn rollback(&self) -> Result<(), SettingsError>;

    /// 完成发布 (停止监控)
    pub async fn complete(&self) -> Result<(), SettingsError>;
}
```

---

## 增强后的数据模型

```sql
-- ============================================================
-- 完整数据模型 (基于业界最佳实践)
-- ============================================================

-- 1. 配置定义表 (增强)
CREATE TABLE settings_definitions (
    id              SERIAL PRIMARY KEY,
    key             VARCHAR(128) NOT NULL UNIQUE,
    display_name    VARCHAR(256) NOT NULL,
    description     TEXT,
    category        VARCHAR(64) NOT NULL,

    -- 类型定义
    value_type      VARCHAR(32) NOT NULL,
    default_value   JSONB NOT NULL,

    -- 验证规则 (增强)
    validation      JSONB,                         -- JSON Schema
    validators      TEXT[],                        -- 自定义验证器名称列表

    -- 作用域
    allowed_scopes  TEXT[] NOT NULL DEFAULT '{global}',

    -- Feature Flag 特性
    is_feature_flag BOOLEAN NOT NULL DEFAULT FALSE,
    variants        JSONB,                         -- Feature Flag 变体
    targeting_rules JSONB,                         -- 目标规则

    -- 生命周期
    lifecycle_status VARCHAR(16) DEFAULT 'active', -- active, deprecated, archived
    expires_at      TIMESTAMPTZ,

    -- 元数据
    tags            TEXT[],
    is_sensitive    BOOLEAN NOT NULL DEFAULT FALSE,
    is_readonly     BOOLEAN NOT NULL DEFAULT FALSE,
    is_enabled      BOOLEAN NOT NULL DEFAULT TRUE,

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 2. 配置值表 (增加版本)
-- scope: global, tenant (简洁 2 层设计)
CREATE TABLE settings_values (
    id              SERIAL PRIMARY KEY,
    setting_key     VARCHAR(128) NOT NULL REFERENCES settings_definitions(key),
    scope           VARCHAR(32) NOT NULL,          -- global, tenant
    scope_id        VARCHAR(128),                  -- tenant_id (global 时为 NULL)

    -- 值与版本
    value           JSONB NOT NULL,
    version         INT NOT NULL DEFAULT 1,
    is_current      BOOLEAN NOT NULL DEFAULT TRUE,

    -- 元数据
    comment         TEXT,                          -- 变更说明

    -- 审计
    created_by      VARCHAR(128),
    updated_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    -- 唯一约束: 当前版本
    UNIQUE (setting_key, scope, scope_id) WHERE is_current = TRUE
);

-- 版本历史索引
CREATE INDEX idx_settings_val_history
    ON settings_values(setting_key, scope, scope_id, version DESC);

-- 3. 配置快照表
CREATE TABLE settings_snapshots (
    id              SERIAL PRIMARY KEY,
    name            VARCHAR(128) NOT NULL,
    description     TEXT,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    snapshot_data   JSONB NOT NULL,

    created_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 4. 灰度发布表
CREATE TABLE settings_releases (
    id              SERIAL PRIMARY KEY,
    setting_key     VARCHAR(128) NOT NULL,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    -- 发布值
    old_value       JSONB,
    new_value       JSONB NOT NULL,

    -- 策略
    strategy        VARCHAR(32) NOT NULL DEFAULT 'immediate',
    target_percent  INT NOT NULL DEFAULT 100,
    current_percent INT NOT NULL DEFAULT 0,
    step_percent    INT DEFAULT 10,
    step_interval   INTERVAL DEFAULT '5 minutes',
    target_rules    JSONB,

    -- 自动回滚
    auto_rollback   BOOLEAN NOT NULL DEFAULT FALSE,
    rollback_config JSONB,

    -- 状态
    status          VARCHAR(16) NOT NULL DEFAULT 'pending',
    started_at      TIMESTAMPTZ,
    completed_at    TIMESTAMPTZ,
    rolled_back_at  TIMESTAMPTZ,
    rollback_reason TEXT,

    created_by      VARCHAR(128),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 5. 审计日志表 (增强)
CREATE TABLE settings_audit_log (
    id              BIGSERIAL PRIMARY KEY,
    setting_key     VARCHAR(128) NOT NULL,
    scope           VARCHAR(32) NOT NULL,
    scope_id        VARCHAR(128),

    action          VARCHAR(16) NOT NULL,
    old_value       JSONB,
    new_value       JSONB,
    old_version     INT,
    new_version     INT,

    -- 关联发布
    release_id      INT REFERENCES settings_releases(id),

    -- 操作者
    actor_id        VARCHAR(128),
    actor_type      VARCHAR(32),

    -- 来源
    source_ip       INET,
    user_agent      TEXT,
    request_id      VARCHAR(64),

    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
) PARTITION BY RANGE (created_at);

-- 按月分区
CREATE TABLE settings_audit_log_2025_01
    PARTITION OF settings_audit_log
    FOR VALUES FROM ('2025-01-01') TO ('2025-02-01');

-- 6. Feature Flag 评估日志 (可选，用于分析)
CREATE TABLE feature_flag_evaluations (
    id              BIGSERIAL PRIMARY KEY,
    flag_key        VARCHAR(128) NOT NULL,

    -- 评估结果
    variant         VARCHAR(64) NOT NULL,
    reason          VARCHAR(32) NOT NULL,

    -- 上下文摘要 (不存敏感数据)
    context_hash    VARCHAR(64),

    -- 时间
    evaluated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
) PARTITION BY RANGE (evaluated_at);
```

---

## 增强后的架构图

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           orthic-settings v2                                │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌────────────────────────────────────────────────────────────────────┐    │
│  │                         Core Layer                                  │    │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────────────┐   │    │
│  │  │ Settings │  │ Feature  │  │ Validator│  │ Version/Snapshot │   │    │
│  │  │  Store   │  │  Flags   │  │ Registry │  │    Manager       │   │    │
│  │  └────┬─────┘  └────┬─────┘  └────┬─────┘  └────────┬─────────┘   │    │
│  │       └─────────────┴─────────────┴─────────────────┘             │    │
│  └───────────────────────────────┬────────────────────────────────────┘    │
│                                  │                                          │
│  ┌───────────────────────────────▼────────────────────────────────────┐    │
│  │                       Release Layer                                 │    │
│  │  ┌──────────────┐  ┌──────────────┐  ┌──────────────────────────┐ │    │
│  │  │   Grayscale  │  │    Auto      │  │     Deployment           │ │    │
│  │  │   Release    │  │   Rollback   │  │     Strategies           │ │    │
│  │  └──────────────┘  └──────────────┘  └──────────────────────────┘ │    │
│  └───────────────────────────────┬────────────────────────────────────┘    │
│                                  │                                          │
│  ┌───────────────────────────────▼────────────────────────────────────┐    │
│  │                        Cache Layer                                  │    │
│  │  ┌────────────────────┐  ┌────────────────────────────────────┐   │    │
│  │  │   Local Cache      │  │   Distributed Cache (Redis)        │   │    │
│  │  │   (RwLock + TTL)   │  │   (Optional, for large clusters)   │   │    │
│  │  └────────────────────┘  └────────────────────────────────────┘   │    │
│  └───────────────────────────────┬────────────────────────────────────┘    │
│                                  │                                          │
│  ┌───────────────────────────────▼────────────────────────────────────┐    │
│  │                        Event Layer                                  │    │
│  │  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌─────────────┐  │    │
│  │  │   Watch    │  │   Hooks    │  │  Broadcast │  │ OpenFeature │  │    │
│  │  │   Stream   │  │  (Events)  │  │  (Pub/Sub) │  │  Provider   │  │    │
│  │  └────────────┘  └────────────┘  └────────────┘  └─────────────┘  │    │
│  └────────────────────────────────────────────────────────────────────┘    │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## 对比总结

| 特性 | Apollo | etcd | AWS AppConfig | LaunchDarkly | orthic-settings |
|------|--------|------|---------------|--------------|-----------------|
| 配置持久化 | MySQL | etcd | DynamoDB | SaaS | PostgreSQL |
| 灰度发布 | ✅ | ❌ | ✅ | ✅ | ✅ |
| 版本回滚 | ✅ | ❌ | ✅ | ✅ | ✅ |
| 自动回滚 | ❌ | ❌ | ✅ | ✅ | ✅ |
| Watch 机制 | 长轮询 | gRPC | ❌ | SSE | Redis Pub/Sub |
| JSON Schema | ❌ | ❌ | ✅ | ❌ | ✅ |
| Feature Flags | ❌ | ❌ | ✅ | ✅ | ✅ |
| 多租户 | Namespace | ❌ | ❌ | Projects | 2层作用域 |
| OpenFeature | ❌ | ❌ | ❌ | ✅ | ✅ |
| 部署方式 | 自托管 | 自托管 | SaaS | SaaS | 自托管 |

---

## Sources

- [Apollo Configuration Management](https://github.com/apolloconfig/apollo)
- [etcd - Distributed Key-Value Store](https://etcd.io/)
- [Deep Dive into etcd](https://medium.com/@extio/deep-dive-into-etcd-a-distributed-key-value-store-a6a7699d3abc)
- [AWS AppConfig Feature Flags](https://aws.amazon.com/blogs/mt/using-aws-appconfig-feature-flags/)
- [Best Practices for AWS AppConfig Validators](https://aws.amazon.com/blogs/mt/best-practices-for-validating-aws-appconfig-feature-flags-and-configuration-data/)
- [OpenFeature Specification](https://openfeature.dev/)
- [OpenFeature - A Standard for Feature Flagging](https://openfeature.dev/blog/openfeature-a-standard-for-feature-flagging/)
- [Feature Flags and Canary Releases](https://dzone.com/articles/feature-flags-and-canary-releases-in-microservices)
- [Progressive Delivery: Canaries and Feature Flags](https://www.harness.io/blog/canaries-and-feature-flags)
- [GitOps Best Practices](https://spacelift.io/blog/gitops-best-practices)
- [Rollback Strategy Guide](https://qabrains.com/the-ultimate-guide-to-rollback-strategy-best-practices-tools-and-real-world-implementation/)

---

## FAQ (常见问题)

### Q1: 为什么选择 2 层而不是更多层？

**答**: 我们通过分析实际 User Stories 发现：

1. **大多数配置只需 2 层**: 平台默认 + 租户覆盖已经满足 90% 的场景
2. **复杂场景有更好的工具**:
   - 团队/项目配额 → API Key 的 quota 字段 (更精确)
   - 用户级 A/B → Feature Flags (专业工具)
3. **更多层带来指数级复杂性**:
   - 4 层需要 4 次数据库查询
   - 缓存失效逻辑变复杂
   - 调试"值从哪来"变困难

### Q2: 如果未来确实需要更多层怎么办？

**答**: 添加层级是向后兼容的：

```rust
// 未来可以扩展为 3 层
pub enum Scope {
    Global,
    Tenant(String),
    Team(String),  // 新增
}

impl Scope {
    pub fn chain(&self) -> Vec<Scope> {
        match self {
            Scope::Global => vec![Scope::Global],
            Scope::Tenant(id) => vec![Scope::Tenant(id.clone()), Scope::Global],
            Scope::Team(id) => vec![
                Scope::Team(id.clone()),
                Scope::Tenant(get_tenant_for_team(id)),
                Scope::Global,
            ],
        }
    }
}
```

但**建议先用 API Key 或 Feature Flags 解决**，只有在这些方案都不适用时才考虑扩展层级。

### Q3: Settings 和 Feature Flags 有什么区别？

**答**:

| 特性 | Settings | Feature Flags |
|------|----------|---------------|
| **目的** | 业务配置 | 动态实验 |
| **粒度** | 租户级 | 用户/请求级 |
| **变化频率** | 低 (偶尔修改) | 高 (实验期间频繁调整) |
| **分流能力** | 无 | 百分比分桶、Targeting Rules |
| **生命周期** | 长期存在 | 实验结束后移除 |

**示例**:
- `pii.action = "mask"` → Settings (租户的固定策略)
- `new_model_enabled = 10%` → Feature Flag (新模型灰度测试)

### Q4: 热更新是如何工作的？

**答**: 两种机制，优先使用 Redis Pub/Sub：

```
写入配置
    │
    ▼
┌──────────────────────────┐
│  1. 写入 PostgreSQL      │
│  2. PUBLISH redis:       │
│     settings:changed     │
└──────────────────────────┘
    │
    ▼
┌──────────────────────────┐     ┌──────────────────────────┐
│  Gateway Instance 1      │     │  Gateway Instance 2      │
│  SUBSCRIBE → 收到通知    │     │  SUBSCRIBE → 收到通知    │
│  → 失效本地缓存          │     │  → 失效本地缓存          │
│  → 下次读取重新加载      │     │  → 下次读取重新加载      │
└──────────────────────────┘     └──────────────────────────┘
```

**降级机制**: 如果 Redis 不可用，自动切换到 60 秒轮询。

### Q5: 如何调试"配置值从哪里来"？

**答**: 使用 API 的 `include_source` 参数：

```bash
GET /api/v1/settings/pii.action?scope=tenant&scope_id=acme_corp&include_source=true

{
  "key": "pii.action",
  "value": "mask",
  "effective_scope": "tenant",      # 值实际来源
  "effective_scope_id": "acme_corp",
  "inheritance_chain": [
    {"scope": "tenant", "scope_id": "acme_corp", "value": "mask"},    # ← 命中
    {"scope": "global", "scope_id": null, "value": "log_only"},       # 被覆盖
    {"scope": "default", "value": "disabled"}                          # 代码默认
  ]
}
```

### Q6: 如何处理敏感配置（如 API 密钥）？

**答**: 使用 `is_sensitive` 标记：

```sql
INSERT INTO settings_definitions (key, ..., is_sensitive) VALUES
('provider.openai_api_key', ..., TRUE);
```

敏感配置的特殊处理：
1. API 返回时值被掩码: `"sk-****...****"`
2. 审计日志不记录实际值
3. 需要特殊权限才能读取原始值

### Q7: 性能如何？会不会成为瓶颈？

**答**: 不会，因为：

1. **本地缓存**: 读取先查内存，命中率 > 95%
2. **批量读取**: `get_batch()` 一次查询多个配置
3. **最多 2 层**: 未命中时最多 2 次数据库查询
4. **连接池**: 使用 sqlx 连接池，避免连接开销

**基准数据** (预估):
- 缓存命中: < 1μs
- 缓存未命中: < 5ms (2 次数据库查询)
- 批量读取 10 个配置: < 10ms

### Q8: 如何迁移现有的环境变量配置？

**答**: 分三步走：

```rust
// Step 1: 定义配置项
INSERT INTO settings_definitions (key, default_value, ...) VALUES
('pii.action', '"log_only"', ...);

// Step 2: 代码中优先读取 Settings，fallback 到环境变量
let pii_action = settings
    .get_opt::<String>("pii.action", &Scope::Global)
    .await?
    .unwrap_or_else(|| std::env::var("PII_ACTION").unwrap_or("log_only".into()));

// Step 3: 逐步迁移后移除环境变量 fallback
let pii_action: String = settings
    .get("pii.action", &Scope::Global)
    .await?;
```

### Q9: 配置验证在哪里执行？

**答**: 在写入时验证：

```rust
// 1. 检查配置定义存在
let definition = store.get_definition(key).await?
    .ok_or(SettingsError::UnknownKey(key.to_string()))?;

// 2. 检查作用域允许
if !definition.allowed_scopes.contains(&scope.scope_type()) {
    return Err(SettingsError::ScopeNotAllowed);
}

// 3. 检查类型匹配
if !value.matches_type(&definition.value_type) {
    return Err(SettingsError::TypeMismatch);
}

// 4. 执行验证器 (JSON Schema, Range, Enum)
if let Some(validation) = &definition.validation {
    validator.validate(value, validation)?;
}

// 5. 写入数据库
store.set(key, scope, value, actor).await?;
```

### Q10: 如何实现多环境（dev/staging/prod）配置？

**答**: 两种方式：

**方式 1: 使用不同的租户 ID**

```
prod 环境: tenant_id = "acme_corp"
staging:   tenant_id = "acme_corp_staging"
dev:       tenant_id = "acme_corp_dev"
```

**方式 2: 使用配置键前缀**

```
pii.action           # 所有环境
pii.staging.action   # staging 特定
pii.dev.action       # dev 特定
```

推荐方式 1，因为保持配置键一致性。

---

*最后更新: 2025-12-22*
