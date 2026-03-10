# Orthic 代码卫生与合规修复（第三轮）

**日期:** 2026-03-08
**策略:** 按风险分层 — P0 消除生产风险，P1 补代码卫生
**前提:** 第一轮完成基础质量修复，第二轮完成死 UI 清除 + Session/Trace 增强

## 背景

第三轮审查发现：
- 后端 1 处 `.unwrap()` 违反 CLAUDE.md 规范（生产 panic 风险）
- 前端 30+ 处 `console.log` 残留（调试信息泄露）
- 5 个页面静默 catch 隐藏 API 错误
- CostsTab/RoutesTab 仍有 ~9 处硬编码中文
- 3 个 TODO 无 issue 链接
- 2 个 Handler 无单测

---

## P0 — 生产风险消除

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 1 | redis.rs 生产代码 .unwrap() | orthic-user/src/store/redis.rs:208-210 | 改为 map_err 返回 AuthError |
| 2 | 30+ console.log 残留 | MetricsExplorerPage.tsx, DashboardView.tsx, DashboardViewGrid.tsx, PanelRow.tsx, ClonePanelDialog.tsx | 全部删除 |
| 3 | Users.tsx 静默 catch | Users.tsx:94-102 | 移除 try/catch，React Query 管理错误态 |
| 4 | Alerts.tsx 三处 catch 返回假数据 | Alerts.tsx:114-117, 132-134, 145-147 | rules/history 移除 catch；budget 保留降级逻辑 |
| 5 | RouteCreate/RouteVersionCreate model 加载静默 | RouteCreate.tsx:349, RouteVersionCreate.tsx:472 | 移除 catch，显示加载失败提示 |

## P1 — 代码卫生与合规

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 6 | CostsTab ~7 处硬编码中文 | CostsTab.tsx | 替换为 t() i18n 调用 + 补 locale key |
| 7 | RoutesTab 2 处硬编码中文 | RoutesTab.tsx:1433 | 替换为 t() |
| 8 | 3 个 TODO 无 issue 链接 | auth.rs:355, social/handlers.rs:489, org/handlers.rs:43 | 加 issue 引用或改为设计决策注释 |
| 9 | TokenizerHandler 无单测 | pipeline/handlers/tokenizer.rs | 补 3-5 个纯逻辑单测 |
| 10 | LiabilityHandler 无单测 | pipeline/handlers/liability.rs | 补 3-5 个纯逻辑单测 |
| 11 | Playground API Key UX | RealRequest.tsx:516-550 | 添加帮助文案说明需手动粘贴 secret |
| 12 | RealRequest.tsx console.error | RealRequest.tsx:78, 88 | 改为静默处理（localStorage 失败不影响功能） |

---

## 成功标准

- Rust 生产代码零 .unwrap()
- 前端零 console.log/console.error（仅保留 Sidebar logout 的 console.error）
- 所有 useQuery 错误对用户可见（有 error banner 或 toast）
- Dashboard 中零硬编码中文（全走 i18n）
- 所有 TODO 有 issue 链接或改为设计决策注释
- TokenizerHandler + LiabilityHandler 有基础测试覆盖
