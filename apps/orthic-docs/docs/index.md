# Orthic - 企业级 LLM Gateway

**一个 API，连接所有大模型。** Orthic 是企业级 LLM Gateway，让你的 AI 应用更安全、更可控、更省钱。

---

## 为什么选择 Orthic?

<table>
<tr>
<td width="50%">

### 🔌 统一接入

一个 API 接入所有 LLM 提供商。OpenAI、Anthropic、Azure、DeepSeek、智谱... 随时切换，业务无感知。

</td>
<td width="50%">

### 🛡️ 安全防护

API Key 加密存储、PII 检测、内容审核、注入防护。企业级安全，开箱即用。

</td>
</tr>
<tr>
<td width="50%">

### 📊 全链路可观测

每次请求的 Token 用量、成本、延迟、成功率一目了然。实时 Dashboard + 完整审计日志。

</td>
<td width="50%">

### 💰 成本可控

按 Route 配置配额限流，精细化成本管理。告别月底账单惊喜。

</td>
</tr>
</table>

---

## 快速开始

**5 分钟** 完成部署，发送第一个请求。

```bash
# 1. 启动服务
docker-compose -f deploy/docker/docker-compose.yaml up -d

# 2. 创建 Route 和 API Key（通过 Dashboard）
open http://localhost:80

# 3. 发送请求
curl http://localhost:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-air-xxx" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "my-route",
    "messages": [{"role": "user", "content": "Hello!"}]
  }'
```

**完全兼容 OpenAI SDK**，只需改两行代码：

```python
from openai import OpenAI

client = OpenAI(
    base_url="http://localhost:8080/v1",  # 改为 Gateway 地址
    api_key="sk-air-xxx"                   # 使用 Orthic API Key
)

response = client.chat.completions.create(
    model="my-route",  # Route 名称，不是模型名
    messages=[{"role": "user", "content": "Hello!"}]
)
```

➡️ [完整快速开始指南](./getting-started/quickstart.md)

---

## 核心功能

### AI Gateway

统一的 LLM 请求入口，提供路由、负载均衡、故障转移能力。

| 功能 | 描述 | 文档 |
|------|------|------|
| **智能路由** | 多 Provider 路由、模型映射、条件路由 | [路由配置](./features/gateway/routing.md) |
| **负载均衡** | 轮询、加权、最少连接 | [负载均衡](./features/gateway/load-balancing.md) |
| **故障转移** | 自动重试、Provider 降级 | [重试与降级](./features/gateway/retry-fallback.md) |
| **缓存** | 响应缓存，降低成本和延迟 | [缓存配置](./features/gateway/caching.md) |

### 安全 & 合规

保护你的 AI 应用免受安全威胁。

| 功能 | 描述 | 文档 |
|------|------|------|
| **API Key 认证** | 密钥管理、权限控制 | [认证](./features/security/authentication.md) |
| **密钥加密** | Provider Key AES-256 加密存储 | [加密](./features/security/encryption.md) |
| **Guardrails** | PII 检测、注入防护、内容审核 | [内容防护](./features/security/guardrails.md) |
| **审计日志** | 完整请求记录，满足合规要求 | [日志](./features/observability/logging.md) |

### 可观测性

全面了解 AI 应用的运行状态。

| 功能 | 描述 | 文档 |
|------|------|------|
| **实时指标** | 延迟、成功率、Token 用量 | [指标系统](./features/observability/metrics.md) |
| **分布式追踪** | OpenTelemetry 集成 | [追踪](./features/observability/tracing.md) |
| **Dashboard** | 可视化监控面板 | [Dashboard](./features/observability/metrics.md#dashboard) |

### 成本管理

精细化控制 AI 使用成本。

| 功能 | 描述 | 文档 |
|------|------|------|
| **配额限流** | RPM / TPM / TPD 多维度限制 | [配额限流](./features/billing/quota.md) |
| **用量统计** | Token 计数、成本分析 | [用量统计](./features/billing/usage.md) |

---

## 支持的 Providers

开箱即用支持主流 LLM 提供商：

| Provider | 类型 | 模型示例 |
|----------|------|----------|
| **OpenAI** | `openai` | GPT-4o, GPT-4 Turbo, GPT-3.5 |
| **Anthropic** | `anthropic` | Claude 3.5 Sonnet, Claude 3 Opus |
| **Azure OpenAI** | `azure_openai` | GPT-4, GPT-3.5 Turbo |
| **DeepSeek** | `deepseek` | DeepSeek Chat, DeepSeek Coder |
| **智谱 AI** | `zhipu` | GLM-4, GLM-3 Turbo |
| **Moonshot** | `moonshot` | Moonshot v1 |
| **Ollama** | `ollama` | Llama 3, Mistral, Qwen |

➡️ [完整 Provider 列表](./integrations/providers.md)

---

## 架构概览

```
┌─────────────────────────────────────────────────────────────────────┐
│                          Your Application                            │
└─────────────────────────────────────────────────────────────────────┘
                                    │
                                    ▼
┌─────────────────────────────────────────────────────────────────────┐
│                         Orthic Gateway                               │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐ │
│  │    Auth     │  │  Guardrails │  │    Quota    │  │   Routing   │ │
│  │  API Key    │  │  PII/Inject │  │  RPM/TPM    │  │  Fallback   │ │
│  └─────────────┘  └─────────────┘  └─────────────┘  └─────────────┘ │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐ │
│  │   Logging   │  │   Metrics   │  │   Tracing   │  │   Caching   │ │
│  └─────────────┘  └─────────────┘  └─────────────┘  └─────────────┘ │
└─────────────────────────────────────────────────────────────────────┘
                                    │
           ┌────────────────────────┼────────────────────────┐
           ▼                        ▼                        ▼
    ┌─────────────┐          ┌─────────────┐          ┌─────────────┐
    │   OpenAI    │          │  Anthropic  │          │    Azure    │
    └─────────────┘          └─────────────┘          └─────────────┘
```

➡️ [详细架构文档](./concepts/architecture.md)

---

## 文档导航

<table>
<tr>
<td width="50%">

### 🚀 入门

- [快速开始](./getting-started/quickstart.md) - 5 分钟上手
- [安装部署](./getting-started/installation.md) - 部署方式
- [第一个请求](./getting-started/first-request.md) - 详细步骤

</td>
<td width="50%">

### 📖 核心概念

- [架构总览](./concepts/architecture.md) - 系统设计
- [请求流程](./concepts/request-flow.md) - 处理链路
- [Route 配置](./concepts/route-config.md) - 核心抽象
- [Sidecar 架构](./concepts/sidecar.md) - 安全隔离

</td>
</tr>
<tr>
<td width="50%">

### 📚 使用指南

- [多 Provider 配置](./guides/multi-provider.md)
- [限流策略](./guides/rate-limiting.md)
- [PII 检测](./guides/pii-detection.md)
- [集成示例](./guides/integration-examples.md)

</td>
<td width="50%">

### 🔧 API 参考

- [Gateway API](./api-reference/gateway-api.md) - OpenAI 兼容 API
- [SDK 参考](./api-reference/sdk-reference.md) - 多语言 SDK
- [错误码](./api-reference/error-codes.md) - 错误处理

</td>
</tr>
<tr>
<td width="50%">

### 🚢 部署运维

- [Docker 部署](./deployment/docker.md)
- [Kubernetes 部署](./deployment/kubernetes.md)
- [配置参考](./deployment/configuration.md)
- [运维监控](./guides/operations.md)

</td>
<td width="50%">

### ❓ 帮助

- [FAQ](./faq.md) - 常见问题
- [故障排查](./guides/troubleshooting.md)
- [支持与资源](./support.md)

</td>
</tr>
</table>

---

## 更新日志

查看 [更新日志](./changelog.md) 了解最新版本信息。
