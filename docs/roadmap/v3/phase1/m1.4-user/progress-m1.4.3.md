# M1.4.3 登录方式进度

> Phase 1.4.3: Login Methods

## 当前状态: **🔸 P0 完成，P1 进行中 (50%)**

---

## 任务列表

### P0 优先级（核心功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| 邮箱+密码登录 | ✅ | LoginService 完整实现 |
| 密码重置流程 | ✅ | PasswordResetService + ResetTokenStore 完整实现 |

### P1 优先级（重要功能）

| 任务 | 状态 | 说明 |
|------|------|------|
| 邮箱验证流程 | ✅ | EmailVerificationService 完整实现 |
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

### 1. LoginService (邮箱+密码登录) ✅

**文件:** `crates/orthic-user/src/auth/login.rs` (411 行)

**功能特性:**
- ✅ 完整的登录流程（邮箱+密码验证）
- ✅ 账户状态检查（locked/suspended/deleted/pending）
- ✅ 密码验证（从独立的 user_passwords 表查询）
- ✅ 失败登录追踪（5 次失败自动锁定 15 分钟）
- ✅ 自动解锁到期时间检测
- ✅ MFA 检测流程（返回 MfaRequired 响应）
- ✅ Session 创建和 JWT Token 生成
- ✅ 成功登录后重置失败计数
- ✅ 登录审计（记录 IP 和时间戳）

**安全特性:**
- 不泄露用户是否存在（统一返回 InvalidCredentials）
- 防暴力破解（失败计数 + 账户锁定）
- 密码存储分离（user_passwords 独立表）
- MFA 支持（第二步验证流程）

**测试覆盖:**
- LoginConfig 默认值测试
- LoginRequest/Response 序列化测试
- UserInfo 转换测试

### 2. PasswordResetService (密码重置) ✅

**文件:** `crates/orthic-user/src/auth/reset.rs` (332 行)

**功能特性:**
- ✅ 完整的密码重置流程（请求→验证→确认）
- ✅ 加密安全的 token 生成（32 字节随机）
- ✅ SHA256 哈希存储（防止 token 泄露）
- ✅ URL-safe base64 编码
- ✅ Token 过期机制（1 小时默认）
- ✅ 单次使用强制（mark_as_used）
- ✅ 密码策略验证（集成 PasswordPolicy）
- ✅ 所有会话撤销（密码修改后强制重新登录）
- ✅ Token 验证（不消费 token，用于显示表单）

**安全特性:**
- 防用户枚举（总是返回成功）
- Token SHA256 哈希存储（数据库泄露也安全）
- 单次使用强制（used_at 字段）
- 密码修改后撤销所有会话（防止会话劫持）

**测试覆盖:**
- Token 生成唯一性测试
- SHA256 哈希一致性测试
- Base64 URL-safe 编码测试
- 序列化测试

### 3. ResetTokenStore (Token 存储层) ✅

**数据库迁移:** `crates/orthic-storage/migrations/008_password_reset_tokens.sql`

**表结构:**
```sql
CREATE TABLE password_reset_tokens (
    id VARCHAR(64) PRIMARY KEY,
    user_id VARCHAR(64) NOT NULL REFERENCES users(id),
    token_hash VARCHAR(64) NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

**索引优化:**
- `idx_password_reset_tokens_token_hash` - 快速 token 查找（仅未使用）
- `idx_password_reset_tokens_user` - 用户 token 查询
- `idx_password_reset_tokens_expires` - 过期清理（仅未使用）

**Store 实现:** `crates/orthic-user/src/store/postgres.rs` (+98 行)

- ✅ `create()` - 创建新 reset token
- ✅ `find_by_hash()` - 通过 SHA256 hash 查找
- ✅ `mark_as_used()` - 标记为已使用（单次使用）
- ✅ `cleanup_expired()` - 清理过期和已使用的 token

### 4. EmailVerificationService (邮箱验证) ✅

**文件:** `crates/orthic-user/src/auth/verification.rs` (265 行)

**功能特性:**
- ✅ 完整的邮箱验证流程（请求→验证→激活）
- ✅ 加密安全的 token 生成（32 字节随机）
- ✅ SHA256 哈希存储（复用 password_reset_tokens 表）
- ✅ URL-safe base64 编码
- ✅ Token 过期机制（24 小时默认，可配置）
- ✅ 单次使用强制（mark_as_used）
- ✅ 邮箱激活（调用 UserStore::verify_email）
- ✅ 重发验证邮件（resend_verification）

**设计特点:**
- 复用 password_reset_tokens 表（避免重复）
- 复用 ResetTokenStore trait（DRY 原则）
- 24 小时 TTL（相比密码重置的 1 小时更友好）
- 明确的错误消息（与密码重置不同，不隐藏用户存在性）

**安全特性:**
- 检查邮箱是否已验证（防止重复 token）
- Token SHA256 哈希存储（数据库泄露也安全）
- 单次使用强制（used_at 字段）
- 已删除用户无法请求验证

**测试覆盖:**
- Token 生成唯一性测试
- SHA256 哈希一致性测试
- Base64 URL-safe 编码测试
- 序列化测试

**新增错误码 (4 个):**
- AUTH_EMAIL_ALREADY_VERIFIED (4020022)
- AUTH_EMAIL_VERIFICATION_INVALID (4020023)
- AUTH_EMAIL_VERIFICATION_EXPIRED (4020024)
- AUTH_EMAIL_VERIFICATION_USED (4020025)

---

## 待开发

### PhoneVerificationService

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

## 完成总结

### 代码统计

| 指标 | 数值 |
|------|------|
| 新增文件 | 1 个 (008_password_reset_tokens.sql) |
| 修改文件 | 4 个 (auth/mod.rs, reset.rs, store/mod.rs, postgres.rs) |
| 新增代码行 | 223 行 |
| 删除代码行 | 89 行（注释和 TODO 替换） |
| 测试通过 | 126 个（所有测试） |

### 提交记录

1. **ba4a006** - M1.4.3 骨架代码（972 行新增）
   - LoginService 和 PasswordResetService 结构定义
   - 错误码扩展（4 个新错误码）
   - 基础类型和 trait

2. **2ca1be5** - 密码重置完整实现（223 行新增）
   - password_reset_tokens 表迁移
   - ResetTokenStore trait 和 PgResetTokenStore 实现
   - PasswordResetService 完整功能
   - 所有安全特性（SHA256, 过期, 单次使用, 会话撤销）

### P0 功能完成度

| 功能 | 状态 | 完成度 |
|------|------|--------|
| LoginService | ✅ | 100% |
| PasswordResetService | ✅ | 100% |
| ResetTokenStore | ✅ | 100% |
| 安全特性 | ✅ | 100% |
| 测试覆盖 | ✅ | 基础测试完成 |

**P0 里程碑达成！** 🎉

### 下一步工作（P1/P2）

**P1 优先级（重要）:**
- [ ] EmailVerificationService (邮箱验证)
- [ ] PhoneVerificationService (手机验证码登录)

**P2 优先级（可选）:**
- [ ] MFA TOTP 实现
- [ ] MFA 恢复码
- [ ] 组织选择流程
- [ ] 集成测试（带 Mock）

---

*最后更新: 2025-12-23*
