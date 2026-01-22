# Orthic Documentation

Orthic 是一个企业级 LLM Gateway，提供统一的 API 接入、安全防护、成本管理和可观测性能力。

## 快速导航

<table>
<tr>
<td width="50%">

### 入门

- [快速开始](./getting-started/quickstart.md) - 5 分钟上手
- [安装部署](./getting-started/installation.md) - 部署到生产环境
- [第一个请求](./getting-started/first-request.md) - 发送你的第一个 LLM 请求

</td>
<td width="50%">

### 核心概念

- [架构总览](./concepts/architecture.md) - 系统架构设计
- [请求流程](./concepts/request-flow.md) - 请求处理链路
- [Route 配置](./concepts/route-config.md) - 路由与配置管理
- [Route Protocol](./concepts/route-protocol.md) - 完整配置规范
- [Sidecar 架构](./concepts/sidecar.md) - 安全隔离与审计能力

</td>
</tr>
</table>

## 产品功能

### Gateway 核心

| 功能 | 描述 |
|------|------|
| [路由配置](./features/gateway/routing.md) | 多 Provider 路由、模型映射 |
| [负载均衡](./features/gateway/load-balancing.md) | 轮询、加权、最少连接 |
| [重试与降级](./features/gateway/retry-fallback.md) | 自动重试、故障转移 |
| [Webhooks](./features/gateway/webhooks.md) | 事件通知、实时告警 |

### 安全与合规

| 功能 | 描述 |
|------|------|
| [API Key 认证](./features/security/authentication.md) | 密钥管理与验证 |
| [密钥加密](./features/security/encryption.md) | Provider Key 加密存储 |
| [内容防护](./features/security/guardrails.md) | PII 检测、注入防护 |

### 可观测性

| 功能 | 描述 |
|------|------|
| [指标系统](./features/observability/metrics.md) | Prometheus 指标、Dashboard |
| [审计日志](./features/observability/logging.md) | 请求日志、合规审计 |
| [分布式追踪](./features/observability/tracing.md) | OpenTelemetry 集成 |

### 成本管理

| 功能 | 描述 |
|------|------|
| [配额限流](./features/billing/quota.md) | RPM/TPM/TPD 限制 |
| [用量统计](./features/billing/usage.md) | Token 计数、成本分析 |

## 使用指南

场景化的配置指南：

- [多 Provider 配置](./guides/multi-provider.md) - 配置多个 LLM 提供商
- [限流策略](./guides/rate-limiting.md) - 配置 API 限流规则
- [PII 检测](./guides/pii-detection.md) - 配置敏感信息检测
- [集成示例](./guides/integration-examples.md) - 各语言/框架集成代码示例

## API 参考

| 文档 | 描述 |
|------|------|
| [Gateway API](./api-reference/gateway-api.md) | OpenAI 兼容 API 完整参考 |
| [SDK 参考](./api-reference/sdk-reference.md) | Python/JS/Go/Rust/Java SDK |
| [错误码](./api-reference/error-codes.md) | 完整错误码列表与处理建议 |
| [API Playground](./api-reference/playground.md) | 在线测试 API |

> **注意**：Route、API Key 等资源的管理请通过 Web Console 操作。

## 部署运维

- [Docker 部署](./deployment/docker.md) - 使用 Docker 部署
- [Kubernetes 部署](./deployment/kubernetes.md) - 使用 Helm Chart 部署
- [配置参考](./deployment/configuration.md) - 完整配置选项
- [运维监控](./guides/operations.md) - 健康检查、告警配置、日志收集
- [容量规划](./guides/capacity-planning.md) - 资源估算与扩缩容
- [升级迁移](./guides/upgrade-migration.md) - 版本升级与配置迁移
- [安全最佳实践](./guides/security-best-practices.md) - 生产环境安全加固
- [故障排查](./guides/troubleshooting.md) - 问题诊断与解决

## 更多资源

- [变更日志](./changelog.md) - 版本更新记录
- [FAQ](./faq.md) - 常见问题解答
- [支持与资源](./support.md) - 获取帮助、报告问题、社区资源
