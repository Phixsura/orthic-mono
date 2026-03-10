# Error Visibility + i18n + Cleanup Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Make all errors visible to users, complete i18n for all user-visible text, and clean up remaining console statements.

**Architecture:** Phase 1 adds onError to mutations and error banners to queries. Phase 2 replaces hardcoded Chinese with t() i18n calls. Phase 3 removes console.error/warn and fixes any types.

**Tech Stack:** React (TypeScript), TanStack Query, react-hot-toast, react-i18next, Tailwind

---

## Phase 1 — Error Visibility

### Task 1: Add onError to all mutations missing error feedback

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeys.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteEdit.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Alerts.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Webhooks.tsx`

All files already import `toast` from `react-hot-toast`.

**Step 1: Add onError to each mutation that lacks it**

For each mutation listed below, add an `onError` callback. The pattern is:

```tsx
onError: () => {
  toast.error('Failed to <action> <resource>');
},
```

Exact mutations to fix (file:line → message):

**Providers.tsx:**
- Line ~173 `deleteMutation` → `'Failed to delete provider'`
- Line ~184 `toggleMutation` → `'Failed to update provider status'`

**gateway/ApiKeysContent.tsx:**
- Line ~27 `deleteMutation` → `'Failed to delete API key'`
- Line ~37 `toggleMutation` → `'Failed to update API key status'`
- Line ~43 `rotateMutation` → `'Failed to rotate API key'`

**gateway/RoutesContent.tsx:**
- Line ~165 `deleteMutation` → `'Failed to delete route'`
- Line ~175 `toggleMutation` → `'Failed to update route status'`

**gateway/ProvidersContent.tsx:**
- Line ~55 `updateMutation` → `'Failed to update provider'`
- Line ~67 `deleteMutation` → `'Failed to delete provider'`
- Line ~77 `toggleMutation` → `'Failed to update provider status'`

**Routes.tsx:**
- Line ~102 `deleteMutation` → `'Failed to delete route'`
- Line ~113 `toggleMutation` → `'Failed to update route status'`
- Line ~137 `activateConfigMutation` → `'Failed to activate configuration'`

**ApiKeys.tsx:**
- Line ~42 `deleteMutation` → `'Failed to delete API key'`
- Line ~53 `toggleMutation` → `'Failed to update API key status'`
- Line ~62 `rotateMutation` → `'Failed to rotate API key'`

**RouteEdit.tsx:**
- Line ~121 `deleteMutation` → `'Failed to delete route'`
- Line ~130 `toggleMutation` → `'Failed to update route status'`
- Line ~138 `activateConfigMutation` → `'Failed to activate configuration'`
- Line ~146 `deleteConfigMutation` → `'Failed to delete configuration'`

**Alerts.tsx:**
- Line ~170 `deleteMutation` → `'Failed to delete alert rule'`
- Line ~179 `toggleMutation` → `'Failed to update alert rule status'`

**Webhooks.tsx:**
- Line ~201 `toggleMutation` → `'Failed to update webhook status'`

**Step 2: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 3: Commit**

```bash
git add apps/orthic-dashboard/src/pages/Providers.tsx \
  apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx \
  apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx \
  apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx \
  apps/orthic-dashboard/src/pages/Routes.tsx \
  apps/orthic-dashboard/src/pages/ApiKeys.tsx \
  apps/orthic-dashboard/src/pages/RouteEdit.tsx \
  apps/orthic-dashboard/src/pages/Alerts.tsx \
  apps/orthic-dashboard/src/pages/Webhooks.tsx
git commit -m "fix(dashboard): add onError toast to all mutations missing error feedback"
```

---

### Task 2: Add error handling to useQuery calls in list/management pages

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeys.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Sessions.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx`

**Step 1: Add error destructuring to each useQuery**

For each file, add `error` (or `error: xxxError`) to the useQuery destructuring. Then add an error banner before the main content:

```tsx
{error && (
  <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
    Failed to load data. Please try again.
  </div>
)}
```

Exact changes per file:

**Providers.tsx** (line ~90):
- Add `error` to `{ data, isLoading }` → `{ data, isLoading, error }`
- Add error banner before provider list

**Routes.tsx** (line ~73, ~79):
- Add `error: routesError` and `error: providersError`
- Add combined error banner: `{(routesError || providersError) && ...}`

**ApiKeys.tsx** (line ~22):
- Add `error` → error banner

**Sessions.tsx** (line ~36):
- Add `error` → error banner

**gateway/ApiKeysContent.tsx** (line ~22):
- Add `error` → error banner

**gateway/RoutesContent.tsx** (line ~144, ~150):
- Add `error: routesError`, `error: usageError`
- Combined error banner

**gateway/ProvidersContent.tsx** (line ~49):
- Add `error` → error banner

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Providers.tsx \
  apps/orthic-dashboard/src/pages/Routes.tsx \
  apps/orthic-dashboard/src/pages/ApiKeys.tsx \
  apps/orthic-dashboard/src/pages/Sessions.tsx \
  apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx \
  apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx \
  apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx
git commit -m "fix(dashboard): add error banners to all list pages missing error handling"
```

---

### Task 3: Fix silent catches in hooks and stores

**Files:**
- Modify: `apps/orthic-dashboard/src/hooks/useRealtimeMetrics.ts`
- Modify: `apps/orthic-dashboard/src/hooks/usePanelData.ts`
- Modify: `apps/orthic-dashboard/src/components/GlobalFilters.tsx`
- Modify: `apps/orthic-dashboard/src/stores/dashboard.ts`

**Step 1: Fix useRealtimeMetrics.ts silent catches**

Remove try/catch blocks at lines ~289, ~375, ~432, ~490. Let errors propagate to React Query which manages error state. The queryFn should just return the API call directly.

**Step 2: Fix usePanelData.ts silent catches**

Remove try/catch at lines ~123 and ~191. Let errors propagate.

**Step 3: Fix GlobalFilters.tsx silent catch**

Remove try/catch around filter value fetching (~line 520). Let errors propagate.

**Step 4: Fix dashboard store catches**

Add `import toast from 'react-hot-toast';` to `stores/dashboard.ts`.

For each catch block that has `console.error`, replace `console.error(...)` with `toast.error('...')`:
- Line ~456: `toast.error('Failed to load dashboard')`
- Line ~501: `toast.error('Failed to update project')`
- Line ~601: `toast.error('Failed to save dashboard')`
- Line ~795: `toast.error('Failed to clone dashboard')`
- Line ~1207: `toast.error('Failed to import dashboard')`
- Line ~1721: `toast.error('Invalid Grafana dashboard format')`
- Line ~1745: `toast.error('Failed to sync Grafana import')`
- Line ~1750: `toast.error('Failed to import Grafana dashboard')`
- Line ~1770: `toast.error('Failed to compress dashboard')`
- Line ~1866: `toast.error('Failed to import compressed dashboard')`
- Line ~1891: `toast.error('Failed to get compression info')`

For `.catch(console.error)` at lines ~704 and ~1861, replace with `.catch(() => toast.error('Failed to sync dashboard'))`.

**Step 5: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/hooks/useRealtimeMetrics.ts \
  apps/orthic-dashboard/src/hooks/usePanelData.ts \
  apps/orthic-dashboard/src/components/GlobalFilters.tsx \
  apps/orthic-dashboard/src/stores/dashboard.ts
git commit -m "fix(dashboard): replace silent catches with toast errors and propagated exceptions"
```

---

## Phase 2 — i18n Completion

### Task 4: CostsTab.tsx full i18n

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1: Add useTranslation import and hook**

Add `import { useTranslation } from 'react-i18next';` and `const { t } = useTranslation();` to each sub-component that has Chinese strings. Check if already present.

**Step 2: Replace ALL hardcoded Chinese strings with t() calls**

Search for Chinese characters: `grep -n '[\u4e00-\u9fff]' apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`

Replace each with `t('costs.keyName')`. Categories of strings to replace:
- Time range labels: `15分钟`, `1小时`, `6小时`, `24小时`, `7天`, `30天`, `自定义`
- Section headers: `费用概览`, `费用趋势`, `维度分析`, `时段分析`, `趋势预测`, `费用归因`
- Stats: `总费用`, `每请求费用`, `每千Token费用`, `月度预测`
- Comparison: `当前`, `平均`, `最高`, `最低`, `环比`, `本期`, `上期`
- Empty states: `暂无数据`, `无匹配结果`, `无可选项`
- Optimization: `费用占比过高`, `启用语义缓存`, `考虑模型降级` etc.
- UI labels: `交叉筛选`, `清空筛选`, `关联维度分析`, `更多`
- Chart: `累计费用`, `缓存节省`, `缓存命中率`

**Step 3: Add keys to en.json and zh.json**

Add all keys under a `costs` section in both locale files. Chinese values should match the original hardcoded text. English values should be proper translations.

**Step 4: Verify zero Chinese remains**

Run: `grep -n '[\u4e00-\u9fff]' apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`
Expected: No output (or only Chinese comments which are lower priority)

**Step 5: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): complete CostsTab i18n — replace all hardcoded Chinese with t() calls"
```

---

### Task 5: ProviderCreate.tsx full i18n

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/ProviderCreate.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

`useTranslation` is already imported in this file.

**Step 1: Replace all hardcoded Chinese provider descriptions with t() calls**

Search: `grep -n '[\u4e00-\u9fff]' apps/orthic-dashboard/src/pages/ProviderCreate.tsx`

These are primarily provider description strings like:
- `'GPT 系列, o 系列推理模型'` → `t('providers.openai.description')`
- `'Claude 系列对话模型'` → `t('providers.anthropic.description')`
- Chinese provider names in parentheses: `豆包`, `通义千问`, `智谱` etc.

For Chinese provider brand names (豆包, 通义千问, etc.), keep as-is in the zh locale but provide English equivalents (Doubao, Tongyi Qianwen, etc.) in en locale.

**Step 2: Add keys to locale files**

Add under `providers` section in both en.json and zh.json.

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/ProviderCreate.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): complete ProviderCreate i18n — replace all hardcoded Chinese with t() calls"
```

---

### Task 6: Small files i18n (useDemoMetrics, RoutesContent, StatValue, UPlotChart, RouteCreate placeholders)

**Files:**
- Modify: `apps/orthic-dashboard/src/hooks/useDemoMetrics.ts`
- Modify: `apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx`
- Modify: `apps/orthic-dashboard/src/components/ui/StatValue.tsx`
- Modify: `apps/orthic-dashboard/src/components/charts/UPlotChart.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1: useDemoMetrics.ts — Replace user-visible Chinese strings**

- Day names: `['周日','周一','周二','周三','周四','周五','周六']` → use i18n day name keys
- Anomaly messages: `'成功率偏低'`, `'延迟较高'`, `'费用增长过快'`, `'请求量下降明显'` → `t('metrics.anomaly.xxx')`
- Trend messages: `'使用量增加'`, `'使用量减少'`, etc.

Note: This is a hook, so it needs to accept `t` as a parameter or use `useTranslation` internally. Check the pattern.

**Step 2: RoutesContent.tsx — 6 strategy descriptions**

Replace: `'单一目标'`, `'故障转移'`, `'权重分配'`, `'轮询'`, `'语义路由'`, `'智能路由'` with `t('routes.strategy.xxx')`

**Step 3: StatValue.tsx — 2 user-visible strings**

Replace `'峰值'` and `'趋势'` with `t('common.peak')` and `t('common.trend')`.

**Step 4: UPlotChart.tsx — Date format**

Replace Chinese date format `${year}年${month}月${day}日` with locale-aware format using i18n interpolation.

**Step 5: RouteCreate.tsx + RouteVersionCreate.tsx — Placeholder**

Replace `placeholder="e.g., 代码|编程|code"` with `placeholder={t('routes.semanticPlaceholder')}`.

**Step 6: Add keys to locale files and verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/hooks/useDemoMetrics.ts \
  apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx \
  apps/orthic-dashboard/src/components/ui/StatValue.tsx \
  apps/orthic-dashboard/src/components/charts/UPlotChart.tsx \
  apps/orthic-dashboard/src/pages/RouteCreate.tsx \
  apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n remaining Chinese in small files (demo metrics, routes, charts)"
```

---

## Phase 3 — Cleanup

### Task 7: Remove remaining console.error/warn from non-store files

**Files:**
- Modify: `apps/orthic-dashboard/src/components/charts/UPlotChart.tsx`
- Modify: `apps/orthic-dashboard/src/utils/localStorageCache.ts`
- Modify: `apps/orthic-dashboard/src/utils/compression.ts`

**Step 1: Remove console statements**

- `UPlotChart.tsx:1066` — Remove `console.error('Failed to create uPlot chart:', err)` (chart silently degrades)
- `localStorageCache.ts:64,77,95,107` — Remove all 4 `console.error` calls (localStorage failure is non-critical)
- `compression.ts:28` — Remove `console.warn('Compression Streams API not supported')` (feature detection)

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/charts/UPlotChart.tsx \
  apps/orthic-dashboard/src/utils/localStorageCache.ts \
  apps/orthic-dashboard/src/utils/compression.ts
git commit -m "fix(dashboard): remove remaining console.error/warn from utils and chart components"
```

---

### Task 8: Fix any type usages

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Logs.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Register.tsx`

**Step 1: Fix Logs.tsx `as any`**

At lines ~214 and ~297, replace `as any` with the correct type for StatusBadge status prop. Read the StatusBadge component to find the correct type.

**Step 2: Fix Register.tsx `catch (err: any)`**

Replace `catch (err: any)` with `catch (err: unknown)` and update error handling to use proper type narrowing:

```tsx
} catch (err: unknown) {
  const message = err instanceof Error ? err.message : 'Registration failed';
  // use message
}
```

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Logs.tsx apps/orthic-dashboard/src/pages/Register.tsx
git commit -m "fix(dashboard): replace any types with proper type annotations"
```

---

### Task 9: Final verification

**Step 1: Verify zero unhandled mutations**

Run: `grep -rn "useMutation" apps/orthic-dashboard/src/pages/ --include="*.tsx" | head -30`

Then for each file, verify it has `onError` in its mutation config.

**Step 2: Verify minimal console statements**

Run: `grep -rn "console\.\(log\|error\|warn\)" apps/orthic-dashboard/src/ --include="*.tsx" --include="*.ts" | grep -v node_modules | grep -v "\.test\."`

Expected: Only Sidebar.tsx, BuiltInDashboards.tsx, stores/auth.ts remain.

**Step 3: Verify TypeScript**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 4: Verify Rust (unchanged but sanity check)**

Run: `/Users/phj/.cargo/bin/cargo test --workspace`

---

## Summary

```
Phase 1 — Error Visibility (Tasks 1-3):
├── Task 1: Add onError to ~23 mutations across 9 files
├── Task 2: Add error banners to 7 list pages
└── Task 3: Fix 10+ silent catches (hooks + stores)

Phase 2 — i18n Completion (Tasks 4-6):
├── Task 4: CostsTab.tsx (~120 Chinese strings)
├── Task 5: ProviderCreate.tsx (~80 Chinese strings)
└── Task 6: Small files (~20 Chinese strings across 6 files)

Phase 3 — Cleanup (Tasks 7-8):
├── Task 7: Remove 6 console.error/warn from utils/charts
└── Task 8: Fix any types in Logs.tsx and Register.tsx

Task 9: Final verification
```
