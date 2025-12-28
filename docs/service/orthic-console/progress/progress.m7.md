# M7: Webhook 管理 - 进度记录

## 概述

M7 里程碑目标是实现完整的 Webhook 管理功能，包括 Webhook CRUD、测试功能、投递记录查询。

**状态**: 已完成
**日期**: 2025-12-27

---

## 完成项

### M7.1 数据层 ✅

**复用 orthic-storage**:

已复用 `orthic-storage` 中的 WebhookStore 存储层:

- `WebhookStore` - Webhook 存储服务
- `Webhook` - Webhook 实体
- `WebhookDelivery` - 投递记录实体
- `WebhookChangeset` - 创建/更新变更集
- `WebhookEvent` - 事件类型常量

**WebhookStore 方法**:

```rust
impl WebhookStore {
    pub async fn list_webhooks(&self, owner_id: &str) -> Result<Vec<Webhook>>;
    pub async fn get_webhook(&self, id: &str) -> Result<Webhook>;
    pub async fn create_webhook(&self, changeset: WebhookChangeset) -> Result<Webhook>;
    pub async fn update_webhook(&self, id: &str, ...) -> Result<Webhook>;
    pub async fn delete_webhook(&self, id: &str) -> Result<()>;
    pub async fn find_by_event(&self, event: &str) -> Result<Vec<Webhook>>;
    pub async fn update_status(&self, id: &str, success: bool) -> Result<()>;
    pub async fn create_delivery(&self, changeset: WebhookDeliveryChangeset) -> Result<i64>;
    pub async fn update_delivery(&self, id: i64, ...) -> Result<()>;
    pub async fn list_deliveries(&self, webhook_id: &str, limit: Option<i64>) -> Result<Vec<WebhookDelivery>>;
    pub async fn get_delivery(&self, id: i64) -> Result<WebhookDelivery>;
}
```

### M7.2 服务层 ✅

**创建的文件**:
- `crates/orthic-console/src/service/webhook.rs`

**WebhookService 实现**:

```rust
impl WebhookService {
    pub fn new(store: Store) -> Self;
    pub async fn list_webhooks(&self, owner_id: &str, query: ListWebhooksQuery) -> ConsoleResult<PaginatedWebhooks>;
    pub async fn get_webhook(&self, owner_id: &str, webhook_id: &str) -> ConsoleResult<WebhookInfo>;
    pub async fn create_webhook(&self, owner_id: &str, params: CreateWebhookParams) -> ConsoleResult<WebhookInfo>;
    pub async fn update_webhook(&self, owner_id: &str, webhook_id: &str, params: UpdateWebhookParams) -> ConsoleResult<WebhookInfo>;
    pub async fn delete_webhook(&self, owner_id: &str, webhook_id: &str) -> ConsoleResult<()>;
    pub async fn test_webhook(&self, owner_id: &str, webhook_id: &str) -> ConsoleResult<TestWebhookResult>;
    pub async fn list_deliveries(&self, owner_id: &str, webhook_id: &str, query: ListDeliveriesQuery) -> ConsoleResult<PaginatedDeliveries>;
    pub async fn get_delivery(&self, owner_id: &str, webhook_id: &str, delivery_id: i64) -> ConsoleResult<DeliveryInfo>;
}
```

**领域模型**:

```rust
pub struct WebhookInfo {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    pub headers: Option<serde_json::Value>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_failure_at: Option<DateTime<Utc>>,
    pub failure_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct DeliveryInfo {
    pub id: i64,
    pub webhook_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub attempt: i32,
    pub status_code: Option<i32>,
    pub response_body: Option<String>,
    pub response_time_ms: Option<i32>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub delivered_at: Option<DateTime<Utc>>,
}

pub struct TestWebhookResult {
    pub success: bool,
    pub status_code: Option<i32>,
    pub response_time_ms: i32,
    pub response_body: Option<String>,
    pub error_message: Option<String>,
}
```

### M7.3 API 层 ✅

**创建的文件**:
- `crates/orthic-console/src/api/webhook.rs`
- `crates/orthic-console/src/dto/webhook.rs`

**实现的端点**:

| 方法 | 路径 | 描述 |
|------|------|------|
| POST | `/api/webhooks` | 创建 Webhook |
| GET | `/api/webhooks` | 列表 |
| GET | `/api/webhooks/{id}` | 详情 |
| PATCH | `/api/webhooks/{id}` | 更新 |
| DELETE | `/api/webhooks/{id}` | 删除 |
| POST | `/api/webhooks/{id}/test` | 测试 |
| GET | `/api/webhooks/{id}/deliveries` | 投递记录列表 |
| GET | `/api/webhooks/{id}/deliveries/{delivery_id}` | 投递记录详情 |

**请求参数**:

```rust
// 创建请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWebhookRequest {
    pub name: String,
    pub url: String,
    pub secret: Option<String>,
    pub events: Vec<String>,
    pub retry_count: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub headers: Option<serde_json::Value>,
}

// 更新请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWebhookRequest {
    pub name: Option<String>,
    pub url: Option<String>,
    pub secret: Option<String>,
    pub events: Option<Vec<String>>,
    pub enabled: Option<bool>,
    pub retry_count: Option<i32>,
    pub timeout_seconds: Option<i32>,
    pub headers: Option<serde_json::Value>,
}
```

**响应类型**:

```rust
// Webhook 响应 (secret 不返回)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookResponse {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    pub enabled: bool,
    pub retry_count: i32,
    pub timeout_seconds: i32,
    pub headers: Option<serde_json::Value>,
    pub last_triggered_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub last_failure_at: Option<DateTime<Utc>>,
    pub failure_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// 创建时返回 secret
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookWithSecretResponse {
    // ... 包含 secret 字段
}

// 测试结果
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestWebhookResponse {
    pub success: bool,
    pub status_code: Option<i32>,
    pub response_time_ms: i32,
    pub response_body: Option<String>,
    pub error_message: Option<String>,
}
```

### M7.4 单元测试 ✅

**测试通过**:

```bash
cargo test -p orthic-console
# 37 passed; 0 failed
```

**新增测试**:
- `test_list_webhooks_query_defaults` - 查询参数默认值
- `test_update_webhook_params_defaults` - 更新参数默认值
- `test_generate_secret` - secret 生成
- `test_generate_signature` - HMAC-SHA256 签名
- `test_create_webhook_request_deserialize` - 创建请求反序列化
- `test_update_webhook_request_deserialize` - 更新请求反序列化
- `test_list_deliveries_params_deserialize` - 投递查询反序列化

---

## 功能设计

### Webhook Secret

创建 Webhook 时自动生成 secret:
```rust
fn generate_secret() -> String {
    let bytes: Vec<u8> = (0..32).map(|_| rng.gen()).collect();
    format!("whsec_{}", hex::encode(bytes))
}
```

格式: `whsec_<64位十六进制字符>`

### Webhook 签名

使用 HMAC-SHA256 生成签名:
```rust
fn generate_signature(payload: &[u8], secret: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())?;
    mac.update(payload);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}
```

签名头: `X-Webhook-Signature`

### 事件类型

支持的事件类型 (定义在 `orthic-storage`):
- `usage.recorded` / `usage.daily_summary`
- `quota.warning` / `quota.exceeded`
- `credits.low` / `credits.depleted` / `credits.added`
- `api_key.created` / `api_key.deleted` / `api_key.expired`
- `endpoint.created` / `endpoint.deleted` / `endpoint.status_changed`
- `provider.created` / `provider.deleted` / `provider.error`
- `organization.member.added` / `organization.member.removed`
- `*` (订阅所有事件)

### Webhook 测试

测试端点发送测试事件:
```json
{
    "event": "webhook.test",
    "timestamp": "2025-12-27T12:00:00Z",
    "webhook_id": "wh_xxx",
    "message": "This is a test event from orthic-console"
}
```

### 安全设计

1. **所有权验证**: 所有操作验证 webhook 属于当前用户
2. **Secret 保护**: 正常响应中不返回 secret，仅创建时返回
3. **URL 验证**: 必须以 `http://` 或 `https://` 开头
4. **超时控制**: 支持配置超时时间 (默认 30 秒)

---

## 验证

### 编译验证

```bash
RUSTFLAGS="-Dwarnings" cargo check -p orthic-console
# ✅ 通过
```

### 单元测试

```bash
cargo test -p orthic-console
# ✅ 37 passed
```

---

## 文件结构

```
crates/orthic-console/
└── src/
    ├── api/
    │   ├── mod.rs           # 更新: 导出 webhook_routes
    │   ├── ...
    │   └── webhook.rs       # 新增: Webhook 端点
    ├── dto/
    │   ├── mod.rs           # 更新: 导出 Webhook DTOs
    │   ├── ...
    │   └── webhook.rs       # 新增: Webhook DTOs
    ├── service/
    │   ├── mod.rs           # 更新: 导出 WebhookService
    │   ├── ...
    │   └── webhook.rs       # 新增: Webhook 服务
    ├── init.rs              # 更新: 添加 webhook 路由
    └── Cargo.toml           # 更新: 添加依赖
```

---

## 依赖新增

```toml
# HTTP client (for webhook delivery)
reqwest = { version = "0.12", features = ["json"] }

# Cryptography (for webhook signatures)
hmac = "0.12"
sha2 = "0.10"
hex = "0.4"
```

---

## 关键设计决策

### 1. 复用 WebhookStore

直接复用 `orthic-storage` 中的 `WebhookStore`:

```rust
impl WebhookService {
    pub fn new(store: Store) -> Self {
        let webhook_store = WebhookStore::new(store.pool().clone());
        Self { webhook_store }
    }
}
```

### 2. 测试功能

提供测试端点便于用户验证 webhook 配置:
- 发送测试 payload
- 返回响应状态码和耗时
- 返回错误信息 (如有)

### 3. 安全考虑

- Secret 仅在创建时返回一次
- 所有操作验证资源所有权
- 使用 HMAC-SHA256 签名

---

## 后续步骤

M7 已完成，后续里程碑:
- M8: Gateway 迁移
- M9: 生产就绪

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- JSON 字段使用 camelCase 命名
- 单元测试覆盖核心功能
- 37 个测试全部通过
