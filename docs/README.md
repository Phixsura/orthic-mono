# Orthic Documentation

Orthic 是一个企业级 AI 基础设施平台，包含 LLM Gateway、Agent 调度引擎等组件。

## 文档结构

```
docs/
├── README.md                 # 本文件 - 文档索引
├── architecture/             # 架构文档
│   ├── README.md             # 平台整体架构（英文）
│   ├── README.zh-CN.md       # 平台整体架构（中文）
│   ├── orthic.md            # Orthic Gateway 简介
│   ├── gateway-analysis.md   # Orthic Gateway 架构分析
│   └── request-flow.md       # 请求处理流程
├── design/                   # 设计文档（内部技术设计）
│   ├── README.md             # 设计文档索引
│   ├── api-key-endpoint-management.md
│   ├── caching-and-redis-keys.md
│   ├── error-handling.md
│   ├── metrics-dashboard-v2.md
│   ├── quota-atomicity.md
│   ├── security-enhancements.md
│   ├── storage-models.md
│   └── token-bucket-with-reserve.md
├── guides/                   # 使用指南
│   ├── README.md             # 指南索引
│   ├── quickstart.md         # 快速开始
│   ├── quota.md              # 配额与限流
│   ├── audit.md              # 审计日志
│   └── encryption.md         # 加密功能配置
├── roadmap/                  # 开发路线图
│   ├── README.md             # 路线图索引
│   └── v3/                   # v3 开发计划（当前）
│       ├── README.md         # v3 总览
│       ├── progress.md       # 详细进度
│       ├── next-steps.md     # 下一步计划
│       └── phase1/           # Phase 1 详细文档
└── service/                  # 各服务文档
    ├── orthic-core/
    ├── orthic-gateway/
    ├── orthic-console/
    ├── orthic-storage/
    └── orthic-user/
```

## 快速导航

### 架构文档

了解 Orthic 平台的整体设计和各组件架构。

| 文档 | 描述 |
|------|------|
| [平台架构](./architecture/README.md) | Orthic 平台整体架构设计 |
| [Orthic Gateway](./architecture/orthic.md) | LLM API Gateway 简介 |
| [架构分析](./architecture/gateway-analysis.md) | Orthic Gateway 架构深度分析 |
| [请求流程](./architecture/request-flow.md) | 完整请求处理链路 |

### 设计文档

内部技术设计文档，适合开发者深入了解实现细节。

| 文档 | 描述 |
|------|------|
| [API Key & Endpoint 管理](./design/api-key-endpoint-management.md) | API Key 和 Endpoint 的管理设计 |
| [缓存与 Redis Keys](./design/caching-and-redis-keys.md) | 缓存架构和 Redis Key 设计 |
| [配额原子性](./design/quota-atomicity.md) | 分布式配额检查的原子性保证 |
| [安全增强](./design/security-enhancements.md) | 安全功能设计（加密、签名等）|
| [存储模型](./design/storage-models.md) | Entity + Changeset 模式 |
| [令牌桶限流](./design/token-bucket-with-reserve.md) | 流式请求的令牌桶限流设计 |
| [错误处理](./design/error-handling.md) | 统一错误处理架构 |
| [Metrics Dashboard](./design/metrics-dashboard-v2.md) | 指标仪表盘设计 |

### 使用指南

功能配置和使用指南，适合运维和开发者参考。

| 文档 | 描述 |
|------|------|
| [快速开始](./guides/quickstart.md) | 快速启动 Orthic Gateway |
| [配额与限流](./guides/quota.md) | 配置 RPM/TPM/RPD/TPD 限制 |
| [审计日志](./guides/audit.md) | 配置审计日志输出和采集 |
| [加密配置](./guides/encryption.md) | Provider API Key 加密配置 |

### 开发相关

| 文档 | 描述 |
|------|------|
| [开发规范](../CONTRIBUTING.md) | 代码规范和开发指南 |
| [开发路线图](./roadmap/v3/README.md) | v3 开发计划 |
| [进度跟踪](./roadmap/v3/progress.md) | 详细实现进度 |

## 语言

部分文档提供中英双语版本：

- 架构文档：[English](./architecture/README.md) | [中文](./architecture/README.zh-CN.md)
- 开发规范：[English](../CONTRIBUTING.md) | [中文](../CONTRIBUTING.zh-CN.md)
