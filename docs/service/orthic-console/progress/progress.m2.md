# M2: API Key 管理 - 进度记录

## 概述

M2 里程碑目标是实现完整的 API Key 管理功能。

**状态**: 已完成
**日期**: 2025-01-27

---

## 完成项

### M2.1 数据层 ✅

**复用 orthic-storage**:

已复用 `orthic-storage` 中的 API Key 存储层，无需额外开发:

- `Store` - 统一存储操作
- `ApiKey` - API Key 实体
- `ApiKeyChangeset` - 创建/更新参数
- `ApiKeyWithSecret` - 创建时返回密钥
- `gen_api_key()` - 生成 `sk-air-xxx` 格式密钥
- `hash_key()` - SHA256 哈希存储
- `key_prefix()` - 前缀提取用于显示

**更新 AppState**:

```rust
pub struct AppState {
    pub pool: PgPool,
    pub store: Store,  // 新增
    pub jwt_validator: Arc<JwtValidator>,
    pub config: Arc<Config>,
}
```

### M2.2 服务层 ✅

**创建的文件**:
- `crates/orthic-console/src/service/api_key.rs`

**ApiKeyService 实现**:

```rust
impl ApiKeyService {
    pub async fn create(&self, params: CreateApiKeyParams) -> ConsoleResult<ApiKeyWithSecret>;
    pub async fn list(&self, owner_id: &str, query: ListApiKeysQuery) -> ConsoleResult<PaginatedApiKeys>;
    pub async fn get(&self, owner_id: &str, key_id: &str) -> ConsoleResult<ApiKey>;
    pub async fn update(&self, owner_id: &str, key_id: &str, params: UpdateApiKeyParams) -> ConsoleResult<ApiKey>;
    pub async fn revoke(&self, owner_id: &str, key_id: &str) -> ConsoleResult<()>;
    pub async fn delete(&self, owner_id: &str, key_id: &str) -> ConsoleResult<()>;
    pub async fn rotate(&self, owner_id: &str, key_id: &str) -> ConsoleResult<ApiKeyWithSecret>;
}
```

**参数类型**:

```rust
pub struct CreateApiKeyParams {
    pub name: Option<String>,
    pub owner_id: String,
    pub owner_type: String,
    pub organization_id: Option<String>,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub rpd_limit: Option<i32>,
    pub tpd_limit: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
    pub metadata: Option<serde_json::Value>,
}

pub struct ListApiKeysQuery {
    pub enabled: Option<bool>,
    pub name_contains: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub struct UpdateApiKeyParams {
    pub name: Option<String>,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    pub tpm_limit: Option<i32>,
    pub enabled: Option<bool>,
}
```

**StorageError 转换**:

```rust
impl From<StorageError> for ConsoleError {
    fn from(err: StorageError) -> Self {
        match &err {
            StorageError::NotFound(entity) => {
                if entity.starts_with("api_key") {
                    ConsoleError::api_key_not_found(entity)
                } else {
                    ConsoleError::not_found(entity)
                }
            }
            StorageError::Database(_) => ConsoleError::database_error(err.to_string()),
            // ...
        }
    }
}
```

### M2.3 API 层 ✅

**创建的文件**:
- `crates/orthic-console/src/api/api_key.rs`
- `crates/orthic-console/src/dto/api_key.rs`

**实现的端点**:

| 方法 | 路径 | 描述 |
|------|------|------|
| POST | `/api/keys` | 创建 API Key |
| GET | `/api/keys` | 列表查询 |
| GET | `/api/keys/:id` | 获取详情 |
| PATCH | `/api/keys/:id` | 更新配置 |
| DELETE | `/api/keys/:id` | 撤销 (软删除) |
| POST | `/api/keys/:id/rotate` | 轮换密钥 |

**认证中间件**:

```rust
pub fn build_router(state: Arc<AppState>) -> Router {
    let protected_routes = api_key_routes().layer(middleware::from_fn_with_state(
        state.jwt_validator.clone(),
        require_auth_middleware,
    ));

    Router::new()
        .merge(health_routes())
        .merge(protected_routes)
        .with_state(state)
}
```

**请求/响应 DTO**:

```rust
// 创建请求
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKeyRequest {
    pub name: Option<String>,
    pub allowed_endpoint_ids: Option<Vec<String>>,
    pub rpm_limit: Option<i32>,
    // ...
}

// 响应 (不含 secret)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyResponse {
    pub id: String,
    pub key_prefix: String,
    pub name: Option<String>,
    // ...
}

// 创建响应 (含 secret，仅返回一次)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyWithSecretResponse {
    #[serde(flatten)]
    pub key: ApiKeyResponse,
    pub secret: String,
}

// 分页响应
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyListResponse {
    pub items: Vec<ApiKeyResponse>,
    pub total: usize,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
```

### M2.4 单元测试 ✅

**测试通过**:

```bash
cargo test -p orthic-console
# 15 passed; 0 failed
```

**测试覆盖**:
- 服务层参数默认值测试
- 中间件认证测试 (无 token、无效 token)
- 配置验证测试
- 健康检查端点测试

---

## 新增的错误码

在 `error.rs` 中添加了便捷构造函数:

```rust
impl ConsoleError {
    pub fn database_error(message: impl Into<String>) -> Self;
    pub fn validation_error(message: impl Into<String>) -> Self;
    pub fn api_key_not_found(key_id: &str) -> Self;
    pub fn api_key_revoked(key_id: &str) -> Self;
    pub fn api_key_expired(key_id: &str) -> Self;
    pub fn endpoint_not_found(endpoint_id: &str) -> Self;
    pub fn provider_not_found(provider_id: &str) -> Self;
}
```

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
# ✅ 15 passed
```

---

## 文件结构

```
crates/orthic-console/
└── src/
    ├── api/
    │   ├── mod.rs           # 更新: 导出 api_key_routes
    │   ├── health.rs        # 无变化
    │   └── api_key.rs       # 新增: API Key 端点
    ├── dto/
    │   ├── mod.rs           # 更新: 导出 API Key DTOs
    │   └── api_key.rs       # 新增: API Key DTOs
    ├── service/
    │   ├── mod.rs           # 更新: 导出 ApiKeyService
    │   └── api_key.rs       # 新增: API Key 服务
    ├── state.rs             # 更新: 添加 Store
    ├── error.rs             # 更新: 添加便捷构造函数
    └── init.rs              # 更新: 构建带认证的路由
```

---

## 后续步骤

M2 已完成，可以进入 M3 (Endpoint 管理) 开发。

M3 将实现:
- Endpoint 服务层 (创建、列表、更新、删除)
- Endpoint API 层 (RESTful 端点)
- 关联检查 (删除时检查 API Key 引用)

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- JSON 字段使用 camelCase 命名
- 错误码遵循 OrthicError 规范 (501_xxxx for API Key)
