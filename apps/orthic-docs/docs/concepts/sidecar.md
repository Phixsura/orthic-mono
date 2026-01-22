# Sidecar 架构

## Sidecar 解决什么问题？

当你管理企业级 LLM 服务时，Provider API Key（如 OpenAI 的 `sk-...`）是最敏感的资产：

> **你的处境**：
>
> 1. 一个 OpenAI Key 每月消费可能超过 $100,000
> 2. Key 泄露 = 直接财务损失 + 可能的数据泄露
> 3. 传统网关架构中，Key 在内存中以明文存在
> 4. 任何能读取进程内存的攻击者都能获取所有 Key
> 5. 出了问题，你无法证明"我们已经尽力保护了"

**核心矛盾**：Gateway 需要用 Key 调用 Provider，但持有明文 Key 就意味着安全风险。

Sidecar 架构通过**进程隔离**解决这个矛盾：Gateway 永远不接触明文 Key。

---

## 传统架构 vs Sidecar 架构

### 传统架构的问题

```mermaid
flowchart TB
    subgraph Traditional["传统 Gateway 架构"]
        Client[客户端请求]
        subgraph GW["Gateway Process"]
            Step1["1. 认证请求"]
            Step2["2. 从数据库读取加密的 Provider Key"]
            Step3["3. 解密 → 明文 Key 在内存中"]
            Step4["4. 构建请求，设置 Authorization: Bearer sk-xxx"]
            Step5["5. 调用 Provider"]

            Step1 --> Step2 --> Step3 --> Step4 --> Step5
        end
        Client --> Step1
    end

    Attacker["⚠️ 攻击面"]
    Attacker -.->|内存转储| Step3
    Attacker -.->|日志误配置| Step3
    Attacker -.->|RCE 漏洞| Step3
    Attacker -.->|运维接触| Step3

    style Step3 fill:#faa,stroke:#333
    style Attacker fill:#f66,stroke:#333
```

**为什么这是问题？**

| 场景 | 风险 | 后果 |
|------|------|------|
| 服务崩溃产生 core dump | 明文 Key 写入磁盘 | Key 可能被恢复 |
| 日志级别设为 DEBUG | HTTP Header 被记录 | Key 泄露到日志 |
| 供应链攻击注入恶意依赖 | 依赖可读取内存 | Key 被外泄 |
| 运维需要调试问题 | 附加调试器到进程 | 可看到 Key |

### Sidecar 架构的解决方案

```mermaid
flowchart TB
    Client[客户端请求]

    subgraph Isolation["Sidecar 隔离架构"]
        subgraph GW["Gateway Process"]
            G1["1. 认证请求"]
            G2["2. 准备请求体"]
            G3["3. 发送到 Sidecar<br/>• 加密的 Provider Key<br/>• 请求体<br/>• 目标 Provider"]
            G8["8. 处理响应返回客户端"]
            NoKey["❌ 永不接触明文 Key"]

            G1 --> G2 --> G3
        end

        subgraph SC["Sidecar Process"]
            MK["Master Key<br/>(唯一解密能力)"]
            S4["4. 解密 Provider Key"]
            S5["5. 构建完整请求"]
            S6["6. 调用 Provider"]
            S7["7. 返回响应"]
            YesKey["✅ 唯一持有明文的进程"]

            S4 --> S5 --> S6 --> S7
        end
    end

    LLM["LLM Provider<br/>(OpenAI 等)"]

    Client --> G1
    G3 -->|加密传输| S4
    S7 --> G8
    S6 -->|HTTPS| LLM

    style NoKey fill:#faa,stroke:#333
    style YesKey fill:#afa,stroke:#333
    style MK fill:#aaf,stroke:#333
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

**攻击者攻破 Gateway 后能做什么？**

| 攻击行为 | 传统架构 | Sidecar 架构 |
|----------|----------|--------------|
| 读取进程内存 | ✓ 获取明文 Key | ✗ 只有加密的 Key |
| 直接调用 Provider | ✓ 冒充任意用户 | ✗ 没有明文 Key |
| 清除审计日志 | ✓ 掩盖痕迹 | ✗ 无权限访问 Sidecar 日志 |
| 持续窃取 Key | ✓ 监控所有请求 | ✗ 无法拦截 |
| 通过 Gateway 代理请求 | - | △ 可以，但会被 Sidecar 记录 |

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

```mermaid
flowchart TB
    subgraph Layer1["Layer 1: 网络边界"]
        L1A["Gateway 接受外部请求"]
        L1B["Sidecar 仅接受 Gateway 请求"]
        L1C["Sidecar 只能出站到 Provider"]
    end

    subgraph Layer2["Layer 2: 进程隔离"]
        L2A["Gateway 和 Sidecar 是独立进程"]
        L2B["内存空间隔离"]
        L2C["容器 namespace 隔离"]
    end

    subgraph Layer3["Layer 3: 权限最小化"]
        L3A["Sidecar 只读文件系统"]
        L3B["禁止特权提升"]
        L3C["移除不必要的 Linux capabilities"]
    end

    subgraph Layer4["Layer 4: 加密保护"]
        L4A["Provider Key AES-256-GCM 加密存储"]
        L4B["Master Key 通过 KMS 管理"]
        L4C["Gateway 无法解密"]
    end

    Layer1 --> Layer2 --> Layer3 --> Layer4

    Result["✅ 突破任意一层都不足以获取明文 Key"]
    Layer4 --> Result

    style Result fill:#afa,stroke:#333
```

### 3. 可证明的审计能力

**问题**：安全事件后，如何证明"我们尽职了"？

**Sidecar 方案**：

```mermaid
sequenceDiagram
    autonumber
    participant Client as 客户端
    participant GW as Gateway
    participant SC as Sidecar
    participant LLM as LLM Provider

    Note over GW: ① 请求入口（Gateway 记录）<br/>时间戳: 2024-01-15T10:30:45.123Z<br/>来源 IP: 10.0.1.50<br/>API Key ID: key_abc123<br/>Trace ID: trace_789xyz

    Client->>GW: 请求 + HMAC-SHA256 签名

    Note over GW: ② 安全检查（Gateway 记录）<br/>PII 检测: 未发现敏感信息<br/>注入检测: 通过<br/>配额检查: RPM 45/100

    GW->>SC: 转发请求

    Note over SC: ③ Provider 调用（Sidecar 独立记录）<br/>时间戳: 2024-01-15T10:30:45.156Z<br/>Provider: OpenAI<br/>Provider Key ID: pkey_xyz<br/>Trace ID: trace_789xyz

    SC->>LLM: HTTPS 请求
    LLM-->>SC: 响应

    SC-->>GW: 返回响应

    Note over GW: ④ 响应处理（Gateway 记录）<br/>Token 使用: prompt=150, completion=80<br/>成本: $0.0023<br/>总耗时: 1,245ms

    GW-->>Client: 响应
```

**证明能力**：
- Gateway 日志证明"谁发起了请求"
- Sidecar 日志证明"请求确实转发到了 Provider"
- 两份独立日志可交叉验证，防止单点篡改
- Trace ID 关联所有步骤，形成完整链路

**为什么这很重要？**

> **场景**：某用户声称"我没有发起过这个请求"

| 对比 | 传统架构的困境 | Sidecar 架构的优势 |
|------|----------------|-------------------|
| 日志来源 | 只有 Gateway 日志 | Gateway + Sidecar 独立日志 |
| 日志完整性 | 攻击者可能已篡改 | 两份独立日志可交叉验证 |
| 请求验证 | 无法证明来源 | HMAC 签名证明请求来自该 Key |
| 证据强度 | 单点证据，可被质疑 | 时间戳匹配，形成不可否认证据 |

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

> **审计员**：你们如何保护 LLM Provider 的 API Key？
>
> **传统回答**："我们在数据库中加密存储，运行时解密使用。"
> - 审计员追问：那运行时谁能看到明文？
> - 你："网关进程可以..."
> - 审计员：这不符合最小权限原则。❌
>
> **Sidecar 回答**："Key 加密存储在数据库。业务网关无解密能力。解密仅在隔离的 Sidecar 进程中进行，Sidecar 只负责转发，不处理业务逻辑，两者有独立的日志和访问控制。"
> - 审计员：职责分离做得不错。✓

---

## 如何部署

### 部署模式选择

#### 模式 1: 同 Pod Sidecar（推荐）

```mermaid
flowchart LR
    subgraph Pod["Kubernetes Pod"]
        Gateway[Gateway]
        Sidecar[Sidecar]
        Gateway <-->|Unix Socket| Sidecar
    end
```

**优点**：最低延迟（< 1ms），无需 TLS，部署简单
**适用**：标准 Kubernetes 部署

#### 模式 2: 独立 Sidecar 服务

```mermaid
flowchart LR
    G1[Gateway 1]
    G2[Gateway 2]

    subgraph SVC["Sidecar Service (独立 Deployment)"]
        SC[Sidecar]
    end

    G1 -->|gRPC/TLS| SC
    G2 -->|gRPC/TLS| SC
```

**优点**：Sidecar 可独立扩缩容，便于统一管理 Master Key
**适用**：大规模部署，对 Key 管理有特殊要求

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

## 通信方式

Gateway 和 Sidecar 之间的通信支持两种方式，根据部署模式选择。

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

| 通信方式 | 额外延迟 | 说明 |
|----------|----------|------|
| Unix Socket | < 0.5ms | 同 Pod，推荐方式 |
| gRPC (同节点) | 1-2ms | TLS 握手开销 |
| gRPC (跨节点) | 2-5ms | 网络 + TLS |

**对比 LLM 响应时间**：

| 指标 | 时间 |
|------|------|
| GPT-4 首 Token | 800-2000ms |
| GPT-4 完整响应 | 3-30 秒 |

> **结论**：Sidecar 延迟 (< 5ms) 相对 LLM 响应可忽略不计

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
