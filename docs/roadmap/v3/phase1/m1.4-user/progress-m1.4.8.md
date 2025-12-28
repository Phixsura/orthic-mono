# M1.4.8 审计与安全 详细进度

> Phase 1 / Milestone 1.4.8 / Audit & Security

## 状态: ✅ P1+P2 完成

---

## 架构概述

```
┌─────────────────────────────────────────────────────────────────────┐
│                      Application Layer                              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────────────────┐  │
│  │ LoginService │  │ AdminService │  │ MfaService               │  │
│  └──────┬───────┘  └──────┬───────┘  └──────────┬───────────────┘  │
│         │                 │                      │                  │
│         └─────────────────┼──────────────────────┘                  │
│                           ▼                                         │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │                   AuditService<A, H>                           │ │
│  │  ┌─────────────┐  ┌─────────────────┐  ┌────────────────────┐  │ │
│  │  │ Event       │  │ Security        │  │ Query              │  │ │
│  │  │ Logging     │  │ Detection       │  │ Methods            │  │ │
│  │  └─────────────┘  └─────────────────┘  └────────────────────┘  │ │
│  └────────────────────────┬───────────────────────────────────────┘ │
│                           │                                         │
├───────────────────────────┼─────────────────────────────────────────┤
│                           ▼                                         │
│  ┌────────────────────────────────────────────────────────────────┐ │
│  │                  Trait Abstractions                            │ │
│  │  ┌───────────────────┐        ┌────────────────────────────┐   │ │
│  │  │ AuthAuditStore    │        │ AlertHandler               │   │ │
│  │  │ (存储抽象)         │        │ (告警处理抽象)              │   │ │
│  │  └─────────┬─────────┘        └──────────────┬─────────────┘   │ │
│  └────────────┼──────────────────────────────────┼────────────────┘ │
│               ▼                                  ▼                  │
│  ┌─────────────────────┐            ┌─────────────────────────┐    │
│  │ PgAuthAuditStore    │            │ EmailAlertHandler       │    │
│  │ (PostgreSQL实现)     │            │ SlackAlertHandler       │    │
│  └─────────────────────┘            │ WebhookAlertHandler     │    │
│                                     └─────────────────────────┘    │
└─────────────────────────────────────────────────────────────────────┘
```

---

## 设计详解

### 1. 核心设计模式

#### 1.1 泛型 + Trait 抽象

```rust
pub struct AuditService<A: AuthAuditStore, H: AlertHandler = NoopAlertHandler> {
    store: Arc<A>,
    config: AuditConfig,
    alert_handler: Arc<H>,
}
```

**设计决策:**
- `A: AuthAuditStore` - 存储层抽象，可替换为任何实现 (PostgreSQL, MySQL, MongoDB)
- `H: AlertHandler = NoopAlertHandler` - 告警处理抽象，默认无操作
- 使用 `Arc` 支持多线程共享

#### 1.2 分离的 impl 块

```rust
// 针对默认 NoopAlertHandler 的简化构造器
impl<A: AuthAuditStore> AuditService<A, NoopAlertHandler> {
    pub fn new(store: Arc<A>, config: AuditConfig) -> Self { ... }
    pub fn with_defaults(store: Arc<A>) -> Self { ... }
}

// 通用方法，适用于任何 AlertHandler
impl<A: AuthAuditStore, H: AlertHandler> AuditService<A, H> {
    pub fn with_alert_handler(...) -> Self { ... }
    // 所有其他方法
}
```

**原因:** 保持向后兼容，简单场景不需要指定告警处理器。

---

### 2. 存储层设计 (AuthAuditStore)

```rust
#[async_trait]
pub trait AuthAuditStore: Send + Sync {
    // CRUD 操作
    async fn create(&self, log: CreateAuditLog) -> Result<AuthAuditLog, AuthError>;
    async fn get_by_id(&self, id: &str) -> Result<Option<AuthAuditLog>, AuthError>;
    async fn list(&self, options: ListAuditLogsOptions) -> Result<Vec<AuthAuditLog>, AuthError>;
    async fn count(&self, options: ListAuditLogsOptions) -> Result<u64, AuthError>;

    // 暴力破解检测专用
    async fn count_recent_failed_logins(&self, user_id: &str, since: DateTime<Utc>) -> Result<u64, AuthError>;
    async fn count_recent_failed_logins_by_ip(&self, ip: IpAddr, since: DateTime<Utc>) -> Result<u64, AuthError>;

    // 维护操作
    async fn delete_older_than(&self, before: DateTime<Utc>) -> Result<u64, AuthError>;
}
```

**设计考量:**
1. **暴力破解检测专用方法** - 避免 `list()` 全量查询，数据库层直接 COUNT
2. **时间窗口过滤** - `since` 参数支持滑动窗口检测
3. **清理机制** - `delete_older_than` 支持日志保留策略

---

### 3. 告警系统设计

#### 3.1 告警类型层次

```rust
pub enum AlertSeverity {
    Low,      // 新设备登录
    Medium,   // 新 IP 登录、密码修改
    High,     // 暴力破解、账户锁定、MFA 禁用
    Critical, // 保留用于最严重事件
}

pub enum AlertType {
    NewIpLogin,           // 新 IP
    NewDeviceLogin,       // 新设备
    BruteForceAttempt,    // 暴力破解
    AccountLocked,        // 账户锁定
    PasswordChanged,      // 密码修改
    MfaDisabled,          // MFA 禁用
    // 预留扩展
    UnusualTimeLogin,
    ConcurrentLocationLogin,
}
```

#### 3.2 告警处理器 trait

```rust
#[async_trait]
pub trait AlertHandler: Send + Sync {
    async fn handle(&self, alert: &SecurityAlert) -> Result<(), AuthError>;
}
```

**可插拔实现示例:**

```rust
// 邮件通知
struct EmailAlertHandler { smtp_client: SmtpClient }

// Slack 通知
struct SlackAlertHandler { webhook_url: String }

// Webhook 回调
struct WebhookAlertHandler { endpoint: String }

// 组合多个处理器
struct CompositeAlertHandler { handlers: Vec<Arc<dyn AlertHandler>> }
```

#### 3.3 Best-effort 发送

```rust
pub async fn analyze_login(&self, ...) -> Result<Vec<SecurityAlert>, AuthError> {
    // ...检测逻辑...

    // Best-effort: 忽略告警发送错误，不影响登录流程
    let _ = self.alert_handler.handle(&alert).await;

    alerts.push(alert);
    Ok(alerts)
}
```

**原因:** 告警是旁路功能，不应阻塞主流程。

---

### 4. 可疑活动检测

#### 4.1 IP 历史分析

```rust
pub async fn is_known_ip(&self, user_id: &str, ip: IpAddr) -> Result<bool, AuthError> {
    let since = Utc::now() - Duration::days(self.config.known_ip_window_days as i64);

    let logs = self.store.list(ListAuditLogsOptions {
        user_id: Some(user_id.to_string()),
        event_type: Some(AuthAuditEvent::LoginSuccess),
        ip_address: Some(ip),
        start_time: Some(since),
        limit: 1,  // 只需要知道存在即可
        ..Default::default()
    }).await?;

    Ok(!logs.is_empty())
}
```

#### 4.2 设备指纹 (User-Agent)

```rust
pub async fn is_known_device(&self, user_id: &str, user_agent: &str) -> Result<bool, AuthError> {
    // 查询历史登录记录，检查 user_agent 匹配
}
```

**局限性:** User-Agent 可伪造，生产环境可考虑:
- 浏览器指纹 (Canvas, WebGL)
- 设备 ID (移动端)
- TLS 指纹

---

### 5. 暴力破解检测

#### 5.1 双维度检测

```rust
// 用户维度: 针对单个账户的攻击
pub async fn check_brute_force_user(&self, user_id: &str) -> Result<BruteForceStatus, AuthError> {
    let count = self.store.count_recent_failed_logins(user_id, since).await?;
    // 默认阈值: 5 次/15分钟
}

// IP 维度: 针对多个账户的攻击 (撞库)
pub async fn check_brute_force_ip(&self, ip: IpAddr) -> Result<BruteForceStatus, AuthError> {
    let count = self.store.count_recent_failed_logins_by_ip(ip, since).await?;
    // 默认阈值: 20 次/15分钟
}
```

#### 5.2 滑动窗口

```rust
let since = Utc::now() - self.config.failed_login_window;  // 默认 15 分钟
```

**优势:** 相比固定时间窗口，滑动窗口更难被攻击者利用。

---

### 6. 配置设计

```rust
pub struct AuditConfig {
    // 暴力破解检测
    pub failed_login_window: Duration,    // 检测时间窗口 (默认 15 分钟)
    pub max_failed_per_user: u32,         // 用户阈值 (默认 5)
    pub max_failed_per_ip: u32,           // IP 阈值 (默认 20)

    // 可疑活动检测
    pub alert_on_new_ip: bool,            // 新 IP 告警 (默认 true)
    pub alert_on_new_device: bool,        // 新设备告警 (默认 true)
    pub known_ip_window_days: u32,        // 已知 IP 时间窗口 (默认 30 天)

    // 全局开关
    pub alerts_enabled: bool,             // 告警总开关 (默认 true)

    // 维护
    pub retention_days: u32,              // 日志保留天数 (默认 90 天)
}
```

---

### 7. AdminService 集成示例

```rust
pub struct AdminService<U: UserStore, S: SessionStore, A: AuthAuditStore> {
    audit_service: Option<Arc<AuditService<A>>>,  // 可选审计
}

impl AdminService {
    pub async fn emergency_disable_user(&self, ...) -> Result<(), AuthError> {
        // 1. 更新用户状态
        self.user_store.update_status(user_id, UserStatus::Suspended).await?;

        // 2. 撤销所有会话
        self.session_store.revoke_all_for_user(user_id).await?;

        // 3. 记录审计日志
        if let Some(ref audit) = self.audit_service {
            let _ = audit.log_user_locked(user_id, ctx, &reason, Some(admin_id)).await;
        }

        Ok(())
    }
}
```

---

### 8. 设计权衡

| 决策 | 选择 | 原因 |
|------|------|------|
| 存储 | Trait 抽象 | 支持多种数据库，便于测试 |
| 告警 | 可插拔 Handler | 企业可自定义通知渠道 |
| 告警发送 | Best-effort | 不影响主业务流程 |
| IP/设备检测 | 数据库查询 | 简单可靠，避免额外缓存层 |
| 暴力破解阈值 | 配置化 | 不同业务有不同安全要求 |
| 日志清理 | 显式调用 | 由定时任务控制，避免隐式删除 |

---

### 9. 文件结构

```
crates/orthic-user/src/
├── auth/
│   ├── mod.rs              # 模块导出
│   ├── audit.rs            # AuditService, AlertHandler, SecurityAlert
│   ├── admin.rs            # AdminService (会话撤销、用户禁用)
│   └── login.rs            # LoginService (集成审计)
├── store/
│   ├── mod.rs              # AuthAuditStore trait
│   └── postgres.rs         # PgAuthAuditStore 实现
└── types.rs                # AuthAuditEvent, AuthAuditLog

crates/orthic-user/tests/
└── test_audit_service.rs   # 集成测试 (12 个用例)
```

---

### 10. 测试覆盖

| 测试类型 | 数量 | 位置 |
|----------|------|------|
| 单元测试 | 11 | `auth/audit.rs` |
| 集成测试 | 25 | `tests/test_audit_service.rs` |
| **总计** | **36** | |

**测试场景:**
- 审计日志创建与查询
- 暴力破解检测 (用户/IP)
- 管理员操作 (会话撤销、用户禁用/启用/锁定/解锁)
- 告警类型与级别
- 配置默认值验证
- 可疑活动检测 (已知 IP/设备识别)
- 登录行为分析
- 综合阻断检测 (should_block_login)
- 登录历史与已知 IP 查询
- 日志清理

---

## 任务列表

### P1 优先级

| 任务 | 状态 | 说明 |
|------|------|------|
| AuthAuditStore trait | ✅ | 审计日志存储层 |
| PgAuthAuditStore | ✅ | PostgreSQL 实现 |
| AuditService | ✅ | 审计日志服务 |
| LoginService 集成 | ✅ | 登录成功/失败记录 |
| 会话强制撤销 | ✅ | 管理员撤销用户会话 |
| 紧急用户禁用 | ✅ | emergency_disable_user |
| AdminService | ✅ | 管理员操作服务 |
| 暴力破解检测 | ✅ | 用户/IP 级别检测 |

### P2 优先级

| 任务 | 状态 | 说明 |
|------|------|------|
| 可疑活动检测 | ✅ | IP 异常、设备异常 |
| 登录失败告警 | ✅ | 连续失败通知 |
| 审计日志查询 API | ✅ | 分页、过滤 |
| AlertHandler trait | ✅ | 告警处理接口 |
| SecurityAlert 类型 | ✅ | 安全告警结构 |

---

## 已有基础

### 数据库表 (007_users.sql)

```sql
CREATE TABLE auth_audit_logs (
    id VARCHAR(64) PRIMARY KEY,                     -- aal_xxx
    event_type VARCHAR(64) NOT NULL,                -- login_success, login_failed, etc.
    user_id VARCHAR(64) REFERENCES users(id) ON DELETE SET NULL,
    organization_id VARCHAR(32) REFERENCES organizations(id) ON DELETE SET NULL,
    details JSONB DEFAULT '{}',
    ip_address VARCHAR(45),
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

### 类型定义 (types.rs)

```rust
pub enum AuthAuditEvent {
    LoginSuccess,
    LoginFailed,
    Logout,
    TokenRefresh,
    PasswordChange,
    PasswordReset,
    MfaEnabled,
    MfaDisabled,
    SessionRevoked,
    UserLocked,
    UserUnlocked,
    SsoLogin,
    SocialLogin,
    Unknown,  // 处理未知事件类型
}

pub struct AuthAuditLog {
    pub id: String,
    pub event_type: AuthAuditEvent,
    pub user_id: Option<String>,
    pub organization_id: Option<String>,
    pub details: serde_json::Value,
    pub ip_address: Option<IpAddr>,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
}
```

### 登录失败追踪 (已实现)

- `users.failed_login_count` 字段
- `users.locked_until` 字段
- `UserStore::record_failed_login()` 方法
- `LoginService::handle_failed_login()` 方法

---

## 更新日志

### 2025-12-25

- 创建 M1.4.8 进度文件
- 实现 `AuthAuditStore` trait 和 `PgAuthAuditStore`
- 实现 `AuditService` 审计日志服务
  - 登录成功/失败记录
  - MFA 事件记录
  - 会话撤销记录
  - 用户锁定/解锁记录
  - 暴力破解检测
- 集成 `LoginService` 审计日志
- 实现 `AdminService` 管理员操作服务
  - `revoke_session` - 撤销单个会话
  - `revoke_all_user_sessions` - 撤销用户所有会话
  - `emergency_disable_user` - 紧急禁用用户
  - `enable_user` - 重新启用用户
  - `unlock_user` - 解锁用户
  - `lock_user_until` - 临时锁定用户
- 添加集成测试 (12 个测试用例)

#### P2 可疑活动检测
- 新增 `AlertHandler` trait 告警处理接口
- 新增 `NoopAlertHandler` 默认实现
- 新增 `SecurityAlert` 安全告警类型
- 新增 `AlertType` 告警类型枚举
- 新增 `AlertSeverity` 告警级别枚举
- 扩展 `AuditConfig` 配置项:
  - `alert_on_new_ip` - 新 IP 登录告警
  - `alert_on_new_device` - 新设备登录告警
  - `known_ip_window_days` - 已知 IP 时间窗口
  - `alerts_enabled` - 告警开关
- 新增 `AuditService` 可疑活动检测方法:
  - `is_known_ip` - 检测是否已知 IP
  - `is_known_device` - 检测是否已知设备
  - `analyze_login` - 登录行为分析
  - `send_brute_force_alert` - 暴力破解告警
  - `send_account_locked_alert` - 账户锁定告警
  - `send_password_changed_alert` - 密码修改告警
  - `send_mfa_disabled_alert` - MFA 禁用告警
  - `get_login_history` - 获取登录历史
  - `get_user_known_ips` - 获取用户已知 IP
- 添加 P2 单元测试 (8 个测试用例)

#### 代码审查修复
- 优化 `is_known_device` 查询效率
  - 新增 `ListAuditLogsOptions.user_agent` 过滤字段
  - 数据库层直接过滤 user_agent，避免内存过滤
- 改进 `parse_auth_audit_event` 未知类型处理
  - 新增 `AuthAuditEvent::Unknown` 变体
  - 遇到未知事件类型时记录警告日志
- 补充缺失测试用例 (8 个新增):
  - `test_audit_service_is_known_ip`
  - `test_audit_service_is_known_device`
  - `test_audit_service_analyze_login_new_ip`
  - `test_audit_service_analyze_login_alerts_disabled`
  - `test_audit_service_should_block_login`
  - `test_audit_service_get_login_history`
  - `test_audit_service_get_user_known_ips`
  - `test_audit_service_cleanup_old_logs`
- 更新 MockAuthAuditStore 支持 ip_address/user_agent/start_time/end_time 过滤

**测试统计:** 11 单元测试 + 20 集成测试 = 31 测试用例

#### 代码审查修复 (第二轮)
- 统一 `send_*_alert` 方法为 best-effort 模式
  - 返回类型从 `Result<(), AuthError>` 改为 `()`
  - 错误记录到日志但不传播
  - 与 `analyze_login` 行为一致
- 添加文档说明:
  - `get_login_history` - 说明过滤无 IP 记录的行为
  - `get_user_known_ips` - 说明 1000 条记录限制
- 补充测试用例 (5 个新增):
  - `test_audit_service_analyze_login_new_ip_and_device` - 双告警场景
  - `test_audit_service_analyze_login_known_ip_new_device` - 已知 IP + 新设备
  - `test_audit_service_send_brute_force_alert` - 暴力破解告警
  - `test_audit_service_send_alerts_disabled` - 告警禁用场景
  - `test_audit_service_get_login_history_filters_no_ip` - IP 过滤行为

**测试统计:** 11 单元测试 + 25 集成测试 = 36 测试用例

