# Route 配置协议

## 概述

Route 是 Orthic Gateway 的核心配置单元，用于定义 LLM 请求的路由、限流、安全策略等行为。

## 架构设计

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              API Request                                     │
│                         model="finance-bot:dev"                              │
└─────────────────────────────────┬───────────────────────────────────────────┘
                                  │
                                  ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                               Route                                          │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │ name: finance-bot                                                    │    │
│  │ quota: { rpm: 100, tpm: 100000, budget: $100/day }                  │    │
│  │ guardrails: { pii, injection, moderation }                          │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                  │                                           │
│         ┌────────────────────────┼────────────────────────┐                 │
│         ▼                        ▼                        ▼                 │
│  ┌─────────────┐         ┌─────────────┐         ┌─────────────┐           │
│  │ tag: latest │         │ tag: dev    │         │ tag: canary │           │
│  │ (default)   │         │             │         │             │           │
│  ├─────────────┤         ├─────────────┤         ├─────────────┤           │
│  │ strategy:   │         │ strategy:   │         │ strategy:   │           │
│  │ fallback    │         │ single      │         │ weighted    │           │
│  │             │         │             │         │             │           │
│  │ targets:    │         │ targets:    │         │ targets:    │           │
│  │ - gpt-4o    │         │ - deepseek  │         │ - gpt-4o 90%│           │
│  │ - claude    │         │             │         │ - gpt-4  10%│           │
│  └─────────────┘         └─────────────┘         └─────────────┘           │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 核心概念

| 概念 | 说明 | 示例 |
|------|------|------|
| **Route** | 路由入口，定义限流和安全策略 | `finance-bot` |
| **RouteConfig** | 版本化配置，通过 tag 选择 | `latest`, `dev`, `canary`, `v1.0` |
| **Target** | 目标模型，包含 provider 和 model | `{ provider: openai, model: gpt-4o }` |
| **Strategy** | 路由策略，决定如何选择 target | `fallback`, `weighted`, `round_robin` |

## 请求语法

```bash
# 使用默认 tag (latest)
curl -X POST /v1/chat/completions \
  -d '{"model": "finance-bot", "messages": [...]}'

# 使用指定 tag
curl -X POST /v1/chat/completions \
  -d '{"model": "finance-bot:dev", "messages": [...]}'

# 版本化发布
curl -X POST /v1/chat/completions \
  -d '{"model": "finance-bot:v1.0", "messages": [...]}'
```

## 文档目录

| 文档 | 说明 |
|------|------|
| [protocol.md](./protocol.md) | 完整配置协议规范 |
| [fields.md](./fields.md) | 字段参考表 |

## 快速开始

### 最小配置

```yaml
routes:
  my-bot:
    routing:
      strategy: single
      targets:
        - provider: openai
          model: gpt-4o
```

### 生产配置

```yaml
routes:
  finance-bot:
    routing:
      strategy: fallback
      targets:
        - provider: openai
          model: gpt-4o
        - provider: anthropic
          model: claude-3-5-sonnet
    quota:
      rpm: 100
      budget: { daily_usd: 100 }
    guardrails:
      input:
        pii: { enabled: true, action: mask }
        injection: { enabled: true, action: block }
    cache:
      semantic: { enabled: true }
    logging:
      level: full
```

## 处理流程

```
Request → Guardrails(Input) → Cache Check → Routing → Provider
                                               ↓
Response ← Guardrails(Output) ← Transform ← Provider Response
                ↓
           Logging/Audit
```

### 阶段说明

| 阶段 | 配置节 | 说明 |
|------|--------|------|
| 1. 输入检查 | `guardrails.input` | PII、注入检测、敏感词、内容审核 |
| 2. 缓存查询 | `cache` | 精确匹配 / 语义缓存 |
| 3. Prompt 处理 | `prompt` | System prompt 注入、模板变量 |
| 4. 请求转换 | `transform.request` | 参数覆盖、消息截断 |
| 5. 路由决策 | `routing` | 选择 target (fallback/weighted/...) |
| 6. 限流检查 | `quota` | RPM/TPM/预算检查 |
| 7. 发送请求 | - | 转发到 Provider |
| 8. 响应转换 | `transform.response` | 格式标准化、字段过滤 |
| 9. 输出检查 | `guardrails.output` | PII 脱敏、内容过滤 |
| 10. 日志记录 | `logging` | 审计日志、采样 |
