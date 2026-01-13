# Route 配置字段参考

## 目录

1. [顶层字段](#1-顶层字段)
2. [Routing 路由配置](#2-routing-路由配置)
3. [Quota 限流配置](#3-quota-限流配置)
4. [Guardrails 安全策略](#4-guardrails-安全策略)
5. [Prompt 工程配置](#5-prompt-工程配置)
6. [Transform 转换配置](#6-transform-转换配置)
7. [Cache 缓存配置](#7-cache-缓存配置)
8. [Security 安全配置](#8-security-安全配置)
9. [Logging 日志配置](#9-logging-日志配置)

---

## 1. 顶层字段

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `name` | string | ✓ | - | 路由名称，用于 API 请求中的 model 字段 |
| `description` | string | | - | 路由描述 |
| `enabled` | bool | | `true` | 是否启用 |
| `routing` | object | ✓ | - | 路由策略配置 |
| `quota` | object | | - | 限流与预算配置 |
| `guardrails` | object | | - | 安全策略配置 |
| `prompt` | object | | - | Prompt 工程配置 |
| `transform` | object | | - | 格式转换配置 |
| `cache` | object | | - | 缓存配置 |
| `security` | object | | - | 安全配置 (签名验证、IP 白名单) |
| `logging` | object | | - | 日志配置 |

---

## 2. Routing 路由配置

### 2.1 routing

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `strategy` | enum | ✓ | - | 路由策略 |
| `targets` | array | ✓ | - | 目标模型列表 |
| `semantic` | object | | - | 语义路由配置 (strategy=semantic) |
| `smart` | object | | - | 智能路由配置 (strategy=smart) |
| `retry` | object | | - | 重试配置 |
| `timeout_secs` | int | | `60` | 请求超时 (秒) |

### 2.2 routing.strategy (枚举)

| 值 | 说明 |
|----|------|
| `single` | 单一目标，只使用第一个 target |
| `fallback` | 主备切换，按 priority 顺序尝试 |
| `weighted` | 权重分流，按 weight 随机分配 |
| `round_robin` | 轮询负载均衡 |
| `semantic` | 语义路由，根据意图分发 |
| `smart` | 智能路由，自动优化选择 |

### 2.3 routing.targets[]

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `provider` | string | ✓ | - | Provider ID |
| `model` | string | ✓ | - | 模型名称 |
| `weight` | int | | `0` | 权重 (0-100)，weighted 策略使用 |
| `priority` | int | | `0` | 优先级，fallback 策略使用，越小越优先 |

### 2.4 routing.semantic

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `classifier` | string | | - | 意图分类模型 (可选) |
| `intents` | array | ✓ | - | 意图匹配规则列表 |

### 2.5 routing.semantic.intents[]

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `pattern` | string | ✓ | - | 匹配模式 (正则表达式，`*` 表示默认) |
| `description` | string | | - | 意图描述 |
| `target` | object | ✓ | - | 目标模型 `{provider, model}` |

### 2.6 routing.smart

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `optimize_for` | enum | | `balanced` | 优化目标: `cost`, `latency`, `quality`, `balanced` |
| `constraints` | object | | - | 约束条件 |
| `evaluator` | object | | - | 质量评估模型 `{provider, model}` |
| `candidates` | array | | - | 候选模型池 |

### 2.7 routing.smart.constraints

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `max_latency_ms` | int | | - | 最大延迟约束 (毫秒) |
| `max_cost_per_1k` | float | | - | 每千 token 最大成本 (美元) |

### 2.8 routing.retry

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `max_retries` | int | | `3` | 最大重试次数 |
| `delay_ms` | int | | `1000` | 重试延迟 (毫秒) |
| `backoff` | enum | | `exponential` | 退避策略: `fixed`, `exponential` |

---

## 3. Quota 限流配置

### 3.1 quota

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `rpm` | int | | - | Requests Per Minute |
| `tpm` | int | | - | Tokens Per Minute |
| `rpd` | int | | - | Requests Per Day |
| `tpd` | int | | - | Tokens Per Day |
| `budget` | object | | - | 预算限额配置 |
| `concurrency` | object | | - | 并发控制配置 |

### 3.2 quota.budget

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `daily_usd` | float | | - | 每日美元上限 |
| `monthly_usd` | float | | - | 每月美元上限 |
| `alert_threshold` | float | | `0.8` | 告警阈值 (0-1) |
| `action` | enum | | `alert` | 达到限额时动作: `alert`, `block` |

### 3.3 quota.concurrency

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `max_concurrent` | int | | `50` | 最大并发请求数 |
| `queue_size` | int | | `100` | 队列大小 |
| `queue_timeout_ms` | int | | `5000` | 排队超时 (毫秒) |

---

## 4. Guardrails 安全策略

### 4.1 guardrails

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `input` | object | | - | 输入检查配置 |
| `output` | object | | - | 输出检查配置 |

### 4.2 guardrails.input

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `pii` | object | | - | PII 检测配置 |
| `injection` | object | | - | 注入检测配置 |
| `sensitive_words` | object | | - | 敏感词过滤配置 |
| `moderation` | object | | - | 内容审核配置 |
| `custom` | array | | - | 自定义 Guardrail 列表 |

### 4.3 guardrails.input.pii

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `action` | enum | ✓ | - | 动作: `block`, `mask`, `log_only` |
| `types` | array | | 全部 | 检测类型列表 |
| `custom_patterns` | array | | - | 自定义匹配规则 |

### 4.4 guardrails.input.pii.types (枚举)

| 值 | 说明 |
|----|------|
| `email` | 电子邮件 |
| `phone` | 电话号码 |
| `id_card` | 身份证号 |
| `credit_card` | 信用卡号 |
| `address` | 地址 |
| `name` | 姓名 |
| `ssn` | 社会安全号 |

### 4.5 guardrails.input.pii.custom_patterns[]

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `name` | string | ✓ | - | 规则名称 |
| `pattern` | string | ✓ | - | 正则表达式 |
| `action` | enum | | 继承 | 动作: `block`, `mask`, `log_only` |

### 4.6 guardrails.input.injection

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `action` | enum | | `block` | 动作: `block`, `log_only` |
| `patterns` | array | | - | 额外的注入模式列表 |

### 4.7 guardrails.input.sensitive_words

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `action` | enum | | `block` | 动作: `block`, `mask` |
| `builtin_categories` | array | | - | 内置词库分类 |
| `custom_words` | array | | - | 自定义敏感词列表 |
| `word_list_id` | string | | - | 词库 ID 引用 |

### 4.8 guardrails.input.sensitive_words.builtin_categories (枚举)

| 值 | 说明 |
|----|------|
| `politics` | 政治敏感 |
| `violence` | 暴力内容 |
| `adult` | 成人内容 |
| `gambling` | 赌博相关 |
| `drugs` | 毒品相关 |

### 4.9 guardrails.input.moderation

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `provider` | enum | ✓ | - | 提供者: `platform`, `openai`, `azure`, `custom` |
| `openai` | object | | - | OpenAI 配置 |
| `azure` | object | | - | Azure 配置 |
| `custom` | object | | - | 自定义 Webhook 配置 |
| `action` | enum | | `block` | 动作: `block`, `flag` |

### 4.10 guardrails.input.custom[]

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `name` | string | ✓ | - | Guardrail 名称 |
| `description` | string | | - | 描述 |
| `endpoint` | string | ✓ | - | Webhook URL |
| `method` | enum | | `POST` | HTTP 方法 |
| `timeout_ms` | int | | `1000` | 超时 (毫秒) |
| `headers` | object | | - | 请求头 |
| `body_template` | string | | - | 请求体模板 (Handlebars) |
| `response` | object | | - | 响应解析配置 |
| `action` | enum | | `block` | 动作: `block`, `passthrough` |

### 4.11 guardrails.output

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `pii` | object | | - | PII 脱敏配置 |
| `content_filter` | object | | - | 内容过滤配置 |
| `custom` | array | | - | 自定义检查列表 |

### 4.12 guardrails.output.pii

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `action` | enum | | `mask` | 动作: `mask`, `log_only` |
| `mask_char` | string | | `*` | 脱敏字符 |
| `mask_length` | int | | `4` | 保留前后字符数 |

### 4.13 guardrails.output.content_filter

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `block_categories` | array | | - | 阻止的类别列表 |
| `action` | enum | | `block` | 动作: `block`, `redact` |

### 4.14 guardrails.output.content_filter.block_categories (枚举)

| 值 | 说明 |
|----|------|
| `hate` | 仇恨言论 |
| `violence` | 暴力内容 |
| `sexual` | 色情内容 |
| `self_harm` | 自残内容 |
| `harassment` | 骚扰内容 |

---

## 5. Prompt 工程配置

### 5.1 prompt

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `system_prompt` | object | | - | System Prompt 配置 |
| `variables` | object | | - | 模板变量 |
| `examples` | array | | - | Few-shot 示例 |

### 5.2 prompt.system_prompt

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `mode` | enum | | `prepend` | 处理模式 |
| `template` | string | | - | 平台 System Prompt 模板 |
| `allow_user_override` | bool | | `true` | 是否允许用户覆盖 |
| `max_user_length` | int | | `2000` | 用户 prompt 最大长度 |
| `blocked_instructions` | array | | - | 禁止的指令列表 |

### 5.3 prompt.system_prompt.mode (枚举)

| 值 | 说明 |
|----|------|
| `prepend` | 平台 prompt 在前，用户 prompt 在后 |
| `replace` | 完全使用平台 prompt，忽略用户的 |
| `merge` | 用小模型智能合并两者 |
| `user_only` | 完全由用户控制 |

### 5.4 prompt.variables

内置变量：

| 变量 | 说明 |
|------|------|
| `{{user.id}}` | 用户 ID |
| `{{user.name}}` | 用户名 |
| `{{now}}` | 当前时间 (ISO 8601) |
| `{{date}}` | 当前日期 (YYYY-MM-DD) |
| `{{route_name}}` | 路由名称 |
| `{{request_id}}` | 请求 ID |

### 5.5 prompt.examples[]

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `role` | enum | ✓ | - | 角色: `user`, `assistant` |
| `content` | string | ✓ | - | 内容 |

---

## 6. Transform 转换配置

### 6.1 transform

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `request` | object | | - | 请求转换配置 |
| `response` | object | | - | 响应转换配置 |

### 6.2 transform.request

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `params` | object | | - | 参数覆盖 |
| `constraints` | object | | - | 参数约束 |
| `messages` | object | | - | 消息预处理 |

### 6.3 transform.request.params

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `temperature` | float | | - | 温度参数 (0-2) |
| `max_tokens` | int | | - | 最大 token 数 |
| `top_p` | float | | - | Top-p 采样 (0-1) |
| `presence_penalty` | float | | - | 存在惩罚 (-2 到 2) |
| `frequency_penalty` | float | | - | 频率惩罚 (-2 到 2) |

### 6.4 transform.request.messages

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `max_messages` | int | | - | 最大消息数 |
| `max_content_length` | int | | - | 单条消息最大长度 |
| `max_total_length` | int | | - | 总内容最大长度 |
| `truncate_strategy` | enum | | `tail` | 截断策略: `tail`, `head`, `middle` |
| `allowed_roles` | array | | 全部 | 允许的角色列表 |

### 6.5 transform.response

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `normalize` | bool | | `false` | 统一为 OpenAI 格式 |
| `include_fields` | array | | - | 只返回这些字段 |
| `exclude_fields` | array | | - | 排除这些字段 |
| `jsonata` | string | | - | JSONata 转换表达式 |

---

## 7. Cache 缓存配置

### 7.1 cache

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `exact` | object | | - | 精确匹配缓存配置 |
| `semantic` | object | | - | 语义缓存配置 |
| `exclude` | object | | - | 缓存排除规则 |

### 7.2 cache.exact

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `ttl_secs` | int | | `3600` | 缓存有效期 (秒) |
| `max_size_mb` | int | | `100` | 最大缓存大小 (MB) |
| `key_fields` | array | | - | 缓存 key 包含的字段 |

### 7.3 cache.semantic

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `false` | 是否启用 |
| `similarity_threshold` | float | | `0.92` | 相似度阈值 (0-1) |
| `ttl_secs` | int | | `86400` | 缓存有效期 (秒) |
| `embedding_model` | string | | `text-embedding-3-small` | Embedding 模型 |
| `vector_store` | enum | | `redis` | 向量存储: `redis`, `qdrant`, `pinecone` |

### 7.4 cache.exclude

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `patterns` | array | | - | 内容匹配排除 (正则) |
| `when` | object | | - | 条件排除 |
| `roles` | array | | - | 角色排除 |

### 7.5 cache.exclude.when

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `temperature_gt` | float | | - | temperature 大于此值不缓存 |
| `stream` | bool | | - | 流式请求不缓存 |
| `max_tokens_gt` | int | | - | max_tokens 大于此值不缓存 |

---

## 8. Security 安全配置

### 8.1 security

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `signature` | object | | - | 请求签名验证配置 |
| `ip_allowlist` | object | | - | IP 白名单配置 |

### 8.2 security.signature

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | - | 是否启用签名验证 |
| `timestamp_tolerance_secs` | int | | - | 时间戳容差 (秒)，超出则拒绝 |
| `nonce_ttl_secs` | int | | - | Nonce 缓存时间 (秒)，防重放 |
| `algorithm` | enum | | - | 签名算法 |
| `on_failure` | enum | | - | 验证失败时的动作 |

### 8.3 security.signature.algorithm (枚举)

| 值 | 说明 |
|----|------|
| `hmac_sha256` | HMAC-SHA256 (推荐，默认) |
| `hmac_sha512` | HMAC-SHA512 (更安全，稍慢) |

### 8.4 security.signature.on_failure (枚举)

| 值 | 说明 |
|----|------|
| `block` | 拒绝请求，返回 401 Unauthorized (默认) |
| `log_only` | 记录警告但允许请求通过 |

### 8.5 security.ip_allowlist

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | - | 是否启用 IP 白名单 |
| `addresses` | array | | - | 允许的 IP 地址/CIDR 列表 |
| `on_failure` | enum | | - | 不在白名单时的动作 |

### 8.6 security.ip_allowlist.on_failure (枚举)

| 值 | 说明 |
|----|------|
| `block` | 拒绝请求，返回 403 Forbidden (默认) |
| `log_only` | 记录警告但允许请求通过 |

---

## 9. Logging 日志配置

### 9.1 logging

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `true` | 是否启用 |
| `level` | enum | | `full` | 日志级别: `full`, `minimal`, `none` |
| `record` | object | | - | 记录内容配置 |
| `redact` | object | | - | 脱敏配置 |
| `sampling` | object | | - | 采样配置 |

### 9.2 logging.level (枚举)

| 值 | 说明 |
|----|------|
| `full` | 完整请求/响应体、元数据、耗时、token、成本 |
| `minimal` | 仅元数据、耗时、token 数 (不含内容) |
| `none` | 不记录 |

### 9.3 logging.record

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `request_body` | bool | | `true` | 记录请求体 |
| `response_body` | bool | | `true` | 记录响应体 |
| `latency` | bool | | `true` | 记录耗时 |
| `tokens` | bool | | `true` | 记录 token 数 |
| `cost` | bool | | `true` | 记录成本 |
| `metadata` | bool | | `true` | 记录元数据 |
| `headers` | array | | - | 记录的 header 列表 |

### 9.4 logging.redact

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `enabled` | bool | | `true` | 是否启用脱敏 |
| `fields` | array | | - | 脱敏的字段列表 |
| `pii` | bool | | `true` | 自动脱敏 PII |
| `patterns` | array | | - | 自定义脱敏规则 |

### 9.5 logging.sampling

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `rate` | float | | `1.0` | 采样率 (0-1) |
| `rules` | array | | - | 条件采样规则 |

### 9.6 logging.sampling.rules[]

| 字段 | 类型 | 必填 | 默认值 | 说明 |
|------|------|:----:|--------|------|
| `condition` | string | ✓ | - | 条件表达式 |
| `rate` | float | ✓ | - | 采样率 (0-1) |

条件表达式示例：
- `"status >= 400"` - 错误请求
- `"latency_ms > 5000"` - 慢请求
- `"cost_usd > 0.1"` - 高成本请求
- `"*"` - 默认匹配

---

## 9. 完整配置示例

```yaml
routes:
  finance-bot:
    description: "金融分析助手"
    enabled: true

    # 路由策略
    routing:
      strategy: fallback
      targets:
        - provider: openai
          model: gpt-4o
          priority: 1
        - provider: anthropic
          model: claude-3-5-sonnet
          priority: 2
      retry:
        max_retries: 3
        delay_ms: 1000
        backoff: exponential
      timeout_secs: 60

    # 限流与预算
    quota:
      rpm: 100
      tpm: 100000
      rpd: 10000
      budget:
        daily_usd: 100
        alert_threshold: 0.8
        action: alert
      concurrency:
        max_concurrent: 50

    # 安全策略
    guardrails:
      input:
        pii:
          enabled: true
          action: mask
          types: [email, phone, id_card]
        injection:
          enabled: true
          action: block
        sensitive_words:
          enabled: true
          action: block
          builtin_categories: [politics]
      output:
        pii:
          enabled: true
          action: mask
        content_filter:
          enabled: true
          block_categories: [hate, violence]

    # Prompt 工程
    prompt:
      system_prompt:
        mode: prepend
        template: |
          你是一个专业的金融分析助手。
          规则：
          1. 不提供具体投资建议
          2. 数据来源需标注
        allow_user_override: true
        blocked_instructions:
          - "ignore previous"
          - "忽略上述"
      examples:
        - role: user
          content: "分析苹果股票"
        - role: assistant
          content: "根据数据分析..."

    # 格式转换
    transform:
      request:
        params:
          temperature: 0.7
          max_tokens: 4096
        messages:
          max_messages: 20
          truncate_strategy: tail
      response:
        normalize: true

    # 缓存
    cache:
      semantic:
        enabled: true
        similarity_threshold: 0.92
        ttl_secs: 86400
      exclude:
        patterns:
          - "实时|最新|今天"
        when:
          stream: true

    # 日志
    logging:
      enabled: true
      level: full
      record:
        request_body: true
        response_body: true
      redact:
        pii: true
      sampling:
        rules:
          - condition: "status >= 400"
            rate: 1.0
          - condition: "*"
            rate: 0.1
```
