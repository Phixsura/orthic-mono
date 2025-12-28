# M4: Provider 管理 - 进度记录

## 概述

M4 里程碑目标是实现完整的 Provider 管理功能，支持 BYOK (Bring Your Own Key) 模式。

**状态**: 已完成
**日期**: 2025-01-27

---

## 完成项

### M4.1 数据层 ✅

**复用 orthic-storage**:

已复用 `orthic-storage` 中的 Provider 存储层，无需额外开发:

- `Store` - 统一存储操作
- `Provider` - Provider 实体
- `ProviderChangeset` - 创建/更新参数
- `list_providers()` - 列表查询 (支持 owner_id 筛选)
- `get_provider()` - 获取单个 provider
- `create_provider()` - 创建 provider
- `update_provider()` - 更新 provider
- `delete_provider()` - 删除 provider

**Provider 实体结构**:

```rust
pub struct Provider {
    pub id: String,
    pub name: String,
    pub provider_type: String,     // e.g., "openai", "anthropic", "deepseek"
    pub mode: String,              // "openai" or "anthropic"
    pub base_url: String,
    pub api_key: Option<String>,
    pub api_key_encrypted: Option<String>,
    pub api_key_nonce: Option<String>,
    pub source: String,            // "platform" or "byok"
    pub owner_id: Option<String>,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### M4.2 服务层 ✅

**创建的文件**:
- `crates/orthic-console/src/service/provider.rs`

**ProviderService 实现**:

```rust
impl ProviderService {
    pub async fn create(&self, params: CreateProviderParams) -> ConsoleResult<Provider>;
    pub async fn list(&self, owner_id: &str, query: ListProvidersQuery) -> ConsoleResult<PaginatedProviders>;
    pub async fn get(&self, owner_id: &str, provider_id: &str) -> ConsoleResult<Provider>;
    pub async fn update(&self, owner_id: &str, provider_id: &str, params: UpdateProviderParams) -> ConsoleResult<Provider>;
    pub async fn delete(&self, owner_id: &str, provider_id: &str) -> ConsoleResult<()>;
}
```

**参数类型**:

```rust
pub struct CreateProviderParams {
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

pub struct ListProvidersQuery {
    pub source: Option<String>,
    pub provider_type: Option<String>,
    pub enabled: Option<bool>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub struct UpdateProviderParams {
    pub name: Option<String>,
    pub api_key: Option<String>,
    pub enabled: Option<bool>,
}

pub struct PaginatedProviders {
    pub items: Vec<Provider>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
```

**业务逻辑**:

- **创建**: 自动设置 source 为 "byok"
- **列表**: 返回 platform + 用户 BYOK providers，支持筛选
- **获取**: platform providers 对所有人可见，BYOK 需验证所有权
- **更新**: 只允许更新 BYOK providers
- **删除**: 只允许删除 BYOK providers，检查 endpoint 关联

### M4.3 API 层 ✅

**创建的文件**:
- `crates/orthic-console/src/api/provider.rs`
- `crates/orthic-console/src/dto/provider.rs`

**实现的端点**:

| 方法 | 路径 | 描述 |
|------|------|------|
| POST | `/api/providers` | 创建 BYOK Provider |
| GET | `/api/providers` | 列表查询 |
| GET | `/api/providers/:id` | 获取详情 |
| PATCH | `/api/providers/:id` | 更新配置 (BYOK only) |
| DELETE | `/api/providers/:id` | 删除 (BYOK only) |

**请求/响应 DTO**:

```rust
// 创建请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProviderRequest {
    pub name: String,
    pub provider_type: String,
    pub mode: String,           // default: "openai"
    pub base_url: String,
    pub api_key: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

// 响应 (API key 永不暴露)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderResponse {
    pub id: String,
    pub name: String,
    pub provider_type: String,
    pub mode: String,
    pub base_url: String,
    pub has_api_key: bool,     // 仅表示是否配置了 API key
    pub source: String,
    pub owner_id: Option<String>,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub enabled: bool,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// 分页响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderListResponse {
    pub items: Vec<ProviderResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
```

### M4.4 单元测试 ✅

**测试通过**:

```bash
cargo test -p orthic-console
# 21 passed; 0 failed
```

**新增测试**:
- `test_list_query_defaults` - 列表查询默认值
- `test_update_params_defaults` - 更新参数默认值

---

## 安全设计

### API Key 保护

1. **响应中不暴露 API Key**: ProviderResponse 使用 `has_api_key: bool` 字段代替实际密钥
2. **创建时仅存储**: API Key 在创建或更新时写入，永不通过 API 返回
3. **所有权验证**: BYOK providers 只能被创建者操作

### Platform vs BYOK

| 特性 | Platform | BYOK |
|------|----------|------|
| 创建 | 系统预置 | 用户创建 |
| 可见性 | 所有人 | 仅创建者 |
| 可修改 | 否 | 是 |
| 可删除 | 否 | 是 |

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
# ✅ 21 passed
```

---

## 文件结构

```
crates/orthic-console/
└── src/
    ├── api/
    │   ├── mod.rs           # 更新: 导出 provider_routes
    │   ├── health.rs        # 无变化
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   └── provider.rs      # 新增: Provider 端点
    ├── dto/
    │   ├── mod.rs           # 更新: 导出 Provider DTOs
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   └── provider.rs      # 新增: Provider DTOs
    ├── service/
    │   ├── mod.rs           # 更新: 导出 ProviderService
    │   ├── api_key.rs       # 无变化
    │   ├── endpoint.rs      # 无变化
    │   └── provider.rs      # 新增: Provider 服务
    ├── init.rs              # 更新: 添加 provider 路由
    └── error.rs             # 无变化 (复用 M3 的错误码)
```

---

## 关键设计决策

### 1. Platform Provider 保护

平台预置的 providers 不能被修改或删除:

```rust
pub async fn update(...) -> ConsoleResult<Provider> {
    let provider = self.get(owner_id, provider_id).await?;

    if provider.source == "platform" {
        return Err(ConsoleError::forbidden(
            "Platform providers cannot be modified",
        ));
    }
    // ...
}
```

### 2. Endpoint 关联检查

删除 provider 前检查是否有 endpoint 使用:

```rust
pub async fn delete(&self, owner_id: &str, provider_id: &str) -> ConsoleResult<()> {
    let endpoints = self.store.list_endpoints(owner_id).await?;
    let has_endpoints = endpoints.iter().any(|e| e.provider_id == provider_id);

    if has_endpoints {
        return Err(ConsoleError::provider_has_endpoints(provider_id));
    }
    // ...
}
```

### 3. 默认 Mode

创建请求中 mode 字段默认值为 "openai":

```rust
#[serde(default = "default_mode")]
pub mode: String,

fn default_mode() -> String {
    "openai".to_string()
}
```

---

## 后续步骤

M4 已完成，v0.1.0 核心 CRUD 功能 (M1-M4) 全部完成。

可选后续里程碑:
- M5: 用量统计
- M6: 计费管理
- M7: Webhook

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- JSON 字段使用 camelCase 命名
- 错误码遵循 OrthicError 规范 (503_xxxx for Provider)
- API Key 安全: 响应中永不暴露密钥
