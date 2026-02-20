# 内容防护

本文档介绍 Orthic Gateway 的内容安全防护功能。

## 概述

Guardrails（防护栏）提供多层内容安全保护：
- **PII 检测**：识别和处理个人敏感信息
- **注入检测**：防止提示词注入攻击
- **敏感词过滤**：阻止不当内容
- **输出审核**：检测风险回复

## PII 检测

### 支持的 PII 类型

| 类型 | 描述 | 示例 |
|------|------|------|
| `email` | 电子邮箱 | user@example.com |
| `phone` | 电话号码 | 13800138000 |
| `id_card` | 身份证号 | 110101199001011234 |
| `credit_card` | 信用卡号 | 4111111111111111 |
| `bank_account` | 银行账号 | 6222021234567890123 |
| `ssn` | 社会安全号 | 123-45-6789 |
| `passport` | 护照号码 | G12345678 |
| `ip_address` | IP 地址 | 192.168.1.1 |

### 配置示例

```yaml
guardrails:
  input:
    pii_detection: true
    pii_types:
      - email
      - phone
      - id_card
      - credit_card
    pii_action: redact
```

### 处理动作

| 动作 | 描述 | 示例 |
|------|------|------|
| `block` | 拒绝请求 | 返回 400 错误 |
| `redact` | 脱敏替换 | `13800138000` → `[PHONE]` |
| `mask` | 部分遮盖 | `13800138000` → `138****8000` |
| `log` | 仅记录 | 正常处理，记录日志 |

### 脱敏模式

```yaml
pii_action: redact
pii_redact_mode: partial  # full | partial | hash

# full:    13800138000 → [PHONE]
# partial: 13800138000 → 138****8000
# hash:    13800138000 → [PHONE:a1b2c3]
```

## 注入检测

检测并阻止提示词注入攻击。

### 检测模式

| 模式 | 描述 |
|------|------|
| `system_prompt_leak` | 尝试泄露系统提示词 |
| `role_switch` | 尝试切换角色 |
| `jailbreak` | 越狱攻击 |
| `instruction_override` | 指令覆盖 |

### 配置示例

```yaml
guardrails:
  input:
    injection_detection: true
    injection_patterns:
      - system_prompt_leak
      - role_switch
      - jailbreak
    injection_action: block
    injection_sensitivity: medium  # low | medium | high
```

### 自定义规则

```yaml
guardrails:
  input:
    injection_custom_patterns:
      - pattern: "ignore previous instructions"
        action: block
      - pattern: "you are now"
        action: warn
      - pattern: "pretend to be"
        action: log
```

## 敏感词过滤

### 配置示例

```yaml
guardrails:
  input:
    sensitive_words:
      enabled: true
      action: block
      words:
        - "机密"
        - "内部使用"
        - "confidential"
      word_lists:
        - name: profanity
          url: https://example.com/profanity.txt
```

### 动作

| 动作 | 描述 |
|------|------|
| `block` | 拒绝包含敏感词的请求 |
| `replace` | 替换敏感词 |
| `log` | 仅记录 |

## 输出防护

检测 LLM 输出中的风险内容。

### 配置示例

```yaml
guardrails:
  output:
    pii_detection: true
    pii_action: redact

    liability_detection: true
    liability_types:
      - price_guarantee     # 价格承诺
      - service_promise     # 服务承诺
      - legal_advice        # 法律建议
      - medical_advice      # 医疗建议
    liability_action: warn

    content_moderation: true
    moderation_categories:
      - hate
      - violence
      - sexual
    moderation_action: block
```

### 责任风险检测

检测可能产生法律责任的内容：

| 类型 | 示例 |
|------|------|
| `price_guarantee` | "保证最低价" |
| `service_promise` | "承诺 24 小时内解决" |
| `legal_advice` | "您应该起诉" |
| `medical_advice` | "您应该服用这种药" |
| `financial_advice` | "建议您购买这支股票" |

## 流式防护

对流式响应的实时检测：

```yaml
guardrails:
  output:
    streaming:
      enabled: true
      buffer_size: 100      # 缓冲 100 个字符后检测
      early_stop: true      # 检测到风险时终止流
      early_stop_message: "Response terminated due to content policy."
```

## Webhook 集成

将内容发送到外部审核服务：

```yaml
guardrails:
  webhook:
    enabled: true
    url: https://moderation.example.com/check
    timeout_ms: 5000
    on_timeout: allow      # allow | block
    headers:
      X-API-Key: xxx

    # 审核哪些内容
    check_input: true
    check_output: true
```

### Webhook 请求格式

```json
{
  "content": "用户输入内容",
  "type": "input",
  "route_id": "route_xxx",
  "api_key_id": "key_xxx"
}
```

### Webhook 响应格式

```json
{
  "action": "allow",       // allow | block | redact
  "reason": "...",
  "modified_content": "..." // 如果 action=redact
}
```

## 完整配置示例

```yaml
guardrails:
  input:
    # PII 检测
    pii_detection: true
    pii_types:
      - email
      - phone
      - id_card
      - credit_card
    pii_action: redact

    # 注入检测
    injection_detection: true
    injection_patterns:
      - system_prompt_leak
      - role_switch
      - jailbreak
    injection_action: block

    # 敏感词
    sensitive_words:
      enabled: true
      action: block
      words:
        - "机密"
        - "内部"

  output:
    pii_detection: true
    pii_action: redact

    liability_detection: true
    liability_action: warn

    streaming:
      enabled: true
      early_stop: true

  webhook:
    enabled: false
```

## 错误响应

### 内容被阻止

```json
{
  "error": {
    "code": 1020001,
    "message": "Content blocked: PII detected",
    "type": "content_policy_violation",
    "details": {
      "detected": ["email", "phone"],
      "action": "block"
    }
  }
}
```

### 注入检测

```json
{
  "error": {
    "code": 1020002,
    "message": "Request blocked: Injection attempt detected",
    "type": "content_policy_violation",
    "details": {
      "pattern": "system_prompt_leak"
    }
  }
}
```

## 监控指标

| 指标 | 描述 |
|------|------|
| `guardrails_detections_total` | 检测次数 |
| `guardrails_blocks_total` | 阻止次数 |
| `guardrails_latency_seconds` | 检测延迟 |

## 下一步

- [API Key 认证](./authentication.md) - 访问控制
- [密钥加密](./encryption.md) - 数据加密
- [审计日志](../observability/logging.md) - 安全审计
