# PII 检测配置指南

本指南介绍如何配置 PII（个人身份信息）检测保护用户隐私。

## 概述

PII 检测帮助你：
- 防止敏感信息泄露到 LLM
- 满足 GDPR、HIPAA 等合规要求
- 保护用户隐私

## 快速开始

### 启用基础 PII 检测

```yaml
routes:
  - name: my-api
    guardrails:
      input:
        pii_detection: true
        pii_action: redact    # block | redact | log
```

### 效果演示

输入：
```
请帮我分析这个用户：
姓名：张三
电话：13800138000
邮箱：zhangsan@example.com
身份证：110101199001011234
```

脱敏后发送给 LLM：
```
请帮我分析这个用户：
姓名：[NAME]
电话：[PHONE]
邮箱：[EMAIL]
身份证：[ID_CARD]
```

## PII 类型

### 内置支持类型

| 类型 | 描述 | 示例 |
|------|------|------|
| `email` | 电子邮箱 | user@example.com |
| `phone` | 电话号码 | 13800138000, +86-138-0013-8000 |
| `id_card` | 身份证号 | 110101199001011234 |
| `credit_card` | 信用卡号 | 4111111111111111 |
| `passport` | 护照号 | E12345678 |
| `bank_account` | 银行账号 | 6222021234567890123 |
| `ip_address` | IP 地址 | 192.168.1.1 |
| `ssn` | 美国社会安全号 | 123-45-6789 |
| `address` | 详细地址 | 北京市朝阳区xxx |
| `name` | 人名 | 张三, John Smith |

### 选择检测类型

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

### 排除类型

```yaml
guardrails:
  input:
    pii_detection: true
    pii_types_exclude:
      - ip_address    # 允许 IP 地址
      - email         # 允许邮箱
    pii_action: redact
```

## 处理动作

### Block - 阻止请求

```yaml
guardrails:
  input:
    pii_detection: true
    pii_action: block
```

返回错误：

```json
{
  "error": {
    "code": "content_blocked",
    "message": "Request contains PII that is not allowed",
    "details": {
      "pii_types_found": ["phone", "id_card"]
    }
  }
}
```

### Redact - 脱敏替换

```yaml
guardrails:
  input:
    pii_detection: true
    pii_action: redact
```

自动替换 PII 为占位符：
- `[EMAIL]`, `[PHONE]`, `[ID_CARD]` 等

### Log - 仅记录

```yaml
guardrails:
  input:
    pii_detection: true
    pii_action: log
```

仅在日志中记录，不阻止或修改请求。

## 自定义规则

### 自定义正则

```yaml
guardrails:
  input:
    pii_detection: true
    custom_patterns:
      - name: employee_id
        pattern: "EMP-[0-9]{6}"
        replacement: "[EMPLOYEE_ID]"

      - name: internal_project
        pattern: "PRJ-[A-Z]{3}-[0-9]{4}"
        replacement: "[PROJECT_ID]"
```

### 关键词检测

```yaml
guardrails:
  input:
    sensitive_words:
      enabled: true
      action: block
      words:
        - "机密"
        - "内部资料"
        - "confidential"
        - "internal only"
```

## 输出检测

### 防止 LLM 泄露 PII

```yaml
guardrails:
  output:
    pii_detection: true
    pii_action: redact
```

检测并脱敏 LLM 响应中的 PII。

### 责任声明检测

```yaml
guardrails:
  output:
    liability_detection: true
    liability_action: warn
    liability_patterns:
      - medical_advice
      - legal_advice
      - financial_advice
```

## 高级配置

### 按字段检测

```yaml
guardrails:
  input:
    pii_detection: true
    pii_fields:
      - path: "$.messages[*].content"  # 仅检测消息内容
      # 不检测 system prompt 或其他字段
```

### 置信度阈值

```yaml
guardrails:
  input:
    pii_detection: true
    pii_confidence_threshold: 0.8  # 80% 以上置信度才判定为 PII
```

### 多语言支持

```yaml
guardrails:
  input:
    pii_detection: true
    pii_languages:
      - zh     # 中文
      - en     # 英文
      - ja     # 日文
```

## 集成外部服务

### AWS Comprehend

```yaml
guardrails:
  input:
    pii_detection: true
    pii_provider: aws_comprehend
    aws:
      region: us-east-1
```

### Azure Content Safety

```yaml
guardrails:
  input:
    pii_detection: true
    pii_provider: azure_content_safety
    azure:
      endpoint: https://xxx.cognitiveservices.azure.com
      api_key: xxx
```

### 自定义 Webhook

```yaml
guardrails:
  input:
    pii_detection: true
    pii_provider: webhook
    webhook:
      url: https://your-pii-service/detect
      timeout_ms: 1000
```

Webhook 请求格式：

```json
{
  "content": "用户输入内容",
  "types": ["email", "phone", "id_card"]
}
```

Webhook 响应格式：

```json
{
  "found": true,
  "entities": [
    {"type": "phone", "value": "13800138000", "start": 10, "end": 21},
    {"type": "email", "value": "test@example.com", "start": 30, "end": 46}
  ]
}
```

## 场景配置

### 医疗应用

```yaml
guardrails:
  input:
    pii_detection: true
    pii_types:
      - name
      - id_card
      - phone
      - email
      - medical_record_number
      - diagnosis
    pii_action: redact

  output:
    liability_detection: true
    liability_action: block
    liability_disclaimer: |
      本回复仅供参考，不构成医疗建议。
      请咨询专业医生获取诊断和治疗方案。
```

### 金融应用

```yaml
guardrails:
  input:
    pii_detection: true
    pii_types:
      - credit_card
      - bank_account
      - id_card
      - ssn
    pii_action: block    # 金融场景直接阻止

  output:
    liability_detection: true
    financial_advice_disclaimer: true
```

### 客服聊天

```yaml
guardrails:
  input:
    pii_detection: true
    pii_types:
      - email
      - phone
      - address
    pii_action: redact    # 脱敏但允许继续

    # 允许订单号
    pii_types_exclude:
      - order_id
```

## 日志和审计

### 记录 PII 检测结果

```yaml
logging:
  include_pii_detection: true
  redact_pii_in_logs: true    # 日志中也脱敏
```

日志示例：

```json
{
  "log_id": "log_abc123",
  "pii_detection": {
    "found": true,
    "action": "redact",
    "entities": [
      {"type": "phone", "count": 1},
      {"type": "email", "count": 2}
    ]
  },
  "request_content": "请帮我分析这个用户：[PHONE], [EMAIL], [EMAIL]"
}
```

### 审计报告

通过 Web Console 查看 PII 检测报告：

1. 进入 **Reports** 页面
2. 选择 **PII Detection** 报告
3. 设置时间范围

报告内容：

```json
{
  "period": "2024-01-01 to 2024-01-31",
  "summary": {
    "total_requests": 50000,
    "pii_detected": 1250,
    "pii_blocked": 50,
    "pii_redacted": 1200
  },
  "by_type": {
    "email": 500,
    "phone": 450,
    "id_card": 200,
    "credit_card": 100
  }
}
```

## 性能考虑

### 本地检测

内置正则检测，延迟 < 5ms：

```yaml
guardrails:
  input:
    pii_detection: true
    pii_provider: local    # 默认
```

### 外部服务检测

外部 API 可能增加 50-200ms 延迟：

```yaml
guardrails:
  input:
    pii_detection: true
    pii_provider: aws_comprehend
    pii_timeout_ms: 200    # 超时降级到本地检测
    pii_fallback: local
```

## 常见问题

### Q: 检测误报太多怎么办？

1. 提高置信度阈值
2. 排除特定类型
3. 添加白名单模式

```yaml
guardrails:
  input:
    pii_detection: true
    pii_confidence_threshold: 0.9
    pii_whitelist:
      - "support@company.com"   # 允许公司邮箱
      - "400-123-4567"          # 允许客服电话
```

### Q: 漏检怎么办？

1. 添加自定义正则
2. 使用外部 ML 服务
3. 启用多语言检测

### Q: 如何测试 PII 检测？

```bash
# 测试请求
curl -X POST http://gateway/v1/chat/completions \
  -H "Authorization: Bearer sk-air-xxx" \
  -H "X-Dry-Run: true" \
  -d '{
    "model": "my-route",
    "messages": [
      {"role": "user", "content": "我的电话是13800138000"}
    ]
  }'
```

Dry-run 模式返回检测结果但不实际转发请求。

## 下一步

- [内容防护](../features/security/guardrails.md) - 完整防护配置
- [审计日志](../features/observability/logging.md) - 日志配置
- [合规要求](../deployment/configuration.md#compliance) - 合规配置
