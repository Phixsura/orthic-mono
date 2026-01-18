# Orthic 重构进度跟踪

本文档记录项目重构和代码质量改进的进度。

---

## 进度概览

| 审查报告 | 总问题数 | 已修复 | 可接受 | 误报 | 延迟(M6) |
|----------|----------|--------|--------|------|----------|
| [REF-1](./ref-1.md) | 15 | 7 | 5 | 1 | 2 |

**说明**: 所有 15 个问题已完成评估。7 个已修复，5 个经评估后判定为可接受（测试存根、错误处理模式、性能优化），1 个为误报（同步阻塞实际是异步），2 个延迟到 M6 里程碑。

---

## 2026-01-18

### 已完成

#### 1. API Key 内存安全修复

**关联**: REF-1 前置修复

**修改文件**:
- `crates/decryption-sidecar/src/service.rs`
  - 导入 `Zeroizing` 类型
  - `decrypt_api_key()` 返回 `Zeroizing<String>`
  - 所有 Authorization header 使用 `Zeroizing` 包装
  - 明文数据在使用后立即 zeroize

- `crates/airlock-gateway/src/hooks/forward.rs`
  - `decrypt_provider_key()` 返回 `Zeroizing<String>`
  - `decrypt_key_from_provider_key()` 返回 `Zeroizing<String>`
  - 更新所有调用点使用 `.as_ref().map(|k| k.as_str())`

**验证**: `cargo build` 通过

---

#### 2. 移除 AWS KMS 死代码

**关联**: REF-1 前置修复

**修改文件**:
- `crates/decryption-sidecar/src/service.rs:113`
  - 移除 `"aws_kms"` 匹配分支
  - 更新错误消息显示支持的 key sources

---

#### 3. 移除 ForwardService 死代码

**关联**: REF-1 前置修复

**修改文件**:
- `crates/airlock-gateway/src/hooks/forward.rs`
  - 删除未使用的 `new()` 方法（原第 40-51 行）
  - 将 `with_sidecar()` 重命名为 `new()`

- `crates/airlock-gateway/src/hooks/mod.rs:99`
  - 更新调用点 `ForwardService::with_sidecar` -> `ForwardService::new`

---

#### 4. Sidecar 配置环境变量支持

**关联**: REF-1 前置修复

**修改文件**:
- `crates/airlock-gateway/src/config.rs`
  - 添加 `default_sidecar_enabled()` 函数，支持 `SIDECAR_ENABLED` 环境变量
  - 更新 `default_sidecar_address()` 函数，支持 `SIDECAR_ADDRESS` 环境变量
  - 添加配置文档注释

**新增环境变量**:
| 变量名 | 备选名 | 说明 |
|--------|--------|------|
| `SIDECAR_ENABLED` | `AIRLOCK_SIDECAR__ENABLED` | 启用 Sidecar |
| `SIDECAR_ADDRESS` | `AIRLOCK_SIDECAR__ADDRESS` | Sidecar 地址 |

---

#### 5. SSO 凭证加密 (REF-1-P1-01)

**关联**: REF-1-P1-01

**修改文件**:
- `crates/orthic-user/src/adapter/http/mod.rs`
  - 导入 `EncryptionService`
  - 添加 `encryption: Option<Arc<EncryptionService>>` 字段到 `AppState`
  - 更新 `new()` 方法接受 encryption 参数

- `crates/orthic-user/src/adapter/http/sso.rs`
  - 添加 `encrypt_secret()` 辅助函数
  - 加密格式: `ciphertext_hex:nonce_base64`
  - `update_oidc_config_handler`: 加密 `client_secret`
  - `update_ldap_config_handler`: 加密 `bind_password`

- `crates/orthic-user/src/init.rs`
  - 更新 `into_app_state()` 传递 `None` (默认禁用)
  - 新增 `into_app_state_with_encryption()` 方法

**验证**: `cargo build --package orthic-user` 通过

---

#### 6. unwrap 移除与代码安全 (REF-1-P1-02/03/04)

**关联**: REF-1-P1-02, REF-1-P1-03, REF-1-P1-04

**修改文件**:
- `crates/orthic-console/src/api/metrics.rs`
  - 将 `.unwrap()` 改为 `if let Some()` 模式匹配

- `crates/airlock-core/src/server/service.rs`
  - 将 `response.body(...).unwrap()` 改为 `.expect("response body build should not fail")`
  - 影响 3 处: chat 响应、stream 响应、error 响应

- `crates/airlock-core/src/server/handler.rs`
  - 将 `unreachable!()` 替换为 `match infallible {}` 模式
  - 添加文档注释解释为什么 `Infallible` 类型不会产生错误

**验证**: `cargo build --package airlock-core --package orthic-console` 通过

---

#### 7. JSON 注入修复 (REF-1-P3-03)

**关联**: REF-1-P3-03

**修改文件**:
- `crates/airlock-core/src/server/service.rs`
  - 添加 `SseError` 结构体用于 JSON 序列化
  - 使用 `serde_json::to_string()` 替代 `format!()` 进行 JSON 转义
  - 防止 SSE 错误消息中的 JSON 注入攻击

**验证**: `cargo build --package airlock-core` 通过

---

#### 8. 指标记录完成 (REF-1-P2-03)

**关联**: REF-1-P2-03

**修改文件**:
- `crates/orthic-console/src/worker/synthetic.rs`
  - 添加成功/错误请求的 Prometheus 指标记录
  - 使用 `orthic_telemetry::metrics::RequestLabels`
  - 记录 `record_request()`, `record_request_duration()`, `record_tokens()`

- `crates/orthic-console/src/api/synthetic.rs`
  - 添加测试请求的 Prometheus 指标记录
  - 成功/错误路径都记录相应指标

- `crates/airlock-gateway/src/internal/synthetic_test.rs`
  - 实现 `execute_synthetic_test()` 实际指标记录
  - 更新 `validate_metrics_delta()` 使用正确的指标名称
  - 移除 TODO 注释，使用 `orthic_telemetry::metrics` 模块

- `crates/airlock-gateway/src/internal/metrics_health.rs`
  - 更新预期指标名称列表与 `orthic_telemetry::metrics` 一致
  - 移除 TODO 注释

- `crates/orthic-telemetry/src/lib.rs`
  - 更新文档示例，展示实际的指标记录用法

**验证**: `cargo build --package orthic-console --package airlock-gateway --package orthic-telemetry` 通过

---

#### 9. clone 调用优化与评估 (REF-1-P2-02)

**关联**: REF-1-P2-02

**评估结论**:
- 大部分 clone 调用属于必要或低成本操作：
  - Arc clone: 仅增加引用计数，O(1)
  - 异步架构必需: 跨 spawn 边界需要 owned 值
  - 放入集合: HashMap/Vec 需要 owned 值
- LLM Gateway 性能瓶颈在网络 I/O，不在内存操作

**修改文件**:
- `crates/airlock-core/src/server/service.rs`
  - 移除 `method.clone()` 在 match 中的不必要调用

**验证**: `cargo build --package airlock-core` 通过

---

#### 10. 性能问题评估 (REF-1-P4-*)

**关联**: REF-1-P4-01, REF-1-P4-02, REF-1-P4-03

**评估结论**:
- **P4-01 (字符串分配)**: 可接受 - 与 P2-02 评估一致
- **P4-02 (连接池配置)**: 可接受 - `pool_max_idle_per_host(10)` 是合理默认值
- **P4-03 (同步阻塞)**: 误报 - `tokio::fs::read_to_string` 是异步操作

---

#### 11. 错误处理模式评估 (REF-1-P2-04)

**关联**: REF-1-P2-04

**评估结论**:
- 混合使用 `?`、`expect()`、`map_err()` 是 Rust 标准实践
- 不同场景使用不同模式是合理的：
  - `?`: 可恢复错误
  - `expect()`: "不应发生"的场景
  - `map_err()`: 错误类型转换
- 生产代码中的 unwrap 已在 P1-02/03 中修复

---

#### 12. RBAC 缓存存根评估 (REF-1-P2-05)

**关联**: REF-1-P2-05

**评估结论**:
- 5 个 `unimplemented!()` 调用都在 `#[cfg(test)]` 块内
- 与 P2-01 的测试 mock 存根是同样的模式
- 不影响生产代码

---

## 任务状态总结

### 高优先级 (P1) - 全部完成 ✅

- [x] REF-1-P1-01: SSO 凭证加密
- [x] REF-1-P1-02: JSON 反序列化 unwrap 移除
- [x] REF-1-P1-03: HTTP 响应构建 unwrap 移除
- [x] REF-1-P1-04: unreachable!() 替换

### 中优先级 (P2-P3) - 全部完成 ✅

- [x] REF-1-P2-01: 测试存根 (评估为可接受 - 测试 mock 模式)
- [x] REF-1-P2-02: clone 调用优化 (评估 + 小优化)
- [x] REF-1-P2-03: 指标记录完成
- [x] REF-1-P2-04: 错误处理模式 (评估为可接受 - 符合 Rust 惯例)
- [x] REF-1-P2-05: RBAC 缓存存根 (评估为可接受 - 与 P2-01 一致)
- [x] REF-1-P3-01: M6 角色解析 (延迟到 M6 里程碑)
- [x] REF-1-P3-02: 工作区 ID 确定 (延迟到 M6 里程碑)
- [x] REF-1-P3-03: JSON 注入修复

### 低优先级 (P4) - 全部评估 ✅

- [x] REF-1-P4-01: 字符串分配 (评估为可接受)
- [x] REF-1-P4-02: 连接池配置 (评估为可接受)
- [x] REF-1-P4-03: 同步阻塞 (评估为误报 - 实际是异步)

---

## 模板

### 新增修复记录模板

```markdown
#### N. 修复标题

**关联**: REF-X-PX-XX

**修改文件**:
- `path/to/file.rs`
  - 具体修改说明

**验证**: 验证方法和结果
```
