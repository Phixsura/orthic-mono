# M1.4.3 登录方式进度

> Phase 1.4.3: Login Methods

## 当前状态: **🚧 开发中**

---

## 任务列表

### P0 优先级（核心功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| 邮箱+密码登录 | ⏳ | LoginService 实现 |
| 密码重置流程 | ⏳ | PasswordResetService + Token |

### P1 优先级（重要功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| 邮箱验证流程 | ⏳ | EmailVerificationService |
| 手机验证码登录 | ⏳ | PhoneVerificationService + SMS |

### P2 优先级（可选功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| MFA (TOTP) | ⏳ | TOTP 生成与验证 |
| MFA 恢复码 | ⏳ | 备用恢复方式 |

---

## 设计概览

### 邮箱+密码登录流程

```
POST /auth/login
{email, password}
  ↓
1. 查找用户 (UserStore)
2. 检查账户状态 (locked, suspended, deleted)
3. 验证密码 (Argon2id)
4. 检查失败次数 (防暴力破解)
5. 检查 MFA 启用状态
  ├─ MFA 未启用 → 直接创建 Session
  └─ MFA 已启用 → 返回 mfa_token (需要第二步验证)
```

### 密码重置流程

```
POST /auth/password/reset
{email}
  ↓
1. 查找用户
2. 生成重置 token (加密存储)
3. 发送重置邮件
4. 返回成功 (不泄露用户是否存在)

POST /auth/password/reset/confirm
{token, new_password}
  ↓
1. 验证 token (未过期、未使用)
2. 验证密码强度
3. 更新密码哈希
4. 标记 token 已使用
5. 撤销所有 session (强制重新登录)
```

---

## 已完成

*(暂无)*

---

## 进行中

### 1. LoginService 实现

**文件:** `crates/orthic-user/src/auth/login.rs`

| 功能 | 状态 | 说明 |
|------|------|------|
| LoginRequest/Response | ⏳ | 请求/响应结构 |
| LoginService | ⏳ | 登录服务 |
| login() | ⏳ | 邮箱密码登录 |
| 账户锁定检查 | ⏳ | locked_until + failed_login_count |
| 失败计数 | ⏳ | 防暴力破解 (5 次锁定 15 分钟) |
| MFA 检测 | ⏳ | mfa_enabled 检查 |

---

## 待开发

### 2. PasswordResetService

**文件:** `crates/orthic-user/src/auth/reset.rs`

### 3. EmailVerificationService

**文件:** `crates/orthic-user/src/auth/verification.rs`

### 4. PhoneVerificationService

**文件:** `crates/orthic-user/src/auth/phone.rs`

### 5. MfaService (TOTP)

**文件:** `crates/orthic-user/src/auth/mfa.rs`

---

## 依赖

```toml
# 已有
argon2 = "0.5"           # 密码验证
chrono = "0.4"           # 时间处理

# 新增 (M1.4.3)
totp-lite = "2.0"        # TOTP MFA (已有)
rand = "0.8"             # 随机码生成

# 可选 (M1.4.4+)
lettre = "0.11"          # 邮件发送 (SMTP)
```

---

*最后更新: 2025-12-23*
