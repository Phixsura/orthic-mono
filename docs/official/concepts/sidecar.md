# Sidecar 架构

## Sidecar 解决什么问题？

当你管理企业级 LLM 服务时，Provider API Key（如 OpenAI 的 `sk-...`）是最敏感的资产：

```
你的处境：

1. 一个 OpenAI Key 每月消费可能超过 $100,000
2. Key 泄露 = 直接财务损失 + 可能的数据泄露
3. 传统网关架构中，Key 在内存中以明文存在
4. 任何能读取进程内存的攻击者都能获取所有 Key
5. 出了问题，你无法证明"我们已经尽力保护了"
```

**核心矛盾**：Gateway 需要用 Key 调用 Provider，但持有明文 Key 就意味着安全风险。

Sidecar 架构通过**进程隔离**解决这个矛盾：Gateway 永远不接触明文 Key。

---

## 传统架构 vs Sidecar 架构

### 传统架构的问题

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         传统 Gateway 架构                                │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   客户端请求                                                             │
│       │                                                                  │
│       ▼                                                                  │
│   ┌─────────────────────────────────────────────────────────────────┐   │
│   │                      Gateway Process                             │   │
│   │                                                                   │   │
│   │   1. 认证请求                                                     │   │
│   │      ▼                                                            │   │
│   │   2. 从数据库读取加密的 Provider Key                              │   │
│   │      ▼                                                            │   │
│   │   3. 解密 → 明文 Key 在内存中 ← ⚠️ 风险点                         │   │
│   │      ▼                                                            │   │
│   │   4. 构建请求，设置 Authorization: Bearer sk-xxx                  │   │
│   │      ▼                                                            │   │
│   │   5. 调用 Provider                                                │   │
│   │                                                                   │   │
│   └─────────────────────────────────────────────────────────────────┘   │
│                                                                          │
│   ⚠️ 攻击面：                                                            │
│   • 内存转储 (core dump) 可提取明文 Key                                 │
│   • 日志误配置可能打印 Key                                               │
│   • RCE 漏洞可读取进程内存                                               │
│   • 运维人员可能接触 Key                                                 │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

**为什么这是问题？**

| 场景 | 风险 | 后果 |
|------|------|------|
| 服务崩溃产生 core dump | 明文 Key 写入磁盘 | Key 可能被恢复 |
| 日志级别设为 DEBUG | HTTP Header 被记录 | Key 泄露到日志 |
| 供应链攻击注入恶意依赖 | 依赖可读取内存 | Key 被外泄 |
| 运维需要调试问题 | 附加调试器到进程 | 可看到 Key |

### Sidecar 架构的解决方案

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         Sidecar 隔离架构                                 │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   客户端请求                                                             │
│       │                                                                  │
│       ▼                                                                  │
│   ┌───────────────────────────────┐    ┌───────────────────────────┐   │
│   │       Gateway Process         │    │     Sidecar Process       │   │
│   │                               │    │                           │   │
│   │  1. 认证请求                  │    │  ┌─────────────────────┐  │   │
│   │     ▼                         │    │  │ Master Key          │  │   │
│   │  2. 准备请求体                │    │  │ (唯一解密能力)      │  │   │
│   │     ▼                         │    │  └─────────────────────┘  │   │
│   │  3. 发送到 Sidecar           ────────▶                         │   │
│   │     • 加密的 Provider Key     │    │  4. 解密 Provider Key    │   │
│   │     • 请求体                  │    │  5. 构建完整请求         │   │
│   │     • 目标 Provider           │    │  6. 调用 Provider        │   │
│   │                               │    │     ▼                     │   │
│   │  ❌ 永不接触明文 Key          │    │  7. 返回响应              │   │
│   │                               │◀────────                       │   │
│   │  8. 处理响应返回客户端        │    │  ✅ 唯一持有明文的进程   │   │
│   │                               │    │                           │   │
│   └───────────────────────────────┘    └─────────────┬─────────────┘   │
│                                                       │                 │
│                                                       │ HTTPS           │
│                                                       ▼                 │
│                                              ┌─────────────────┐       │
│                                              │  LLM Provider   │       │
│                                              │  (OpenAI 等)    │       │
│                                              └─────────────────┘       │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

**关键区别**：

| 对比项 | 传统架构 | Sidecar 架构 |
|--------|----------|--------------|
| 明文 Key 存在位置 | Gateway 内存 | 仅 Sidecar 内存 |
| Gateway 被攻破后果 | 所有 Key 泄露 | 无法获取 Key |
| 攻击面 | Gateway + 所有依赖 | 仅 Sidecar（极简） |
| 审计能力 | 单点日志，可被篡改 | 双重日志，独立验证 |

---

## 你获得什么

### 1. 真正的密钥隔离

**问题**：传统架构中，一个 RCE 漏洞就能窃取所有 Provider Key。

**Sidecar 方案**：

```
攻击者攻破 Gateway 后能做什么？

传统架构：
✓ 读取进程内存 → 获取明文 Key
✓ 冒充任意用户调用 Provider
✓ 清除审计日志掩盖痕迹
✓ 持续窃取新请求中的 Key

Sidecar 架构：
✗ 读取 Gateway 内存 → 只有加密的 Key
✗ 直接调用 Provider → 没有明文 Key
✗ 清除 Sidecar 日志 → 无权限访问
△ 可以通过 Gateway 代理请求 → 但会被 Sidecar 记录
```

**实际效果**：

```yaml
# 即使在 Gateway 进程内打印所有环境变量和内存
# 也只能看到：

provider_key: "encrypted:AES256-GCM:base64data..."

# 而不是：

provider_key: "sk-proj-xxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
```

### 2. 防御纵深

**问题**：单点防御容易被突破。

**Sidecar 方案**：

```
┌─────────────────────────────────────────────────────────────────────────┐
│                           防御纵深层次                                   │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   Layer 1: 网络边界                                                      │
│   ├── Gateway 接受外部请求，Sidecar 仅接受 Gateway 请求                  │
│   └── Sidecar 只能出站到 Provider，无法访问内网其他服务                  │
│                                                                          │
│   Layer 2: 进程隔离                                                      │
│   ├── Gateway 和 Sidecar 是独立进程，内存空间隔离                        │
│   └── 容器运行时提供额外的 namespace 隔离                                │
│                                                                          │
│   Layer 3: 权限最小化                                                    │
│   ├── Sidecar 只读文件系统                                               │
│   ├── 禁止特权提升                                                       │
│   └── 移除所有不必要的 Linux capabilities                                │
│                                                                          │
│   Layer 4: 加密保护                                                      │
│   ├── Provider Key 存储时 AES-256-GCM 加密                               │
│   ├── Master Key 通过 KMS 或安全 Secret 管理                             │
│   └── Gateway 无法解密（没有 Master Key）                                │
│                                                                          │
│   突破任意一层都不足以获取明文 Key                                       │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

### 3. 可证明的审计能力

**问题**：安全事件后，如何证明"我们尽职了"？

**Sidecar 方案**：

```
┌─────────────────────────────────────────────────────────────────────────┐
│                      审计证据链 - 请求生命周期                           │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   ① 请求入口（Gateway 记录）                                             │
│      ├── 时间戳: 2024-01-15T10:30:45.123Z                               │
│      ├── 来源 IP: 10.0.1.50                                             │
│      ├── API Key ID: key_abc123 (用户 ID: user_456)                     │
│      ├── 请求签名: HMAC-SHA256 验证通过                                  │
│      └── Trace ID: trace_789xyz                                         │
│                                                                          │
│   ② 安全检查（Gateway 记录）                                             │
│      ├── PII 检测: 未发现敏感信息                                        │
│      ├── 注入检测: 通过                                                  │
│      └── 配额检查: RPM 45/100，通过                                      │
│                                                                          │
│   ③ Provider 调用（Sidecar 独立记录）                                    │
│      ├── 时间戳: 2024-01-15T10:30:45.156Z                               │
│      ├── Provider: OpenAI                                                │
│      ├── Provider Key ID: pkey_xyz (不记录明文)                          │
│      ├── 请求大小: 1,234 bytes                                           │
│      ├── Trace ID: trace_789xyz (与 Gateway 关联)                        │
│      └── 响应状态: 200 OK                                                │
│                                                                          │
│   ④ 响应处理（Gateway 记录）                                             │
│      ├── Token 使用: prompt=150, completion=80                           │
│      ├── 成本: $0.0023                                                   │
│      └── 总耗时: 1,245ms                                                 │
│                                                                          │
│   证明能力：                                                              │
│   • Gateway 日志证明"谁发起了请求"                                       │
│   • Sidecar 日志证明"请求确实转发到了 Provider"                          │
│   • 两份独立日志可交叉验证，防止单点篡改                                 │
│   • Trace ID 关联所有步骤，形成完整链路                                  │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

**为什么这很重要？**

```
场景：某用户声称"我没有发起过这个请求"

传统架构的困境：
├── 只有 Gateway 日志
├── 攻击者可能已篡改日志
└── 无法证明日志的完整性

Sidecar 架构的优势：
├── Gateway 日志：记录用户请求 + 签名验证
├── Sidecar 日志：独立记录 Provider 调用
├── 签名验证：HMAC 证明请求来自该 Key
└── 两份日志时间戳匹配，形成不可否认证据
```

### 4. 合规就绪

**问题**：SOC 2、PCI DSS、HIPAA 等合规审计如何通过？

**Sidecar 方案直接满足的要求**：

| 合规标准 | 控制要求 | Sidecar 如何满足 |
|----------|----------|------------------|
| **SOC 2** | CC6.1 逻辑访问控制 | 密钥仅 Sidecar 可访问，Gateway 无权限 |
| **SOC 2** | CC7.2 系统监控 | 双层独立日志，可交叉验证 |
| **PCI DSS** | 3.5 密钥保护 | 密钥加密存储，运行时隔离 |
| **PCI DSS** | 10.5 审计追踪保护 | Sidecar 日志独立于应用层 |
| **HIPAA** | 164.312(b) 审计控制 | 完整的请求/响应审计链路 |
| **GDPR** | Art.32 安全措施 | 最小权限 + 加密 + 隔离 |

**审计对话示例**：

```
审计员：你们如何保护 LLM Provider 的 API Key？

传统回答：
"我们在数据库中加密存储，运行时解密使用。"
→ 审计员追问：那运行时谁能看到明文？
→ 你："网关进程可以..."
→ 审计员：这不符合最小权限原则。

Sidecar 回答：
"Key 加密存储在数据库。业务网关无解密能力。
 解密仅在隔离的 Sidecar 进程中进行，
 Sidecar 只负责转发，不处理业务逻辑，
 两者有独立的日志和访问控制。"
→ 审计员：职责分离做得不错。✓
```

---

## 如何部署

### 部署模式选择

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        Sidecar 部署模式                                  │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   模式 1: 同 Pod Sidecar（推荐）                                         │
│   ┌─────────────────────────────────────────────────────────┐           │
│   │  Pod                                                     │           │
│   │  ┌─────────────┐  Unix Socket  ┌─────────────┐          │           │
│   │  │   Gateway   │ ◄────────────▶ │   Sidecar   │          │           │
│   │  └─────────────┘                └─────────────┘          │           │
│   └─────────────────────────────────────────────────────────┘           │
│   优点：最低延迟（< 1ms），无需 TLS，部署简单                            │
│   适用：标准 Kubernetes 部署                                             │
│                                                                          │
│   ─────────────────────────────────────────────────────────             │
│                                                                          │
│   模式 2: 独立 Sidecar 服务                                              │
│   ┌─────────────┐   gRPC/TLS    ┌─────────────────────────┐            │
│   │  Gateway 1  │ ─────────────▶│                         │            │
│   └─────────────┘               │   Sidecar Service       │            │
│   ┌─────────────┐               │   (独立 Deployment)     │            │
│   │  Gateway 2  │ ─────────────▶│                         │            │
│   └─────────────┘               └─────────────────────────┘            │
│   优点：Sidecar 可独立扩缩容，便于统一管理 Master Key                   │
│   适用：大规模部署，对 Key 管理有特殊要求                                │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

### 模式 1：同 Pod Sidecar（Kubernetes）

**步骤 1：准备 Secret**

```bash
# Master Key 用于解密 Provider Key
# 建议使用 32 字节随机值
MASTER_KEY=$(openssl rand -base64 32)

kubectl create secret generic orthic-secrets \
  --from-literal=master-key=$MASTER_KEY
```

**预期结果**：
```
secret/orthic-secrets created
```

**步骤 2：部署配置**

```yaml
# gateway-with-sidecar.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: orthic-gateway
spec:
  replicas: 3
  selector:
    matchLabels:
      app: orthic-gateway
  template:
    metadata:
      labels:
        app: orthic-gateway
    spec:
      containers:
        # Gateway 容器
        - name: gateway
          image: your-registry/orthic-gateway:latest
          ports:
            - containerPort: 8080
          env:
            # 启用 Sidecar 模式
            - name: ORTHIC__SIDECAR__ENABLED
              value: "true"
            # 通过 Unix Socket 通信
            - name: ORTHIC__SIDECAR__SOCKET
              value: "/var/run/sidecar/sidecar.sock"
            # 数据库连接
            - name: ORTHIC__DATABASE__URL
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: database-url
          volumeMounts:
            - name: sidecar-socket
              mountPath: /var/run/sidecar
          securityContext:
            readOnlyRootFilesystem: true
            runAsNonRoot: true
            runAsUser: 1000

        # Sidecar 容器（安全加固）
        - name: sidecar
          image: your-registry/orthic-sidecar:latest
          env:
            - name: SIDECAR__SOCKET
              value: "/var/run/sidecar/sidecar.sock"
            # Master Key 仅 Sidecar 可访问
            - name: SIDECAR__MASTER_KEY
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: master-key
            - name: SIDECAR__DATABASE__URL
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: database-url
          volumeMounts:
            - name: sidecar-socket
              mountPath: /var/run/sidecar
          # 严格的安全上下文
          securityContext:
            readOnlyRootFilesystem: true      # 只读文件系统
            allowPrivilegeEscalation: false   # 禁止提权
            runAsNonRoot: true                # 非 root 运行
            runAsUser: 1001                   # 不同于 Gateway 的用户
            capabilities:
              drop:
                - ALL                          # 移除所有 capabilities

      volumes:
        # Socket 共享卷
        - name: sidecar-socket
          emptyDir: {}
```

**步骤 3：应用部署**

```bash
kubectl apply -f gateway-with-sidecar.yaml
```

**验证部署**：

```bash
# 检查 Pod 状态
kubectl get pods -l app=orthic-gateway

# 预期输出：
NAME                              READY   STATUS    RESTARTS   AGE
orthic-gateway-5d8f9c7b6d-abc12   2/2     Running   0          1m
orthic-gateway-5d8f9c7b6d-def34   2/2     Running   0          1m
orthic-gateway-5d8f9c7b6d-ghi56   2/2     Running   0          1m
# 注意 READY 是 2/2，表示两个容器都在运行
```

**步骤 4：验证隔离**

```bash
# 进入 Gateway 容器，尝试查看环境变量
kubectl exec -it orthic-gateway-xxx -c gateway -- env | grep -i key

# 预期输出：
ORTHIC__DATABASE__URL=postgres://...  # 有数据库连接
# 没有 MASTER_KEY！Gateway 无法解密 Provider Key

# 进入 Sidecar 容器
kubectl exec -it orthic-gateway-xxx -c sidecar -- env | grep -i key

# 预期输出：
SIDECAR__MASTER_KEY=...  # Sidecar 有 Master Key
```

### 模式 2：Docker Compose 开发环境

```yaml
# docker-compose.yaml
version: '3.8'

services:
  gateway:
    image: orthic/gateway:latest
    ports:
      - "8080:8080"
    environment:
      ORTHIC__SIDECAR__ENABLED: "true"
      ORTHIC__SIDECAR__GRPC__ADDRESS: "sidecar:9090"
      ORTHIC__DATABASE__URL: "postgres://postgres:password@db:5432/orthic"
    depends_on:
      - sidecar
      - db
    # Gateway 不需要 Master Key

  sidecar:
    image: orthic/sidecar:latest
    environment:
      SIDECAR__LISTEN: "0.0.0.0:9090"
      SIDECAR__MASTER_KEY: "${MASTER_KEY}"  # 从环境变量读取
      SIDECAR__DATABASE__URL: "postgres://postgres:password@db:5432/orthic"
    # 不暴露端口到宿主机，仅 Gateway 可访问

  db:
    image: postgres:15
    environment:
      POSTGRES_DB: orthic
      POSTGRES_PASSWORD: password
    volumes:
      - postgres_data:/var/lib/postgresql/data

volumes:
  postgres_data:
```

**启动**：

```bash
# 生成 Master Key
export MASTER_KEY=$(openssl rand -base64 32)

# 启动服务
docker-compose up -d

# 验证
docker-compose logs sidecar | grep "listening"
# 预期：Sidecar listening on 0.0.0.0:9090
```

---

## 通信协议

### Gateway → Sidecar 请求

```protobuf
// Sidecar gRPC 接口
service DecryptionService {
  // 转发请求到 Provider
  rpc ForwardRequest(ForwardRequest) returns (ForwardResponse);
}

message ForwardRequest {
  // 加密的 Provider Key（Gateway 只有加密形式）
  bytes encrypted_provider_key = 1;

  // Provider 类型
  string provider_type = 2;  // "openai", "anthropic", etc.

  // 目标 URL
  string target_url = 3;

  // 请求体
  bytes request_body = 4;

  // 额外 Headers（不含 Authorization）
  map<string, string> headers = 5;

  // 追踪 ID
  string trace_id = 6;
}
```

**安全设计要点**：

1. **Gateway 只传加密的 Key**：无法伪造或篡改
2. **Sidecar 独立构建 Authorization Header**：Gateway 看不到最终请求
3. **Trace ID 传递**：日志可关联但保持独立

### 通信安全

#### Unix Socket（同 Pod）

```yaml
# 无需额外配置，共享 Volume 即可
gateway:
  ORTHIC__SIDECAR__SOCKET: /var/run/sidecar/sidecar.sock

sidecar:
  SIDECAR__LISTEN: unix:///var/run/sidecar/sidecar.sock
```

**为什么 Unix Socket 更安全**：
- 仅同主机进程可访问
- 无网络层，不可能被远程攻击
- 可通过文件权限控制访问

#### gRPC over TLS（跨节点）

```yaml
# Gateway 配置
gateway:
  ORTHIC__SIDECAR__GRPC__ADDRESS: sidecar.namespace.svc.cluster.local:9090
  ORTHIC__SIDECAR__GRPC__TLS__ENABLED: "true"
  ORTHIC__SIDECAR__GRPC__TLS__CA_CERT: /etc/certs/ca.pem

# Sidecar 配置
sidecar:
  SIDECAR__LISTEN: 0.0.0.0:9090
  SIDECAR__TLS__ENABLED: "true"
  SIDECAR__TLS__CERT: /etc/certs/sidecar.pem
  SIDECAR__TLS__KEY: /etc/certs/sidecar-key.pem
```

---

## 性能影响

### 延迟测试结果

```
┌──────────────────────────────────────────────────────────────┐
│             Sidecar 架构额外延迟                              │
├──────────────────────────────────────────────────────────────┤
│                                                               │
│   通信方式          额外延迟    说明                          │
│   ──────────────   ─────────   ────────────────────          │
│   Unix Socket      < 0.5ms    同 Pod，推荐方式                │
│   gRPC (同节点)    1-2ms      TLS 握手开销                    │
│   gRPC (跨节点)    2-5ms      网络 + TLS                      │
│                                                               │
│   对比 LLM 响应时间：                                         │
│   ──────────────────────────────────────────────             │
│   GPT-4 首 Token      800-2000ms                              │
│   GPT-4 完整响应      3-30 秒                                 │
│                                                               │
│   结论：Sidecar 延迟 (< 5ms) 相对 LLM 响应可忽略不计          │
│                                                               │
└──────────────────────────────────────────────────────────────┘
```

### 吞吐量

| 配置 | QPS | 说明 |
|------|-----|------|
| 单 Sidecar | 1,000+ | 瓶颈在 LLM Provider |
| 多 Sidecar 副本 | 线性扩展 | 无状态，可水平扩展 |

---

## 故障排查

### 常见问题

**问题 1：Gateway 报 "sidecar connection refused"**

```bash
# 检查 Sidecar 是否运行
kubectl logs -l app=orthic-gateway -c sidecar

# 检查 Socket 文件
kubectl exec orthic-gateway-xxx -c gateway -- ls -la /var/run/sidecar/

# 预期输出：
srwxr-xr-x 1 1001 1001 0 Jan 15 10:00 sidecar.sock
```

**问题 2：请求超时**

```bash
# 检查 Sidecar 到 Provider 的网络
kubectl exec orthic-gateway-xxx -c sidecar -- \
  curl -I https://api.openai.com/v1/models

# 如果超时，检查出站网络策略
kubectl get networkpolicy
```

**问题 3：解密失败**

```bash
# 检查 Master Key 是否正确配置
kubectl exec orthic-gateway-xxx -c sidecar -- env | grep MASTER_KEY

# 确认 Provider Key 是用相同 Master Key 加密的
# 如果更换过 Master Key，需要重新加密所有 Provider Key
```

---

## 下一步

- [密钥加密](../features/security/encryption.md) - 了解 Provider Key 加密细节
- [审计日志](../features/observability/logging.md) - 配置日志收集和分析
- [Kubernetes 部署](../deployment/kubernetes.md) - 完整 K8s 部署指南
