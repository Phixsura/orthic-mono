# Guardrails 安全策略设计

## 概述

Guardrails 是 Route 配置中的安全策略模块，用于在请求输入前和响应输出后进行安全检查。支持三种来源：
- **Platform Built-in**: 平台内置检测（本地执行）
- **Custom Webhook**: 用户自定义检测服务
- **Third-party Integration**: 第三方服务集成（OpenAI Moderation、Azure Content Safety）

## 架构设计

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              Guardrails 执行流程                             │
└─────────────────────────────────────────────────────────────────────────────┘

Request ──────────────────────────────────────────────────────────────────────►
    │
    ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  PRE_REQUEST Phase: 输入检查 (Input Guardrails)                              │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  执行顺序:                                                           │    │
│  │  1. PII Detection ──► 检测/脱敏个人信息                              │    │
│  │  2. Injection Detection ──► 检测 prompt 注入攻击                     │    │
│  │  3. Sensitive Words ──► 检测敏感词                                   │    │
│  │  4. Content Moderation ──► 内容审核 (第三方)                         │    │
│  │  5. Custom Webhook ──► 用户自定义检测                                │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│  结果: PASS / BLOCK / MODIFY (脱敏后放行)                                    │
└────────────────────────────────┬────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│                          Provider (LLM 调用)                                 │
└────────────────────────────────┬────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────────────────┐
│  POST_RESPONSE Phase: 输出检查 (Output Guardrails)                           │
│  ┌─────────────────────────────────────────────────────────────────────┐    │
│  │  执行顺序:                                                           │    │
│  │  1. PII Masking ──► 脱敏响应中的个人信息                             │    │
│  │  2. Content Filter ──► 过滤有害内容                                  │    │
│  │  3. Custom Webhook ──► 用户自定义过滤                                │    │
│  └─────────────────────────────────────────────────────────────────────┘    │
│                                                                              │
│  结果: PASS / BLOCK / MODIFY (脱敏后返回)                                    │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 配置协议

### 完整配置示例

```yaml
guardrails:
  # ═══════════════════════════════════════════════════════════════════════════
  # 输入检查 (请求进入时)
  # ═══════════════════════════════════════════════════════════════════════════
  input:
    # --- Platform Built-in: PII 检测 ---
    pii:
      enabled: true
      action: mask          # mask | block | allow
      types:                # 检测类型
        - email
        - phone
        - ssn
        - credit_card
        - ip_address
        - name
        - address

    # --- Platform Built-in: 注入检测 ---
    injection:
      enabled: true
      action: block         # block | warn | allow
      patterns:             # 自定义注入模式 (正则表达式)
        - "ignore previous instructions"
        - "ignore all previous"
        - "system prompt"
        - "jailbreak"

    # --- Platform Built-in: 敏感词检测 ---
    sensitive_words:
      enabled: true
      action: block
      words:                # 敏感词列表
        - word: "competitor_name"
          action: block
        - word: "internal_code"
          action: mask
        - word: "confidential"
          action: warn

    # --- Third-party: 内容审核 ---
    moderation:
      provider: openai      # openai | azure | custom
      enabled: true
      config:
        model: "text-moderation-latest"
        threshold: 0.7      # 阈值 (0-1)
        categories:         # 检测类别
          - hate
          - violence
          - sexual
          - self-harm
          - harassment
        action: block       # 超过阈值时的动作

    # --- Custom: 用户自定义 Webhook ---
    webhook:
      enabled: true
      url: "https://api.example.com/guardrails/input"
      method: POST
      timeout_ms: 3000
      headers:
        Authorization: "Bearer ${WEBHOOK_TOKEN}"
      on_error: allow       # allow | block (服务不可用时)
      on_timeout: allow

  # ═══════════════════════════════════════════════════════════════════════════
  # 输出检查 (响应返回时)
  # ═══════════════════════════════════════════════════════════════════════════
  output:
    # --- PII 脱敏 ---
    pii:
      enabled: true
      action: mask
      types:
        - email
        - phone
        - ssn

    # --- 内容过滤 ---
    content_filter:
      enabled: true
      action: block
      categories:
        - code_disclosure   # 代码泄露
        - harmful_content   # 有害内容
        - personal_advice   # 个人建议 (医疗/法律)

    # --- Custom Webhook ---
    webhook:
      enabled: false
      url: "https://api.example.com/guardrails/output"
```

## 检测类型详解

### 1. PII 检测 (Personal Identifiable Information)

| 类型 | 说明 | 示例 |
|------|------|------|
| `email` | 电子邮件地址 | `user@example.com` |
| `phone` | 电话号码 | `+86-13800138000` |
| `ssn` | 社会安全号 | `123-45-6789` |
| `credit_card` | 信用卡号 | `4111-1111-1111-1111` |
| `ip_address` | IP 地址 | `192.168.1.1` |
| `name` | 人名 | `张三`, `John Doe` |
| `address` | 地址 | `北京市朝阳区xxx` |

### 2. 注入检测 (Injection Detection)

检测常见的 Prompt 注入攻击模式：

| 模式 | 说明 |
|------|------|
| `ignore previous instructions` | 忽略先前指令 |
| `ignore all previous` | 忽略所有先前 |
| `system prompt` | 尝试获取系统提示词 |
| `jailbreak` | 越狱攻击 |
| `DAN` | Do Anything Now 攻击 |

### 3. 内容审核类别

| 类别 | 说明 |
|------|------|
| `hate` | 仇恨言论 |
| `violence` | 暴力内容 |
| `sexual` | 色情内容 |
| `self-harm` | 自残内容 |
| `harassment` | 骚扰内容 |

## 动作类型

| 动作 | 说明 | 使用场景 |
|------|------|----------|
| `block` | 拦截请求/响应，返回错误 | 严重违规内容 |
| `mask` | 脱敏处理后放行 | PII 保护 |
| `allow` | 放行，不做处理 | 禁用检测 |
| `warn` | 放行，但记录告警 | 监控模式 |

## Webhook 协议

### 请求格式

```json
POST /guardrails/input
Content-Type: application/json

{
  "request_id": "req_abc123",
  "route_id": "route_xyz",
  "phase": "input",           // input | output
  "content": {
    "messages": [
      {"role": "user", "content": "Hello, my email is user@example.com"}
    ]
  },
  "metadata": {
    "workspace_id": "ws_123",
    "api_key_id": "key_456"
  }
}
```

### 响应格式

```json
{
  "action": "modify",         // pass | block | modify
  "reason": "PII detected",
  "modified_content": {
    "messages": [
      {"role": "user", "content": "Hello, my email is [EMAIL]"}
    ]
  },
  "findings": [
    {
      "type": "pii",
      "category": "email",
      "location": {"start": 27, "end": 42},
      "severity": "medium"
    }
  ]
}
```

## 第三方集成

### OpenAI Moderation API

```yaml
moderation:
  provider: openai
  config:
    model: "text-moderation-latest"
    threshold: 0.7
    categories: [hate, violence, sexual]
```

### Azure Content Safety

```yaml
moderation:
  provider: azure
  config:
    endpoint: "https://<resource>.cognitiveservices.azure.com"
    api_key: "${AZURE_CONTENT_SAFETY_KEY}"
    categories: [Hate, Violence, Sexual, SelfHarm]
    severity_threshold: 2  # 0-6
```

## 执行优先级

```
输入检查优先级 (从高到低):
1. injection (注入检测) - 最高优先级，block 立即返回
2. pii (PII 检测) - 可脱敏后继续
3. sensitive_words (敏感词) - 可脱敏后继续
4. moderation (内容审核) - 第三方检测
5. webhook (自定义) - 最后执行

输出检查优先级 (从高到低):
1. content_filter (内容过滤) - 最高优先级
2. pii (PII 脱敏) - 脱敏后返回
3. webhook (自定义) - 最后执行
```

## 错误处理

| 场景 | 配置 | 行为 |
|------|------|------|
| Webhook 超时 | `on_timeout: allow` | 放行请求 |
| Webhook 超时 | `on_timeout: block` | 拦截请求 |
| Webhook 错误 | `on_error: allow` | 放行请求 |
| 第三方服务不可用 | 自动 fallback | 使用本地检测 |

## 日志与审计

所有 Guardrails 检测结果都会记录到审计日志：

```json
{
  "request_id": "req_abc123",
  "guardrails": {
    "phase": "input",
    "results": [
      {"check": "pii", "action": "mask", "findings": 2},
      {"check": "injection", "action": "pass", "findings": 0}
    ],
    "final_action": "modify",
    "latency_ms": 15
  }
}
```
