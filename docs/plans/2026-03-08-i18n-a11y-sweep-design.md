# Orthic i18n 扫尾 + 无障碍补全（第六轮）

**日期:** 2026-03-08
**策略:** 3 Phase — i18n 大户 → i18n 扫尾 → a11y 补全
**前提:** 第 1-5 轮完成基础修复、UI 清理、错误可见性、主要 i18n、安全防护

## 背景

第六轮审查发现：
- 508 处硬编码英文残留，分布在 43 个文件
- 8 个页面完全无 i18n（Providers、ProviderEdit、RealRequest、ProvidersContent、ApiKeysContent、SyntheticTraffic 等）
- 8 个组件有用户可见文本但无 i18n（TraceComparison、PanelConfigModal、CreateWorkspaceDialog 等）
- RouteCreate.tsx (113 处) 和 RouteVersionCreate.tsx (70 处) 占总残留量 36%
- 66+ 个纯图标按钮缺少 title/aria-label
- 3 个 tab 组件缺少 ARIA role
- SyntheticTraffic 用 div onClick 替代 button
- 2 处 as any、1 处 zh.json 缺失 key

---

## Phase 1 — i18n 大户

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 1 | RouteCreate 113 处硬编码 | RouteCreate.tsx | 全文本走 t()，keys 加 routes namespace |
| 2 | RouteVersionCreate 70 处硬编码 | RouteVersionCreate.tsx | 同上，复用 routes keys |
| 3 | Providers 零 i18n | Providers.tsx (26 处) | 加 useTranslation，providers namespace |
| 4 | ProviderEdit 零 i18n | ProviderEdit.tsx (23 处) | 同上 |
| 5 | RealRequest 零 i18n | playground/RealRequest.tsx (22 处) | playground namespace |
| 6 | ProvidersContent 零 i18n | gateway/ProvidersContent.tsx (21 处) | gateway namespace |
| 7 | ApiKeysContent 零 i18n | gateway/ApiKeysContent.tsx (18 处) | gateway namespace |
| 8 | SyntheticTraffic 零 i18n | playground/SyntheticTraffic.tsx (14 处) | playground namespace |
| 9 | 8 组件 i18n | TraceComparison(26), PanelConfigModal(17), CreateWorkspaceDialog(6), QueryBuilder(4), SessionTimeline(3), HeaderWorkspaceSelector(3), DashboardList(3), AddPanelModal(2) | 各组件加 useTranslation |

## Phase 2 — i18n 扫尾

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 10 | ProviderCreate 残留 21 处 | ProviderCreate.tsx | 补漏 |
| 11 | Metrics.tsx 残留 14 处 | Metrics.tsx | 补漏 |
| 12 | RoutesContent 残留 10 处 | gateway/RoutesContent.tsx | 补漏 |
| 13 | CostsTab 残留 6 处 | metrics/CostsTab.tsx | 补漏 |
| 14 | Login 残留 4 处 | Login.tsx | 补漏（品牌文字仍需 i18n）|
| 15 | GlobalFilters 17 处 | components/GlobalFilters.tsx | 加 useTranslation |
| 16 | Sidebar fallback | components/layout/Sidebar.tsx | 'User' → t('common.user') |
| 17 | zh.json 缺失 key | zh.json | 补 nav.sessions |

## Phase 3 — 无障碍 (a11y)

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 18 | 66 个 icon-only button | 全局 43 文件 | 加 title={t('...')} 或 aria-label |
| 19 | 3 个 tab 缺 ARIA | Settings, RoutesTab, ExportDialog | 加 role="tablist"/role="tab"/role="tabpanel" |
| 20 | div onClick 替代 button | SyntheticTraffic:309-317 | 改为 <button> |
| 21 | 2 处 as any | DashboardList:290, DashboardList:272 | 替换为正确类型 |

---

## 成功标准

- 前端零硬编码用户可见文本（全走 i18n）
- 所有 icon-only button 有 title 或 aria-label
- Tab 组件有正确 ARIA role
- 所有交互元素使用语义化 HTML
