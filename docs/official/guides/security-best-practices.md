# 安全最佳实践

本指南提供 Orthic Gateway 生产环境的安全加固建议。

---

## 安全加固清单

部署前请完成以下检查：

### 必需项

- [ ] 配置 TLS/HTTPS
- [ ] 设置强随机主密钥
- [ ] 启用 API Key 认证
- [ ] 配置数据库 SSL 连接
- [ ] 设置合理的配额限制
- [ ] 启用审计日志

### 推荐项

- [ ] 部署 Sidecar 隔离 Provider Key
- [ ] 启用 HMAC 签名验证
- [ ] 配置 IP 白名单
- [ ] 启用 PII 检测
- [ ] 配置注入防护
- [ ] 设置密钥轮换策略

---

## 网络安全

### TLS 配置

**必须启用 HTTPS**：

```yaml
server:
  tls:
    enabled: true
    cert_path: /etc/orthic/tls/cert.pem
    key_path: /etc/orthic/tls/key.pem
    min_version: "1.2"  # 最低 TLS 1.2
```

证书管理建议：
- 使用 Let's Encrypt 自动续期
- 或使用内部 PKI 签发
- 证书有效期监控告警

### 网络隔离

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                              网络隔离架构                                     │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   公网 (Internet)                                                            │
│         │                                                                    │
│         │ HTTPS (443)                                                        │
│         ▼                                                                    │
│   ┌───────────────┐                                                          │
│   │ 负载均衡/WAF  │  ← 第一层防护                                            │
│   └───────┬───────┘                                                          │
│           │                                                                  │
│   ════════╪══════════════════════════════════════════════════════════════   │
│           │     DMZ 区域                                                     │
│           │                                                                  │
│           │ HTTP (8080)                                                      │
│           ▼                                                                  │
│   ┌───────────────┐                                                          │
│   │    Gateway    │  ← 应用层                                                │
│   │   (无状态)    │                                                          │
│   └───────┬───────┘                                                          │
│           │                                                                  │
│   ════════╪══════════════════════════════════════════════════════════════   │
│           │     内部网络                                                     │
│           │                                                                  │
│     ┌─────┴─────┐                                                            │
│     │           │                                                            │
│     ▼           ▼                                                            │
│   ┌─────┐    ┌─────┐    ┌─────────┐                                         │
│   │ DB  │    │Redis│    │ Sidecar │  ← 数据层                                │
│   │     │    │     │    │(可选)   │                                         │
│   └─────┘    └─────┘    └─────────┘                                         │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

Kubernetes NetworkPolicy 示例：

```yaml
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: orthic-gateway-policy
spec:
  podSelector:
    matchLabels:
      app: orthic-gateway
  policyTypes:
    - Ingress
    - Egress
  ingress:
    # 只允许来自 Ingress Controller 的流量
    - from:
        - namespaceSelector:
            matchLabels:
              name: ingress-nginx
      ports:
        - port: 8080
  egress:
    # 允许访问数据库
    - to:
        - namespaceSelector:
            matchLabels:
              name: database
      ports:
        - port: 5432
    # 允许访问 Redis
    - to:
        - namespaceSelector:
            matchLabels:
              name: cache
      ports:
        - port: 6379
    # 允许访问 LLM Provider (外网)
    - to:
        - ipBlock:
            cidr: 0.0.0.0/0
      ports:
        - port: 443
```

### IP 白名单

限制可访问 Gateway 的 IP 范围：

```yaml
security:
  ip_whitelist:
    enabled: true
    allowed_ranges:
      - "10.0.0.0/8"        # 内网
      - "172.16.0.0/12"     # 内网
      - "192.168.0.0/16"    # 内网
      - "203.0.113.0/24"    # 特定公网 IP 段
```

也可在 Route 级别配置：

```yaml
# RouteConfig
security:
  ip_whitelist:
    - "10.0.1.0/24"  # 仅允许特定子网
```

---

## 密钥安全

### 主密钥管理

**生成强随机密钥**：

```bash
# 生成 32 字节随机密钥
openssl rand -hex 32
```

**密钥存储建议**：

| 环境 | 推荐方案 |
|------|----------|
| 开发 | 环境变量 |
| 测试 | Kubernetes Secret |
| 生产 | KMS (AWS/GCP/Azure) |

**使用 KMS**：

```yaml
encryption:
  kms:
    enabled: true
    provider: aws  # aws | gcp | azure
    key_id: arn:aws:kms:us-east-1:123456789:key/xxx

# AWS
# key_id: arn:aws:kms:region:account:key/key-id

# GCP
# key_id: projects/project-id/locations/global/keyRings/ring/cryptoKeys/key

# Azure
# key_id: https://vault-name.vault.azure.net/keys/key-name
```

### Provider Key 保护

**推荐：使用 Sidecar 模式**

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         Sidecar 安全架构                                     │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   Gateway 进程                        Sidecar 进程                          │
│   ┌─────────────────────────┐        ┌─────────────────────────┐           │
│   │                         │        │                         │           │
│   │  • 处理业务逻辑         │        │  • 持有明文 Provider Key│           │
│   │  • 不持有明文 Key       │  Unix  │  • 构建 Provider 请求   │           │
│   │  • 发送加密请求体       │ Socket │  • 添加 Authorization   │           │
│   │                         │ ─────▶ │  • 转发到 Provider      │           │
│   │  即使被攻破，也无法     │        │                         │           │
│   │  获取 Provider Key      │        │  可在更严格的沙箱中运行 │           │
│   │                         │        │                         │           │
│   └─────────────────────────┘        └─────────────────────────┘           │
│                                                                              │
│   优势：                                                                     │
│   1. 密钥永不进入 Gateway 进程内存                                          │
│   2. Sidecar 可以有独立的安全策略和审计                                     │
│   3. 即使 Gateway 有漏洞，攻击者也无法获取 Provider Key                     │
│                                                                              │
└─────────────────────────────────────────────────────────────────────────────┘
```

启用 Sidecar：

```yaml
sidecar:
  enabled: true
  socket: /var/run/sidecar/sidecar.sock
```

### 密钥轮换

**API Key 轮换流程**：

1. 通过 Web Console 创建新 API Key
2. 更新客户端使用新 Key
3. 监控旧 Key 使用量
4. 确认无流量后禁用旧 Key
5. 保留一段时间后删除

**Provider Key 轮换**：

通过多 Key 配置实现零停机轮换：

1. 添加新 Provider Key
2. 将新 Key 设置为主要（weight 更高）
3. 监控新 Key 正常工作
4. 移除旧 Key

---

## 请求签名验证

### HMAC-SHA256 签名

对于高安全要求的场景，启用请求签名：

```yaml
# RouteConfig
security:
  signature:
    enabled: true
    algorithm: hmac-sha256
    secret: ${SIGNATURE_SECRET}  # 与客户端共享的密钥
    header: X-Signature
    timestamp_header: X-Timestamp
    timestamp_tolerance_seconds: 300  # 防重放：5 分钟内有效
```

**客户端签名示例（Python）**：

```python
import hmac
import hashlib
import time
import json

def sign_request(body: dict, secret: str) -> tuple[str, str]:
    timestamp = str(int(time.time()))
    body_json = json.dumps(body, separators=(',', ':'), sort_keys=True)

    message = f"{timestamp}.{body_json}"
    signature = hmac.new(
        secret.encode(),
        message.encode(),
        hashlib.sha256
    ).hexdigest()

    return signature, timestamp

# 使用
body = {"model": "gpt-4o", "messages": [...]}
signature, timestamp = sign_request(body, "your-secret")

headers = {
    "Authorization": "Bearer sk-air-xxx",
    "X-Signature": signature,
    "X-Timestamp": timestamp
}
```

---

## 内容安全

### PII 检测

保护敏感个人信息：

```yaml
# RouteConfig
guardrails:
  input:
    pii:
      enabled: true
      action: redact  # block | redact | log
      types:
        - email
        - phone
        - id_card
        - credit_card
        - bank_account
```

### 注入防护

防止提示注入攻击：

```yaml
guardrails:
  input:
    injection:
      enabled: true
      action: block
      patterns:
        - ignore_previous
        - system_override
        - role_switch
```

### 敏感词过滤

```yaml
guardrails:
  input:
    sensitive_words:
      enabled: true
      action: block
      categories:
        - politics
        - violence
        - illegal
```

---

## 审计与合规

### 审计日志

启用完整审计：

```yaml
logging:
  audit:
    level: full
    include_content: true
    redact_pii: true  # 日志中脱敏 PII

    # 完整性保护
    integrity_hash: true
```

### 日志保留

根据合规要求设置保留期：

```yaml
logging:
  retention_days: 90      # GDPR 建议
  # retention_days: 365   # 金融行业
  # retention_days: 2555  # 7 年（部分行业要求）
```

### GDPR 合规

```yaml
logging:
  gdpr:
    enabled: true
    anonymize_ip: true           # IP 匿名化
    deletion_on_request: true    # 支持删除请求
```

### SOC 2 合规

```yaml
logging:
  soc2:
    integrity_hash: true         # 日志完整性哈希
    tamper_detection: true       # 篡改检测
```

---

## 容器安全

### 非 root 运行

```dockerfile
FROM rust:slim AS runtime
RUN useradd -r -u 1000 orthic
USER orthic
```

### 只读文件系统

```yaml
# Kubernetes
securityContext:
  readOnlyRootFilesystem: true
  runAsNonRoot: true
  runAsUser: 1000
  capabilities:
    drop:
      - ALL
```

### 资源限制

```yaml
resources:
  limits:
    cpu: "2"
    memory: "4Gi"
  requests:
    cpu: "500m"
    memory: "1Gi"
```

---

## 安全监控

### 异常检测告警

```yaml
# Prometheus 告警规则
groups:
  - name: orthic-security
    rules:
      # 认证失败激增
      - alert: AuthFailureSpike
        expr: |
          increase(orthic_auth_failures_total[5m]) > 100
        labels:
          severity: warning
        annotations:
          summary: "认证失败数异常"

      # 单 IP 请求量异常
      - alert: SuspiciousIPActivity
        expr: |
          sum by (client_ip) (rate(orthic_gateway_requests_total[5m])) > 1000
        labels:
          severity: warning
        annotations:
          summary: "单 IP 请求量异常"

      # 敏感内容检测
      - alert: PIIDetected
        expr: |
          increase(orthic_pii_detected_total[5m]) > 0
        labels:
          severity: warning
        annotations:
          summary: "检测到 PII 内容"

      # 注入攻击
      - alert: InjectionAttempt
        expr: |
          increase(orthic_injection_blocked_total[5m]) > 0
        labels:
          severity: critical
        annotations:
          summary: "检测到注入攻击尝试"
```

---

## 安全检查脚本

定期运行以下检查：

```bash
#!/bin/bash
# security-check.sh

echo "=== Orthic 安全检查 ==="

# 检查 TLS 配置
echo -n "TLS 启用: "
curl -s -o /dev/null -w "%{http_code}" https://gateway:8080/health && echo "OK" || echo "FAIL"

# 检查认证
echo -n "认证生效: "
curl -s -o /dev/null -w "%{http_code}" http://gateway:8080/v1/chat/completions | grep -q "401" && echo "OK" || echo "FAIL"

# 检查健康端点
echo -n "健康检查: "
curl -s http://gateway:8080/health/ready | grep -q "ready" && echo "OK" || echo "FAIL"

# 检查审计日志
echo -n "审计日志: "
curl -s http://gateway:9090/metrics | grep -q "orthic_audit_logs_total" && echo "OK" || echo "WARN"

echo "=== 检查完成 ==="
```

---

## 下一步

- [运维监控指南](./operations.md) - 日常运维操作
- [故障排查指南](./troubleshooting.md) - 安全相关问题排查
- [密钥加密](../features/security/encryption.md) - 加密机制详解
