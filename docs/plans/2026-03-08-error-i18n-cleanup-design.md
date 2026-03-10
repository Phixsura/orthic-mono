# Orthic 错误可见性 + i18n 补全 + 代码清理（第四轮）

**日期:** 2026-03-08
**策略:** 3 Phase — 错误可见性 → i18n 补全 → 代码清理
**前提:** 第一轮基础修复，第二轮 UI/Session，第三轮代码卫生

## 背景

第四轮审查发现：
- 22 个 useMutation 无 onError — delete/toggle/rotate 失败完全静默
- 30+ useQuery 无 error 解构 — 页面加载失败无反馈
- 10 个静默 catch 返回空数据隐藏错误
- 350+ 处硬编码中文（CostsTab 120+、ProviderCreate 80+、useDemoMetrics 90+）
- 25 处残留 console.error/warn
- 11 处 any 类型

---

## Phase 1 — 错误可见性

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 1 | 22 个 useMutation 无 onError | Providers, ApiKeys*, Routes*, RouteEdit, Alerts, Webhooks | 加 `onError: () => toast.error(...)` |
| 2 | 30+ useQuery 无 error 处理 | Providers, ApiKeys, Routes, Sessions, Metrics, CostsTab, 等 | 解构 error + rose 错误 banner |
| 3 | 10 个静默 catch | useRealtimeMetrics, usePanelData, GlobalFilters, dashboard store | hooks 移除 catch 让 React Query 管；store 加 toast |

## Phase 2 — i18n 补全

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 4 | CostsTab ~120 处中文 | CostsTab.tsx | 替换为 t() + 补 ~80 locale key |
| 5 | ProviderCreate ~80 处中文 | ProviderCreate.tsx | provider 描述走 t() + ~50 key |
| 6 | useDemoMetrics 用户可见中文 | useDemoMetrics.ts | 星期名/异常消息走 t() |
| 7 | 小文件中文残留 | RoutesContent, StatValue, UPlotChart, RouteCreate/VersionCreate | 走 t() |

## Phase 3 — 清理

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 8 | dashboard store 10 处 console.error | stores/dashboard.ts | 替换为 toast.error |
| 9 | 其他 console.error/warn | UPlotChart, localStorageCache, compression | 移除 |
| 10 | any 类型 | Logs.tsx, Register.tsx | 替换为正确类型 |

---

## 保留不动的 console.error

- `Sidebar.tsx:65` — logout 降级处理
- `BuiltInDashboards.tsx:117,128` — 浏览器 fullscreen API
- `stores/auth.ts:122` — workspace switch 降级

## 成功标准

- 所有 useMutation 有 onError 或 toast 反馈
- 所有 useQuery 错误对用户可见
- 前端零硬编码中文用户可见文本
- console.error/warn 仅保留有意义的降级处理（≤5 处）
