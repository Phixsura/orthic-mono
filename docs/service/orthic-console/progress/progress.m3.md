# M3: Endpoint 管理 - 进度记录

## 概述

M3 里程碑目标是实现完整的 Endpoint 管理功能。

**状态**: 已完成
**日期**: 2025-01-27

---

## 完成项

### M3.1 数据层 ✅

**复用 orthic-storage**:

已复用 `orthic-storage` 中的 Endpoint 存储层，无需额外开发:

- `Store` - 统一存储操作
- `Endpoint` - Endpoint 实体
- `EndpointChangeset` - 创建/更新参数
- `create_endpoint()` - 创建端点
- `list_endpoints()` - 列表查询
- `get_endpoint()` - 获取单个端点
- `update_endpoint()` - 更新端点
- `update_endpoint_pii_action()` - 更新 PII action
- `delete_endpoint()` - 删除端点

### M3.2 服务层 ✅

**创建的文件**:
- `crates/orthic-console/src/service/endpoint.rs`

**EndpointService 实现**:

```rust
impl EndpointService {
    pub async fn create(&self, params: CreateEndpointParams) -> ConsoleResult<Endpoint>;
    pub async fn list(&self, owner_id: &str, query: ListEndpointsQuery) -> ConsoleResult<PaginatedEndpoints>;
    pub async fn get(&self, owner_id: &str, endpoint_id: &str) -> ConsoleResult<Endpoint>;
    pub async fn update(&self, owner_id: &str, endpoint_id: &str, params: UpdateEndpointParams) -> ConsoleResult<Endpoint>;
    pub async fn delete(&self, owner_id: &str, endpoint_id: &str) -> ConsoleResult<()>;
}
```

**参数类型**:

```rust
pub struct CreateEndpointParams {
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub tpm_limit_monthly: Option<i64>,
    pub rpm_limit_monthly: Option<i32>,
    pub fallback_endpoint_id: Option<String>,
    pub pii_action: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

pub struct ListEndpointsQuery {
    pub enabled: Option<bool>,
    pub provider_id: Option<String>,
    pub model_contains: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub struct UpdateEndpointParams {
    pub name: Option<String>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub pii_action: Option<String>,
    pub enabled: Option<bool>,
}

pub struct PaginatedEndpoints {
    pub items: Vec<Endpoint>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
```

**业务逻辑**:

- **创建**: 验证 provider 存在后创建 endpoint
- **列表**: 支持按 enabled、provider_id、model 过滤，分页
- **获取**: 验证所有权
- **更新**: 验证所有权后更新
- **删除**: 验证所有权，检查 API Key 关联后删除

### M3.3 API 层 ✅

**创建的文件**:
- `crates/orthic-console/src/api/endpoint.rs`
- `crates/orthic-console/src/dto/endpoint.rs`

**实现的端点**:

| 方法 | 路径 | 描述 |
|------|------|------|
| POST | `/api/endpoints` | 创建 Endpoint |
| GET | `/api/endpoints` | 列表查询 |
| GET | `/api/endpoints/:id` | 获取详情 |
| PATCH | `/api/endpoints/:id` | 更新配置 |
| DELETE | `/api/endpoints/:id` | 删除端点 |

**认证中间件**:

Endpoint 路由已与 API Key 路由一起添加到受保护路由中:

```rust
pub fn build_router(state: Arc<AppState>) -> Router {
    let protected_routes = api_key_routes()
        .merge(endpoint_routes())
        .layer(middleware::from_fn_with_state(
            state.jwt_validator.clone(),
            require_auth_middleware,
        ));
    // ...
}
```

**请求/响应 DTO**:

```rust
// 创建请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEndpointRequest {
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub rpm_limit: Option<i32>,
    // ...
}

// 响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointResponse {
    pub id: String,
    pub name: String,
    pub model: String,
    pub provider_id: String,
    pub owner_id: String,
    pub owner_type: String,
    // ...
}

// 分页响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointListResponse {
    pub items: Vec<EndpointResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
```

### M3.4 单元测试 ✅

**测试通过**:

```bash
cargo test -p orthic-console
# 19 passed; 0 failed
```

**新增测试**:
- `test_list_endpoints_query_defaults` - 列表查询默认值
- `test_update_endpoint_params_defaults` - 更新参数默认值

---

## 新增的错误码

在 `error.rs` 中添加了便捷构造函数:

```rust
impl ConsoleError {
    pub fn endpoint_not_found(endpoint_id: &str) -> Self;
    pub fn provider_not_found(provider_id: &str) -> Self;
    pub fn endpoint_has_associations(endpoint_id: &str) -> Self;
    pub fn provider_has_endpoints(provider_id: &str) -> Self;
}
```

错误码范围:
- `502_0001`: EndpointNotFound
- `502_0002`: EndpointInvalid
- `502_0003`: EndpointDisabled
- `502_0004`: EndpointLimitExceeded
- `502_0005`: EndpointProviderMismatch
- `502_0006`: EndpointHasAssociations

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
# ✅ 19 passed
```

---

## 文件结构

```
crates/orthic-console/
└── src/
    ├── api/
    │   ├── mod.rs           # 更新: 导出 endpoint_routes
    │   ├── health.rs        # 无变化
    │   ├── api_key.rs       # 无变化
    │   └── endpoint.rs      # 新增: Endpoint 端点
    ├── dto/
    │   ├── mod.rs           # 更新: 导出 Endpoint DTOs
    │   ├── api_key.rs       # 无变化
    │   └── endpoint.rs      # 新增: Endpoint DTOs
    ├── service/
    │   ├── mod.rs           # 更新: 导出 EndpointService
    │   ├── api_key.rs       # 无变化
    │   └── endpoint.rs      # 新增: Endpoint 服务
    ├── init.rs              # 更新: 添加 endpoint 路由
    └── error.rs             # 更新: 添加 endpoint 相关错误
```

---

## 关键设计决策

### 1. Provider 验证

创建 Endpoint 时验证 Provider 存在:

```rust
pub async fn create(&self, params: CreateEndpointParams) -> ConsoleResult<Endpoint> {
    // Verify provider exists
    self.store
        .get_provider(&params.provider_id)
        .await
        .map_err(|_| ConsoleError::provider_not_found(&params.provider_id))?;
    // ...
}
```

### 2. 关联检查

删除 Endpoint 前检查 API Key 关联:

```rust
pub async fn delete(&self, owner_id: &str, endpoint_id: &str) -> ConsoleResult<()> {
    // Check for API key associations
    let api_keys = self.store.list_api_keys(owner_id).await?;
    let has_association = api_keys.iter().any(|k| {
        if let Some(ref allowed_ids) = k.allowed_endpoint_ids {
            allowed_ids.contains(&endpoint_id.to_string())
        } else {
            false
        }
    });

    if has_association {
        return Err(ConsoleError::endpoint_has_associations(endpoint_id));
    }
    // ...
}
```

### 3. 内存过滤与分页

由于 storage 层不支持复杂查询，在服务层实现内存过滤和分页:

```rust
pub async fn list(&self, owner_id: &str, query: ListEndpointsQuery) -> ConsoleResult<PaginatedEndpoints> {
    let all_endpoints = self.store.list_endpoints(owner_id).await?;

    // Apply filters in memory
    let filtered: Vec<Endpoint> = all_endpoints
        .into_iter()
        .filter(|e| {
            if let Some(enabled) = query.enabled {
                if e.enabled != enabled { return false; }
            }
            // ... more filters
            true
        })
        .collect();

    // Apply pagination
    let start = ((page - 1) * per_page) as usize;
    let items = filtered.into_iter().skip(start).take(per_page as usize).collect();
    // ...
}
```

---

## 后续步骤

M3 已完成，可以进入 M4 (Provider 管理) 开发。

M4 将实现:
- Provider 服务层 (创建 BYOK、列表、更新、删除)
- Provider API 层 (RESTful 端点)
- API Key 加密存储
- 关联检查 (删除时检查 Endpoint 引用)

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- JSON 字段使用 camelCase 命名
- 错误码遵循 OrthicError 规范 (502_xxxx for Endpoint)
