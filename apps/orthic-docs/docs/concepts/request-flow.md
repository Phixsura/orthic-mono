# 请求流程

本文档从用户视角介绍 Orthic Gateway 的请求处理流程。

## 流程概览

当你的应用发送请求到 Orthic Gateway 时，会经过以下处理流程：

```mermaid
flowchart LR
    App[你的应用] --> Gateway[Orthic Gateway]
    Gateway --> Provider[LLM Provider]
    Provider --> Gateway
    Gateway --> App
```

## 完整请求生命周期

```mermaid
sequenceDiagram
    autonumber
    participant App as 你的应用
    participant Gateway as Orthic Gateway
    participant Provider as LLM Provider

    App->>Gateway: POST /v1/chat/completions<br/>Authorization: Bearer sk-air-xxx<br/>{"model": "my-route", ...}

    Note over Gateway: ① 认证：验证 API Key
    Note over Gateway: ② 路由：根据 model 找到 Provider
    Note over Gateway: ③ 安全检查：PII 检测、注入防护
    Note over Gateway: ④ 配额检查：确认未超限

    Gateway->>Provider: 转发请求

    Provider-->>Gateway: 响应

    Note over Gateway: ⑤ 用量统计：Token 数、成本
    Note over Gateway: ⑥ 审计日志：记录完整信息

    Gateway-->>App: 返回响应
```

## 各阶段详解

### 1. 认证阶段

Gateway 验证你的 API Key 是否有效。

| 检查项 | 说明 |
|--------|------|
| API Key 格式 | 必须是 `sk-air-` 开头的有效格式 |
| Key 状态 | Key 必须是启用状态 |
| 过期时间 | Key 必须未过期 |
| 访问权限 | Key 必须有权访问目标 Route |

**失败响应**：`401 Unauthorized`

### 2. 路由阶段

Gateway 根据请求中的 `model` 字段找到对应的 Route 配置。

```json
{
  "model": "finance-bot"  // 这是 Route 名称，不是实际模型名
}
```

Route 配置决定：
- 使用哪个 Provider（OpenAI、Anthropic、Azure 等）
- 使用哪个实际模型（gpt-4o、claude-3-opus 等）
- 应用哪些安全策略

**失败响应**：`404 Route Not Found`

### 3. 安全检查阶段

Gateway 对请求内容进行安全检查：

| 检查类型 | 作用 | 可配置 |
|----------|------|--------|
| PII 检测 | 识别手机号、身份证等敏感信息 | ✅ |
| 提示注入检测 | 防止恶意提示攻击 | ✅ |
| 敏感词过滤 | 过滤自定义敏感词 | ✅ |
| 签名验证 | 验证请求完整性（可选） | ✅ |

**失败响应**：`400 Bad Request` 或 `403 Forbidden`

### 4. 配额检查阶段

Gateway 检查当前请求是否超出配额限制：

| 配额类型 | 说明 |
|----------|------|
| RPM | 每分钟请求数 |
| TPM | 每分钟 Token 数 |
| RPD | 每天请求数 |
| TPD | 每天 Token 数 |

**失败响应**：`429 Too Many Requests`

### 5. 转发阶段

Gateway 将请求转发到实际的 LLM Provider。

支持的转发模式：
- **直接转发**：Gateway 直接调用 Provider
- **Sidecar 模式**：通过独立进程转发，Provider Key 更安全

### 6. 响应处理阶段

收到 Provider 响应后，Gateway 执行：

| 处理 | 说明 |
|------|------|
| Token 统计 | 计算 prompt tokens 和 completion tokens |
| 成本计算 | 根据模型定价计算本次调用成本 |
| 配额更新 | 更新 TPM/TPD 计数 |
| 审计记录 | 写入完整的请求/响应日志 |

## 流式响应

对于流式请求（`stream: true`），处理流程略有不同：

```mermaid
sequenceDiagram
    participant App as 你的应用
    participant Gateway as Orthic Gateway
    participant Provider as LLM Provider

    App->>Gateway: stream: true
    Gateway->>Provider: 转发

    loop 流式返回
        Provider-->>Gateway: SSE Chunk
        Gateway-->>App: SSE Chunk（实时转发）
    end

    Provider-->>Gateway: [DONE]
    Gateway-->>App: [DONE]

    Note over Gateway: 响应结束后统计用量
```

**特点**：
- 收到即转发，延迟 < 50ms
- 边流边计数 Token
- 响应结束后再执行用量统计

## 错误处理

### 常见错误码

| HTTP 状态码 | 含义 | 建议处理 |
|-------------|------|----------|
| 400 | 请求格式错误或内容被拦截 | 检查请求格式和内容 |
| 401 | 认证失败 | 检查 API Key |
| 403 | 权限不足 | 确认 Key 有访问权限 |
| 404 | Route 不存在 | 检查 model 名称 |
| 429 | 超出配额限制 | 等待或申请更高配额 |
| 500 | Gateway 内部错误 | 联系支持 |
| 502 | Provider 返回错误 | 检查 Provider 状态 |
| 504 | Provider 超时 | 重试或检查网络 |

### 错误响应格式

```json
{
  "error": {
    "code": "RATE_LIMITED",
    "message": "Rate limit exceeded: 100 RPM",
    "type": "quota_error"
  }
}
```

## 下一步

- [Route 配置](./route-config.md) - 了解如何配置路由
- [配额管理](../features/billing/quota.md) - 配置配额限制
- [安全防护](../features/security/guardrails.md) - 配置安全策略
