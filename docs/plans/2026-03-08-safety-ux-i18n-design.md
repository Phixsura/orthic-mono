# Orthic 安全防护 + 可用性 + i18n 长尾（第五轮）

**日期:** 2026-03-08
**策略:** 3 Phase — 安全防护 → 可用性增强 → i18n 长尾补全
**前提:** 第 1-4 轮完成基础修复、UI 清理、错误可见性、主要 i18n

## 背景

第五轮审查发现：
- 4 处危险操作无确认对话框（API Key 旋转、Config 激活）
- Modal.tsx 不支持 Escape 关闭、无焦点陷阱、无滚动锁定
- 7 个表单不支持回车提交
- 响应式网格缺断点（Gateway, RouteCreate）
- 6 个页面零 i18n（Register, ForgotPassword, ApiKeyCreate, ApiKeyEdit, Sessions, SessionDetail）
- 8+ 个页面有大量硬编码英文未走 t()

---

## Phase 1 — 安全防护

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 1 | API Key 旋转无确认 | ApiKeys.tsx:214, ApiKeysContent.tsx:208 | 加 ConfirmDialog（danger），提示旧 key 立即失效 |
| 2 | Config 激活无确认 | Routes.tsx:547, RouteEdit.tsx:619 | 加 ConfirmDialog（warning），提示影响线上流量 |
| 3 | Modal.tsx 无 Escape | Modal.tsx:16-77 | 加 useEffect 监听 Escape 调用 onClose |
| 4 | Modal.tsx 无焦点陷阱 | Modal.tsx | 加 Tab 循环 + 首焦点 + body overflow hidden |

## Phase 2 — 可用性增强

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 5 | 7 表单不支持回车 | RouteCreate, RouteVersionCreate, ApiKeyCreate, ApiKeyEdit, ProviderCreate, Alerts, Webhooks | 改 form onSubmit + button type="submit" |
| 6 | 响应式网格缺断点 | Gateway:117, RouteCreate:1090, RouteVersionCreate:1153 | 加 sm/lg 断点 |
| 7 | OverviewTab 中文 fallback | OverviewTab:376,466 | 改英文 fallback |
| 8 | SessionDetail 加载态 | SessionDetail:24-27 | 改 skeleton loading |
| 9 | Gateway 设置按钮空操作 | Gateway:109 | 链接到 /settings 或移除 |

## Phase 3 — i18n 长尾

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 10 | 6 页面零 i18n | Register, ForgotPassword, ApiKeyCreate, ApiKeyEdit, Sessions, SessionDetail | 全文本走 t() |
| 11 | ApiKeys 硬编码英文 | ApiKeys.tsx (30+ 处) | toast/表头/按钮/空状态走 t() |
| 12 | Alerts 硬编码英文 | Alerts.tsx ALERT_METRICS | 走 t() |
| 13 | ErrorsTab/ProvidersTab/KeysTab | 各 20+ 处 | 走 t() |
| 14 | Logs/RouteEdit/Routes | 各 5-10 处 | 走 t() |

---

## 成功标准

- 所有危险操作（delete/rotate/activate）有确认对话框
- Modal 支持 Escape 关闭 + 焦点陷阱
- 所有表单支持回车提交
- 所有网格有响应式断点
- 前端零硬编码用户可见文本（全走 i18n）
