# 多 Provider 配置指南

本指南介绍如何配置多 LLM Provider 以实现高可用和成本优化。

## 架构概览

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        多 Provider 路由架构                                  │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│                           用户请求                                           │
│                              │                                               │
│                              ▼                                               │
│                      ┌─────────────┐                                        │
│                      │   Gateway   │                                        │
│                      │  路由决策   │                                        │
│                      └──────┬──────┘                                        │
│                             │                                               │
│          ┌──────────────────┼──────────────────┐                           │
│          │                  │                  │                           │
│          ▼                  ▼                  ▼                           │
│   ┌─────────────┐    ┌─────────────┐    ┌─────────────┐                   │
│   │   OpenAI    │    │  Anthropic  │    │    Azure    │                   │
│   │  Primary    │    │  Fallback   │    │   Backup    │                   │
│   │             │    │             │    │             │                   │
│   │ • gpt-4o    │    │ • claude-3  │    │ • gpt-4o    │                   │
│   │ • gpt-4o-   │    │ • claude-3  │    │ • gpt-4    │                   │
│   │   mini      │    │   opus      │    │             │                   │
│   └──────┬──────┘    └──────┬──────┘    └──────┬──────┘                   │
│          │                  │                  │                           │
│          └──────────────────┴──────────────────┘                           │
│                             │                                               │
│                             ▼                                               │
│   ┌─────────────────────────────────────────────────────────────────────┐  │
│   │                         路由策略                                      │  │
│   │  • fallback: 主备切换，失败时尝试下一个                               │  │
│   │  • weighted: 按权重分配流量，A/B 测试                                 │  │
│   │  • round_robin: 轮询负载均衡                                          │  │
│   │  • geo: 按地域路由                                                    │  │
│   └─────────────────────────────────────────────────────────────────────┘  │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 场景

- **高可用**：主 Provider 故障时自动切换
- **成本优化**：根据任务选择最优模型
- **地域合规**：不同地区使用不同 Provider
- **负载分散**：避免单 Provider 限流

## 配置 Provider

### 添加 Provider

通过 Web Console 添加 Provider：

1. 登录 Web Console
2. 进入 **Providers** 页面
3. 点击 **添加 Provider**
4. 填写配置信息：
   - **名称**：如 `openai-primary`
   - **类型**：选择 Provider 类型
   - **API Key**：填写 Provider 的 API Key
   - **启用状态**：开启

支持的 Provider 类型及配置：

| Provider | 必填字段 |
|----------|----------|
| OpenAI | API Key |
| Anthropic | API Key |
| Azure OpenAI | API Key, Deployment ID, API Version |
| AWS Bedrock | Region, Access Key, Secret Key |
| Ollama | Base URL |

### Provider 类型

| 类型 | 描述 | 兼容模型 |
|------|------|----------|
| `openai` | OpenAI 官方 | gpt-4o, gpt-4o-mini |
| `anthropic` | Anthropic 官方 | claude-3-opus, claude-3-sonnet |
| `azure` | Azure OpenAI | gpt-4, gpt-4o |
| `bedrock` | AWS Bedrock | claude, titan |
| `vertex` | GCP Vertex AI | gemini, palm |
| `ollama` | 本地 Ollama | llama, mistral |

## 场景一：故障自动切换

### 配置 Fallback

```yaml
routes:
  - name: production-api
    routing:
      provider: openai
      model: gpt-4o

      fallback:
        - provider: anthropic
          model: claude-3-sonnet
          conditions:
            - error_type: rate_limit
            - error_type: timeout
            - error_type: server_error

        - provider: azure
          model: gpt-4o
          conditions:
            - error_type: any
```

### 工作流程

```
Request
   │
   ▼
OpenAI (Primary)
   │
   ├── Success → Response
   │
   └── Error (rate_limit/timeout)
         │
         ▼
   Anthropic (Fallback 1)
         │
         ├── Success → Response
         │
         └── Error
               │
               ▼
         Azure (Fallback 2)
               │
               └── Response / Final Error
```

### 客户端体验

客户端无感知，始终使用相同 API：

```python
# 客户端代码无需修改
response = client.chat.completions.create(
    model="production-api",
    messages=[{"role": "user", "content": "Hello"}]
)

# 响应头包含实际使用的 Provider
# X-Provider-Used: anthropic
```

## 场景二：负载均衡

### 多 Key 轮询

```yaml
routes:
  - name: high-volume-api
    routing:
      provider: openai
      model: gpt-4o

      load_balance:
        strategy: round_robin
        provider_keys:
          - key_id: openai-key-1
          - key_id: openai-key-2
          - key_id: openai-key-3
```

### 加权负载

```yaml
load_balance:
  strategy: weighted
  provider_keys:
    - key_id: openai-key-1
      weight: 50    # 50% 流量
    - key_id: openai-key-2
      weight: 30    # 30% 流量
    - key_id: openai-key-3
      weight: 20    # 20% 流量
```

### 最少连接

```yaml
load_balance:
  strategy: least_connections
  provider_keys:
    - key_id: openai-key-1
    - key_id: openai-key-2
```

## 场景三：成本优化路由

### 按模型选择 Provider

```yaml
routes:
  - name: cost-optimized
    routing:
      # 默认使用便宜模型
      provider: openai
      model: gpt-4o-mini

      # 复杂任务升级
      upgrade:
        conditions:
          - input_tokens_gt: 2000
          - system_prompt_contains: "complex"
        to:
          provider: openai
          model: gpt-4o
```

### A/B 测试

```yaml
routes:
  - name: ab-test
    routing:
      experiment:
        enabled: true
        variants:
          - name: control
            weight: 50
            provider: openai
            model: gpt-4o
          - name: treatment
            weight: 50
            provider: anthropic
            model: claude-3-sonnet
```

## 场景四：地域路由

### 按来源 IP 路由

```yaml
routes:
  - name: geo-routing
    routing:
      geo:
        default:
          provider: openai
          model: gpt-4o

        regions:
          - match: ["CN", "HK", "TW"]
            provider: azure-eastasia
            model: gpt-4o

          - match: ["EU", "UK"]
            provider: azure-westeurope
            model: gpt-4o
```

## 监控多 Provider

### Provider 健康度

```promql
# 各 Provider 成功率
sum by (provider) (rate(orthic_gateway_requests_total{status="success"}[5m]))
/
sum by (provider) (rate(orthic_gateway_requests_total[5m]))
```

### Fallback 触发率

```promql
# Fallback 使用率
sum(rate(orthic_fallback_total[5m]))
/
sum(rate(orthic_gateway_requests_total[5m]))
```

### Provider 延迟对比

```promql
# P50 延迟对比
histogram_quantile(0.5,
  sum by (provider, le) (
    rate(orthic_gateway_request_duration_seconds_bucket[5m])
  )
)
```

## 最佳实践

### 1. Provider 优先级

```
Primary   → 最便宜/最快的
Fallback1 → 可靠但较贵的
Fallback2 → 完全不同的 Provider（避免共同故障点）
```

### 2. 健康检查

```yaml
providers:
  - name: openai
    health_check:
      enabled: true
      interval_seconds: 30
      timeout_seconds: 5
      unhealthy_threshold: 3
```

### 3. 熔断器

```yaml
providers:
  - name: openai
    circuit_breaker:
      enabled: true
      error_threshold: 0.5    # 50% 错误率触发
      open_duration_seconds: 60
```

### 4. 成本控制

```yaml
routes:
  - name: production
    routing:
      provider: openai
      model: gpt-4o

    quota:
      daily_budget_cents: 10000

      # 超过预算时自动降级
      on_budget_exceeded: degrade
      degrade_model: gpt-4o-mini
```

## 故障排查

### Provider 不可用

通过 Web Console 检查：

1. 进入 **Providers** 页面
2. 查看 Provider 状态指示器
3. 点击 Provider 查看健康检查详情

或查看 **Logs** 页面筛选错误日志。

### Fallback 未生效

检查 Fallback 条件配置：

1. 进入 **Routes** 页面
2. 选择对应 Route
3. 查看 **Routing** 配置中的 Fallback 条件

确认错误类型匹配 Fallback 条件。

## 下一步

- [负载均衡](../features/gateway/load-balancing.md) - 详细配置
- [重试降级](../features/gateway/retry-fallback.md) - 重试策略
- [监控指标](../features/observability/metrics.md) - Provider 监控
