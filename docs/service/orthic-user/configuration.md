# orthic-user 配置参考

## 概述

orthic-user 使用 YAML 配置文件和环境变量进行配置。配置加载遵循以下优先级（从高到低）：

1. **环境变量** (`USER_*` 或 `USER_<section>__<key>`)
2. **配置文件** (`--config` 参数或 `USER_CONFIG` 环境变量)
3. **编译时嵌入的默认配置** (开发/生产)

## 配置文件

### 文件位置

| 构建模式 | 嵌入配置 |
|----------|----------|
| Debug | `config/user.development.yaml` |
| Release | `config/user.release.yaml` |

### 启动时指定配置

```bash
# 方式 1: 命令行参数
./orthic-user --config /path/to/config.yaml

# 方式 2: 环境变量
USER_CONFIG=/path/to/config.yaml ./orthic-user
```

---

## 完整配置示例

### 开发环境

```yaml
env: development

server:
  host: "0.0.0.0"
  port: 3000

database:
  url: "postgres://localhost:5432/orthic_user"
  max_connections: 10
  min_connections: 2

jwt:
  algorithm: hs256
  secret: "dev-secret-key-change-me-in-prod-32bytes"
  issuer: "orthic-user"
  audience: "orthic"
  access_token_ttl_secs: 3600      # 1 hour
  refresh_token_ttl_secs: 604800   # 7 days

session:
  max_sessions_per_user: 10
  ttl_secs: 2592000  # 30 days

logging:
  level: debug
```

### 生产环境

```yaml
env: production

server:
  host: "0.0.0.0"
  port: 3000

database:
  url: "postgres://user:password@db.example.com:5432/orthic_user"
  max_connections: 50
  min_connections: 5

jwt:
  algorithm: rs256
  private_key_path: "/etc/orthic/keys/jwt-private.pem"
  public_key_path: "/etc/orthic/keys/jwt-public.pem"
  issuer: "orthic-user"
  audience: "orthic"
  access_token_ttl_secs: 3600      # 1 hour
  refresh_token_ttl_secs: 604800   # 7 days

session:
  max_sessions_per_user: 10
  ttl_secs: 2592000  # 30 days

logging:
  level: info
```

---

## 配置项详解

### env

运行环境标识。

| 值 | 说明 |
|----|------|
| `development` | 开发环境 |
| `staging` | 预发布环境 |
| `production` | 生产环境 |

**默认值**:
- Debug 构建: `development`
- Release 构建: `production`

**作用**:
- 生产环境会进行额外的安全检查（如弱密钥检测）
- 影响默认日志级别

---

### server

HTTP 服务器配置。

| 参数 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `host` | string | `0.0.0.0` | 监听地址 |
| `port` | integer | `3000` | 监听端口 |

**环境变量**:
```bash
USER_SERVER__HOST=127.0.0.1
USER_SERVER__PORT=8080
```

**验证规则**:
- `host` 不能为空
- `port` 必须 > 0

---

### database

PostgreSQL 数据库配置。

| 参数 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `url` | string | (必填) | PostgreSQL 连接 URL |
| `max_connections` | integer | 10 (dev) / 50 (prod) | 连接池最大连接数 |
| `min_connections` | integer | 2 (dev) / 5 (prod) | 连接池最小连接数 |

**连接 URL 格式**:
```
postgres://username:password@host:port/database?sslmode=require
postgresql://username:password@host:port/database
```

**环境变量**:
```bash
USER_DATABASE__URL=postgres://user:pass@localhost:5432/orthic_user
USER_DATABASE__MAX_CONNECTIONS=100
USER_DATABASE__MIN_CONNECTIONS=10
```

**验证规则**:
- `url` 必须以 `postgres://` 或 `postgresql://` 开头
- `max_connections` 必须 > 0
- `min_connections` 不能大于 `max_connections`

**连接池推荐配置**:
| 环境 | max_connections | min_connections |
|------|-----------------|-----------------|
| 开发 | 10 | 2 |
| 生产 (小型) | 20-50 | 5 |
| 生产 (中型) | 50-100 | 10 |
| 生产 (大型) | 100-200 | 20 |

---

### jwt

JWT 令牌配置。

| 参数 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `algorithm` | string | `hs256` | 签名算法 (`hs256` 或 `rs256`) |
| `secret` | string | - | HS256 密钥 (至少 32 字节) |
| `private_key_path` | string | - | RS256 私钥路径 (PEM 格式) |
| `public_key_path` | string | - | RS256 公钥路径 (PEM 格式) |
| `issuer` | string | `orthic-user` | 令牌签发者 (iss claim) |
| `audience` | string | `orthic` | 令牌受众 (aud claim) |
| `access_token_ttl_secs` | integer | `3600` | Access Token 有效期 (秒) |
| `refresh_token_ttl_secs` | integer | `604800` | Refresh Token 有效期 (秒) |

**算法选择**:

| 算法 | 优点 | 缺点 | 适用场景 |
|------|------|------|----------|
| `hs256` | 配置简单 | 密钥需要共享 | 单实例、开发环境 |
| `rs256` | 公钥可分发 | 配置复杂 | 多实例、生产环境 |

**HS256 配置**:
```yaml
jwt:
  algorithm: hs256
  secret: "your-secret-key-at-least-32-bytes-long!"
```

生成密钥:
```bash
openssl rand -base64 32
```

**RS256 配置**:
```yaml
jwt:
  algorithm: rs256
  private_key_path: "/etc/orthic/keys/jwt-private.pem"
  public_key_path: "/etc/orthic/keys/jwt-public.pem"
```

生成密钥对:
```bash
# 生成私钥
openssl genrsa -out jwt-private.pem 2048

# 提取公钥
openssl rsa -in jwt-private.pem -pubout -out jwt-public.pem
```

**环境变量**:
```bash
# HS256
USER_JWT__ALGORITHM=hs256
USER_JWT__SECRET=your-secret-key-at-least-32-bytes-long!

# RS256
USER_JWT__ALGORITHM=rs256
USER_JWT__PRIVATE_KEY_PATH=/etc/orthic/keys/jwt-private.pem
USER_JWT__PUBLIC_KEY_PATH=/etc/orthic/keys/jwt-public.pem

# 通用
USER_JWT__ISSUER=orthic-user
USER_JWT__AUDIENCE=orthic
USER_JWT__ACCESS_TOKEN_TTL_SECS=3600
USER_JWT__REFRESH_TOKEN_TTL_SECS=604800
```

**验证规则**:
- HS256 时 `secret` 必须存在且至少 32 字节
- RS256 时 `private_key_path` 和 `public_key_path` 都必须存在
- `access_token_ttl_secs` 必须 > 0
- `refresh_token_ttl_secs` 必须 > 0
- `access_token_ttl_secs` 必须 < `refresh_token_ttl_secs`
- 生产环境会检测弱密钥 (如包含 "changeme", "secret" 等)

**推荐 TTL 配置**:
| 环境 | Access Token | Refresh Token |
|------|--------------|---------------|
| 开发 | 1 小时 (3600) | 7 天 (604800) |
| 生产 | 5-15 分钟 (300-900) | 7-30 天 |
| 高安全 | 5 分钟 (300) | 1 天 (86400) |

---

### session

会话管理配置。

| 参数 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `max_sessions_per_user` | integer | `10` | 每用户最大会话数 |
| `ttl_secs` | integer | `2592000` | 会话有效期 (秒，默认 30 天) |

**环境变量**:
```bash
USER_SESSION__MAX_SESSIONS_PER_USER=5
USER_SESSION__TTL_SECS=604800  # 7 days
```

**验证规则**:
- `max_sessions_per_user` 必须 > 0
- `ttl_secs` 必须 > 0

**建议**:
- `ttl_secs` 应该 >= `refresh_token_ttl_secs`
- 高安全场景可设置较低的 `max_sessions_per_user` (如 3-5)

---

### logging

日志配置。

| 参数 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `level` | string | `debug` (dev) / `info` (prod) | 日志级别 |

**日志级别**:
| 级别 | 说明 |
|------|------|
| `trace` | 最详细，包括所有跟踪信息 |
| `debug` | 调试信息 |
| `info` | 常规信息 |
| `warn` | 警告信息 |
| `error` | 错误信息 |

**环境变量**:
```bash
USER_LOGGING__LEVEL=debug
```

---

## 环境变量参考

所有配置都可通过环境变量覆盖，使用 `USER_` 前缀和双下划线分隔嵌套字段：

```bash
# 顶层配置
USER_ENV=production

# server 配置
USER_SERVER__HOST=0.0.0.0
USER_SERVER__PORT=3000

# database 配置
USER_DATABASE__URL=postgres://user:pass@localhost:5432/orthic_user
USER_DATABASE__MAX_CONNECTIONS=50
USER_DATABASE__MIN_CONNECTIONS=5

# jwt 配置
USER_JWT__ALGORITHM=rs256
USER_JWT__PRIVATE_KEY_PATH=/etc/orthic/keys/jwt-private.pem
USER_JWT__PUBLIC_KEY_PATH=/etc/orthic/keys/jwt-public.pem
USER_JWT__ISSUER=orthic-user
USER_JWT__AUDIENCE=orthic
USER_JWT__ACCESS_TOKEN_TTL_SECS=3600
USER_JWT__REFRESH_TOKEN_TTL_SECS=604800

# session 配置
USER_SESSION__MAX_SESSIONS_PER_USER=10
USER_SESSION__TTL_SECS=2592000

# logging 配置
USER_LOGGING__LEVEL=info
```

---

## Docker 配置

### Docker Compose

```yaml
version: '3.8'

services:
  orthic-user:
    image: orthic/orthic-user:latest
    ports:
      - "3000:3000"
    environment:
      USER_ENV: production
      USER_DATABASE__URL: postgres://postgres:password@db:5432/orthic_user
      USER_JWT__ALGORITHM: hs256
      USER_JWT__SECRET: ${JWT_SECRET}
    volumes:
      - ./config/user.yaml:/etc/orthic/config/user.yaml:ro
      - ./keys:/etc/orthic/keys:ro
    depends_on:
      - db

  db:
    image: postgres:14
    environment:
      POSTGRES_PASSWORD: password
      POSTGRES_DB: orthic_user
    volumes:
      - pgdata:/var/lib/postgresql/data

volumes:
  pgdata:
```

### Kubernetes ConfigMap

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: orthic-user-config
data:
  user.yaml: |
    env: production
    server:
      host: "0.0.0.0"
      port: 3000
    database:
      max_connections: 50
      min_connections: 10
    jwt:
      algorithm: rs256
      issuer: "orthic-user"
      audience: "orthic"
      access_token_ttl_secs: 900
      refresh_token_ttl_secs: 604800
    session:
      max_sessions_per_user: 10
      ttl_secs: 2592000
    logging:
      level: info
```

### Kubernetes Secret

```yaml
apiVersion: v1
kind: Secret
metadata:
  name: orthic-user-secrets
type: Opaque
stringData:
  database-url: "postgres://user:pass@db:5432/orthic_user"
  jwt-private-key: |
    -----BEGIN RSA PRIVATE KEY-----
    ...
    -----END RSA PRIVATE KEY-----
  jwt-public-key: |
    -----BEGIN PUBLIC KEY-----
    ...
    -----END PUBLIC KEY-----
```

---

## 配置验证

服务启动时会自动验证配置，以下情况会导致启动失败：

### 必须配置项

| 配置项 | 说明 |
|--------|------|
| `database.url` | 必须提供有效的 PostgreSQL URL |
| `jwt.secret` | HS256 时必须提供且至少 32 字节 |
| `jwt.private_key_path` | RS256 时必须提供 |
| `jwt.public_key_path` | RS256 时必须提供 |

### 验证示例

```rust
// 启动时自动验证
let config = Config::load_from_args()?;
config.validate()?;  // 失败则 panic
```

### 手动验证

```bash
# 检查配置是否有效
./orthic-user --config config.yaml --validate-only
```

---

## 最佳实践

### 1. 敏感信息管理

**不要**:
```yaml
# 不要把敏感信息写在配置文件中
jwt:
  secret: "my-secret-key"
```

**推荐**:
```bash
# 使用环境变量
USER_JWT__SECRET=$(cat /run/secrets/jwt-secret)

# 或使用密钥管理器
USER_JWT__SECRET=$(vault kv get -field=jwt_secret secret/orthic-user)
```

### 2. 不同环境配置分离

```
config/
├── user.development.yaml   # 开发环境
├── user.staging.yaml       # 预发布环境
└── user.production.yaml    # 生产环境
```

### 3. 生产环境检查清单

- [ ] 使用 RS256 算法
- [ ] 私钥文件权限设置为 600
- [ ] 数据库使用 SSL 连接
- [ ] 设置适当的连接池大小
- [ ] 日志级别设置为 info 或 warn
- [ ] Access Token TTL 设置为较短时间 (5-15 分钟)
- [ ] 配置 TLS/HTTPS

### 4. 密钥轮换

定期轮换 JWT 签名密钥:

```bash
# 1. 生成新密钥对
openssl genrsa -out jwt-private-new.pem 2048
openssl rsa -in jwt-private-new.pem -pubout -out jwt-public-new.pem

# 2. 更新配置
# 将 jwt-public-new.pem 添加到验证密钥列表 (支持多公钥验证)

# 3. 等待旧令牌过期后，完全切换到新密钥

# 4. 删除旧密钥
```

---

## 故障排除

### 常见错误

| 错误信息 | 原因 | 解决方案 |
|----------|------|----------|
| `database.url is required` | 未配置数据库 URL | 设置 `USER_DATABASE__URL` |
| `jwt.secret must be at least 32 bytes` | JWT 密钥太短 | 使用更长的密钥 |
| `jwt: secret appears to be a default/weak value` | 生产环境使用了弱密钥 | 更换为强随机密钥 |
| `database.min_connections cannot exceed max_connections` | 连接池配置错误 | 调整连接池参数 |

### 调试配置

```bash
# 启用详细日志查看配置加载过程
RUST_LOG=figment=debug ./orthic-user

# 打印最终配置 (开发模式)
./orthic-user --print-config
```

---

## 相关文档

- [部署文档](./deployment.md) - 部署指南
- [安全文档](./security.md) - 安全配置
- [架构文档](./architecture.md) - 系统架构
- [API 文档](./api.md) - API 接口
