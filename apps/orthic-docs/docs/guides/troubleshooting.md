# 故障排查指南

本指南帮助诊断和解决 Orthic Gateway 的常见问题。

---

## 快速诊断流程

```
问题发生
    │
    ▼
┌─────────────────┐
│ 1. 检查健康状态  │ ──▶ /health/ready 返回 503？──▶ 依赖问题
└────────┬────────┘
         │ 200 OK
         ▼
┌─────────────────┐
│ 2. 检查错误日志  │ ──▶ 有错误码？──▶ 查看错误码解读
└────────┬────────┘
         │ 无明显错误
         ▼
┌─────────────────┐
│ 3. 检查监控指标  │ ──▶ 异常指标？──▶ 性能问题
└────────┬────────┘
         │ 指标正常
         ▼
┌─────────────────┐
│ 4. 检查请求链路  │ ──▶ 使用 log_id 追踪
└─────────────────┘
```

---

## 错误码速查

### 认证错误 (101_xxxx)

| 错误码 | 描述 | 解决方案 |
|--------|------|----------|
| 1010001 | 未授权 | 检查 Authorization header 格式 |
| 1010002 | API Key 无效 | 确认 Key 存在且未被禁用 |
| 1010003 | API Key 已过期 | 更新或续期 Key |
| 1010004 | 签名验证失败 | 检查签名算法和密钥 |
| 1010005 | Route 未找到 | 确认 model 字段配置正确 |

### 配额错误 (103_xxxx)

| 错误码 | 描述 | 解决方案 |
|--------|------|----------|
| 1030001 | 请求频率超限 (RPM) | 降低请求频率或提升配额 |
| 1030002 | Token 超限 (TPM/TPD) | 减少单次请求 Token 或提升配额 |
| 1030003 | 余额不足 | 充值或检查计费配置 |
| 1030004 | Max tokens 超限 | 减少 max_tokens 参数 |

### 内容安全错误 (102_xxxx)

| 错误码 | 描述 | 解决方案 |
|--------|------|----------|
| 1020001 | 内容被拦截 | 检查 Guardrails 配置 |
| 1020002 | PII 检测触发 | 移除敏感信息或调整策略 |
| 1020003 | 注入攻击检测 | 检查请求内容 |

### 系统错误 (888_xxxx)

| 错误码 | 描述 | 解决方案 |
|--------|------|----------|
| 8880001 | 内部错误 | 查看详细日志 |
| 8880002 | 数据库错误 | 检查数据库连接 |
| 8880003 | 缓存错误 | 检查 Redis 连接 |
| 8880004 | Provider 错误 | 检查上游服务状态 |

---

## 常见问题排查

### 启动失败

**问题**：Gateway 启动后立即退出

**诊断步骤**：

```bash
# 1. 查看启动日志
docker logs orthic-gateway 2>&1 | head -50

# 2. 检查配置文件语法
cat config.yaml | yq .

# 3. 验证环境变量
env | grep ORTHIC
```

**常见原因**：

| 错误信息 | 原因 | 解决 |
|----------|------|------|
| `Failed to connect to database` | 数据库连接失败 | 检查 DATABASE_URL |
| `Invalid master key` | 主密钥格式错误 | 确保是 64 字符 hex |
| `Port already in use` | 端口被占用 | 更换端口或停止占用进程 |
| `Config parse error` | 配置格式错误 | 检查 YAML 语法 |

---

### 连接问题

#### 数据库连接失败

**错误**：`Database connection failed` 或 `8880002`

```bash
# 1. 测试数据库连通性
psql $DATABASE_URL -c "SELECT 1"

# 2. 检查连接数
psql $DATABASE_URL -c "SELECT count(*) FROM pg_stat_activity"

# 3. 检查最大连接数
psql $DATABASE_URL -c "SHOW max_connections"
```

**解决方案**：

- 连接被拒绝：检查网络/防火墙
- 认证失败：检查用户名密码
- 连接数满：减少 `max_connections` 或增加 PostgreSQL 限制

#### Redis 连接失败

**错误**：`Redis connection failed` 或 `8880003`

```bash
# 1. 测试 Redis 连通性
redis-cli -u $REDIS_URL ping

# 2. 检查 Redis 状态
redis-cli -u $REDIS_URL info clients
```

**解决方案**：

- 连接超时：检查网络延迟
- 认证失败：检查密码配置
- 内存满：清理或扩容 Redis

---

### 认证问题

#### API Key 无效

**错误**：`401 Unauthorized` / `1010002`

**诊断步骤**：

```bash
# 1. 确认 Header 格式正确
curl -v -H "Authorization: Bearer sk-air-xxx" \
  http://gateway:8080/v1/chat/completions

# 2. 检查 Key 状态（通过 Console API）
curl http://console:8081/api/v1/api-keys/sk-air-xxx/status
```

**常见原因**：

| 情况 | 解决 |
|------|------|
| Key 不存在 | 创建新 Key |
| Key 已禁用 | 启用 Key |
| Key 已过期 | 更新过期时间 |
| Header 格式错误 | 使用 `Bearer ` 前缀 |

#### Route 未找到

**错误**：`Route not found` / `1010005`

**诊断**：

```bash
# 检查请求中的 model 字段
echo '{"model": "your-route-name", ...}' | jq .model

# 确认 Route 存在且已启用
curl http://console:8081/api/v1/routes
```

**解决**：
- 确保 `model` 字段值与 Route 名称匹配
- 使用 `route-name:tag` 格式指定特定版本
- 确认 Route 已启用

---

### 性能问题

#### 高延迟

**诊断步骤**：

```bash
# 1. 查看延迟分布
curl -s http://gateway:9090/metrics | grep orthic_request_duration

# 2. 查看各阶段耗时
curl -s http://gateway:9090/metrics | grep orthic_phase_duration
```

**延迟分解**：

```
总延迟 = Gateway 处理 + Provider 响应
       = (认证 + 配额检查 + Guardrails + 其他)
         + (网络 + Provider 推理)
```

**优化方向**：

| 瓶颈 | 指标 | 优化 |
|------|------|------|
| 认证慢 | `auth_duration > 100ms` | 检查缓存命中率 |
| Guardrails 慢 | `guardrails_duration > 500ms` | 优化规则或使用异步 |
| Provider 慢 | `provider_duration` 占比高 | 无法优化，考虑换 Provider |
| 数据库慢 | `db_query_duration > 50ms` | 添加索引或优化查询 |

#### 缓存命中率低

**诊断**：

```bash
curl -s http://gateway:9090/metrics | grep orthic_cache
# orthic_cache_hits_total
# orthic_cache_misses_total
```

**计算命中率**：
```
命中率 = hits / (hits + misses)
目标: > 80%
```

**优化**：
- 增加 L1 缓存容量
- 延长 TTL
- 检查是否有缓存失效风暴

---

### 配额问题

#### RPM 限流

**错误**：`429 Too Many Requests` / `1030001`

**诊断**：

```bash
# 查看当前配额使用
curl -s http://gateway:9090/metrics | grep orthic_quota

# 查看限流次数
curl -s http://gateway:9090/metrics | grep orthic_rate_limited
```

**解决**：
- 客户端实现退避重试
- 提升 Route 的 RPM 限制
- 分散请求到多个 Route

#### Token 超限

**错误**：`1030002` (TPM/TPD exceeded)

**诊断**：

```bash
# 查看 Token 使用量
curl -s http://gateway:9090/metrics | grep orthic_tokens
```

**解决**：
- 减少单次请求的 `max_tokens`
- 提升 TPM/TPD 限制
- 压缩 prompt 长度

---

### Provider 问题

#### Provider 错误

**错误**：`8880004` 或上游返回 5xx

**诊断**：

```bash
# 查看 Provider 健康状态
curl -s http://gateway:9090/metrics | grep orthic_provider_healthy

# 查看 Provider 错误率
curl -s http://gateway:9090/metrics | grep orthic_provider_errors
```

**解决方案**：

| 情况 | 解决 |
|------|------|
| Provider 临时故障 | 等待自动重试 |
| 持续不可用 | 启用 Fallback 切换备用 Provider |
| Key 问题 | 检查 Provider Key 有效性 |
| 限流 | 检查 Provider 配额 |

#### Fallback 未生效

**诊断**：

```bash
# 确认 RouteConfig 配置了 Fallback
curl http://console:8081/api/v1/routes/xxx/config | jq .fallback

# 查看 Fallback 触发次数
curl -s http://gateway:9090/metrics | grep orthic_fallback
```

**检查项**：
- `fallback.enabled` 是否为 `true`
- `fallback.providers` 是否配置
- 触发条件是否满足

---

## 日志分析

### 使用 log_id 追踪请求

每个请求都有唯一的 `log_id`，用于关联所有相关日志：

```bash
# 按 log_id 查询
grep "log_abc123" /var/log/orthic/*.log

# 使用 jq 解析 JSON 日志
cat /var/log/orthic/gateway.log | jq 'select(.log_id == "log_abc123")'
```

### 关键日志模式

```bash
# 认证失败
grep "auth_failed" /var/log/orthic/gateway.log

# 配额超限
grep "quota_exceeded" /var/log/orthic/gateway.log

# Provider 错误
grep "provider_error" /var/log/orthic/gateway.log

# 慢请求 (> 10s)
cat /var/log/orthic/gateway.log | jq 'select(.latency_ms > 10000)'
```

### 错误统计

```bash
# 按错误码统计
cat /var/log/orthic/gateway.log | \
  jq -r 'select(.error_code) | .error_code' | \
  sort | uniq -c | sort -rn

# 按时间段统计错误
cat /var/log/orthic/gateway.log | \
  jq -r 'select(.level == "error") | .timestamp[:13]' | \
  uniq -c
```

---

## 调试模式

### 启用详细日志

```yaml
logging:
  level: debug
```

或通过环境变量：

```bash
ORTHIC__LOGGING__LEVEL=debug
```

### 请求追踪

启用追踪后，可以看到完整的请求链路：

```yaml
tracing:
  enabled: true
  sampling:
    strategy: always  # 调试时采样所有请求
```

在 Jaeger/Zipkin 中查看 Trace：
1. 打开 Jaeger UI
2. 选择服务 `orthic-gateway`
3. 搜索 `log_id` 标签

---

## 紧急恢复

### 服务不可用

```bash
# 1. 快速重启
kubectl rollout restart deployment/orthic-gateway

# 2. 回滚到上一版本
kubectl rollout undo deployment/orthic-gateway

# 3. 扩容应对突发流量
kubectl scale deployment/orthic-gateway --replicas=10
```

### 数据库连接池耗尽

```bash
# 1. 检查连接数
psql -c "SELECT count(*) FROM pg_stat_activity WHERE datname='orthic'"

# 2. 终止空闲连接
psql -c "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
         WHERE datname='orthic' AND state='idle' AND query_start < now() - interval '10 minutes'"

# 3. 临时增加连接数
# 修改 postgresql.conf: max_connections = 200
# 然后重载配置
psql -c "SELECT pg_reload_conf()"
```

### 缓存雪崩

```bash
# 1. 临时禁用 L2 缓存
# 修改配置: cache.l2.enabled = false

# 2. 增加 L1 容量和 TTL
# cache.l1.max_capacity = 50000
# cache.l1.ttl_seconds = 600

# 3. 重启服务
kubectl rollout restart deployment/orthic-gateway
```

---

## 获取帮助

如果以上方法无法解决问题：

1. **收集诊断信息**：
   ```bash
   # 生成诊断报告
   kubectl logs deployment/orthic-gateway --tail=1000 > gateway.log
   kubectl describe pod -l app=orthic-gateway > pod-describe.txt
   curl http://gateway:9090/metrics > metrics.txt
   ```

2. **联系支持**：
   - 提供 `log_id` 和时间范围
   - 附上诊断报告
   - 描述问题现象和复现步骤

---

## 下一步

- [运维监控指南](./operations.md) - 日常运维操作
- [配置参考](../deployment/configuration.md) - 配置选项说明
- [FAQ](../faq.md) - 常见问题解答
