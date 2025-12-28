# M5: 用量统计 - 进度记录

## 概述

M5 里程碑目标是实现完整的用量统计功能，包括概览统计、按维度分组统计、时间序列数据和实时用量查询。

**状态**: 已完成
**日期**: 2025-01-27

---

## 完成项

### M5.1 数据层 ✅

**复用 orthic-storage**:

已复用 `orthic-storage` 中的 UsageRecord 存储层:

- `UsageRecord` - 用量记录实体
- `record_usage()` - 记录用量
- `Store.pool()` - 访问数据库连接池进行自定义查询

**UsageRecord 实体结构**:

```rust
pub struct UsageRecord {
    pub id: i64,
    pub api_key_id: String,
    pub endpoint_id: String,
    pub provider_id: String,
    pub owner_id: String,
    pub model: String,
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub total_tokens: i32,
    pub latency_ms: Option<i32>,
    pub status: String,
    pub error_code: Option<String>,
    pub provider_cost: Option<i64>,
    pub service_fee: Option<i64>,
    pub total_cost: Option<i64>,
    pub is_byok: Option<bool>,
    pub created_at: DateTime<Utc>,
}
```

### M5.2 服务层 ✅

**创建的文件**:
- `crates/orthic-console/src/service/usage.rs`

**UsageService 实现**:

```rust
impl UsageService {
    pub async fn get_overview(&self, owner_id: &str, query: &UsageQuery) -> ConsoleResult<UsageOverview>;
    pub async fn get_by_endpoint(&self, owner_id: &str, query: &UsageQuery) -> ConsoleResult<PaginatedEndpointUsage>;
    pub async fn get_by_api_key(&self, owner_id: &str, query: &UsageQuery) -> ConsoleResult<PaginatedApiKeyUsage>;
    pub async fn get_by_model(&self, owner_id: &str, query: &UsageQuery) -> ConsoleResult<Vec<ModelUsage>>;
    pub async fn get_time_series(&self, owner_id: &str, query: &UsageQuery, bucket_size: &str) -> ConsoleResult<Vec<UsageDataPoint>>;
    pub async fn get_realtime(&self, owner_id: &str, period: &str) -> ConsoleResult<UsageOverview>;
}
```

**查询参数类型**:

```rust
pub struct UsageQuery {
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub endpoint_id: Option<String>,
    pub api_key_id: Option<String>,
    pub model: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}
```

**返回类型**:

```rust
pub struct UsageOverview {
    pub total_requests: i64,
    pub successful_requests: i64,
    pub failed_requests: i64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_tokens: i64,
    pub total_cost: i64,           // 微美分
    pub avg_latency_ms: Option<f64>,
}

pub struct EndpointUsage {
    pub endpoint_id: String,
    pub request_count: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub total_tokens: i64,
    pub total_cost: i64,
    pub avg_latency_ms: Option<f64>,
}

pub struct ApiKeyUsage {
    pub api_key_id: String,
    pub request_count: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub total_tokens: i64,
    pub total_cost: i64,
    pub avg_latency_ms: Option<f64>,
}

pub struct ModelUsage {
    pub model: String,
    pub request_count: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub total_tokens: i64,
    pub total_cost: i64,
    pub avg_latency_ms: Option<f64>,
}

pub struct UsageDataPoint {
    pub time_bucket: DateTime<Utc>,
    pub request_count: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub total_cost: i64,
}
```

### M5.3 API 层 ✅

**创建的文件**:
- `crates/orthic-console/src/api/usage.rs`
- `crates/orthic-console/src/dto/usage.rs`

**实现的端点**:

| 方法 | 路径 | 描述 |
|------|------|------|
| GET | `/api/usage` | 用量概览统计 |
| GET | `/api/usage/by-endpoint` | 按 Endpoint 统计 |
| GET | `/api/usage/by-key` | 按 API Key 统计 |
| GET | `/api/usage/by-model` | 按模型统计 |
| GET | `/api/usage/timeseries` | 时间序列数据 |
| GET | `/api/usage/realtime` | 实时用量 |

**请求参数**:

```rust
// 通用查询参数
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageQueryParams {
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub endpoint_id: Option<String>,
    pub api_key_id: Option<String>,
    pub model: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

// 时间序列参数
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSeriesQueryParams {
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub endpoint_id: Option<String>,
    pub api_key_id: Option<String>,
    pub model: Option<String>,
    #[serde(default = "default_bucket_size")]
    pub bucket_size: String,  // "hour", "day", "week", "month"
}

// 实时用量参数
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeQueryParams {
    #[serde(default = "default_period")]
    pub period: String,  // "hour" or "day"
}
```

**响应类型**:

```rust
// 概览响应 (含成功率和格式化费用)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageOverviewResponse {
    pub total_requests: i64,
    pub successful_requests: i64,
    pub failed_requests: i64,
    pub success_rate: f64,           // 成功率百分比 (0-100)
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub total_tokens: i64,
    pub total_cost: i64,
    pub total_cost_formatted: String, // e.g., "$1.0000"
    pub avg_latency_ms: Option<f64>,
}

// 时间序列响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSeriesResponse {
    pub data: Vec<UsageDataPointResponse>,
    pub bucket_size: String,
}
```

### M5.4 单元测试 ✅

**测试通过**:

```bash
cargo test -p orthic-console
# 25 passed; 0 failed
```

**新增测试**:
- `test_usage_query_defaults` - 查询参数默认值
- `test_usage_overview_response_conversion` - 响应转换
- `test_default_bucket_size` - 时间序列默认桶大小
- `test_default_period` - 实时查询默认周期

---

## 功能设计

### 查询功能

1. **概览统计**: 返回总请求数、成功/失败数、token 统计、费用统计、平均延迟
2. **按维度分组**: 支持按 Endpoint、API Key、Model 分组统计
3. **时间序列**: 支持 hour/day/week/month 粒度的时间序列数据
4. **实时用量**: 返回当前小时或当天的实时统计

### 筛选条件

所有端点支持以下筛选:
- `startDate` / `endDate`: 时间范围
- `endpointId`: 按 Endpoint 筛选
- `apiKeyId`: 按 API Key 筛选
- `model`: 按模型筛选

### 分页

按维度分组的统计支持分页:
- `page`: 页码 (1-based)
- `perPage`: 每页数量 (最大 100)

### 费用格式化

响应中包含格式化的费用字符串:
- `totalCost`: 原始微美分值 (1/1,000,000 美分)
- `totalCostFormatted`: 格式化为美元字符串 (e.g., "$1.0000")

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
# ✅ 25 passed
```

---

## 文件结构

```
crates/orthic-console/
└── src/
    ├── api/
    │   ├── mod.rs           # 更新: 导出 usage_routes
    │   ├── health.rs        # 无变化
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   ├── provider.rs      # 无变化
    │   └── usage.rs         # 新增: Usage 端点
    ├── dto/
    │   ├── mod.rs           # 更新: 导出 Usage DTOs
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   ├── provider.rs      # 无变化
    │   └── usage.rs         # 新增: Usage DTOs
    ├── service/
    │   ├── mod.rs           # 更新: 导出 UsageService
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   ├── provider.rs      # 无变化
    │   └── usage.rs         # 新增: Usage 服务
    ├── init.rs              # 更新: 添加 usage 路由
    └── error.rs             # 无变化
```

---

## 关键设计决策

### 1. 直接 SQL 查询

由于用量查询需要聚合操作 (COUNT, SUM, AVG, GROUP BY)，无法通过 Store 现有方法实现，因此使用 `store.pool()` 直接执行 SQL 查询:

```rust
let sql = r#"
    SELECT
        COUNT(*) as total_requests,
        COUNT(*) FILTER (WHERE status = 'success') as successful_requests,
        COALESCE(SUM(input_tokens), 0) as total_input_tokens,
        ...
    FROM usage_records
    WHERE owner_id = $1
"#;

sqlx::query_as::<_, OverviewRow>(&sql)
    .bind(owner_id)
    .fetch_one(self.store.pool())
    .await
```

### 2. 动态 SQL 构建

支持多种筛选条件的动态 SQL 构建:

```rust
let mut sql = String::from("SELECT ... FROM usage_records WHERE owner_id = $1");
let mut param_idx = 2u32;

if query.start_date.is_some() {
    sql.push_str(&format!(" AND created_at >= ${param_idx}"));
    param_idx += 1;
}
// ... 其他筛选条件
```

### 3. 时间序列桶大小

使用 PostgreSQL 的 `date_trunc` 函数实现时间序列聚合:

```rust
let time_bucket_expr = match bucket_size {
    "hour" => "date_trunc('hour', created_at)",
    "day" => "date_trunc('day', created_at)",
    "week" => "date_trunc('week', created_at)",
    "month" => "date_trunc('month', created_at)",
    _ => "date_trunc('day', created_at)",
};
```

### 4. 成功率计算

响应中自动计算成功率:

```rust
let success_rate = if u.total_requests > 0 {
    (u.successful_requests as f64 / u.total_requests as f64) * 100.0
} else {
    100.0  // 无请求时返回 100%
};
```

---

## 后续步骤

M5 已完成，可选后续里程碑:
- M6: 计费管理
- M7: Webhook

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- JSON 字段使用 camelCase 命名
- 响应包含格式化费用字符串便于前端展示
- 支持完整的筛选和分页功能
