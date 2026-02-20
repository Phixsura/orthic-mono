# Kubernetes 部署

本文档介绍如何在 Kubernetes 上部署 Orthic Gateway。

## 前置要求

- Kubernetes 1.24+
- Helm 3.0+
- kubectl 已配置
- PostgreSQL（外部或内部）
- Redis（外部或内部）

## Helm 安装

### 添加仓库

```bash
helm repo add orthic https://charts.orthic.dev
helm repo update
```

### 快速安装

```bash
helm install orthic orthic/orthic \
  --namespace orthic \
  --create-namespace \
  --set global.postgresql.host=your-postgres-host \
  --set global.redis.host=your-redis-host \
  --set gateway.encryption.masterKey=your-32-byte-key
```

### 使用 values 文件

创建 `values.yaml`：

```yaml
global:
  postgresql:
    host: postgres.database.svc
    port: 5432
    database: orthic
    username: orthic
    existingSecret: orthic-db-secret
    secretKey: password

  redis:
    host: redis.cache.svc
    port: 6379

gateway:
  replicaCount: 3

  encryption:
    masterKey: ""  # 使用 existingSecret
    existingSecret: orthic-encryption-secret
    secretKey: masterKey

  resources:
    limits:
      cpu: 2
      memory: 2Gi
    requests:
      cpu: 500m
      memory: 512Mi

  autoscaling:
    enabled: true
    minReplicas: 3
    maxReplicas: 10
    targetCPUUtilizationPercentage: 70

console:
  replicaCount: 2

  ingress:
    enabled: true
    className: nginx
    hosts:
      - host: console.example.com
        paths:
          - path: /
            pathType: Prefix

dashboard:
  enabled: true
  ingress:
    enabled: true
    hosts:
      - host: dashboard.example.com
```

安装：

```bash
helm install orthic orthic/orthic \
  --namespace orthic \
  --create-namespace \
  -f values.yaml
```

## 手动 YAML 部署

### 命名空间和 Secrets

```yaml
apiVersion: v1
kind: Namespace
metadata:
  name: orthic
---
apiVersion: v1
kind: Secret
metadata:
  name: orthic-secrets
  namespace: orthic
type: Opaque
stringData:
  database-url: "postgres://orthic:password@postgres:5432/orthic"
  redis-url: "redis://redis:6379"
  master-key: "your-32-byte-encryption-key-here"
  jwt-secret: "your-jwt-secret-here"
```

### Gateway Deployment

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: orthic-gateway
  namespace: orthic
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
        - name: gateway
          image: orthic/gateway:latest
          ports:
            - containerPort: 8080
              name: http
            - containerPort: 9090
              name: metrics
          env:
            - name: DATABASE_URL
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: database-url
            - name: REDIS_URL
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: redis-url
            - name: ORTHIC__ENCRYPTION__MASTER_KEY
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: master-key
            - name: RUST_LOG
              value: "info"
          resources:
            limits:
              cpu: "2"
              memory: 2Gi
            requests:
              cpu: 500m
              memory: 512Mi
          livenessProbe:
            httpGet:
              path: /health/live
              port: 8080
            initialDelaySeconds: 10
            periodSeconds: 10
          readinessProbe:
            httpGet:
              path: /health/ready
              port: 8080
            initialDelaySeconds: 5
            periodSeconds: 5
      affinity:
        podAntiAffinity:
          preferredDuringSchedulingIgnoredDuringExecution:
            - weight: 100
              podAffinityTerm:
                labelSelector:
                  matchLabels:
                    app: orthic-gateway
                topologyKey: kubernetes.io/hostname
```

### Service

```yaml
apiVersion: v1
kind: Service
metadata:
  name: orthic-gateway
  namespace: orthic
spec:
  selector:
    app: orthic-gateway
  ports:
    - name: http
      port: 80
      targetPort: 8080
    - name: metrics
      port: 9090
      targetPort: 9090
---
apiVersion: v1
kind: Service
metadata:
  name: orthic-gateway-headless
  namespace: orthic
spec:
  clusterIP: None
  selector:
    app: orthic-gateway
  ports:
    - name: http
      port: 8080
```

### Ingress

```yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: orthic-gateway
  namespace: orthic
  annotations:
    nginx.ingress.kubernetes.io/proxy-body-size: "10m"
    nginx.ingress.kubernetes.io/proxy-read-timeout: "300"
spec:
  ingressClassName: nginx
  tls:
    - hosts:
        - api.example.com
      secretName: orthic-tls
  rules:
    - host: api.example.com
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: orthic-gateway
                port:
                  number: 80
```

### HPA

```yaml
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: orthic-gateway
  namespace: orthic
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: orthic-gateway
  minReplicas: 3
  maxReplicas: 20
  metrics:
    - type: Resource
      resource:
        name: cpu
        target:
          type: Utilization
          averageUtilization: 70
    - type: Resource
      resource:
        name: memory
        target:
          type: Utilization
          averageUtilization: 80
```

### PodDisruptionBudget

```yaml
apiVersion: policy/v1
kind: PodDisruptionBudget
metadata:
  name: orthic-gateway
  namespace: orthic
spec:
  minAvailable: 2
  selector:
    matchLabels:
      app: orthic-gateway
```

## Sidecar 模式

### Gateway + Sidecar

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: orthic-gateway
  namespace: orthic
spec:
  template:
    spec:
      containers:
        - name: gateway
          image: orthic/gateway:latest
          env:
            - name: ORTHIC__SIDECAR__ENABLED
              value: "true"
            - name: ORTHIC__SIDECAR__SOCKET
              value: "/var/run/sidecar/sidecar.sock"
          volumeMounts:
            - name: sidecar-socket
              mountPath: /var/run/sidecar

        - name: sidecar
          image: orthic/sidecar:latest
          env:
            - name: SIDECAR__SOCKET
              value: "/var/run/sidecar/sidecar.sock"
            - name: SIDECAR__ENCRYPTION__MASTER_KEY
              valueFrom:
                secretKeyRef:
                  name: orthic-secrets
                  key: master-key
          volumeMounts:
            - name: sidecar-socket
              mountPath: /var/run/sidecar
          securityContext:
            readOnlyRootFilesystem: true
            allowPrivilegeEscalation: false
            capabilities:
              drop:
                - ALL

      volumes:
        - name: sidecar-socket
          emptyDir: {}
```

## 监控配置

### ServiceMonitor (Prometheus Operator)

```yaml
apiVersion: monitoring.coreos.com/v1
kind: ServiceMonitor
metadata:
  name: orthic-gateway
  namespace: orthic
spec:
  selector:
    matchLabels:
      app: orthic-gateway
  endpoints:
    - port: metrics
      interval: 15s
      path: /metrics
```

### Grafana Dashboard ConfigMap

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: orthic-grafana-dashboard
  namespace: monitoring
  labels:
    grafana_dashboard: "true"
data:
  orthic-overview.json: |
    {
      "dashboard": {
        "title": "Orthic Gateway Overview",
        ...
      }
    }
```

## 生产环境最佳实践

### 1. 资源配置

```yaml
resources:
  limits:
    cpu: "4"
    memory: 4Gi
  requests:
    cpu: "1"
    memory: 1Gi
```

### 2. 亲和性配置

```yaml
affinity:
  # 跨节点分布
  podAntiAffinity:
    requiredDuringSchedulingIgnoredDuringExecution:
      - labelSelector:
          matchLabels:
            app: orthic-gateway
        topologyKey: kubernetes.io/hostname

  # 优先调度到高性能节点
  nodeAffinity:
    preferredDuringSchedulingIgnoredDuringExecution:
      - weight: 100
        preference:
          matchExpressions:
            - key: node-type
              operator: In
              values:
                - high-performance
```

### 3. 安全配置

```yaml
securityContext:
  runAsNonRoot: true
  runAsUser: 1000
  fsGroup: 1000

containerSecurityContext:
  allowPrivilegeEscalation: false
  readOnlyRootFilesystem: true
  capabilities:
    drop:
      - ALL
```

### 4. 网络策略

```yaml
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: orthic-gateway
  namespace: orthic
spec:
  podSelector:
    matchLabels:
      app: orthic-gateway
  policyTypes:
    - Ingress
    - Egress
  ingress:
    - from:
        - namespaceSelector:
            matchLabels:
              name: ingress-nginx
      ports:
        - port: 8080
    - from:
        - namespaceSelector:
            matchLabels:
              name: monitoring
      ports:
        - port: 9090
  egress:
    - to:
        - namespaceSelector:
            matchLabels:
              name: database
      ports:
        - port: 5432
    - to:
        - namespaceSelector:
            matchLabels:
              name: cache
      ports:
        - port: 6379
    - to:  # LLM Providers
        - ipBlock:
            cidr: 0.0.0.0/0
      ports:
        - port: 443
```

## 升级策略

### 滚动更新

```yaml
spec:
  strategy:
    type: RollingUpdate
    rollingUpdate:
      maxSurge: 25%
      maxUnavailable: 0
```

### 金丝雀发布

使用 Argo Rollouts：

```yaml
apiVersion: argoproj.io/v1alpha1
kind: Rollout
metadata:
  name: orthic-gateway
spec:
  replicas: 5
  strategy:
    canary:
      steps:
        - setWeight: 10
        - pause: {duration: 5m}
        - setWeight: 30
        - pause: {duration: 10m}
        - setWeight: 50
        - pause: {duration: 10m}
```

## 故障排查

### 检查 Pod 状态

```bash
kubectl get pods -n orthic -l app=orthic-gateway
kubectl describe pod -n orthic orthic-gateway-xxx
kubectl logs -n orthic orthic-gateway-xxx
```

### 检查服务

```bash
kubectl get svc -n orthic
kubectl get endpoints -n orthic orthic-gateway
```

### 测试连接

```bash
# 端口转发
kubectl port-forward -n orthic svc/orthic-gateway 8080:80

# 测试
curl http://localhost:8080/health
```

### 检查资源使用

```bash
kubectl top pods -n orthic
kubectl top nodes
```

## 下一步

- [Docker 部署](./docker.md) - Docker 部署
- [配置参考](./configuration.md) - 完整配置项
- [监控配置](../features/observability/metrics.md) - 监控设置
