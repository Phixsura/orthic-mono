# Orthic Round 7 — 全面打磨（P0 + P1 + P2）

**日期:** 2026-03-08
**策略:** 4 Phase — P0 紧急 → P1 i18n → P1 清理 → P2 重构
**前提:** 第 1-6 轮完成基础修复、UX、i18n 主扫、a11y

## 背景

第七轮审查发现：
- 18 条硬编码 toast/error 消息（stores/dashboard.ts 13条、api/client.ts 3条、Webhooks 1条、Users 1条）
- 3 处 `alert()` 应改 `toast.error()`
- Metrics AlertModal Save 按钮无功能
- ~80 处 i18n 残余（图表 legend、trace 标签、No data、Loading、ProviderCreate 配置、单位选择器等）
- 4 处 `href="#"` 死链、4 处 `void _xxx` hack、中文注释
- 31 处 index key、0 处 React.memo
- RouteCreate + RouteVersionCreate 90% 重复（~3000 行）
- CostsTab 2813 行巨型文件
- recharts + uPlot 双图表库

---

## Phase 1 — P0 紧急修复

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 1 | stores/dashboard.ts 13条硬编码 toast | stores/dashboard.ts | 加 i18n-helper 或直接 t() |
| 2 | api/client.ts 3条硬编码 toast | api/client.ts | 改用 i18n key |
| 3 | Webhooks.tsx 1条硬编码 toast | Webhooks.tsx:208 | 改用 t() |
| 4 | Users.tsx 1条硬编码错误提示 | Users.tsx:234 | 改用 t() |
| 5 | 3处 alert() → toast.error() | DashboardView, DashboardViewGrid, DashboardList | 替换 |
| 6 | AlertModal 死按钮 | Metrics.tsx:195-231 | 移除非功能 AlertModal |

## Phase 2 — P1 i18n 扫尾

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 7 | 图表 legend Min/Max/Avg/Current/Total | UPlotChart.tsx | t() |
| 8 | No data 6处 | UPlotChart, UPlotChartWrapper(4), DropZone | t() |
| 9 | Loading... 2处 | App.tsx, UPlotChart.tsx | t() |
| 10 | trace 标签 | PipelineWaterfall, RequestWaterfall | t() |
| 11 | Demo 模式 4处 | Metrics.tsx | t() |
| 12 | ProviderCreate 配置 30+ label/hint | ProviderCreate.tsx:546-671 | t() |
| 13 | PanelOptionsSidebar 单位选择器 | PanelOptionsSidebar.tsx:240-273 | t() |
| 14 | TimeRangePicker title + placeholder | TimeRangePicker.tsx:931,953 | t() |
| 15 | QueryCard 残余 | QueryCard.tsx:254,329 | t() |
| 16 | PanelConfigModal placeholders | PanelConfigModal.tsx:501,602 | t() |
| 17 | MetricSelector placeholder | MetricSelector.tsx:91 | t() |

## Phase 3 — P1 代码清理

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 18 | href="#" 死链 4处 | Login.tsx, Register.tsx | 改为 /terms、/privacy 或移除 |
| 19 | void _xxx 4处 | CostsTab, ProvidersTab, RoutesTab, KeysTab | 删除未使用变量 |
| 20 | api/client.ts 中文注释 | api/client.ts:66-88 | 翻译为英文 |
| 21 | @ts-expect-error | CostsTab.tsx:505 | 用 typed CSS 变量替代 |

## Phase 4 — P2 重构

| # | 问题 | 位置 | 方案 |
|---|---|---|---|
| 22 | RouteCreate + RouteVersionCreate 重复 | RouteCreate, RouteVersionCreate | 提取 RouteConfigForm 共享组件 |
| 23 | CostsTab 2813 行 | CostsTab.tsx | 拆为 CostOverview、CostByDimension、CostOptimization 等子组件 |
| 24 | recharts → uPlot | CostsTab.tsx | 移除 recharts，用 uPlot 重写 sparkline |
| 25 | React.memo 列表项 | 全局 | 对频繁重渲染的列表卡片加 memo |
| 26 | 31处 index key | 19 文件 | 改用 item.id 或唯一标识 |

---

## 成功标准

- 前端零硬编码用户可见文本
- 零 alert() 调用
- 零死链
- 零未使用变量 hack
- 零中文注释
- RouteCreate + RouteVersionCreate 共享核心表单
- CostsTab 拆为 <500 行子组件
- 统一 uPlot 图表库
- 关键列表项使用 React.memo
- 数据列表使用稳定 key
