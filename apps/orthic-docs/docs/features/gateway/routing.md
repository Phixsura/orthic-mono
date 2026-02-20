# 路由配置

本文档介绍 Orthic Gateway 的路由配置功能。

## 概述

路由配置决定了请求如何被转发到 LLM Provider。支持：
- 多 Provider 路由
- 模型映射
- 故障转移
- 负载均衡

## 基本路由

### 单 Provider 路由

```yaml
routing:
  provider: openai
  model: gpt-4o
```

请求会直接转发到 OpenAI 的 gpt-4o 模型。

### 模型映射

```yaml
routing:
  provider: openai
  model: gpt-4-turbo  # 实际使用的模型

# 客户端请求 model="my-route"
# 实际转发到 OpenAI gpt-4-turbo
```

## 多 Provider 配置

### Provider 类型

| Provider | 类型 | 说明 |
|----------|------|------|
| OpenAI | `openai` | OpenAI API |
| Anthropic | `anthropic` | Claude API |
| Azure OpenAI | `azure_openai` | Azure 托管的 OpenAI |
| DeepSeek | `deepseek` | DeepSeek API |
| Moonshot | `moonshot` | 月之暗面 |
| Zhipu | `zhipu` | 智谱 AI |
| Ollama | `ollama` | 本地 Ollama |

### 配置 Provider

通过 Web Console 添加 Provider：

1. 进入 **Providers** 页面
2. 点击 **添加 Provider**
3. 填写：
   - **名称**：如 `openai-prod`
   - **类型**：选择 Provider 类型
   - **API Key**：填写 Provider 的 API Key
4. 点击 **创建**

## 故障转移

当主 Provider 失败时，自动切换到备用 Provider。

### 配置示例

```yaml
routing:
  provider: openai
  model: gpt-4o

  fallback:
    - provider: anthropic
      model: claude-3-opus
    - provider: azure_openai
      model: gpt-4
```

### 触发条件

```yaml
fallback:
  - provider: anthropic
    model: claude-3-opus
    conditions:
      - error_type: rate_limit    # 触发限流
      - error_type: timeout       # 请求超时
      - error_type: unavailable   # 服务不可用
      - status_code: 503          # 特定状态码
```

### 降级策略

| 策略 | 描述 |
|------|------|
| `sequential` | 按顺序尝试（默认） |
| `parallel` | 并行请求，取最快响应 |

```yaml
fallback:
  strategy: sequential
  max_attempts: 3
  providers:
    - provider: anthropic
      model: claude-3-opus
    - provider: azure_openai
      model: gpt-4
```

## 重试配置

```yaml
retry:
  enabled: true
  max_attempts: 3
  initial_delay_ms: 1000
  max_delay_ms: 30000
  backoff: exponential  # exponential | linear | constant

  # 可重试的错误
  retryable_errors:
    - timeout
    - rate_limit
    - 500
    - 502
    - 503
```

## 超时配置

```yaml
timeout:
  connect_ms: 5000      # 连接超时
  request_ms: 60000     # 请求超时
  stream_idle_ms: 30000 # 流式响应空闲超时
```

## 请求转换

### 添加 System Prompt

```yaml
transform:
  request:
    system_prompt: |
      You are a helpful assistant for financial analysis.
      Always be accurate and cite sources.
```

### 添加请求头

```yaml
transform:
  request:
    add_headers:
      X-Custom-Header: "value"
      X-Request-Source: "orthic"
```

### 参数覆盖

```yaml
transform:
  request:
    override_params:
      temperature: 0.7
      max_tokens: 2048
```

## 条件路由

根据请求内容动态选择 Provider：

```yaml
routing:
  rules:
    - condition:
        model_contains: "vision"
      provider: openai
      model: gpt-4-vision-preview

    - condition:
        input_tokens_gt: 100000
      provider: anthropic
      model: claude-3-opus  # 支持更长上下文

    - default:
        provider: openai
        model: gpt-4o
```

## 通过 Web Console 配置

### 创建 Route

1. 进入 **Routes** 页面
2. 点击 **创建 Route**
3. 填写基本信息：
   - **名称**：如 `my-route`
   - **主 Provider**：选择 Provider
   - **模型**：选择或输入模型名称
4. 配置高级选项（可选）：
   - **Fallback**：添加备用 Provider
   - **重试**：配置重试策略
5. 点击 **创建**

### 更新路由配置

1. 在 **Routes** 页面选择 Route
2. 进入 **Configuration** 标签页
3. 修改配置
4. 点击 **保存**

## 最佳实践

### 1. 生产环境配置

```yaml
routing:
  provider: openai
  model: gpt-4o

fallback:
  - provider: azure_openai
    model: gpt-4
    conditions:
      - error_type: rate_limit

retry:
  enabled: true
  max_attempts: 3

timeout:
  request_ms: 30000
```

### 2. 成本优化

```yaml
routing:
  rules:
    # 简单任务用便宜模型
    - condition:
        input_tokens_lt: 1000
      provider: openai
      model: gpt-3.5-turbo

    # 复杂任务用高级模型
    - default:
        provider: openai
        model: gpt-4o
```

### 3. 高可用配置

```yaml
fallback:
  strategy: sequential
  providers:
    - provider: openai      # 主
    - provider: azure       # 备用 1
    - provider: anthropic   # 备用 2

retry:
  max_attempts: 3
  backoff: exponential
```

## 下一步

- [负载均衡](./load-balancing.md) - 多 Key 负载均衡
- [重试与降级](./retry-fallback.md) - 详细的容错配置
- [Route 配置](../../concepts/route-config.md) - RouteConfig 完整字段
