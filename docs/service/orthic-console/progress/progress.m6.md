# M6: 计费管理 - 进度记录

## 概述

M6 里程碑目标是实现完整的计费管理功能，包括额度账户管理、交易记录、发票生成等。

**状态**: 已完成
**日期**: 2025-12-27

---

## 完成项

### M6.1 数据层 ✅

**复用 orthic-storage**:

已复用 `orthic-storage` 中的 BillingStore 存储层:

- `BillingStore` - 计费存储服务
- `CreditAccount` - 额度账户实体
- `CreditTransaction` - 交易记录实体
- `UsageSummary` - 用量汇总

**BillingStore 方法**:

```rust
impl BillingStore {
    pub async fn get_or_create_account(&self, owner_id: &str) -> Result<CreditAccount>;
    pub async fn get_balance(&self, owner_id: &str) -> Result<i64>;
    pub async fn check_balance(&self, owner_id: &str, amount: i64) -> Result<bool>;
    pub async fn topup(&self, owner_id: &str, amount: i64, reference_id: Option<&str>, description: Option<&str>) -> Result<CreditTransaction>;
    pub async fn get_transactions(&self, owner_id: &str, limit: i32, offset: i32) -> Result<Vec<CreditTransaction>>;
    pub async fn get_usage_summary(&self, owner_id: &str, start: DateTime<Utc>, end: DateTime<Utc>) -> Result<UsageSummary>;
}
```

### M6.2 服务层 ✅

**创建的文件**:
- `crates/orthic-console/src/service/billing.rs`

**BillingService 实现**:

```rust
impl BillingService {
    pub fn new(store: Store) -> Self;
    pub async fn get_account(&self, owner_id: &str) -> ConsoleResult<CreditAccountInfo>;
    pub async fn get_balance(&self, owner_id: &str) -> ConsoleResult<i64>;
    pub async fn check_balance(&self, owner_id: &str, amount: i64) -> ConsoleResult<bool>;
    pub async fn topup(&self, owner_id: &str, params: TopupParams) -> ConsoleResult<TransactionInfo>;
    pub async fn get_transactions(&self, owner_id: &str, query: TransactionQuery) -> ConsoleResult<PaginatedTransactions>;
    pub async fn get_invoices(&self, owner_id: &str, query: InvoiceQuery) -> ConsoleResult<PaginatedInvoices>;
    pub async fn get_invoice(&self, owner_id: &str, invoice_id: &str) -> ConsoleResult<InvoiceSummary>;
}
```

**领域模型**:

```rust
pub struct CreditAccountInfo {
    pub id: String,
    pub owner_id: String,
    pub balance: i64,           // 微美分
    pub currency: String,       // "USD"
    pub credit_limit: Option<i64>,
    pub status: String,         // "active", "suspended"
    pub available: i64,         // balance + credit_limit
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct TransactionInfo {
    pub id: i64,
    pub account_id: String,
    pub txn_type: String,       // "topup", "usage", "refund", "adjustment"
    pub amount: i64,            // 正数为入账，负数为出账
    pub balance_after: i64,
    pub reference_id: Option<String>,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub struct InvoiceSummary {
    pub id: String,             // "inv_2025_01" 格式
    pub owner_id: String,
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
    pub total_cost: i64,
    pub total_service_fee: i64,
    pub request_count: i64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub status: String,         // "draft", "issued", "paid"
    pub created_at: DateTime<Utc>,
}
```

**查询参数类型**:

```rust
pub struct TransactionQuery {
    pub txn_type: Option<String>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub struct InvoiceQuery {
    pub status: Option<String>,
    pub year: Option<i32>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub struct TopupParams {
    pub amount: i64,
    pub reference_id: Option<String>,
    pub description: Option<String>,
}
```

### M6.3 API 层 ✅

**创建的文件**:
- `crates/orthic-console/src/api/billing.rs`
- `crates/orthic-console/src/dto/billing.rs`

**实现的端点**:

| 方法 | 路径 | 描述 |
|------|------|------|
| GET | `/api/credits` | 获取额度账户信息 |
| POST | `/api/credits/topup` | 充值 |
| GET | `/api/credits/transactions` | 交易记录列表 |
| GET | `/api/billing/invoices` | 发票列表 |
| GET | `/api/billing/invoices/{id}` | 发票详情 |

**请求参数**:

```rust
// 充值请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopupRequest {
    pub amount: i64,              // 微美分 (必须为正数)
    pub reference_id: Option<String>,
    pub description: Option<String>,
}

// 交易查询参数
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionQueryParams {
    pub txn_type: Option<String>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

// 发票查询参数
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceQueryParams {
    pub status: Option<String>,   // "draft", "issued", "paid"
    pub year: Option<i32>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}
```

**响应类型**:

```rust
// 额度账户响应 (含格式化金额)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditAccountResponse {
    pub id: String,
    pub owner_id: String,
    pub balance: i64,
    pub balance_formatted: String,        // e.g., "$10.0000"
    pub currency: String,
    pub credit_limit: Option<i64>,
    pub credit_limit_formatted: Option<String>,
    pub status: String,
    pub available: i64,
    pub available_formatted: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// 发票响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceResponse {
    pub id: String,
    pub owner_id: String,
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
    pub total_cost: i64,
    pub total_cost_formatted: String,
    pub total_service_fee: i64,
    pub total_service_fee_formatted: String,
    pub request_count: i64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_tokens: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
}
```

### M6.4 单元测试 ✅

**测试通过**:

```bash
cargo test -p orthic-console
# 30 passed; 0 failed
```

**新增测试**:
- `test_format_microcents` - 微美分格式化
- `test_transaction_query_params_deserialize` - 交易查询反序列化
- `test_invoice_query_params_deserialize` - 发票查询反序列化
- `test_transaction_query_defaults` - 交易查询默认值
- `test_invoice_query_defaults` - 发票查询默认值

---

## 功能设计

### 金额单位

所有金额使用 **微美分** (microcents):
- 1 美元 = 100 美分 = 100,000,000 微美分
- 例如: `$1.00` = `100_000_000` 微美分

格式化函数:
```rust
fn format_microcents(microcents: i64) -> String {
    let dollars = microcents as f64 / 100_000_000.0;
    if microcents < 0 {
        format!("-${:.4}", dollars.abs())
    } else {
        format!("${:.4}", dollars)
    }
}
```

### 发票生成

发票 ID 格式: `inv_YYYY_MM` (例如: `inv_2025_01`)

发票按月生成，状态分为:
- `draft`: 当前月 (未结束)
- `issued`: 已结束的月份
- `paid`: 已付款 (未来扩展)

发票数据来源于 `usage_records` 表的汇总统计。

### 交易类型

支持的交易类型:
- `topup`: 充值
- `usage`: 使用扣费
- `refund`: 退款
- `adjustment`: 调整

### 分页

列表端点支持分页:
- `page`: 页码 (1-based)
- `perPage`: 每页数量 (交易最大 100，发票最大 24)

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
# ✅ 30 passed
```

---

## 文件结构

```
crates/orthic-console/
└── src/
    ├── api/
    │   ├── mod.rs           # 更新: 导出 billing_routes
    │   ├── health.rs        # 无变化
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   ├── provider.rs      # 无变化
    │   ├── usage.rs         # 无变化
    │   └── billing.rs       # 新增: Billing 端点
    ├── dto/
    │   ├── mod.rs           # 更新: 导出 Billing DTOs
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   ├── provider.rs      # 无变化
    │   ├── usage.rs         # 无变化
    │   └── billing.rs       # 新增: Billing DTOs
    ├── service/
    │   ├── mod.rs           # 更新: 导出 BillingService
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   ├── provider.rs      # 无变化
    │   ├── usage.rs         # 无变化
    │   └── billing.rs       # 新增: Billing 服务
    ├── init.rs              # 更新: 添加 billing 路由
    └── error.rs             # 无变化
```

---

## 关键设计决策

### 1. 复用 BillingStore

直接复用 `orthic-storage` 中的 `BillingStore`，无需重复实现数据层:

```rust
impl BillingService {
    pub fn new(store: Store) -> Self {
        let billing_store = BillingStore::from_pool(store.pool());
        Self { billing_store }
    }
}
```

### 2. 即时发票生成

发票采用即时生成策略 (on-the-fly):
- 解析发票 ID 获取年月
- 计算时间范围
- 查询 `usage_records` 表汇总数据
- 生成发票响应

优点:
- 无需预先生成发票
- 数据始终最新

### 3. 金额格式化

响应中同时返回原始值和格式化字符串:
- `balance`: 原始微美分值
- `balanceFormatted`: 格式化为美元字符串 (e.g., "$10.0000")

便于前端展示，同时保留精确计算能力。

### 4. 充值验证

充值金额必须为正数:
```rust
pub async fn topup(&self, owner_id: &str, params: TopupParams) -> ConsoleResult<TransactionInfo> {
    if params.amount <= 0 {
        return Err(ConsoleError::validation_error("Topup amount must be positive"));
    }
    // ...
}
```

---

## 后续步骤

M6 已完成，可选后续里程碑:
- M7: Webhook 管理
- M8: Gateway 迁移
- M9: 生产就绪

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- JSON 字段使用 camelCase 命名
- 响应包含格式化金额字符串便于前端展示
- 支持完整的筛选和分页功能
- 单元测试覆盖 DTO 序列化/反序列化
