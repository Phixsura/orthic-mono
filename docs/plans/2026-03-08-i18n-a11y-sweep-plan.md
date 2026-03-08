# i18n Sweep + a11y Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Eliminate all remaining hardcoded English strings (508) and fix all accessibility gaps (66 icon buttons, 3 tab bars, semantic HTML) to make the dashboard fully i18n-ready and WCAG-compliant.

**Architecture:** Phase 1 adds i18n to the largest files and zero-i18n pages/components. Phase 2 sweeps remaining hardcoded strings in partially-i18n'd files. Phase 3 adds a11y attributes (title/aria-label on icon buttons, ARIA roles on tabs, semantic button elements).

**Tech Stack:** React (TypeScript), react-i18next, Tailwind CSS

---

## Phase 1 — i18n Big Files + Zero-i18n Pages

### Task 1: i18n for RouteCreate.tsx (~113 strings)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/RouteCreate.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** The file already imports `useTranslation`. Find ALL remaining hardcoded English strings — form labels, section headers, placeholders, button text, toast messages, select options, descriptions, help text, error messages. Replace each with `t('routes.keyName')`.

Key areas to check:
- Section headers: "Basic Information", "Routing Strategy", "Targets", "Guardrails", "Smart Optimizations", "Rate Limiting", "Prompt Engineering"
- Form labels: "Route Name", "Description", "Provider", "Model", "Weight", "Max Tokens", etc.
- Button labels: "Add Target", "Remove", "Distribute Evenly", "Add Intent Rule", "Create Route", "Cancel"
- Placeholders: "e.g., finance-bot", "Enter description...", "Select a provider..."
- Select options: strategy names, guardrail names
- Toast messages and error text
- Help/description text under inputs

Add all keys to `routes` namespace in en.json and zh.json.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/RouteCreate.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): complete i18n for RouteCreate page"
```

---

### Task 2: i18n for RouteVersionCreate.tsx (~70 strings)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Same pattern as Task 1. This file mirrors RouteCreate closely — reuse the same i18n keys where possible under `routes` namespace. Additional keys for version-specific text ("Create New Version", "Copy from version", version bump selectors).

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): complete i18n for RouteVersionCreate page"
```

---

### Task 3: i18n for Providers.tsx and ProviderEdit.tsx

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ProviderEdit.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Add `import { useTranslation } from 'react-i18next'` and `const { t } = useTranslation()` to both files. Replace all ~49 hardcoded strings. Use `providers` namespace. Covers: page titles, table headers, button labels, toast messages, empty states, search placeholder, status badges, modal content, form labels.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Providers.tsx \
  apps/orthic-dashboard/src/pages/ProviderEdit.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): add i18n to Providers and ProviderEdit pages"
```

---

### Task 4: i18n for gateway sub-pages (ProvidersContent, ApiKeysContent)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Add `useTranslation` to both. Replace ~39 hardcoded strings. Use `gateway` namespace (check what already exists). Covers: table headers, button labels, status badges, toast messages, empty states, search placeholders.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx \
  apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): add i18n to gateway ProvidersContent and ApiKeysContent"
```

---

### Task 5: i18n for Playground pages (RealRequest, SyntheticTraffic)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/playground/RealRequest.tsx`
- Modify: `apps/orthic-dashboard/src/pages/playground/SyntheticTraffic.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Add `useTranslation` to both. Replace ~36 hardcoded strings. Use `playground` namespace. Covers: form labels, button text, placeholders, section headers, scenario descriptions, status text.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/playground/RealRequest.tsx \
  apps/orthic-dashboard/src/pages/playground/SyntheticTraffic.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): add i18n to Playground pages"
```

---

### Task 6: i18n for components (TraceComparison, PanelConfigModal, CreateWorkspaceDialog, etc.)

**Files:**
- Modify: `apps/orthic-dashboard/src/components/trace/TraceComparison.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/PanelConfigModal.tsx`
- Modify: `apps/orthic-dashboard/src/components/layout/CreateWorkspaceDialog.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/QueryBuilder.tsx`
- Modify: `apps/orthic-dashboard/src/components/trace/SessionTimeline.tsx`
- Modify: `apps/orthic-dashboard/src/components/layout/HeaderWorkspaceSelector.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/DashboardList.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/AddPanelModal.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** Add `useTranslation` to each component. Replace ~64 hardcoded strings. Use appropriate namespaces: `trace.*`, `dashboard.*`, `workspace.*`. Covers: column headers, labels, button text, empty states, modal titles, form labels.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/trace/TraceComparison.tsx \
  apps/orthic-dashboard/src/components/dashboard/PanelConfigModal.tsx \
  apps/orthic-dashboard/src/components/layout/CreateWorkspaceDialog.tsx \
  apps/orthic-dashboard/src/components/dashboard/QueryBuilder.tsx \
  apps/orthic-dashboard/src/components/trace/SessionTimeline.tsx \
  apps/orthic-dashboard/src/components/layout/HeaderWorkspaceSelector.tsx \
  apps/orthic-dashboard/src/components/dashboard/DashboardList.tsx \
  apps/orthic-dashboard/src/components/dashboard/AddPanelModal.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): add i18n to 8 components (trace, dashboard, layout)"
```

---

## Phase 2 — i18n Sweep (Partially-i18n'd Files)

### Task 7: i18n sweep for ProviderCreate, Metrics, RoutesContent, CostsTab, Login

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/ProviderCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Metrics.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Login.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:** These files already have `useTranslation` but have remaining hardcoded strings. Grep each file for quoted strings not wrapped in `t()`. Replace remaining ~55 strings.

- ProviderCreate.tsx: ~21 remaining (form labels, descriptions)
- Metrics.tsx: ~14 remaining (tab labels, section headers)
- RoutesContent.tsx: ~10 remaining (strategy descriptions, labels)
- CostsTab.tsx: ~6 remaining (chart labels)
- Login.tsx: ~4 remaining ("Orthic AI", "Enterprise Gateway" branding — still needs i18n for localized branding)

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/ProviderCreate.tsx \
  apps/orthic-dashboard/src/pages/Metrics.tsx \
  apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx \
  apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx \
  apps/orthic-dashboard/src/pages/Login.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): sweep remaining hardcoded strings in partially-i18n'd files"
```

---

### Task 8: i18n for GlobalFilters, Sidebar fallback, zh.json missing key

**Files:**
- Modify: `apps/orthic-dashboard/src/components/GlobalFilters.tsx`
- Modify: `apps/orthic-dashboard/src/components/layout/Sidebar.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1:**
- GlobalFilters.tsx: Add `useTranslation`, replace ~17 hardcoded filter labels and button text with `t('filters.*')`.
- Sidebar.tsx: Change `'User'` fallback to `t('common.user')`.
- zh.json: Add missing `nav.sessions` key.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/GlobalFilters.tsx \
  apps/orthic-dashboard/src/components/layout/Sidebar.tsx \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): i18n for GlobalFilters, Sidebar fallback, zh.json missing key"
```

---

## Phase 3 — Accessibility (a11y)

### Task 9: Add title/aria-label to all icon-only buttons (pages)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/MetricsExplorer/MetricsExplorerPage.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/RoutesTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/CostsTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ProviderEdit.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ProvidersContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/RoutesContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/playground/RealRequest.tsx`
- Modify: `apps/orthic-dashboard/src/pages/playground/SyntheticTraffic.tsx`

**Step 1:** Find all `<button>` elements that contain only an icon (e.g., `<button ...><Trash2 className="h-4 w-4" /></button>`) and add `title={t('common.actionName')}` using the appropriate i18n key. Common patterns:
- Trash2 icon → `title={t('common.delete')}`
- Edit/Edit2 icon → `title={t('common.edit')}`
- Copy icon → `title={t('common.copy')}`
- X icon → `title={t('common.close')}`
- Settings/Cog icon → `title={t('common.settings')}`
- Plus icon → `title={t('common.add')}`
- ChevronLeft/Right → `title={t('common.previous')}` / `title={t('common.next')}`
- Refresh/RotateCw → `title={t('common.refresh')}`
- Eye/EyeOff → `title={t('common.show')}` / `title={t('common.hide')}`
- MoreVertical/MoreHorizontal → `title={t('common.moreOptions')}`

Add any new `common.*` keys to en.json and zh.json.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/ \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): add accessible labels to icon-only buttons in pages"
```

---

### Task 10: Add title/aria-label to icon-only buttons (components + custom dashboards)

**Files:**
- Modify: `apps/orthic-dashboard/src/components/ui/Modal.tsx`
- Modify: `apps/orthic-dashboard/src/components/TimeRangePicker.tsx`
- Modify: `apps/orthic-dashboard/src/components/TimeRangeSelector.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/AddPanelModal.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/PanelConfigModal.tsx`
- Modify: `apps/orthic-dashboard/src/components/dashboard/QueryBuilder.tsx`
- Modify: `apps/orthic-dashboard/src/components/layout/CreateWorkspaceDialog.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/DashboardView.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/DashboardViewGrid.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/components/PanelRow.tsx`
- Modify: Various Custom dashboard dialog components

**Step 1:** Same pattern as Task 9, but for components and custom dashboard pages. Focus on:
- Modal.tsx close button (line 119)
- TimeRangePicker navigation buttons
- Dashboard panel action buttons (edit, delete, clone, drag)
- Dialog close/submit buttons

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/ \
  apps/orthic-dashboard/src/pages/metrics/Custom/ \
  apps/orthic-dashboard/src/i18n/locales/en.json \
  apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): add accessible labels to icon-only buttons in components"
```

---

### Task 11: ARIA tab roles + semantic HTML + type fixes

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Settings.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/RoutesTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/components/ExportDialog.tsx`
- Modify: `apps/orthic-dashboard/src/pages/playground/SyntheticTraffic.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/Custom/DashboardList.tsx` (or `components/dashboard/DashboardList.tsx`)

**Step 1: Add ARIA tab roles** to the 3 custom tab implementations:

For each tab bar, apply this pattern:
```tsx
<div role="tablist" className="flex ...">
  <button
    role="tab"
    aria-selected={activeTab === 'tabName'}
    onClick={() => setActiveTab('tabName')}
    className={...}
  >
    Tab Label
  </button>
</div>
<div role="tabpanel">
  {/* tab content */}
</div>
```

**Step 2: Fix SyntheticTraffic.tsx semantic HTML**

Change scenario cards from `<div onClick={...} className="cursor-pointer">` to `<button className="text-left w-full">` for keyboard accessibility.

**Step 3: Fix `as any` type casts**

In DashboardList.tsx (~line 290 and 272), replace `(dashboard as any).elements` with proper type assertion or type guard.

**Step 4: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Settings.tsx \
  apps/orthic-dashboard/src/pages/metrics/RoutesTab.tsx \
  apps/orthic-dashboard/src/pages/metrics/Custom/components/ExportDialog.tsx \
  apps/orthic-dashboard/src/pages/playground/SyntheticTraffic.tsx \
  apps/orthic-dashboard/src/pages/metrics/Custom/DashboardList.tsx \
  apps/orthic-dashboard/src/components/dashboard/DashboardList.tsx
git commit -m "fix(dashboard): add ARIA tab roles, semantic buttons, fix type casts"
```

---

### Task 12: Final verification

**Step 1:** Check for remaining hardcoded English strings:
```bash
grep -rn ">[A-Z][a-z]" apps/orthic-dashboard/src/pages/ --include="*.tsx" | grep -v "t(" | grep -v "className" | grep -v "import " | grep -v "//" | grep -v "key=" | grep -v "icon=" | head -30
```

**Step 2:** `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 3:** `/Users/phj/.cargo/bin/cargo test --workspace`

---

## Summary

```
Phase 1 — i18n Big Files + Zero-i18n (Tasks 1-6):
├── Task 1: RouteCreate.tsx (~113 strings)
├── Task 2: RouteVersionCreate.tsx (~70 strings)
├── Task 3: Providers.tsx + ProviderEdit.tsx (~49 strings)
├── Task 4: ProvidersContent + ApiKeysContent (~39 strings)
├── Task 5: RealRequest + SyntheticTraffic (~36 strings)
└── Task 6: 8 components (~64 strings)

Phase 2 — i18n Sweep (Tasks 7-8):
├── Task 7: ProviderCreate + Metrics + RoutesContent + CostsTab + Login (~55 strings)
└── Task 8: GlobalFilters + Sidebar + zh.json key (~19 strings)

Phase 3 — a11y (Tasks 9-11):
├── Task 9: Icon button labels in pages (~40 buttons)
├── Task 10: Icon button labels in components (~26 buttons)
└── Task 11: ARIA tabs + semantic HTML + type fixes

Task 12: Final verification
```
