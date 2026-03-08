# Round 7 — Full Polish Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Eliminate all remaining hardcoded strings, fix UX bugs (alert→toast, dead links, dead AlertModal), clean code quality issues, and refactor large duplicate files for launch readiness.

**Architecture:** Phase 1 fixes P0 user-facing bugs (toast i18n, alert→toast, dead AlertModal). Phase 2 sweeps all remaining i18n strings in charts/trace/config components. Phase 3 cleans code quality (dead links, unused vars, Chinese comments). Phase 4 refactors large duplicate files and performance.

**Tech Stack:** React (TypeScript), react-i18next, uPlot, Zustand, Tailwind CSS

---

## Phase 1 — P0 Urgent Fixes

### Task 1: i18n for stores/dashboard.ts toast messages

**Files:**
- Modify: `apps/orthic-dashboard/src/stores/dashboard.ts`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** The dashboard store is a Zustand store (not a React component), so `useTranslation()` cannot be used. Instead, import `i18n` directly:

At top of file, add:
```tsx
import i18n from '@/i18n';
```

Then replace each hardcoded toast with `i18n.t()`:

| Line | Old | New |
|------|-----|-----|
| 457 | `toast.error('Failed to load dashboard')` | `toast.error(i18n.t('dashboard.store.loadFailed'))` |
| 502 | `toast.error('Failed to update project')` | `toast.error(i18n.t('dashboard.store.updateProjectFailed'))` |
| 602 | `toast.error('Failed to save dashboard')` | `toast.error(i18n.t('dashboard.store.saveFailed'))` |
| 705 | `toast.error('Failed to sync dashboard')` | `toast.error(i18n.t('dashboard.store.syncFailed'))` |
| 796 | `toast.error('Failed to clone dashboard')` | `toast.error(i18n.t('dashboard.store.cloneFailed'))` |
| 1208 | `toast.error('Failed to import dashboard')` | `toast.error(i18n.t('dashboard.store.importFailed'))` |
| 1722 | `toast.error('Invalid Grafana dashboard format')` | `toast.error(i18n.t('dashboard.store.invalidGrafanaFormat'))` |
| 1746 | `toast.error('Failed to sync Grafana import')` | `toast.error(i18n.t('dashboard.store.grafanaSyncFailed'))` |
| 1751 | `toast.error('Failed to import Grafana dashboard')` | `toast.error(i18n.t('dashboard.store.grafanaImportFailed'))` |
| 1771 | `toast.error('Failed to compress dashboard')` | `toast.error(i18n.t('dashboard.store.compressFailed'))` |
| 1862 | `toast.error('Failed to sync dashboard')` | `toast.error(i18n.t('dashboard.store.syncFailed'))` (reuse) |
| 1867 | `toast.error('Failed to import compressed dashboard')` | `toast.error(i18n.t('dashboard.store.compressedImportFailed'))` |
| 1892 | `toast.error('Failed to get compression info')` | `toast.error(i18n.t('dashboard.store.compressionInfoFailed'))` |

Add 12 new keys to `dashboard.store` namespace in en.json and zh.json.

**Step 2:** Check that `@/i18n` exists — read `apps/orthic-dashboard/src/i18n/index.ts` to confirm the default export.

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/stores/dashboard.ts \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for dashboard store toast messages"
```

---

### Task 2: i18n for api/client.ts + Chinese comments → English

**Files:**
- Modify: `apps/orthic-dashboard/src/api/client.ts`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Same pattern as Task 1 — import i18n directly since this is not a React component:

```tsx
import i18n from '@/i18n';
```

Replace hardcoded error strings:

| Line | Old | New |
|------|-----|-----|
| 61 | `'An unexpected error occurred'` | `i18n.t('errors.unexpected')` |
| 72 | `toast.error('You do not have permission...')` | `toast.error(i18n.t('errors.forbidden'))` |
| 78 | `toast.error('Too many requests...')` | `toast.error(i18n.t('errors.tooManyRequests'))` |
| 84 | `toast.error('Server error...')` | `toast.error(i18n.t('errors.serverError'))` |

**Step 2:** Translate Chinese comments to English:

| Line | Old | New |
|------|-----|-----|
| 63 | `// 401 - 未授权，清除 token 并跳转登录` | `// 401 - Unauthorized, clear token and redirect to login` |
| 66 | `// 不显示 toast，让路由守卫处理` | `// Don't show toast, let route guard handle it` |
| 70 | `// 403 - 禁止访问` | `// 403 - Forbidden` |
| 76 | `// 429 - 请求过多` | `// 429 - Too many requests` |
| 82 | `// 500+ - 服务器错误` | `// 500+ - Server error` |
| 88 | `// 其他错误显示具体信息` | `// Other errors show specific message` |

Add 4 new keys under `errors` namespace in en.json and zh.json.

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/api/client.ts \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for API client errors, translate Chinese comments"
```

---

### Task 3: i18n for Webhooks + Users hardcoded messages

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Webhooks.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Users.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Both files already have `useTranslation`.

In Webhooks.tsx line 208:
```tsx
// Old:
toast.error('Failed to update webhook status')
// New:
toast.error(t('webhooks.updateStatusFailed'))
```

In Users.tsx line 234:
```tsx
// Old:
Failed to load users. Please try again.
// New:
{t('users.loadFailed')}
```

Add 2 new keys to en.json and zh.json.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Webhooks.tsx \
  apps/orthic-dashboard/src/pages/Users.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for Webhooks and Users hardcoded messages"
```

---

### Task 4: alert() → toast.error() + remove dead AlertModal

**Files:**
- Modify: `apps/orthic-dashboard/src/components/dashboard/DashboardList.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/DashboardView.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/DashboardViewGrid.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Metrics.tsx`

**Step 1:** Replace all 3 `alert()` calls with `toast.error()`:

Each file already imports `toast` (verify). Replace:
```tsx
// Old:
alert(t('...'))
// New:
toast.error(t('...'))
```

- `DashboardList.tsx:95`: `alert(...)` → `toast.error(...)`
- `DashboardView.tsx:351`: `alert(...)` → `toast.error(...)`
- `DashboardViewGrid.tsx:274`: `alert(...)` → `toast.error(...)`

If `toast` is not imported in a file, add: `import toast from 'react-hot-toast'`

**Step 2:** In `Metrics.tsx`, examine AlertModal (~lines 190-231). If Save Alert onClick only calls onClose and the form inputs are not wired to any state/mutation, remove the AlertModal component entirely and remove the state/trigger that opens it. If there IS some partial wiring, comment it out with a TODO.

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/dashboard/DashboardList.tsx \
  apps/orthic-dashboard/src/pages/metrics/Custom/DashboardView.tsx \
  apps/orthic-dashboard/src/pages/metrics/Custom/DashboardViewGrid.tsx \
  apps/orthic-dashboard/src/pages/Metrics.tsx
git commit -m "fix(dashboard): replace alert() with toast.error(), remove dead AlertModal"
```

---

## Phase 2 — P1 i18n Sweep

### Task 5: i18n for UPlotChart (legend + loading + no data)

**Files:**
- Modify: `apps/orthic-dashboard/src/components/charts/UPlotChart.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Add `useTranslation` to UPlotChart if not present. Replace:

| Line | Old | New |
|------|-----|-----|
| 1092 | `Loading...` | `{t('common.loading')}` |
| 1101 | `No data` | `{t('common.noData')}` |
| 1128 | `Min` | `{t('charts.min')}` |
| 1129 | `Max` | `{t('charts.max')}` |
| 1130 | `Avg` | `{t('charts.avg')}` |
| 1131 | `Current` | `{t('charts.current')}` |
| 1132 | `Total` | `{t('charts.total')}` |

Add keys under `charts` namespace + `common.noData` + ensure `common.loading` exists.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/charts/UPlotChart.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for chart legend headers, loading, and no data"
```

---

### Task 6: i18n for trace components + UPlotChartWrapper + DropZone

**Files:**
- Modify: `apps/orthic-dashboard/src/components/trace/PipelineWaterfall.tsx`
- Modify: `apps/orthic-dashboard/src/components/trace/RequestWaterfall.tsx`
- Modify: `apps/orthic-dashboard/src/pages/MetricsExplorer/components/UPlotChartWrapper.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/components/DropZone.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Add `useTranslation` to each file. Replace all hardcoded strings:

PipelineWaterfall: `"Handler Timing"`, `"total: "`, phase tags (PRE/FWD/POST — these are technical abbreviations, can keep as-is or i18n).

RequestWaterfall: `"Request Lifecycle"`, `"total: "`, `"trace:"`, `"span:"`, `"session:"`, `"Retry Attempts"`, phase labels (`Pipeline`, `Provider`, `Post`).

UPlotChartWrapper: 4× `No data` → `{t('common.noData')}`

DropZone: `"Drop here"` → `{t('dashboard.dropHere')}`

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/trace/PipelineWaterfall.tsx \
  apps/orthic-dashboard/src/components/trace/RequestWaterfall.tsx \
  apps/orthic-dashboard/src/pages/MetricsExplorer/components/UPlotChartWrapper.tsx \
  apps/orthic-dashboard/src/pages/metrics/Custom/components/DropZone.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for trace components, chart wrappers, drop zone"
```

---

### Task 7: i18n for Metrics demo mode + misc remaining

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Metrics.tsx`
- Modify: `apps/orthic-dashboard/src/App.tsx`
- Modify: `apps/orthic-dashboard/src/pages/MetricsExplorer/components/QueryCard.tsx`
- Modify: `apps/orthic-dashboard/src/components/TimeRangePicker.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/PanelConfigModal.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/MetricSelector.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Metrics.tsx demo strings:
- Line 2201: `DEMO MODE` → `{t('metrics.demoMode')}`
- Line 2202: `You are viewing...` → `{t('metrics.demoDescription')}`
- Line 2209: `Exit Demo` → `{t('metrics.exitDemo')}`
- Line 2357: `'Demo'` / `'View Demo'` → `t('metrics.demo')` / `t('metrics.viewDemo')`

App.tsx: `Loading...` → `{t('common.loading')}` (add useTranslation if needed)

QueryCard.tsx: `Requests` → `{t('metrics.requests')}`, `PromQL` stays as technical term.

TimeRangePicker.tsx:
- Line 931 placeholder → `{t('timeRange.inputPlaceholder')}`
- Line 953 title → `{t('timeRange.apply')}`

PanelConfigModal.tsx:
- Line 501 placeholder → `{t('dashboard.panelConfig.unitPlaceholder')}`
- Line 602 placeholder → `{t('dashboard.panelConfig.textPlaceholder')}`

MetricSelector.tsx: `"Search metrics..."` → `{t('dashboard.searchMetrics')}`

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Metrics.tsx \
  apps/orthic-dashboard/src/App.tsx \
  apps/orthic-dashboard/src/pages/MetricsExplorer/components/QueryCard.tsx \
  apps/orthic-dashboard/src/components/TimeRangePicker.tsx \
  apps/orthic-dashboard/src/components/dashboard/PanelConfigModal.tsx \
  apps/orthic-dashboard/src/components/dashboard/MetricSelector.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for demo mode, time picker, panel config, misc"
```

---

### Task 8: i18n for ProviderCreate PROVIDER_CONFIGS

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/ProviderCreate.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** The file already has `useTranslation`. The `PROVIDER_CONFIGS` object (lines 546-672) has ~30 hardcoded `label`, `placeholder`, and `hint` strings for OpenAI, Azure, AWS Bedrock, and Vertex AI config fields.

Convert `PROVIDER_CONFIGS` from a module-level constant to a function that takes `t` as a parameter, or move it inside the component. Replace all strings with `t('providerCreate.config.xxx')` calls.

Example for openai section:
```tsx
// Old:
{ key: 'project_id', label: 'Project ID', placeholder: 'proj-xxx (optional)', hint: 'OpenAI Project ID for usage tracking' }
// New:
{ key: 'project_id', label: t('providerCreate.config.projectId'), placeholder: t('providerCreate.config.projectIdPlaceholder'), hint: t('providerCreate.config.projectIdHint') }
```

Add ~30 new keys under `providerCreate.config` namespace.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/ProviderCreate.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for ProviderCreate config labels and hints"
```

---

### Task 9: i18n for PanelOptionsSidebar unit selector

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/MetricsExplorer/components/PanelOptionsSidebar.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** The file already has `useTranslation`. Replace hardcoded `<optgroup label>` and `<option>` text (lines 240-273):

optgroup labels: `Misc`, `Data`, `Data Rate`, `Throughput`, `Time`, `Currency` → `t('metrics.units.misc')`, etc.

option labels: `None`, `Short (K/M/G)`, `Percent (0-100)`, `Bytes (IEC)`, etc. → `t('metrics.units.none')`, etc.

Add ~25 new keys under `metrics.units` namespace.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/MetricsExplorer/components/PanelOptionsSidebar.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for panel options unit selector labels"
```

---

## Phase 3 — P1 Code Cleanup

### Task 10: Fix href="#" dead links + remove void hacks + @ts-expect-error

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Login.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Register.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/ProvidersTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/RoutesTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/KeysTab.tsx`

**Step 1: Fix dead links.** In Login.tsx (lines 330, 334) and Register.tsx (lines 192, 196), replace `href="#"` with a non-navigating handler since these are placeholder links:

```tsx
// Old:
<a href="#" className="...">Terms of Service</a>
// New:
<span className="text-primary-500 cursor-default">Terms of Service</span>
```

Or link to a real route if one exists. Since no Terms/Privacy pages exist, use `<span>` to remove the broken link behavior.

**Step 2: Remove void hacks.** In 4 metrics files, the `void _xxx` pattern suppresses unused variable warnings. Find the variable declarations and remove both the declaration and the void statement:

- CostsTab.tsx:771 — Remove `void _prevAvg; void _periodChange;` and find/remove where `_prevAvg` and `_periodChange` are declared.
- ProvidersTab.tsx:327 — Remove `void _demoData;` and the `_demoData` declaration.
- RoutesTab.tsx:921 — Remove `void _timeRange; void _includeSynthetic; void _customStartDate; void _customEndDate;` and their declarations.
- KeysTab.tsx:250 — Remove `void _demoData;` and the `_demoData` declaration.

**Step 3: Fix @ts-expect-error.** In CostsTab.tsx:505, the `@ts-expect-error` is for a CSS custom property. Replace with:
```tsx
style={{ '--tw-ring-color': color } as React.CSSProperties}
```

**Step 4: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Login.tsx \
  apps/orthic-dashboard/src/pages/Register.tsx \
  apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx \
  apps/orthic-dashboard/src/pages/metrics/ProvidersTab.tsx \
  apps/orthic-dashboard/src/pages/metrics/RoutesTab.tsx \
  apps/orthic-dashboard/src/pages/metrics/KeysTab.tsx
git commit -m "fix(dashboard): remove dead links, unused variable hacks, ts-expect-error"
```

---

## Phase 4 — P2 Refactoring

### Task 11: Extract shared RouteConfigForm component

**Files:**
- Create: `apps/orthic-dashboard/src/components/routes/RouteConfigForm.tsx`
- Create: `apps/orthic-dashboard/src/components/routes/Section.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx`

**Step 1:** Extract the shared `Section` component (identical in both files) to `components/routes/Section.tsx`.

**Step 2:** Extract the shared form sections into a `RouteConfigForm` component. Both files share these sections:
- Routing Strategy + Targets
- Quota & Rate Limits
- Guardrails
- Prompt Engineering
- Transform
- Cache
- Logging & Audit
- Configuration Preview

The component should accept props for:
- `config` (the form state)
- `setConfig` (state updater)
- `providers` (provider list for dropdowns)
- `t` (translation function)

**Step 3:** Refactor RouteCreate to import and use RouteConfigForm. It should keep only:
- Page title + Basic Info section (name, version alias, description, tags)
- The submit handler and footer buttons
- RouteConfigForm for the shared sections

**Step 4:** Refactor RouteVersionCreate similarly, keeping only:
- Version header + version bump selector
- RouteConfigForm for the shared sections
- The submit handler

**Step 5: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/routes/ \
  apps/orthic-dashboard/src/pages/RouteCreate.tsx \
  apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx
git commit -m "refactor(dashboard): extract shared RouteConfigForm component"
```

---

### Task 12: Split CostsTab into sub-components

**Files:**
- Create: `apps/orthic-dashboard/src/pages/metrics/costs/MetricCard.tsx`
- Create: `apps/orthic-dashboard/src/pages/metrics/costs/ChartCard.tsx`
- Create: `apps/orthic-dashboard/src/pages/metrics/costs/ComparisonCard.tsx`
- Create: `apps/orthic-dashboard/src/pages/metrics/costs/Sparkline.tsx`
- Create: `apps/orthic-dashboard/src/pages/metrics/costs/CrossFilter.tsx`
- Create: `apps/orthic-dashboard/src/pages/metrics/costs/TrendModal.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`

**Step 1:** Extract self-contained sub-components from CostsTab.tsx:
- `MetricCard` (lines 204-262) → `costs/MetricCard.tsx`
- `ChartCard` (lines 264-294) → `costs/ChartCard.tsx`
- `ComparisonCard` (lines 295-334) → `costs/ComparisonCard.tsx`
- `Sparkline` (lines 336-386) → `costs/Sparkline.tsx`
- `CrossFilter` + `CrossFilterResults` (lines 388-702) → `costs/CrossFilter.tsx`
- `TrendModal` (lines 723-1028) → `costs/TrendModal.tsx`

Move shared utility functions and constants to a `costs/utils.ts` file.

**Step 2:** Update CostsTab.tsx to import from the new files. The main component should drop from ~1658 lines to ~800-900 lines.

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/metrics/costs/ \
  apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx
git commit -m "refactor(dashboard): split CostsTab into sub-components"
```

---

### Task 13: Replace recharts with uPlot in CostsTab sparklines

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/metrics/costs/Sparkline.tsx` (or CostsTab if not yet split)
- Modify: `apps/orthic-dashboard/package.json` (remove recharts dependency)

**Step 1:** The `Sparkline` component currently uses recharts (`AreaChart`, `Area`, `ResponsiveContainer`). Rewrite it using uPlot (which the rest of the app uses). Use a minimal uPlot config for a sparkline:

```tsx
const opts: uPlot.Options = {
  width,
  height: 40,
  cursor: { show: false },
  legend: { show: false },
  axes: [{ show: false }, { show: false }],
  series: [
    {},
    { stroke: color, fill: `${color}20`, width: 1.5 },
  ],
};
```

**Step 2:** Remove recharts from package.json:
```bash
cd apps/orthic-dashboard && pnpm remove recharts
```

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/metrics/ \
  apps/orthic-dashboard/package.json \
  pnpm-lock.yaml
git commit -m "refactor(dashboard): replace recharts sparklines with uPlot, remove recharts"
```

---

### Task 14: React.memo for list items + fix index keys

**Files:**
- Modify: Multiple page and component files (see list below)

**Step 1: Add React.memo to list item components.** Identify card/row components rendered in lists and wrap with `React.memo`:

Look for components rendered inside `.map()` calls in:
- Provider cards in Providers.tsx
- Route cards in Routes.tsx
- API key cards in ApiKeys.tsx
- Alert cards in Alerts.tsx
- Webhook cards in Webhooks.tsx
- DashboardCard in DashboardList.tsx (components)

Wrap each with `React.memo()` or `memo()` import from React.

**Step 2: Fix index-based keys in data lists.** In files using `key={i}` or `key={idx}` on data items (not skeleton loaders), replace with unique item IDs:

- AuditLog.tsx:154 → `key={entry.id}`
- Users.tsx:270 → `key={user.id}`
- ApiKeys.tsx:157 → `key={apiKey.id}`
- Logs.tsx:179 → `key={log.id}`
- Webhooks.tsx:357 → `key={webhook.id}`

Keep `key={i}` for skeleton/placeholder arrays (those are fine).

**Step 3: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/ \
  apps/orthic-dashboard/src/components/
git commit -m "perf(dashboard): add React.memo to list items, fix index-based keys"
```

---

### Task 15: Final verification

**Step 1:** Run TypeScript check:
```bash
cd apps/orthic-dashboard && npx tsc --noEmit
```

**Step 2:** Run Rust tests:
```bash
/Users/phj/.cargo/bin/cargo test --workspace
```

**Step 3:** Check for remaining hardcoded strings:
```bash
grep -rn ">[A-Z][a-z]" apps/orthic-dashboard/src/ --include="*.tsx" | grep -v "t(" | grep -v "className" | grep -v "import " | grep -v "//" | grep -v "console\." | grep -v "const " | grep -v "export " | grep -v "interface " | head -20
```

**Step 4:** Check for remaining alert() calls:
```bash
grep -rn "alert(" apps/orthic-dashboard/src/ --include="*.tsx" --include="*.ts" | grep -v "//"
```

**Step 5:** Check for remaining `as any`:
```bash
grep -rn "as any" apps/orthic-dashboard/src/ --include="*.tsx" --include="*.ts"
```

---

## Summary

```
Phase 1 — P0 Urgent Fixes (Tasks 1-4):
├── Task 1: stores/dashboard.ts 13 toast messages → i18n
├── Task 2: api/client.ts errors → i18n + Chinese comments → English
├── Task 3: Webhooks + Users hardcoded messages → i18n
└── Task 4: alert() → toast.error() + remove dead AlertModal

Phase 2 — P1 i18n Sweep (Tasks 5-9):
├── Task 5: UPlotChart legend + loading + no data
├── Task 6: Trace components + UPlotChartWrapper + DropZone
├── Task 7: Metrics demo mode + misc remaining
├── Task 8: ProviderCreate PROVIDER_CONFIGS labels
└── Task 9: PanelOptionsSidebar unit selector

Phase 3 — P1 Code Cleanup (Task 10):
└── Task 10: Dead links + void hacks + @ts-expect-error

Phase 4 — P2 Refactoring (Tasks 11-14):
├── Task 11: Extract shared RouteConfigForm
├── Task 12: Split CostsTab into sub-components
├── Task 13: Replace recharts with uPlot sparklines
└── Task 14: React.memo + fix index keys

Task 15: Final verification
```
