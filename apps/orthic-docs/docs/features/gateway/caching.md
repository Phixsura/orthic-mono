# 响应缓存

缓存 LLM 响应，降低成本和延迟。相同或相似的请求直接返回缓存结果，无需调用 Provider。

---

## 缓存类型

### 精确匹配缓存

完全相同的请求直接命中缓存。

**匹配条件**：
- 相同的 `messages` 内容
- 相同的 `model`（Route）
- 相同的参数（`temperature`、`max_tokens` 等）

```yaml
caching:
  enabled: true
  type: exact
  ttl: 3600  # 缓存 1 小时
```

**适用场景**：
- 重复查询（如常见问题解答）
- 批量处理中的重复请求
- 测试和开发环境

### 语义缓存

语义相似的请求也能命中缓存，即使措辞不完全相同。

```yaml
caching:
  enabled: true
  type: semantic
  ttl: 3600
  similarity_threshold: 0.95  # 相似度阈值
```

**匹配原理**：
1. 将请求文本转换为向量
2. 与缓存中的请求向量计算余弦相似度
3. 超过阈值则命中缓存

**示例**：

```
请求 1: "What is the capital of France?"
请求 2: "Tell me the capital city of France"
相似度: 0.97 → 命中缓存
```

**适用场景**：
- 用户可能用不同方式问同一个问题
- FAQ 场景
- 客服机器人

---

## 配置选项

### 基础配置

```yaml
caching:
  enabled: true
  type: exact          # exact | semantic
  ttl: 3600            # 缓存有效期（秒）
  max_tokens: 4096     # 超过此 Token 数不缓存
```

### 语义缓存配置

```yaml
caching:
  enabled: true
  type: semantic
  ttl: 3600
  similarity_threshold: 0.95  # 相似度阈值 (0.0-1.0)
  embedding_model: text-embedding-3-small  # 用于计算相似度的模型
```

### 缓存键配置

自定义哪些参数参与缓存键计算：

```yaml
caching:
  enabled: true
  cache_key_params:
    - messages          # 消息内容（必需）
    - temperature       # 温度参数
    - max_tokens        # 最大 Token
    # 不包含 user 字段，不同用户可共享缓存
```

### 条件缓存

仅对特定请求启用缓存：

```yaml
caching:
  enabled: true
  conditions:
    # 仅缓存短请求
    max_input_tokens: 1000
    # 仅缓存低温度请求（结果确定性高）
    temperature_lte: 0.3
    # 排除流式请求
    stream: false
```

---

## 缓存存储

### Redis（推荐）

```yaml
caching:
  storage: redis
  redis:
    url: redis://localhost:6379
    prefix: orthic:cache:
```

### 内存缓存

```yaml
caching:
  storage: memory
  memory:
    max_size: 1000  # 最大缓存条目数
```

> **注意**：内存缓存在重启后丢失，多实例部署时不共享。生产环境建议使用 Redis。

---

## 缓存行为

### 缓存命中

响应头包含缓存信息：

```
X-Cache: HIT
X-Cache-Age: 1234  # 缓存已存在秒数
```

**成本节省**：
- 缓存命中不计入 Token 用量
- 不消耗 Provider 配额
- 响应延迟大幅降低

### 缓存未命中

```
X-Cache: MISS
```

响应会被写入缓存（如果满足缓存条件）。

### 强制刷新

跳过缓存，强制调用 Provider：

```bash
curl -X POST http://gateway:8080/v1/chat/completions \
  -H "Authorization: Bearer sk-air-xxx" \
  -H "X-Cache-Control: no-cache" \
  -d '...'
```

---

## 最佳实践

### 1. 设置合理的 TTL

| 场景 | 建议 TTL |
|------|----------|
| 实时性要求高 | 60-300 秒 |
| 一般应用 | 3600 秒（1 小时） |
| 静态内容问答 | 86400 秒（1 天） |

### 2. 语义缓存阈值

| 阈值 | 效果 |
|------|------|
| 0.99 | 非常严格，仅极相似请求命中 |
| 0.95 | 推荐，平衡命中率和准确性 |
| 0.90 | 宽松，可能命中语义有差异的请求 |

### 3. 不适合缓存的场景

- 需要实时信息的请求
- 高 `temperature` 的创意生成
- 个性化内容（依赖用户上下文）
- 流式响应（通常不缓存）

### 4. 监控缓存效果

关注以下指标：

| 指标 | 说明 |
|------|------|
| `cache_hit_rate` | 缓存命中率 |
| `cache_latency_ms` | 缓存响应延迟 |
| `cache_size` | 当前缓存条目数 |

---

## 配置示例

### 生产环境推荐

```yaml
caching:
  enabled: true
  type: exact
  ttl: 3600
  storage: redis
  redis:
    url: redis://redis:6379
    prefix: orthic:cache:
  conditions:
    stream: false
    temperature_lte: 0.5
```

### 高命中率配置

```yaml
caching:
  enabled: true
  type: semantic
  ttl: 7200
  similarity_threshold: 0.92
  storage: redis
  redis:
    url: redis://redis:6379
```

---

## 下一步

- [配额限流](../billing/quota.md) - 配合缓存进一步控制成本
- [指标系统](../observability/metrics.md) - 监控缓存效果
