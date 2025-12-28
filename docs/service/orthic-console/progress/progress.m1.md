# M1: 项目初始化与基础架构 - 进度记录

## 概述

M1 里程碑目标是建立 orthic-console 的项目骨架和核心基础设施。

**状态**: 已完成
**日期**: 2025-01-27

---

## 完成项

### M1.1 项目结构搭建 ✅

**创建的文件和目录**:

```
crates/orthic-console/
├── Cargo.toml                    # 项目配置
├── config/
│   ├── console.development.yaml  # 开发环境配置
│   └── console.release.yaml      # 生产环境配置
└── src/
    ├── lib.rs                    # 库入口
    ├── main.rs                   # 二进制入口
    ├── config.rs                 # 配置加载
    ├── error.rs                  # 错误定义
    ├── init.rs                   # 初始化逻辑
    ├── state.rs                  # 应用状态
    ├── api/
    │   ├── mod.rs                # API 模块
    │   └── health.rs             # 健康检查端点
    ├── dto/
    │   └── mod.rs                # 数据传输对象
    ├── middleware/
    │   ├── mod.rs                # 中间件模块
    │   └── auth.rs               # JWT 认证中间件
    └── service/
        └── mod.rs                # 业务服务
```

**依赖项**:
- `orthic-common` - 公共类型
- `orthic-telemetry` - 日志和追踪
- `orthic-storage` - 数据存储
- `axum 0.8` - HTTP 框架
- `sqlx 0.8` - 数据库
- `jsonwebtoken 9` - JWT 验证
- `figment` - 配置管理

### M1.2 配置管理 ✅

**实现特性**:
- 编译时嵌入配置 (development/release)
- 支持 YAML 配置文件
- 环境变量覆盖 (`CONSOLE_*`)
- 命令行参数 (`--config`)
- 完整的配置验证

**配置项**:
```yaml
server:
  host: "0.0.0.0"
  port: 3002

database:
  url: "postgres://localhost:5432/airlock"
  max_connections: 20
  min_connections: 2

jwt:
  algorithm: hs256  # 或 rs256
  secret: "..."     # HS256 用
  public_key_path: "..."  # RS256 用
  issuer: "orthic-user"
  audience: "orthic"

cors:
  enabled: true
  origins: ["http://localhost:3000"]
```

### M1.3 HTTP 服务基础 ✅

**实现的端点**:
- `GET /health` - 简单健康检查
- `GET /ready` - 就绪检查 (含数据库状态)

**健康检查响应**:
```json
{
  "status": "ok",
  "version": "0.1.0",
  "service": "orthic-console"
}
```

**就绪检查响应**:
```json
{
  "status": "ok",
  "database": {
    "connected": true
  }
}
```

### M1.4 认证中间件 ✅

**JWT 验证**:
- 支持 HS256 和 RS256 算法
- 与 orthic-user 共享 JWT 配置
- 验证 issuer 和 audience

**中间件类型**:
- `auth_middleware` - 可选认证 (无 token 也放行)
- `require_auth_middleware` - 必须认证
- `require_org_middleware` - 必须组织上下文

**Claims 结构**:
```rust
pub struct Claims {
    pub sub: String,      // 用户 ID
    pub email: String,    // 邮箱
    pub org_id: Option<String>,  // 组织 ID
    pub roles: Vec<String>,      // 角色列表
    pub sid: Option<String>,     // 会话 ID
    // ... 其他标准字段
}
```

**错误码体系**:
- `500_0101` - Token 缺失
- `500_0102` - Token 无效
- `500_0103` - Token 过期
- `500_0106` - 组织上下文缺失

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
# ✅ 通过 (config 和 middleware 测试)
```

---

## 后续步骤

M1 已完成，可以进入 M2 (API Key 管理) 开发。

M2 将实现:
- API Key 数据层 (复用 orthic-storage)
- API Key 服务层 (创建、列表、更新、撤销、轮换)
- API Key API 层 (RESTful 端点)
- 完整的单元测试和集成测试

---

## 代码质量

- 所有代码通过 `cargo check` 无警告
- 遵循项目现有代码风格
- 完整的文档注释
- 错误码遵循 OrthicError 规范 (500_xxxx)
