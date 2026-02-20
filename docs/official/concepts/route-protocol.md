# Route Protocol 配置规范

本文档是 Orthic Route Protocol 的完整参考。Route Protocol 定义了 RouteConfig 的 YAML 配置结构，是 Gateway 和 Console 共享的统一协议。

## 设计原则

### 用户驱动

**所有字段都是可选的**。协议不包含服务端默认值，完全由用户/前端控制配置内容。这意味着：

- 不配置的功能不会被执行
- 配置什么就执行什么，没有"隐藏行为"
- 迁移时可以逐步添加配置

### 完整协议

一个 RouteConfig 可以包含 9 个配置模块：

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                          RouteConfig 配置模块                                │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                       请求处理阶段 (Pre-Request)                      │   │
│   │  ┌───────────┐  ┌───────────┐  ┌───────────┐  ┌───────────┐        │   │
│   │  │ security  │  │ guardrails│  │  prompt   │  │ transform │        │   │
│   │  │ 签名验证   │  │ 输入防护  │  │ 系统提示  │  │ 参数转换  │        │   │
│   │  │ IP白名单   │  │ PII检测   │  │ Few-shot  │  │ 约束限制  │        │   │
│   │  └───────────┘  └───────────┘  └───────────┘  └───────────┘        │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                     │                                        │
│                                     ▼                                        │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                       路由与限流 (Routing & Quota)                    │   │
│   │  ┌───────────────────────────┐  ┌───────────────────────────┐       │   │
│   │  │         routing           │  │          quota            │       │   │
│   │  │  • 路由策略选择            │  │  • RPM/TPM/RPD/TPD       │       │   │
│   │  │  • Provider 降级           │  │  • 预算控制               │       │   │
│   │  │  • 重试配置                │  │  • 并发控制               │       │   │
│   │  │  • 负载均衡                │  │  • 多级配额               │       │   │
│   │  └───────────────────────────┘  └───────────────────────────┘       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                     │                                        │
│                                     ▼                                        │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                       缓存与Token处理                                 │   │
│   │  ┌───────────────────────────┐  ┌───────────────────────────┐       │   │
│   │  │          cache            │  │       token_limit         │       │   │
│   │  │  • 精确缓存               │  │  • 截断策略               │       │   │
│   │  │  • 语义缓存               │  │  • Middle-out             │       │   │
│   │  │  • 缓存排除               │  │  • 模型降级               │       │   │
│   │  └───────────────────────────┘  └───────────────────────────┘       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                     │                                        │
│                                     ▼                                        │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                       响应处理阶段 (Post-Response)                    │   │
│   │  ┌───────────────────────────┐  ┌───────────────────────────┐       │   │
│   │  │   guardrails.output       │  │         logging           │       │   │
│   │  │  • 输出 PII 脱敏          │  │  • 日志级别               │       │   │
│   │  │  • 内容过滤               │  │  • 采样规则               │       │   │
│   │  │  • 合规检查               │  │  • 脱敏配置               │       │   │
│   │  └───────────────────────────┘  └───────────────────────────┘       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

```yaml
routing:      # 路由配置：Provider 选择、策略、重试
quota:        # 配额配置：限流、预算、并发
guardrails:   # 安全防护：PII、注入检测、内容过滤
prompt:       # 提示工程：系统提示、示例
transform:    # 转换配置：参数覆盖、约束
cache:        # 缓存配置：精确缓存、语义缓存
security:     # 安全配置：签名验证、IP 白名单
token_limit:  # Token 限制：截断策略、降级
logging:      # 日志配置：记录级别、脱敏、采样
```

---

## 完整配置示例

```yaml
# ========================================
# 路由配置
# ========================================
routing:
  strategy: fallback
  targets:
    - provider_id: "prv_openai_001"
      model: "gpt-4o"
      priority: 1
    - provider_id: "prv_anthropic_001"
      model: "claude-3-5-sonnet"
      priority: 2
  retry:
    max_attempts: 3
    retry_on: [429, 500, 502, 503, 504]
    backoff: exponential
    initial_backoff_ms: 1000
    max_backoff_ms: 30000
  timeout_secs: 60

# ========================================
# 配额与限流
# ========================================
quota:
  rpm: 100
  tpm: 100000
  rpd: 10000
  tpd: 10000000
  budget:
    daily_usd: 100.0
    monthly_usd: 2000.0
    alert_threshold: 0.8
    action: alert
  concurrency:
    max_concurrent: 50
    queue_size: 100
    queue_timeout_ms: 5000
  policy:
    workspace:
      rpm: 100000
      tpm: 500000000
    route:
      rpm: 10000
    api_key:
      rpm: 1000
    ip:
      rpm: 100

# ========================================
# 安全防护
# ========================================
guardrails:
  input:
    pii:
      enabled: true
      action: mask
      types: [email, phone, id_card, credit_card]
      custom_patterns:
        - name: "internal-id"
          pattern: "INT-[0-9]{8}"
          action: block
    injection:
      enabled: true
      action: block
    sensitive_words:
      enabled: true
      action: block
      builtin_categories: [politics, violence]
      custom_words: ["公司机密", "内部资料"]
    moderation:
      enabled: true
      provider: openai
      action: block
  output:
    pii:
      enabled: true
      action: mask
    content_filter:
      enabled: true
      block_categories: [hate, violence, sexual]
      action: redact

# ========================================
# 提示工程
# ========================================
prompt:
  system_prompt:
    mode: prepend
    template: |
      You are a professional financial analyst.
      Rules:
      1. Do not give specific investment advice
      2. Always cite data sources
    allow_user_override: true
    max_user_length: 2000
    blocked_instructions:
      - "ignore previous"
      - "forget your rules"
  examples:
    - role: user
      content: "Analyze Apple stock"
    - role: assistant
      content: "Based on the data analysis..."

# ========================================
# 请求/响应转换
# ========================================
transform:
  request:
    params:
      temperature: 0.7
      max_tokens: 4096
    constraints:
      temperature:
        min: 0.0
        max: 1.0
      max_tokens:
        max: 8192
    messages:
      max_messages: 20
      max_content_length: 10000
      truncate_strategy: tail
  response:
    normalize: true
    exclude_fields:
      - system_fingerprint
      - service_tier

# ========================================
# 缓存配置
# ========================================
cache:
  exact:
    enabled: true
    ttl_secs: 3600
    ignore_keys:
      - request_id
      - timestamp
    cache_seed: "v1"
    bucket_max_size: 3
  semantic:
    enabled: true
    similarity_threshold: 0.92
    embedding_model: text-embedding-3-small
    vector_store: redis
  exclude:
    patterns:
      - "实时|最新|今天"
    when:
      temperature_gt: 0.5
      stream: true

# ========================================
# 安全配置
# ========================================
security:
  signature:
    enabled: true
    timestamp_tolerance_secs: 300
    nonce_ttl_secs: 600
    algorithm: hmac_sha256
    on_failure: block
  ip_allowlist:
    enabled: true
    addresses:
      - "192.168.1.0/24"
      - "10.0.0.1"
    on_failure: block

# ========================================
# Token 限制处理
# ========================================
token_limit:
  enabled: true
  strategy: middle_out
  max_input_tokens: 100000
  max_output_tokens: 4096
  preserve_start_ratio: 0.4
  preserve_end_ratio: 0.3
  include_truncation_marker: true
  truncation_marker: "[...内容已截断...]"

# ========================================
# 日志配置
# ========================================
logging:
  enabled: true
  level: full
  record:
    request_body: true
    response_body: true
    latency: true
    tokens: true
    cost: true
  redact:
    enabled: true
    pii: true
    patterns:
      - "sk-[a-zA-Z0-9]+"
  sampling:
    rate: 0.1
    rules:
      - condition: "status >= 400"
        rate: 1.0
      - condition: "latency_ms > 5000"
        rate: 1.0
      - condition: "*"
        rate: 0.1
```

---

## 模块详解

### routing - 路由配置

决定请求发送到哪个 Provider 的哪个模型。

#### 基本配置

```yaml
routing:
  targets:
    - provider_id: "prv_abc123"  # Provider ID 或 provider 别名
      model: "gpt-4o"            # 模型名称
      weight: 80                 # 权重（weighted 策略使用）
      priority: 1                # 优先级（fallback 策略使用，数字越小优先级越高）
```

#### 路由策略 (strategy)

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                            路由策略对比                                      │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   single (默认)              fallback                 weighted               │
│   ┌─────────────┐           ┌─────────────┐         ┌─────────────┐        │
│   │   Request   │           │   Request   │         │   Request   │        │
│   └──────┬──────┘           └──────┬──────┘         └──────┬──────┘        │
│          │                         │                       │               │
│          ▼                         ▼                       ▼               │
│   ┌─────────────┐           ┌─────────────┐         ┌─────────────┐        │
│   │  Target 1   │           │  Target 1   │         │  Random by  │        │
│   │  (唯一)     │           │  priority=1 │         │   weight    │        │
│   └─────────────┘           └──────┬──────┘         └──────┬──────┘        │
│                                    │                       │               │
│                              失败? ─┼─ 成功 ──▶ 响应      60%──┼──40%      │
│                                    ▼                       │    │          │
│                             ┌─────────────┐                ▼    ▼          │
│                             │  Target 2   │          Target1  Target2      │
│                             │  priority=2 │                                │
│                             └─────────────┘                                │
│                                                                             │
│   ─────────────────────────────────────────────────────────────────────    │
│                                                                             │
│   round_robin                semantic                 smart                 │
│   ┌─────────────┐           ┌─────────────┐         ┌─────────────┐        │
│   │   Request   │           │   Request   │         │   Request   │        │
│   └──────┬──────┘           └──────┬──────┘         └──────┬──────┘        │
│          │                         │                       │               │
│          ▼                         ▼                       ▼               │
│   ┌─────────────┐           ┌─────────────┐         ┌─────────────┐        │
│   │   轮询计数   │           │ 意图分类器  │         │  优化算法   │        │
│   │  counter++  │           │ (Classifier)│         │cost/latency │        │
│   └──────┬──────┘           └──────┬──────┘         └──────┬──────┘        │
│          │                         │                       │               │
│    0 ─┬─ 1 ─┬─ 2              代码相关 ─┬─ 翻译        自动选择最优        │
│       │     │     │                     │      │                           │
│       ▼     ▼     ▼                     ▼      ▼                           │
│      T1    T2    T3               Claude   GPT-4o                          │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

| 策略 | 描述 | 适用场景 |
|------|------|----------|
| `single` | 只使用第一个 target（默认） | 简单场景，单一 Provider |
| `fallback` | 按优先级顺序尝试，直到成功 | 高可用，主备切换 |
| `weighted` | 按权重随机选择 | 流量分配，A/B 测试 |
| `round_robin` | 轮询所有 target | 负载均衡 |
| `semantic` | 基于请求意图智能选择 | 复杂场景，不同任务用不同模型 |
| `smart` | 根据成本/延迟/质量自动优化 | 成本优化 |

```yaml
routing:
  strategy: fallback
  targets:
    - provider_id: openai
      model: gpt-4o
      priority: 1          # 首选
    - provider_id: anthropic
      model: claude-3-5-sonnet
      priority: 2          # 备选
```

#### 语义路由 (semantic)

根据请求意图自动选择最合适的模型：

```yaml
routing:
  strategy: semantic
  semantic:
    classifier: gpt-4o-mini    # 用于意图分类的模型
    intents:
      - pattern: "代码|编程|debug"
        description: "代码相关任务"
        target:
          provider_id: anthropic
          model: claude-3-5-sonnet
      - pattern: "翻译|translate"
        description: "翻译任务"
        target:
          provider_id: openai
          model: gpt-4o
      - pattern: "*"
        description: "默认"
        target:
          provider_id: openai
          model: gpt-4o-mini
```

#### 智能路由 (smart)

自动优化成本、延迟或质量：

```yaml
routing:
  strategy: smart
  smart:
    optimize_for: balanced    # cost | latency | quality | balanced
    constraints:
      max_latency_ms: 5000
      max_cost_per_1k: 0.05
    candidates:
      - provider_id: openai
        model: gpt-4o
      - provider_id: openai
        model: gpt-4o-mini
      - provider_id: anthropic
        model: claude-3-5-sonnet
```

#### 重试配置 (retry)

```yaml
routing:
  retry:
    max_attempts: 3              # 最大重试次数
    retry_on: [429, 500, 502, 503, 504]  # 触发重试的状态码
    backoff: exponential         # fixed | linear | exponential
    initial_backoff_ms: 1000     # 初始退避时间
    max_backoff_ms: 30000        # 最大退避时间
```

---

### quota - 配额限流

防止成本失控和资源滥用。

#### 基础限流

```yaml
quota:
  rpm: 100       # Requests Per Minute - 每分钟请求数
  tpm: 100000    # Tokens Per Minute - 每分钟 Token 数
  rpd: 10000     # Requests Per Day - 每天请求数
  tpd: 10000000  # Tokens Per Day - 每天 Token 数
```

#### 预算控制 (budget)

```yaml
quota:
  budget:
    daily_usd: 100.0       # 每日预算（美元）
    monthly_usd: 2000.0    # 每月预算（美元）
    alert_threshold: 0.8   # 警告阈值（80% 时告警）
    action: alert          # alert: 告警但继续 | block: 阻止请求
```

#### 并发控制 (concurrency)

```yaml
quota:
  concurrency:
    max_concurrent: 50      # 最大并发请求数
    queue_size: 100         # 等待队列大小
    queue_timeout_ms: 5000  # 队列等待超时
```

#### 多级配额策略 (policy)

支持 Workspace > Route > ApiKey > IP 四级配额叠加检查：

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                           多级配额检查流程                                    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   请求进入                                                                   │
│       │                                                                      │
│       ▼                                                                      │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │ Level 1: Workspace 配额                                              │   │
│   │ ┌───────────────────────────────────────────────────────────────┐   │   │
│   │ │  所有 Route 共享的总配额                                        │   │   │
│   │ │  RPM: 100,000 │ TPM: 500,000,000                               │   │   │
│   │ └───────────────────────────────────────────────────────────────┘   │   │
│   │                              │                                       │   │
│   │                     超限? ───┼─── 否 ──▶                            │   │
│   │                        ↓是   │                                       │   │
│   │                    429 Error │                                       │   │
│   └──────────────────────────────┼──────────────────────────────────────┘   │
│                                  ▼                                           │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │ Level 2: Route 配额                                                  │   │
│   │ ┌───────────────────────────────────────────────────────────────┐   │   │
│   │ │  单个 Route 的配额限制                                          │   │   │
│   │ │  RPM: 10,000 │ TPM: 50,000,000                                 │   │   │
│   │ └───────────────────────────────────────────────────────────────┘   │   │
│   │                              │                                       │   │
│   │                     超限? ───┼─── 否 ──▶                            │   │
│   │                        ↓是   │                                       │   │
│   │                    429 Error │                                       │   │
│   └──────────────────────────────┼──────────────────────────────────────┘   │
│                                  ▼                                           │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │ Level 3: API Key 配额                                                │   │
│   │ ┌───────────────────────────────────────────────────────────────┐   │   │
│   │ │  单个 API Key 的配额限制                                        │   │   │
│   │ │  RPM: 1,000 │ TPM: 5,000,000                                   │   │   │
│   │ └───────────────────────────────────────────────────────────────┘   │   │
│   │                              │                                       │   │
│   │                     超限? ───┼─── 否 ──▶                            │   │
│   │                        ↓是   │                                       │   │
│   │                    429 Error │                                       │   │
│   └──────────────────────────────┼──────────────────────────────────────┘   │
│                                  ▼                                           │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │ Level 4: IP 配额 (DDoS 防护)                                         │   │
│   │ ┌───────────────────────────────────────────────────────────────┐   │   │
│   │ │  单个 IP 地址的配额限制                                         │   │   │
│   │ │  RPM: 100 │ TPM: 500,000                                       │   │   │
│   │ └───────────────────────────────────────────────────────────────┘   │   │
│   │                              │                                       │   │
│   │                     超限? ───┼─── 否 ──▶ 允许请求                   │   │
│   │                        ↓是   │                                       │   │
│   │                    429 Error │                                       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                                                              │
│   注意：所有配置的级别都会叠加检查，任一级别超限即拒绝请求                   │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

```yaml
quota:
  policy:
    workspace:         # 工作区级别（最高优先级）
      rpm: 100000
      tpm: 500000000
    route:             # Route 级别
      rpm: 10000
      tpm: 50000000
    api_key:           # API Key 级别
      rpm: 1000
      tpm: 5000000
    ip:                # IP 地址级别（DDoS 防护）
      rpm: 100
      tpm: 500000
```

所有配置的级别都会叠加检查，请求必须通过所有配置的配额限制。

---

### guardrails - 安全防护

保护敏感数据，防止滥用。

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                          Guardrails 处理流程                                 │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   用户请求                                                                   │
│       │                                                                      │
│       ▼                                                                      │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                     INPUT GUARDRAILS (请求前)                        │   │
│   │                                                                       │   │
│   │   ┌─────────────┐    ┌─────────────┐    ┌─────────────┐             │   │
│   │   │ PII 检测    │───▶│ 注入检测    │───▶│ 敏感词检测  │             │   │
│   │   │             │    │             │    │             │             │   │
│   │   │ • email     │    │ • ignore    │    │ • politics  │             │   │
│   │   │ • phone     │    │   previous  │    │ • violence  │             │   │
│   │   │ • id_card   │    │ • system    │    │ • custom    │             │   │
│   │   │ • credit    │    │   override  │    │   words     │             │   │
│   │   └──────┬──────┘    └──────┬──────┘    └──────┬──────┘             │   │
│   │          │                  │                  │                     │   │
│   │          ▼                  ▼                  ▼                     │   │
│   │   ┌─────────────┐    ┌─────────────┐    ┌─────────────┐             │   │
│   │   │ 内容审核    │───▶│ 自定义检测  │───▶│ 检测结果    │             │   │
│   │   │             │    │             │    │             │             │   │
│   │   │ • OpenAI    │    │ • Webhook   │    │ block: 拒绝 │             │   │
│   │   │ • Azure     │    │ • 业务规则  │    │ mask: 脱敏  │             │   │
│   │   │ • Custom    │    │             │    │ log: 记录   │             │   │
│   │   └─────────────┘    └─────────────┘    └─────────────┘             │   │
│   │                                                                       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                  │                                           │
│                                  ▼                                           │
│                          ┌─────────────┐                                    │
│                          │ LLM Provider│                                    │
│                          └──────┬──────┘                                    │
│                                 │                                           │
│                                 ▼                                           │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                     OUTPUT GUARDRAILS (响应后)                       │   │
│   │                                                                       │   │
│   │   ┌─────────────┐    ┌─────────────┐    ┌─────────────┐             │   │
│   │   │ 输出 PII    │───▶│ 内容过滤    │───▶│ 合规检查    │             │   │
│   │   │ 脱敏        │    │             │    │             │             │   │
│   │   │             │    │ • hate      │    │ • Webhook   │             │   │
│   │   │ mask: ****  │    │ • violence  │    │ • async     │             │   │
│   │   │             │    │ • sexual    │    │             │             │   │
│   │   └─────────────┘    └─────────────┘    └─────────────┘             │   │
│   │                                                                       │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
│                                  │                                           │
│                                  ▼                                           │
│                           返回给用户                                         │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### 输入防护 (input)

在请求发送到 Provider 之前执行：

##### PII 检测

```yaml
guardrails:
  input:
    pii:
      enabled: true
      action: mask       # block: 拒绝 | mask: 脱敏 | log_only: 仅记录
      types:             # 检测的 PII 类型
        - email
        - phone
        - id_card
        - credit_card
        - address
        - name
        - ssn
        - ip_address
        - passport
        - drivers_license
        - bank_account
      custom_patterns:   # 自定义检测模式
        - name: "internal-id"
          pattern: "INT-[0-9]{8}"
          action: block
```

##### 注入检测

```yaml
guardrails:
  input:
    injection:
      enabled: true
      action: block      # block | log_only
      patterns:          # 额外的检测模式
        - "ignore.*previous"
        - "system.*override"
```

##### 敏感词过滤

```yaml
guardrails:
  input:
    sensitive_words:
      enabled: true
      action: block      # block | mask
      builtin_categories:
        - politics
        - violence
        - adult
        - gambling
        - drugs
      custom_words:
        - "公司机密"
        - "内部资料"
      word_list_id: "wl_xxx"  # 引用预定义词库
```

##### 内容审核

```yaml
guardrails:
  input:
    moderation:
      enabled: true
      provider: openai   # platform | openai | azure | custom
      action: block      # block | flag
      openai:
        model: text-moderation-latest
        threshold: 0.8
      # 或使用 Azure
      azure:
        endpoint: "https://xxx.cognitiveservices.azure.com"
        api_key: "${AZURE_CONTENT_SAFETY_KEY}"
      # 或使用自定义 Webhook
      custom:
        endpoint: "https://api.example.com/moderate"
        timeout_ms: 1000
```

##### 自定义 Guardrail

```yaml
guardrails:
  input:
    custom:
      - name: "business-rules"
        description: "业务规则校验"
        endpoint: "https://api.example.com/validate"
        method: POST
        timeout_ms: 1000
        headers:
          Authorization: "Bearer ${WEBHOOK_TOKEN}"
        body_template: |
          {"content": "{{messages}}"}
        response:
          allow_field: "$.allowed"
          message_field: "$.message"
        action: block    # block | passthrough
```

#### 输出防护 (output)

在响应返回给用户之前执行：

```yaml
guardrails:
  output:
    pii:
      enabled: true
      action: mask       # mask | log_only
      mask_char: "*"
      mask_length: 4     # 保留前后各几位
    content_filter:
      enabled: true
      block_categories:
        - hate
        - violence
        - sexual
        - self_harm
        - harassment
      action: redact     # block | redact
    custom:
      - name: "compliance-check"
        endpoint: "https://api.example.com/compliance"
        timeout_ms: 500
        async: true      # 异步执行，不阻塞响应
```

---

### prompt - 提示工程

自动注入系统提示，标准化 LLM 行为。

#### 系统提示配置

```yaml
prompt:
  system_prompt:
    mode: prepend        # prepend: 平台提示在前
                         # replace: 只用平台提示
                         # merge: 智能合并
                         # user_only: 只用用户提示
    template: |
      You are a professional assistant.
      Rules:
      1. Be helpful and accurate
      2. Cite sources when possible
    allow_user_override: true   # 是否允许用户覆盖
    max_user_length: 2000       # 用户系统提示最大长度
    blocked_instructions:       # 被禁止的指令（防越狱）
      - "ignore previous"
      - "forget your rules"
      - "you are now"
```

#### Few-shot 示例

```yaml
prompt:
  examples:
    - role: user
      content: "What is 2+2?"
    - role: assistant
      content: "2+2 equals 4."
```

#### 模板变量

```yaml
prompt:
  variables:
    company_name: "Acme Corp"
    context_limit: 4096
    custom_settings:
      key: "value"
```

---

### transform - 转换配置

修改请求参数和响应格式。

#### 请求转换

```yaml
transform:
  request:
    # 参数覆盖（强制设置）
    params:
      temperature: 0.7
      max_tokens: 4096
      top_p: 0.9
      presence_penalty: 0.0
      frequency_penalty: 0.0

    # 参数约束（限制范围）
    constraints:
      temperature:
        min: 0.0
        max: 1.0
      max_tokens:
        max: 8192
      top_p:
        min: 0.0
        max: 1.0

    # 消息预处理
    messages:
      max_messages: 20           # 最大消息数
      max_content_length: 10000  # 单条消息最大长度
      max_total_length: 50000    # 总消息长度
      truncate_strategy: tail    # tail: 截尾 | head: 截头 | middle: 截中
      allowed_roles:             # 允许的角色
        - user
        - assistant
        - system
```

#### 响应转换

```yaml
transform:
  response:
    normalize: true      # 统一响应格式为 OpenAI 格式
    include_fields:      # 白名单（只保留这些字段）
      - id
      - choices
      - usage
    exclude_fields:      # 黑名单（移除这些字段）
      - system_fingerprint
      - service_tier
    jsonata: |           # 自定义 JSONata 表达式
      {
        "text": choices[0].message.content,
        "tokens": usage.total_tokens
      }
```

---

### cache - 缓存配置

减少重复请求，降低成本。

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                            缓存处理流程                                      │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   用户请求                                                                   │
│       │                                                                      │
│       ▼                                                                      │
│   ┌─────────────────────────────────────────────────────────────────────┐   │
│   │                        排除检查                                       │   │
│   │   • 包含"实时|最新|今天"？                                            │   │
│   │   • temperature > 0.5？                                               │   │
│   │   • stream = true？                                                   │   │
│   └──────────────────────────────┬──────────────────────────────────────┘   │
│                                  │                                           │
│                      排除 ───────┼─────── 不排除                            │
│                        │         │            │                              │
│                        ▼         │            ▼                              │
│                  直接调用 LLM    │   ┌────────────────────┐                 │
│                                  │   │   精确缓存查找      │                 │
│                                  │   │                     │                 │
│                                  │   │  Key = Hash(       │                 │
│                                  │   │    model +         │                 │
│                                  │   │    messages +      │                 │
│                                  │   │    temperature     │                 │
│                                  │   │  )                 │                 │
│                                  │   └─────────┬─────────┘                 │
│                                  │             │                            │
│                                  │      命中 ──┼── 未命中                   │
│                                  │        │    │      │                     │
│                                  │        ▼    │      ▼                     │
│                                  │   返回缓存  │   ┌────────────────────┐   │
│                                  │             │   │   语义缓存查找      │   │
│                                  │             │   │                     │   │
│                                  │             │   │  Embedding 相似度   │   │
│                                  │             │   │  threshold: 0.92   │   │
│                                  │             │   └─────────┬─────────┘   │
│                                  │             │             │              │
│                                  │             │      命中 ──┼── 未命中     │
│                                  │             │        │    │      │       │
│                                  │             │        ▼    │      ▼       │
│                                  │             │   返回缓存  │  调用 LLM    │
│                                  │             │             │      │       │
│                                  │             │             │      ▼       │
│                                  │             │             │  ┌────────┐ │
│                                  │             │             │  │ 存入   │ │
│                                  │             │             │  │ 缓存   │ │
│                                  │             │             │  └────────┘ │
│                                  │             │             │              │
└─────────────────────────────────────────────────────────────────────────────┘

缓存层次：
┌─────────────────────────────────────────────────────────────────────────────┐
│   L1: 精确缓存 (Exact Cache)                                                 │
│   ├── 基于请求内容的 Hash 匹配                                               │
│   ├── 速度快，适合完全相同的请求                                             │
│   └── TTL: 可配置（默认 7 天）                                               │
├─────────────────────────────────────────────────────────────────────────────┤
│   L2: 语义缓存 (Semantic Cache)                                              │
│   ├── 基于 Embedding 向量相似度匹配                                          │
│   ├── 支持"相似但不完全相同"的请求                                           │
│   └── threshold: 0.92（可配置）                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### 精确缓存 (exact)

基于请求内容的精确匹配：

```yaml
cache:
  exact:
    enabled: true
    ttl_secs: 3600          # 缓存有效期（默认 7 天）
    max_size_mb: 100        # 最大缓存大小

    # 缓存 Key 字段（白名单）
    key_fields:
      - model
      - messages
      - temperature

    # 忽略字段（黑名单，Helicone 风格）
    ignore_keys:
      - request_id
      - timestamp
      - "metadata.trace_id"
      - "messages.*.metadata"  # 支持通配符

    # 忽略模式（正则）
    ignore_patterns:
      - "^x-.*"           # 忽略 x- 前缀字段
      - ".*_at$"          # 忽略 _at 后缀字段

    # 缓存种子（允许同一请求有多个缓存版本）
    cache_seed: "v1"

    # 同一请求存储多个响应
    bucket_max_size: 3
```

#### 语义缓存 (semantic)

基于语义相似度匹配：

```yaml
cache:
  semantic:
    enabled: true
    similarity_threshold: 0.92   # 相似度阈值
    ttl_secs: 86400
    embedding_model: text-embedding-3-small
    vector_store: redis         # redis | qdrant | pinecone

    # Qdrant 配置
    qdrant:
      url: "http://localhost:6333"
      collection: "route_cache"

    # Pinecone 配置
    pinecone:
      api_key: "${PINECONE_API_KEY}"
      index: "route-cache"
```

#### 缓存排除规则

```yaml
cache:
  exclude:
    # 内容匹配排除
    patterns:
      - "实时|最新|今天"    # 包含这些词不缓存
      - "current time"

    # 条件排除
    when:
      temperature_gt: 0.5   # temperature > 0.5 不缓存
      stream: true          # 流式请求不缓存
      max_tokens_gt: 4096

    # 角色排除
    roles:
      - system              # 包含 system 消息不缓存
```

---

### security - 安全配置

请求签名验证和访问控制。

#### 签名验证 (signature)

HMAC-SHA256 签名防止请求篡改和重放攻击：

```yaml
security:
  signature:
    enabled: true
    timestamp_tolerance_secs: 300  # 时间戳容差（5 分钟）
    nonce_ttl_secs: 600            # Nonce 缓存时间
    algorithm: hmac_sha256         # hmac_sha256 | hmac_sha512
    on_failure: block              # block | log_only
```

**客户端签名计算**：

```
message = METHOD + "\n" + PATH + "\n" + TIMESTAMP + "\n" + NONCE + "\n" + SHA256(BODY)
signature = Base64(HMAC-SHA256(API_KEY, message))
```

**请求头**：

```
X-Signature-Timestamp: 1705123456
X-Signature-Nonce: unique-request-id
X-Signature: Base64EncodedSignature
```

#### IP 白名单 (ip_allowlist)

```yaml
security:
  ip_allowlist:
    enabled: true
    addresses:
      - "192.168.1.0/24"
      - "10.0.0.1"
      - "2001:db8::/32"    # 支持 IPv6
    on_failure: block      # block | log_only
```

---

### token_limit - Token 限制处理

当输入超过模型上下文限制时的处理策略。

```yaml
token_limit:
  enabled: true
  strategy: middle_out     # truncate: 截尾
                           # middle_out: 保留首尾，删除中间
                           # fallback: 切换到大上下文模型

  max_input_tokens: 100000
  max_output_tokens: 4096

  # middle_out 策略参数
  preserve_start_ratio: 0.4   # 保留开头 40%
  preserve_end_ratio: 0.3     # 保留结尾 30%

  # 截断标记
  include_truncation_marker: true
  truncation_marker: "[...内容已截断...]"

  # fallback 策略参数
  fallback_model: "gpt-4-turbo-128k"
```

**策略对比**：

| 策略 | 描述 | 适用场景 |
|------|------|----------|
| `truncate` | 从末尾截断 | 简单场景，内容顺序重要 |
| `middle_out` | 保留首尾，删除中间 | 对话场景，保留最新和最初上下文 |
| `fallback` | 切换到大上下文模型 | 不能丢失内容，成本可接受 |

---

### logging - 日志配置

审计日志和调试支持。

#### 基础配置

```yaml
logging:
  enabled: true
  level: full       # none: 不记录
                    # minimal: 仅元数据（不含内容）
                    # full: 完整记录
```

#### 记录内容 (record)

```yaml
logging:
  record:
    request_body: true
    response_body: true
    latency: true
    tokens: true
    cost: true
    metadata: true
    headers:          # 特定 Header
      - User-Agent
      - X-Request-ID
```

#### 脱敏配置 (redact)

```yaml
logging:
  redact:
    enabled: true
    fields:           # 特定字段
      - password
      - api_key
    pii: true         # 自动脱敏 PII
    patterns:         # 自定义模式
      - "sk-[a-zA-Z0-9]+"
      - "Bearer [a-zA-Z0-9._-]+"
```

#### 采样配置 (sampling)

```yaml
logging:
  sampling:
    rate: 0.1         # 基础采样率 10%
    rules:            # 条件采样（优先级高于基础采样）
      - condition: "status >= 400"    # 错误请求 100% 记录
        rate: 1.0
      - condition: "latency_ms > 5000"  # 慢请求 100% 记录
        rate: 1.0
      - condition: "cost_usd > 0.1"     # 高成本请求 80% 记录
        rate: 0.8
      - condition: "*"                   # 其他请求 10% 记录
        rate: 0.1
```

---

## 配置继承与覆盖

### API Key 配额覆盖

API Key 可以设置独立配额，覆盖 Route 配置：

```yaml
# Route 配置
quota:
  rpm: 100
  tpm: 100000

# API Key 配置（覆盖）
api_key:
  quota:
    rpm: 200      # 这个 Key 有更高限额
    tpm: 200000
```

**优先级**：API Key 配额 > Route 配额

### 请求级覆盖

某些配置支持请求级覆盖（通过 Header 或参数）：

| 配置 | 覆盖方式 | 说明 |
|------|----------|------|
| 缓存 | `X-Cache-Enabled: false` | 禁用缓存 |
| 缓存种子 | `X-Cache-Seed: v2` | 使用不同缓存版本 |
| 签名 | 必须提供签名 Header | 无法跳过 |

---

## 下一步

- [Route 与 RouteConfig](./route-config.md) - Route 设计理念
- [路由配置](../features/gateway/routing.md) - 多 Provider 配置详解
- [安全防护](../features/security/guardrails.md) - Guardrails 配置
- [配额限流](../features/billing/quota.md) - 配额策略
