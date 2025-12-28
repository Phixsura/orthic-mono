# orthic-common

Orthic Common Types and Traits - 公共类型和特性

## 简介

orthic-common 提供 Orthic 平台所有服务共享的基础类型和特性，包括统一的错误处理、ID 生成、请求上下文等核心功能。

## 核心功能

| 功能 | 说明 |
|------|------|
| OrthicError | 统一的错误类型 |
| ErrorCode | 结构化错误码 |
| Id | UUID 封装 |
| LogId | 日志追踪 ID |
| Context | 请求上下文 |
| Redis Keys | Redis 键名规范 |

## 统一错误处理

### ErrorCode

结构化错误码格式：`MMM_EEEE` (7 位数字)

- `MMM` (3 位): 模块标识
- `EEEE` (4 位): 模块内错误码

### 模块分配

| 范围 | 模块 | 说明 |
|------|------|------|
| 100-199 | Airlock | LLM Gateway |
| 200-299 | Helix | Agent Framework (保留) |
| 300-399 | Nexus | Orchestration (保留) |
| 400-499 | User | 认证与身份 |
| 888 | System | 基础设施错误 |
| 900-999 | Common | 公共组件 |

### Airlock 错误码

```rust
// 100_xxxx: 通用/验证错误
ErrorCode::INVALID_PARAM      // 1000001 - 参数无效
ErrorCode::NOT_FOUND          // 1000002 - 资源不存在
ErrorCode::INVALID_REQUEST    // 1000003 - 请求格式无效
ErrorCode::DUPLICATE          // 1000004 - 资源重复

// 101_xxxx: 认证/授权错误
ErrorCode::UNAUTHORIZED       // 1010001 - 认证失败
ErrorCode::FORBIDDEN          // 1010002 - 权限不足
ErrorCode::KEY_EXPIRED        // 1010003 - API Key 过期
ErrorCode::ENDPOINT_NOT_FOUND // 1010004 - 端点不存在
ErrorCode::PROVIDER_NOT_FOUND // 1010005 - Provider 不存在
ErrorCode::MODEL_NOT_SUPPORTED // 1010006 - 模型不支持

// 102_xxxx: 合规/过滤错误
ErrorCode::CONTENT_BLOCKED    // 1020001 - 内容被阻止
ErrorCode::POLICY_VIOLATION   // 1020002 - 违反策略
ErrorCode::SENSITIVE_CONTENT  // 1020003 - 敏感内容

// 103_xxxx: 计费/配额错误
ErrorCode::RATE_LIMITED       // 1030001 - 请求频率超限
ErrorCode::QUOTA_EXCEEDED     // 1030002 - Token 配额超限
ErrorCode::INSUFFICIENT_CREDITS // 1030003 - 额度不足
ErrorCode::BUDGET_EXCEEDED    // 1030004 - 预算超限
```

### User 错误码

```rust
// 401_xxxx: 用户/组织管理
ErrorCode::USER_NOT_FOUND     // 4010001 - 用户不存在
ErrorCode::USER_ALREADY_EXISTS // 4010002 - 用户已存在
ErrorCode::USER_SUSPENDED     // 4010003 - 用户已暂停
ErrorCode::ORG_NOT_FOUND      // 4011001 - 组织不存在
ErrorCode::ORG_ALREADY_EXISTS // 4011002 - 组织已存在

// 402_xxxx: 认证/会话
ErrorCode::AUTH_INVALID_CREDENTIALS // 4020001 - 凭证无效
ErrorCode::AUTH_TOKEN_EXPIRED  // 4020002 - Token 过期
ErrorCode::AUTH_TOKEN_INVALID  // 4020003 - Token 无效
ErrorCode::AUTH_SESSION_NOT_FOUND // 4020005 - 会话不存在
ErrorCode::AUTH_MFA_REQUIRED   // 4020007 - 需要 MFA

// 403_xxxx: RBAC
ErrorCode::RBAC_PERMISSION_DENIED // 4030001 - 权限拒绝
ErrorCode::RBAC_ROLE_NOT_FOUND // 4030002 - 角色不存在
```

### 系统错误码

```rust
// 888_xxxx: 基础设施错误
ErrorCode::INTERNAL           // 8880001 - 内部错误
ErrorCode::DATABASE           // 8880002 - 数据库错误
ErrorCode::CACHE              // 8880003 - 缓存错误
ErrorCode::PROVIDER_ERROR     // 8880004 - 上游提供商错误
ErrorCode::PROVIDER_TIMEOUT   // 8880005 - 提供商超时
ErrorCode::NETWORK            // 8880008 - 网络错误
```

## OrthicError

统一错误类型，支持 HTTP 状态码映射和 JSON 序列化：

```rust
use orthic_common::{OrthicError, ErrorCode};

// 创建错误
let err = OrthicError::new(ErrorCode::UNAUTHORIZED, "Invalid API key");

// 便捷构造
let err = OrthicError::unauthorized("Invalid API key");
let err = OrthicError::not_found("User not found");
let err = OrthicError::rate_limited("Too many requests");

// 获取信息
err.error_code();  // 1010001
err.status();      // StatusCode::UNAUTHORIZED

// JSON 输出
err.to_json();     // {"error":{"code":1010001,"message":"Invalid API key"}}
```

## ID 生成

### Id 类型

基于 UUID v4 的 ID 封装：

```rust
use orthic_common::Id;

let id = Id::new();
println!("{}", id);        // 完整 UUID
println!("{:?}", id);      // 前 8 位 (调试用)
```

### LogId

日志追踪 ID：

```rust
use orthic_common::LogId;

let log_id = LogId::new();
// 用于请求链路追踪
```

## 请求上下文

```rust
use orthic_common::Context;

let ctx = Context::new();
// ctx.request_id: 自动生成的请求 ID
// ctx.tenant_id: 可选的租户 ID
// ctx.user_id: 可选的用户 ID
```

## Redis 键名规范

```rust
use orthic_common::redis_keys;

// 提供统一的 Redis 键名生成函数
// 确保各服务使用一致的键名格式
```

## 使用示例

### 错误处理

```rust
use orthic_common::{OrthicError, ErrorCode, Result};

fn validate_api_key(key: &str) -> Result<()> {
    if key.is_empty() {
        return Err(OrthicError::new(
            ErrorCode::UNAUTHORIZED,
            "API key is required"
        ));
    }
    Ok(())
}
```

### HTTP 响应转换

```rust
use axum::response::{IntoResponse, Response};
use orthic_common::OrthicError;

impl IntoResponse for OrthicError {
    fn into_response(self) -> Response {
        let status = self.status();
        let body = self.to_json_bytes();
        (status, body).into_response()
    }
}
```

## 模块结构

```
orthic-common/
├── src/
│   ├── lib.rs              # 库入口
│   ├── id.rs               # Id 类型
│   ├── logid.rs            # LogId 类型
│   ├── orthic_error.rs     # 错误处理
│   └── redis_keys.rs       # Redis 键名
│
└── Cargo.toml
```

## 公开 API

```rust
// ID 类型
pub use id::Id;
pub use logid::LogId;

// 错误处理
pub use orthic_error::{ErrorCode, IntoOrthicError, OrthicError};

// 结果类型
pub type Result<T> = std::result::Result<T, OrthicError>;

// 上下文
pub struct Context {
    pub request_id: Id,
    pub tenant_id: Option<String>,
    pub user_id: Option<String>,
}

// Redis 键名
pub mod redis_keys;
```

## 依赖关系

```
orthic-common
├── http           # HTTP 状态码
├── serde          # 序列化
├── uuid           # UUID 生成
└── bytes          # 字节处理
```

## 相关服务

| Crate | 说明 |
|-------|------|
| orthic-telemetry | 使用 OrthicError 进行错误日志 |
| orthic-storage | 使用 OrthicError 包装存储错误 |
| orthic-user | 使用 ErrorCode 定义业务错误 |
| airlock-gateway | 使用 ErrorCode 定义 API 错误 |
