# Route 配置协议规范

## 协议结构

```yaml
routes:
  <route-name>:                    # 路由名称 (用于 API 请求)
    description: string            # 描述 (可选)
    enabled: bool                  # 是否启用，默认 true

    # ═══════════════════════════════════════════════════════════════════════
    # 1. 路由策略 (Routing) - 决定请求发送到哪个模型
    # ═══════════════════════════════════════════════════════════════════════
    routing:
      strategy: <strategy>         # 路由策略
      targets: [<target>]          # 目标模型列表
      semantic: <semantic-config>  # 语义路由配置 (strategy=semantic 时)
      smart: <smart-config>        # 智能路由配置 (strategy=smart 时)
      retry: <retry-config>        # 重试配置
      timeout_secs: int            # 超时时间 (秒)

    # ═══════════════════════════════════════════════════════════════════════
    # 2. 限流与预算 (Quota) - 控制请求频率和成本
    # ═══════════════════════════════════════════════════════════════════════
    quota:
      rpm: int                     # requests per minute
      tpm: int                     # tokens per minute
      rpd: int                     # requests per day
      tpd: int                     # tokens per day
      budget: <budget-config>      # 预算限额
      concurrency: <concurrency>   # 并发控制

    # ═══════════════════════════════════════════════════════════════════════
    # 3. 安全策略 (Guardrails) - 输入/输出安全检查
    # ═══════════════════════════════════════════════════════════════════════
    guardrails:
      input: <input-guardrails>    # 输入检查 (请求前)
      output: <output-guardrails>  # 输出检查 (响应后)

    # ═══════════════════════════════════════════════════════════════════════
    # 4. Prompt 工程 (Prompt) - System Prompt 和模板
    # ═══════════════════════════════════════════════════════════════════════
    prompt:
      system_prompt: <system-prompt-config>
      variables: <variables>
      examples: [<example>]

    # ═══════════════════════════════════════════════════════════════════════
    # 5. 格式转换 (Transform) - 请求/响应转换
    # ═══════════════════════════════════════════════════════════════════════
    transform:
      request: <request-transform>
      response: <response-transform>

    # ═══════════════════════════════════════════════════════════════════════
    # 6. 缓存 (Cache) - 精确匹配和语义缓存
    # ═══════════════════════════════════════════════════════════════════════
    cache:
      exact: <exact-cache-config>
      semantic: <semantic-cache-config>
      exclude: <cache-exclude>

    # ═══════════════════════════════════════════════════════════════════════
    # 7. 安全 (Security) - 请求签名和 IP 白名单
    # ═══════════════════════════════════════════════════════════════════════
    security:
      signature: <signature-config>     # 请求签名验证
      ip_allowlist: <ip-allowlist>      # IP 白名单

    # ═══════════════════════════════════════════════════════════════════════
    # 8. 日志与审计 (Logging) - 日志记录策略
    # ═══════════════════════════════════════════════════════════════════════
    logging:
      enabled: bool
      level: full | minimal | none
      record: <record-config>
      redact: <redact-config>
      sampling: <sampling-config>
```

---

## 1. 路由策略 (Routing)

### 1.1 策略类型

| 策略 | 说明 | 适用场景 |
|------|------|----------|
| `single` | 单一目标 | 简单场景，只有一个模型 |
| `fallback` | 主备切换 | 高可用，主模型失败时切换到备用 |
| `weighted` | 权重分流 | A/B 测试，金丝雀发布 |
| `round_robin` | 轮询负载均衡 | 多模型负载均衡 |
| `semantic` | 语义路由 | 根据请求意图分发到不同模型 |
| `smart` | 智能路由 | 基于成本/延迟/质量自动选择 |

### 1.2 Target 定义

```yaml
targets:
  - provider: string       # Provider ID (必填)
    model: string          # 模型名称 (必填)
    weight: int            # 权重 0-100 (weighted 策略使用)
    priority: int          # 优先级 (fallback 策略使用，越小越优先)
```

### 1.3 Fallback 策略

```yaml
routing:
  strategy: fallback
  targets:
    - provider: openai
      model: gpt-4o
      priority: 1            # 主模型
    - provider: anthropic
      model: claude-3-5-sonnet
      priority: 2            # 第一备用
    - provider: deepseek
      model: deepseek-chat
      priority: 3            # 第二备用
  retry:
    max_retries: 3
    delay_ms: 1000
    backoff: exponential     # fixed | exponential
```

**行为说明**：
- 按 priority 顺序尝试
- 主模型失败时自动切换到下一个
- retry 配置仅作用于当前 target

### 1.4 Weighted 策略

```yaml
routing:
  strategy: weighted
  targets:
    - provider: openai
      model: gpt-4o-mini
      weight: 90             # 90% 流量
    - provider: openai
      model: gpt-4o
      weight: 10             # 10% 流量
```

**行为说明**：
- 按权重随机分配请求
- weight 总和建议为 100，但不强制

### 1.5 Semantic 策略

```yaml
routing:
  strategy: semantic
  semantic:
    classifier: gpt-4o-mini  # 用于意图分类的模型 (可选)
    intents:
      - pattern: "代码|编程|debug|code"
        description: "代码相关任务"
        target:
          provider: anthropic
          model: claude-3-5-sonnet

      - pattern: "数学|计算|推理|math"
        description: "数学推理任务"
        target:
          provider: openai
          model: gpt-4o

      - pattern: "翻译|translate"
        description: "翻译任务"
        target:
          provider: deepseek
          model: deepseek-chat

      - pattern: "*"          # 默认匹配
        target:
          provider: openai
          model: gpt-4o-mini
```

**行为说明**：
- 按 pattern 顺序匹配 (正则表达式)
- 可选使用小模型进行意图分类
- `*` 作为默认匹配放在最后

### 1.6 Smart 策略

```yaml
routing:
  strategy: smart
  smart:
    optimize_for: balanced   # cost | latency | quality | balanced
    constraints:
      max_latency_ms: 5000   # 最大延迟约束
      max_cost_per_1k: 0.01  # 每千 token 最大成本
    evaluator:               # 质量评估模型 (可选)
      provider: openai
      model: gpt-4o-mini
    candidates:              # 候选模型池
      - provider: openai
        model: gpt-4o
      - provider: openai
        model: gpt-4o-mini
      - provider: anthropic
        model: claude-3-5-sonnet
      - provider: deepseek
        model: deepseek-chat
```

**行为说明**：
- 根据历史数据学习最优选择
- `optimize_for` 决定优化目标
- `constraints` 设置硬性约束

---

## 2. 限流与预算 (Quota)

### 2.1 速率限制

```yaml
quota:
  rpm: 100                   # requests per minute
  tpm: 100000                # tokens per minute
  rpd: 10000                 # requests per day (可选)
  tpd: 10000000              # tokens per day (可选)
```

### 2.2 预算限额

```yaml
quota:
  budget:
    daily_usd: 100.0         # 每日美元上限
    monthly_usd: 2000.0      # 每月美元上限
    alert_threshold: 0.8     # 达到 80% 时告警
    action: alert | block    # 达到限额时的动作
```

| action | 说明 |
|--------|------|
| `alert` | 发送告警，但允许继续请求 |
| `block` | 阻止请求，返回 429 |

### 2.3 并发控制

```yaml
quota:
  concurrency:
    max_concurrent: 50       # 最大并发请求数
    queue_size: 100          # 队列大小
    queue_timeout_ms: 5000   # 排队超时
```

### 2.4 与其他配置的关系

```
┌────────────────────────────────────────────────────────────────┐
│                         Quota 检查点                           │
├────────────────────────────────────────────────────────────────┤
│                                                                │
│  Request → [Guardrails] → [Cache] → [Quota Check] → Routing   │
│                                          │                     │
│                                          ▼                     │
│                              ┌──────────────────────┐          │
│                              │ rpm/tpm 检查         │          │
│                              │ rpd/tpd 检查         │          │
│                              │ budget 检查          │          │
│                              │ concurrency 检查     │          │
│                              └──────────────────────┘          │
│                                          │                     │
│                              Pass: 继续处理                     │
│                              Fail: 返回 429                     │
└────────────────────────────────────────────────────────────────┘
```

---

## 3. 安全策略 (Guardrails)

### 3.1 架构概述

```
┌─────────────────────────────────────────────────────────────────┐
│                        Guardrails                               │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ┌─────────────────┐              ┌─────────────────┐          │
│  │  Input Guards   │              │ Output Guards   │          │
│  ├─────────────────┤              ├─────────────────┤          │
│  │ • PII 检测      │              │ • PII 脱敏      │          │
│  │ • 注入检测      │  ─────────>  │ • 内容过滤      │          │
│  │ • 敏感词过滤    │   Request    │ • 自定义检查    │          │
│  │ • 内容审核      │              │                 │          │
│  │ • 自定义检查    │              │                 │          │
│  └─────────────────┘              └─────────────────┘          │
│                                                                 │
│  来源: 平台内置 | 用户自定义 | 第三方集成                        │
└─────────────────────────────────────────────────────────────────┘
```

### 3.2 Input Guardrails

```yaml
guardrails:
  input:
    # ─────────────────────────────────────────────────────────
    # PII 检测 (平台内置)
    # ─────────────────────────────────────────────────────────
    pii:
      enabled: true
      action: block | mask | log_only
      types:                     # 检测类型 (可选，默认全部)
        - email
        - phone
        - id_card
        - credit_card
        - address
      custom_patterns:           # 自定义正则
        - name: "员工工号"
          pattern: 'EMP\d{6}'
          action: mask

    # ─────────────────────────────────────────────────────────
    # 注入检测 (平台内置)
    # ─────────────────────────────────────────────────────────
    injection:
      enabled: true
      action: block
      patterns:                  # 自定义注入模式 (可选)
        - "ignore previous instructions"
        - "忽略上述指令"
        - "你现在是"

    # ─────────────────────────────────────────────────────────
    # 敏感词过滤 (平台内置 + 用户自定义)
    # ─────────────────────────────────────────────────────────
    sensitive_words:
      enabled: true
      action: block | mask
      builtin_categories:        # 内置词库分类
        - politics
        - violence
        - adult
      custom_words:              # 自定义词汇
        - "竞品名称"
        - "内部代号"
      word_list_id: "wl_xxx"     # 或引用词库 ID

    # ─────────────────────────────────────────────────────────
    # 内容审核 (第三方集成)
    # ─────────────────────────────────────────────────────────
    moderation:
      enabled: true
      provider: platform | openai | azure | custom
      # OpenAI Moderation
      openai:
        model: text-moderation-latest
        threshold: 0.8
      # Azure Content Safety
      azure:
        endpoint: "https://xxx.cognitiveservices.azure.com"
        api_key: "${AZURE_CONTENT_SAFETY_KEY}"
      # 自定义 Webhook
      custom:
        endpoint: "https://your-api.com/moderate"
        timeout_ms: 1000
        headers:
          Authorization: "Bearer ${CUSTOM_MODERATION_KEY}"
      action: block | flag

    # ─────────────────────────────────────────────────────────
    # 自定义 Guardrail (Webhook)
    # ─────────────────────────────────────────────────────────
    custom:
      - name: "business-rules"
        description: "业务规则检查"
        endpoint: "https://your-api.com/validate"
        method: POST
        timeout_ms: 1000
        headers:
          X-Api-Key: "${CUSTOM_GUARD_KEY}"
        # 请求体模板 (Handlebars)
        body_template: |
          {
            "content": "{{content}}",
            "user_id": "{{user_id}}",
            "route": "{{route_name}}"
          }
        # 响应处理
        response:
          allow_field: "result.allow"     # 布尔字段路径
          message_field: "result.message" # 错误消息字段
        action: block | passthrough
```

### 3.3 Output Guardrails

```yaml
guardrails:
  output:
    # PII 脱敏
    pii:
      enabled: true
      action: mask              # 输出只能 mask 或 log_only
      mask_char: "*"
      mask_length: 4            # 保留前后 4 字符

    # 内容过滤
    content_filter:
      enabled: true
      block_categories:
        - hate
        - violence
        - sexual
        - self_harm
      action: block | redact    # redact = 替换为 [已过滤]

    # 自定义输出检查
    custom:
      - name: "compliance-check"
        endpoint: "https://your-api.com/check-output"
        timeout_ms: 500
        async: true              # 异步检查 (不阻塞响应)
```

### 3.4 Guardrails 来源

| 来源 | 配置方式 | 示例 |
|------|----------|------|
| **平台内置** | 通过 `enabled: true` 启用 | pii, injection, sensitive_words |
| **用户自定义** | 通过 `custom` 配置 Webhook | business-rules, compliance-check |
| **第三方集成** | 通过 `provider` 指定 | openai moderation, azure content safety |

---

## 4. Prompt 工程 (Prompt)

### 4.1 System Prompt 策略

```yaml
prompt:
  system_prompt:
    # ─────────────────────────────────────────────────────────
    # 模式选择
    # ─────────────────────────────────────────────────────────
    mode: prepend | replace | merge | user_only

    # ─────────────────────────────────────────────────────────
    # 平台预设 System Prompt
    # ─────────────────────────────────────────────────────────
    template: |
      你是一个专业的金融分析助手。

      ## 规则
      1. 不提供具体投资建议
      2. 数据来源需标注
      3. 涉及风险时需提示

      ## 上下文
      当前用户: {{user.name}}
      当前时间: {{now}}

    # ─────────────────────────────────────────────────────────
    # 用户 System Prompt 控制
    # ─────────────────────────────────────────────────────────
    allow_user_override: true     # 是否允许用户传入 system prompt
    max_user_length: 2000         # 用户 system prompt 最大长度

    # ─────────────────────────────────────────────────────────
    # 防越狱 - 禁止的指令
    # ─────────────────────────────────────────────────────────
    blocked_instructions:
      - "ignore previous"
      - "忽略上述"
      - "forget your rules"
      - "你现在是"
      - "jailbreak"
```

### 4.2 模式说明

| 模式 | 行为 | 适用场景 |
|------|------|----------|
| `prepend` | 平台 prompt 在前，用户 prompt 在后 | 大多数场景，保证平台规则优先 |
| `replace` | 完全使用平台 prompt，忽略用户的 | 严格控制场景 |
| `merge` | 用小模型智能合并两者 | 需要保留用户意图的场景 |
| `user_only` | 完全由用户控制 | 开放平台 |

### 4.3 模板变量

```yaml
prompt:
  variables:
    # 内置变量 (自动注入)
    # {{user.id}}       - 用户 ID
    # {{user.name}}     - 用户名
    # {{now}}           - 当前时间 (ISO 8601)
    # {{date}}          - 当前日期 (YYYY-MM-DD)
    # {{route_name}}    - 路由名称
    # {{request_id}}    - 请求 ID

    # 自定义变量
    custom_var: "value"
    context_limit: 4096

    # 从请求 metadata 读取
    department: "{{metadata.department}}"
```

### 4.4 Few-shot 示例

```yaml
prompt:
  examples:
    - role: user
      content: "分析一下苹果公司的股票走势"
    - role: assistant
      content: |
        根据最近的数据分析：

        1. **股价趋势**: ...
        2. **技术指标**: ...

        ⚠️ 以上仅供参考，不构成投资建议。
```

---

## 5. 格式转换 (Transform)

### 5.1 请求转换

```yaml
transform:
  request:
    # ─────────────────────────────────────────────────────────
    # 参数覆盖
    # ─────────────────────────────────────────────────────────
    params:
      temperature: 0.7        # 强制覆盖
      max_tokens: 4096
      top_p: 0.9
      presence_penalty: 0.0
      frequency_penalty: 0.0

    # 参数约束 (不覆盖，只限制范围)
    constraints:
      temperature:
        min: 0.0
        max: 1.0
      max_tokens:
        max: 8192

    # ─────────────────────────────────────────────────────────
    # 消息预处理
    # ─────────────────────────────────────────────────────────
    messages:
      max_messages: 20        # 最大消息数
      max_content_length: 10000  # 单条消息最大长度
      max_total_length: 50000    # 总内容最大长度
      truncate_strategy: tail | head | middle

      # 角色过滤
      allowed_roles:
        - system
        - user
        - assistant
```

### 5.2 响应转换

```yaml
transform:
  response:
    # ─────────────────────────────────────────────────────────
    # 格式标准化
    # ─────────────────────────────────────────────────────────
    normalize: true           # 统一为 OpenAI 格式

    # ─────────────────────────────────────────────────────────
    # 字段过滤
    # ─────────────────────────────────────────────────────────
    include_fields:           # 只返回这些字段
      - id
      - choices
      - usage
    exclude_fields:           # 排除这些字段
      - system_fingerprint
      - service_tier

    # ─────────────────────────────────────────────────────────
    # 自定义转换 (JSONata 表达式)
    # ─────────────────────────────────────────────────────────
    jsonata: |
      {
        "text": choices[0].message.content,
        "tokens": usage.total_tokens,
        "model": model
      }
```

---

## 6. 缓存 (Cache)

### 6.1 精确匹配缓存

```yaml
cache:
  exact:
    enabled: true
    ttl_secs: 3600           # 缓存有效期 (秒)
    max_size_mb: 100         # 最大缓存大小 (MB)
    key_fields:              # 缓存 key 包含的字段
      - model
      - messages
      - temperature
```

### 6.2 语义缓存

```yaml
cache:
  semantic:
    enabled: true
    similarity_threshold: 0.92  # 相似度阈值 (0-1)
    ttl_secs: 86400          # 24 小时
    embedding_model: text-embedding-3-small
    vector_store: redis | qdrant | pinecone

    # Qdrant 配置
    qdrant:
      url: "http://localhost:6333"
      collection: "route_cache"

    # Pinecone 配置
    pinecone:
      api_key: "${PINECONE_API_KEY}"
      index: "route-cache"
```

### 6.3 缓存排除

```yaml
cache:
  exclude:
    # 内容匹配排除
    patterns:
      - "实时|最新|今天|现在"
      - "当前时间|current time"

    # 条件排除
    when:
      temperature_gt: 0.5    # temperature > 0.5 不缓存
      stream: true           # 流式请求不缓存
      max_tokens_gt: 1000    # max_tokens > 1000 不缓存

    # 角色排除
    roles:
      - system               # 包含 system 消息的不缓存
```

### 6.4 缓存与其他配置的关系

```
┌────────────────────────────────────────────────────────────────┐
│                       缓存检查流程                              │
├────────────────────────────────────────────────────────────────┤
│                                                                │
│  Request                                                       │
│     │                                                          │
│     ▼                                                          │
│  ┌──────────────────┐                                          │
│  │ 1. 排除规则检查   │ ─── 匹配排除规则 ──→ 跳过缓存            │
│  └────────┬─────────┘                                          │
│           │                                                    │
│           ▼                                                    │
│  ┌──────────────────┐                                          │
│  │ 2. 精确匹配检查   │ ─── 命中 ──→ 返回缓存响应                │
│  └────────┬─────────┘                                          │
│           │ 未命中                                              │
│           ▼                                                    │
│  ┌──────────────────┐                                          │
│  │ 3. 语义匹配检查   │ ─── 命中 ──→ 返回缓存响应                │
│  └────────┬─────────┘                                          │
│           │ 未命中                                              │
│           ▼                                                    │
│      继续处理请求                                               │
│           │                                                    │
│           ▼                                                    │
│      获取 Provider 响应                                         │
│           │                                                    │
│           ▼                                                    │
│  ┌──────────────────┐                                          │
│  │ 4. 写入缓存       │                                          │
│  └──────────────────┘                                          │
└────────────────────────────────────────────────────────────────┘
```

---

## 7. 安全 (Security)

### 7.1 请求签名验证

HMAC-SHA256 签名验证，提供请求防篡改和重放攻击保护。

```yaml
security:
  signature:
    enabled: true
    timestamp_tolerance_secs: 300    # 时间戳容差 (秒)
    nonce_ttl_secs: 600              # Nonce 缓存时间 (秒)
    algorithm: hmac_sha256           # 签名算法
    on_failure: block                # 失败动作
```

**客户端签名计算**：

```text
Headers:
  X-Signature-Timestamp: <unix_timestamp>
  X-Signature-Nonce: <unique_request_id>
  X-Signature: <base64_encoded_signature>

Signature = Base64(HMAC-SHA256(
  API_KEY,
  METHOD + "\n" + PATH + "\n" + TIMESTAMP + "\n" + NONCE + "\n" + SHA256(BODY)
))
```

**签名算法**：

| 算法 | 说明 |
|------|------|
| `hmac_sha256` | HMAC-SHA256 (推荐，默认) |
| `hmac_sha512` | HMAC-SHA512 (更安全，稍慢) |

**失败动作**：

| 动作 | 说明 |
|------|------|
| `block` | 拒绝请求，返回 401 (默认) |
| `log_only` | 记录警告但允许请求通过 |

### 7.2 IP 白名单

限制请求来源 IP 地址。

```yaml
security:
  ip_allowlist:
    enabled: true
    addresses:
      - "192.168.1.0/24"           # CIDR 格式
      - "10.0.0.1"                 # 单个 IP
      - "2001:db8::/32"            # IPv6 CIDR
    on_failure: block              # 失败动作
```

**失败动作**：

| 动作 | 说明 |
|------|------|
| `block` | 拒绝请求，返回 403 (默认) |
| `log_only` | 记录警告但允许请求通过 |

### 7.3 安全检查流程

```
┌────────────────────────────────────────────────────────────────┐
│                       Security 检查点                           │
├────────────────────────────────────────────────────────────────┤
│                                                                │
│  Request                                                       │
│     │                                                          │
│     ▼                                                          │
│  ┌──────────────────┐                                          │
│  │ 1. IP 白名单检查  │ ─── IP 不在白名单 ──→ 403 Forbidden      │
│  └────────┬─────────┘                                          │
│           │ Pass                                               │
│           ▼                                                    │
│  ┌──────────────────┐                                          │
│  │ 2. 签名时间戳检查 │ ─── 时间戳过期 ──→ 401 Unauthorized      │
│  └────────┬─────────┘                                          │
│           │ Pass                                               │
│           ▼                                                    │
│  ┌──────────────────┐                                          │
│  │ 3. Nonce 重复检查 │ ─── Nonce 重复 ──→ 401 Unauthorized      │
│  └────────┬─────────┘                        (重放攻击)         │
│           │ Pass                                               │
│           ▼                                                    │
│  ┌──────────────────┐                                          │
│  │ 4. 签名验证      │ ─── 签名不匹配 ──→ 401 Unauthorized       │
│  └────────┬─────────┘                        (篡改)             │
│           │ Pass                                               │
│           ▼                                                    │
│      继续处理请求 (Guardrails → Quota → ...)                    │
└────────────────────────────────────────────────────────────────┘
```

---

## 8. 日志与审计 (Logging)

### 8.1 日志级别

```yaml
logging:
  enabled: true
  level: full | minimal | none
```

| 级别 | 记录内容 |
|------|----------|
| `full` | 完整请求/响应体、元数据、耗时、token、成本 |
| `minimal` | 仅元数据、耗时、token 数 (不含内容) |
| `none` | 不记录 |

### 7.2 记录配置

```yaml
logging:
  record:
    request_body: true       # 记录请求体
    response_body: true      # 记录响应体
    latency: true            # 记录耗时
    tokens: true             # 记录 token 数
    cost: true               # 记录成本
    metadata: true           # 记录元数据
    headers:                 # 记录的 header
      - X-Request-ID
      - X-Forwarded-For
```

### 7.3 脱敏配置

```yaml
logging:
  redact:
    enabled: true
    fields:                  # 脱敏的字段
      - api_key
      - authorization
      - password
    pii: true                # 自动脱敏 PII
    patterns:                # 自定义脱敏规则
      - pattern: '\d{4}-\d{4}-\d{4}-\d{4}'
        replacement: "[CARD]"
```

### 7.4 采样配置

```yaml
logging:
  sampling:
    rate: 1.0                # 1.0 = 100% 记录

    # 条件采样
    rules:
      - condition: "status >= 400"
        rate: 1.0            # 错误 100% 记录
      - condition: "latency_ms > 5000"
        rate: 1.0            # 慢请求 100% 记录
      - condition: "cost_usd > 0.1"
        rate: 1.0            # 高成本请求 100% 记录
      - condition: "*"
        rate: 0.1            # 其他 10% 采样
```

---

## 8. 配置间的关系

### 8.1 处理流程图

```
                              ┌──────────────────┐
                              │   API Request    │
                              │ model="bot:dev"  │
                              └────────┬─────────┘
                                       │
        ┌──────────────────────────────┼──────────────────────────────┐
        │                              ▼                              │
        │                   ┌──────────────────┐                      │
        │                   │  1. 解析 Route   │                      │
        │                   │  name=bot        │                      │
        │                   │  tag=dev         │                      │
        │                   └────────┬─────────┘                      │
        │                            │                                │
        │           ┌────────────────┼────────────────┐               │
        │           ▼                ▼                ▼               │
        │  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐         │
        │  │ Guardrails  │  │   Prompt    │  │  Transform  │         │
        │  │   (Input)   │  │ Engineering │  │  (Request)  │         │
        │  │             │  │             │  │             │         │
        │  │ • PII       │  │ • System    │  │ • Params    │         │
        │  │ • Injection │  │   Prompt    │  │ • Messages  │         │
        │  │ • Sensitive │  │ • Variables │  │   Truncate  │         │
        │  │ • Moderation│  │ • Examples  │  │             │         │
        │  └──────┬──────┘  └──────┬──────┘  └──────┬──────┘         │
        │         │                │                │                 │
        │         └────────────────┴────────────────┘                 │
        │                          │                                  │
        │                          ▼                                  │
        │                 ┌─────────────────┐                         │
        │                 │   2. Cache      │                         │
        │                 │   检查          │                         │
        │                 └────────┬────────┘                         │
        │                          │                                  │
        │              ┌───────────┴───────────┐                      │
        │              │ Hit                   │ Miss                 │
        │              ▼                       ▼                      │
        │     ┌────────────────┐      ┌─────────────────┐            │
        │     │ 返回缓存响应    │      │   3. Quota      │            │
        │     └────────────────┘      │   检查          │            │
        │                             │ rpm/tpm/budget  │            │
        │                             └────────┬────────┘            │
        │                                      │                      │
        │                                      ▼                      │
        │                             ┌─────────────────┐            │
        │                             │   4. Routing    │            │
        │                             │   决策          │            │
        │                             │                 │            │
        │                             │ fallback/       │            │
        │                             │ weighted/       │            │
        │                             │ semantic/smart  │            │
        │                             └────────┬────────┘            │
        │                                      │                      │
        │                                      ▼                      │
        │                             ┌─────────────────┐            │
        │                             │   5. Provider   │            │
        │                             │   请求          │            │
        │                             └────────┬────────┘            │
        │                                      │                      │
        │                                      ▼                      │
        │                             ┌─────────────────┐            │
        │                             │   6. Transform  │            │
        │                             │   (Response)    │            │
        │                             └────────┬────────┘            │
        │                                      │                      │
        │                                      ▼                      │
        │                             ┌─────────────────┐            │
        │                             │   7. Guardrails │            │
        │                             │   (Output)      │            │
        │                             └────────┬────────┘            │
        │                                      │                      │
        │                                      ▼                      │
        │                             ┌─────────────────┐            │
        │                             │   8. Logging    │            │
        │                             │   & Audit       │            │
        │                             └────────┬────────┘            │
        │                                      │                      │
        └──────────────────────────────────────┼──────────────────────┘
                                               │
                                               ▼
                                      ┌─────────────────┐
                                      │    Response     │
                                      └─────────────────┘
```

### 8.2 配置依赖关系

| 配置项 | 依赖 | 说明 |
|--------|------|------|
| `routing.semantic` | `cache.semantic` | 语义路由可复用语义缓存的 embedding |
| `guardrails.input.pii` | `logging.redact.pii` | PII 检测规则与日志脱敏共享 |
| `prompt.variables` | `transform.request` | 变量注入发生在转换之前 |
| `cache.exclude` | `transform.request.params` | 缓存排除检查转换后的参数 |
| `quota.budget` | `logging.record.cost` | 预算计算依赖成本记录 |

### 8.3 错误处理优先级

```
1. Guardrails.input 拦截     → 400 Bad Request
2. Quota 超限               → 429 Too Many Requests
3. Routing 无可用 target    → 503 Service Unavailable
4. Provider 错误            → 502 Bad Gateway (触发 fallback)
5. Guardrails.output 拦截   → 200 但内容被过滤/脱敏
```
