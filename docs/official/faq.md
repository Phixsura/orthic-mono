# 常见问题

本文档解答 Orthic Gateway 的常见问题。

## 基础问题

### Q: Orthic Gateway 是什么？

Orthic Gateway 是一个企业级 LLM 网关，提供：
- OpenAI 兼容的统一 API
- 多 Provider 路由和负载均衡
- 配额限流和成本控制
- 安全防护（PII 检测、注入防护）
- 可观测性（指标、日志、追踪）

### Q: 支持哪些 LLM Provider？

目前支持：
- OpenAI（GPT-4、GPT-4o、GPT-4o-mini）
- Anthropic（Claude 3 Opus/Sonnet/Haiku）
- Azure OpenAI
- AWS Bedrock
- 本地 Ollama

### Q: 是否支持流式响应？

是的，完全支持 SSE（Server-Sent Events）流式响应，延迟 < 50ms。

### Q: 需要修改现有代码吗？

修改很少。只需将 API 端点改为 Orthic Gateway 地址，使用 Orthic API Key，并将 `model` 改为 Route 名称。

```python
# 原代码（直接调用 OpenAI）
client = OpenAI(api_key="sk-xxx")
response = client.chat.completions.create(
    model="gpt-4o",  # 直接指定模型
    messages=[...]
)

# 使用 Orthic（必须通过 Route）
client = OpenAI(
    base_url="http://gateway/v1",
    api_key="sk-air-xxx"
)
response = client.chat.completions.create(
    model="production-bot",  # Route 名称，而非模型名
    messages=[...]
)
```

> **注意**：Orthic 不支持直接指定底层模型名称，必须使用预先配置的 Route。Route 决定了请求的路由策略、配额、安全策略等。

## 部署问题

### Q: 最低硬件要求是什么？

| 组件 | 最低配置 | 推荐配置 |
|------|---------|---------|
| Gateway | 1 CPU, 512MB | 2 CPU, 2GB |
| PostgreSQL | 1 CPU, 1GB | 2 CPU, 4GB |
| Redis | 1 CPU, 256MB | 1 CPU, 1GB |

### Q: 支持哪些部署方式？

- Docker / Docker Compose
- Kubernetes (Helm Chart)
- 源码编译

### Q: 如何实现高可用？

1. 部署多个 Gateway 实例
2. 使用负载均衡器（Nginx、HAProxy、K8s Ingress）
3. PostgreSQL 主从复制
4. Redis 哨兵或集群

### Q: 数据存储在哪里？

- **PostgreSQL**：配置、API Key、审计日志
- **Redis**：缓存、配额计数器
- Provider API Key 加密存储在 PostgreSQL

## 安全问题

### Q: API Key 如何存储？

Orthic API Key 使用 SHA-256 哈希存储，原文永不保存。

### Q: Provider API Key 如何保护？

使用 AES-256-GCM 加密存储。可选 Sidecar 模式进一步隔离。

### Q: 如何防止 Provider Key 泄露？

1. 加密存储
2. Sidecar 进程隔离
3. 审计日志追踪
4. 定期轮换

### Q: PII 检测准确率如何？

内置正则检测准确率约 95%。可集成 AWS Comprehend 等 ML 服务提高准确率。

## 性能问题

### Q: Gateway 会增加多少延迟？

- 认证 + 配额检查：< 5ms
- PII 检测（本地）：< 10ms
- 总体开销：< 20ms

### Q: 最大支持多少 QPS？

单实例可支持 1000+ QPS。横向扩展可支持更高。

### Q: 如何优化性能？

1. 启用 L1 本地缓存
2. 增加连接池大小
3. 调整工作线程数
4. 使用 Unix Socket（Sidecar）

## 配额问题

### Q: 配额是实时生效的吗？

是的，RPM/TPM 使用 Redis 原子计数，实时生效。

### Q: 配额用完后如何处理？

默认返回 HTTP 429。可配置：
- 队列等待
- 降级到便宜模型
- 自定义响应

### Q: 如何重置配额？

通过 Web Console 的 **Routes** 页面：
1. 选择对应 Route
2. 进入 **Quota** 标签页
3. 点击 **重置配额**

## 监控问题

### Q: 支持哪些监控系统？

- Prometheus（原生支持）
- Grafana（预置 Dashboard）
- Jaeger / Tempo（追踪）
- 任何支持 OTLP 的系统

### Q: 如何查看实时 QPS？

```promql
rate(orthic_gateway_requests_total[1m])
```

### Q: 日志保留多久？

默认 30 天，可配置。

## 故障排查

### Q: 请求返回 401

检查：
1. API Key 是否正确
2. API Key 是否启用
3. API Key 是否过期

### Q: 请求返回 429

原因：配额超限

解决：
1. 等待配额重置
2. 提升配额限制
3. 使用多个 API Key

### Q: 请求返回 502

原因：Provider 不可用

检查：
1. Provider 服务状态
2. Provider API Key 有效性
3. 网络连接

### Q: 流式响应中断

可能原因：
1. 客户端超时设置过短
2. 代理超时设置
3. 网络不稳定

解决：
```yaml
server:
  request_timeout: 300  # 5 分钟
```

### Q: 日志中出现 "connection pool exhausted"

原因：数据库连接不足

解决：
```yaml
database:
  max_connections: 50  # 增加连接数
```

## 功能请求

### Q: 是否支持响应缓存？

是的，可配置基于请求内容的缓存：

```yaml
cache:
  response:
    enabled: true
    ttl_seconds: 3600
```

### Q: 是否支持 A/B 测试？

是的，通过 RouteConfig 实验功能：

```yaml
routing:
  experiment:
    enabled: true
    variants:
      - name: control
        weight: 50
        model: gpt-4o
      - name: treatment
        weight: 50
        model: claude-3-sonnet
```

### Q: 是否支持自定义 Provider？

是的，实现 Provider 接口即可添加自定义 Provider。

## 获取帮助

如有问题，请联系内部技术支持团队。
