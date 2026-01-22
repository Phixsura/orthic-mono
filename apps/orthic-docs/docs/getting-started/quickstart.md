# 快速开始

本指南帮助你在 10 分钟内完成 Orthic Gateway 的部署和首次调用。完成后，你将：

- 运行一个完整的 Gateway 环境
- 理解 Route 的核心概念
- 成功发送一个经过 Gateway 代理的 LLM 请求
- 在 Dashboard 中看到这次请求的审计记录

## 你需要准备什么

| 依赖 | 用途 | 如何获取 |
|------|------|----------|
| Docker + Docker Compose | 运行 Gateway 及依赖服务 | [docker.com](https://docker.com) |
| LLM Provider API Key | Gateway 需要转发请求到真实的 LLM | OpenAI/Anthropic 官网申请 |

## 第一步：启动服务

```bash
cd orthic
docker-compose -f deploy/docker/docker-compose.yaml up -d
```

**启动后你会得到什么：**

| 服务 | 地址 | 作用 |
|------|------|------|
| Gateway | `http://localhost:8080` | 接收 LLM 请求的代理入口 |
| Console | `http://localhost:3000` | 管理 API，配置 Route/Key |
| Dashboard | `http://localhost:80` | Web 管理界面 |
| PostgreSQL | `localhost:5432` | 存储配置和审计日志 |
| Redis | `localhost:6379` | 缓存和配额计数 |

**如何验证启动成功：**

```bash
curl http://localhost:8080/health
# 预期输出: {"status":"ok"}
```

## 第二步：添加 Provider

Provider 是 Gateway 背后真正提供 LLM 能力的服务（如 OpenAI）。

```bash
curl -X POST http://localhost:3000/api/v1/providers \
  -H "Content-Type: application/json" \
  -d '{
    "name": "openai-main",
    "provider_type": "openai",
    "base_url": "https://api.openai.com/v1",
    "api_key": "sk-proj-你的OpenAI密钥"
  }'
```

**返回示例：**
```json
{
  "id": "prov_abc123",
  "name": "openai-main",
  "provider_type": "openai",
  "enabled": true
}
```

> **Provider Key 安全性**：你提供的 OpenAI API Key 会被 AES-256-GCM 加密后存储，Gateway 进程永远不会接触到明文。详见 [Sidecar 架构](../concepts/sidecar.md)。

## 第三步：创建 Route

**为什么需要 Route？**

Orthic 的核心设计原则是：**所有 LLM 请求必须通过 Route**，不允许直接指定模型。这不是限制，而是为了：

1. **统一管控**：每个 Route 绑定配额、安全策略、审计配置
2. **灵活切换**：修改 Route 配置即可切换底层模型，调用方无感知
3. **成本可控**：按 Route 统计用量和成本，而非按模型

```bash
curl -X POST http://localhost:3000/api/v1/routes \
  -H "Content-Type: application/json" \
  -d '{
    "name": "gpt4o-standard",
    "provider_id": "prov_abc123",
    "model": "gpt-4o",
    "config": {
      "quota": {
        "rpm": 60,
        "tpm": 100000
      }
    }
  }'
```

**返回示例：**
```json
{
  "id": "route_xyz789",
  "name": "gpt4o-standard",
  "enabled": true
}
```

现在你有了一个名为 `gpt4o-standard` 的 Route，它：
- 底层使用 OpenAI 的 gpt-4o 模型
- 限制每分钟 60 次请求、10 万 Token

## 第四步：创建 API Key

API Key 是调用方访问 Gateway 的凭证。

```bash
curl -X POST http://localhost:3000/api/v1/api-keys \
  -H "Content-Type: application/json" \
  -d '{
    "name": "my-first-key",
    "route_ids": ["route_xyz789"]
  }'
```

**返回示例：**
```json
{
  "id": "key_def456",
  "name": "my-first-key",
  "key": "sk-air-ws1_xxxxxxxxxxxxxxxxxxxx"
}
```

> **重要**：`key` 字段只会返回一次，请立即保存。如果丢失，需要重新创建。

## 第五步：发送请求

现在用你的 API Key 调用 Gateway：

```bash
curl http://localhost:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-air-ws1_xxxxxxxxxxxxxxxxxxxx" \
  -H "Content-Type: application/json" \
  -d '{
    "model": "gpt4o-standard",
    "messages": [
      {"role": "user", "content": "用一句话解释什么是 API Gateway"}
    ]
  }'
```

**关键点：`model` 字段填写 Route 名称**

```
❌ "model": "gpt-4o"           → 返回 404 route_not_found
✅ "model": "gpt4o-standard"   → 正确，使用你创建的 Route
```

**预期响应：**
```json
{
  "id": "chatcmpl-xxx",
  "model": "gpt-4o",
  "choices": [
    {
      "message": {
        "role": "assistant",
        "content": "API Gateway 是一个统一入口，负责接收、验证、路由和管理所有 API 请求。"
      }
    }
  ],
  "usage": {
    "prompt_tokens": 18,
    "completion_tokens": 25,
    "total_tokens": 43
  }
}
```

## 第六步：查看审计记录

每次请求都会被记录。查看刚才的请求：

```bash
curl "http://localhost:3000/api/v1/logs?limit=1"
```

**返回示例：**
```json
{
  "logs": [
    {
      "log_id": "log_abc123",
      "timestamp": "2024-01-15T10:30:00Z",
      "route_id": "route_xyz789",
      "route_name": "gpt4o-standard",
      "api_key_id": "key_def456",
      "provider": "openai",
      "model": "gpt-4o",
      "input_tokens": 18,
      "output_tokens": 25,
      "cost_cents": 0.35,
      "latency_ms": 1200,
      "status": "success"
    }
  ]
}
```

**你能看到什么：**
- 谁（api_key_id）在什么时候（timestamp）调用了什么（route_name）
- 消耗了多少资源（tokens）和成本（cost_cents）
- 请求是否成功、耗时多少

## 使用 OpenAI SDK

Orthic 完全兼容 OpenAI SDK，只需修改两处：

```python
from openai import OpenAI

client = OpenAI(
    base_url="http://localhost:8080/v1",    # 改为 Gateway 地址
    api_key="sk-air-ws1_xxxxxxxxxxxxxxxxxxxx"  # 使用 Orthic API Key
)

response = client.chat.completions.create(
    model="gpt4o-standard",  # Route 名称，不是 "gpt-4o"
    messages=[
        {"role": "user", "content": "Hello!"}
    ]
)

print(response.choices[0].message.content)
```

## 常见问题

### 请求返回 404 route_not_found

**原因**：`model` 字段填写了底层模型名而非 Route 名称。

```bash
# 错误
"model": "gpt-4o"

# 正确
"model": "gpt4o-standard"  # 你创建的 Route 名称
```

### 请求返回 401 unauthorized

**检查项**：
1. API Key 格式是否正确（以 `sk-air-` 开头）
2. API Key 是否已启用
3. API Key 是否有权访问该 Route

### 请求返回 429 rate_limited

**原因**：超出 Route 配置的配额（rpm/tpm）。

**解决**：
- 等待下一分钟
- 或修改 Route 配置提升配额

## 你刚才做了什么？

```
                                    你完成的配置
                                         │
    ┌────────────────────────────────────┼────────────────────────────────────┐
    │                                    ▼                                     │
    │  ┌─────────────┐    ┌─────────────────────┐    ┌─────────────────────┐  │
    │  │  API Key    │───▶│       Route         │───▶│     Provider        │  │
    │  │             │    │                     │    │                     │  │
    │  │ sk-air-xxx  │    │ name: gpt4o-standard│    │ name: openai-main   │  │
    │  │             │    │ quota: 60 rpm       │    │ type: openai        │  │
    │  │             │    │ model: gpt-4o       │    │ key: sk-proj-xxx    │  │
    │  └─────────────┘    └─────────────────────┘    └─────────────────────┘  │
    │        │                      │                          │              │
    │        │                      │                          │              │
    │        ▼                      ▼                          ▼              │
    │   认证调用方              控制配额/策略              连接真实 LLM         │
    │                                                                         │
    └─────────────────────────────────────────────────────────────────────────┘
```

## 下一步

| 目标 | 文档 |
|------|------|
| 理解 Gateway 架构设计 | [架构总览](../concepts/architecture.md) |
| 配置多 Provider 高可用 | [多 Provider 配置](../guides/multi-provider.md) |
| 设置更精细的配额控制 | [配额限流](../features/billing/quota.md) |
| 启用 PII 检测保护隐私 | [PII 检测指南](../guides/pii-detection.md) |
| 部署到生产环境 | [Kubernetes 部署](../deployment/kubernetes.md) |
