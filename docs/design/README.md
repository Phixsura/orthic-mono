# Design Documents

本目录包含 Orthic 平台的内部技术设计文档，适合开发者深入了解实现细节。

## 文档列表

### 安全相关

| 文档 | 描述 | 状态 |
|------|------|------|
| [security-enhancements.md](./security-enhancements.md) | 安全增强设计（内存保护、请求签名、密钥加密）| P1-P2 已实现 |

### 存储与缓存

| 文档 | 描述 | 状态 |
|------|------|------|
| [storage-models.md](./storage-models.md) | Entity + Changeset 数据模型设计 | 已实现 |
| [caching-and-redis-keys.md](./caching-and-redis-keys.md) | 缓存架构与 Redis Key 设计 | 已实现 |

### 配额与限流

| 文档 | 描述 | 状态 |
|------|------|------|
| [quota-atomicity.md](./quota-atomicity.md) | 分布式配额检查原子性设计 | 已实现 |
| [token-bucket-with-reserve.md](./token-bucket-with-reserve.md) | 令牌桶 + 预扣结算（流式请求）| 已实现 |

### API 管理

| 文档 | 描述 | 状态 |
|------|------|------|
| [api-key-endpoint-management.md](./api-key-endpoint-management.md) | API Key 与 Endpoint 管理设计 | 已实现 |

### 通用

| 文档 | 描述 | 状态 |
|------|------|------|
| [error-handling.md](./error-handling.md) | 统一错误处理架构 | 已实现 |

## 设计文档规范

设计文档应包含以下部分：

1. **概述** - 解决什么问题
2. **设计目标** - 要达成的目标
3. **方案设计** - 具体技术方案
4. **替代方案** - 考虑过的其他方案及其取舍
5. **实现计划** - 分阶段实现步骤

## 相关链接

- [架构文档](../architecture/README.md) - 整体架构设计
- [使用指南](../guides/README.md) - 功能配置指南
