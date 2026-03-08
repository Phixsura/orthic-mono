# Safety + UX + i18n Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Add confirmation dialogs for dangerous operations, enhance Modal accessibility, fix form submission UX, responsive grids, and complete i18n for remaining pages.

**Architecture:** Phase 1 adds ConfirmDialog to key rotation/config activation and enhances Modal.tsx with Escape/focus-trap/scroll-lock. Phase 2 converts forms to onSubmit, fixes responsive grids, and misc UX. Phase 3 adds i18n to remaining pages.

**Tech Stack:** React (TypeScript), TanStack Query, react-i18next, Tailwind CSS

---

## Phase 1 — Safety

### Task 1: Add confirmation dialogs for API Key rotation and Config activation

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/ApiKeys.tsx`
- Modify: `apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteEdit.tsx`

**Step 1: ApiKeys.tsx — Add rotation confirmation**

Import `ConfirmDialog` from `@/components/ui/Modal` (it's already exported there). Add state:

```tsx
const [rotateConfirmId, setRotateConfirmId] = useState<string | null>(null);
```

Find the rotate button (around line 214) that calls `rotateMutation.mutate(key.id)` directly. Change it to `setRotateConfirmId(key.id)`.

Add the ConfirmDialog at the end of the JSX (before closing fragment):

```tsx
<ConfirmDialog
  isOpen={!!rotateConfirmId}
  onClose={() => setRotateConfirmId(null)}
  onConfirm={() => {
    if (rotateConfirmId) rotateMutation.mutate(rotateConfirmId);
    setRotateConfirmId(null);
  }}
  title="Rotate API Key"
  message="This will immediately invalidate the current key. Any integrations using this key will stop working. Are you sure?"
  confirmText="Rotate Key"
  variant="danger"
  isLoading={rotateMutation.isPending}
/>
```

**Step 2: gateway/ApiKeysContent.tsx — Same pattern for rotation**

Same approach as Step 1. Find `rotateMutation.mutate(key.id)` (~line 208), replace with state-driven confirmation.

**Step 3: Routes.tsx — Add config activation confirmation**

Add state: `const [activateConfirmConfig, setActivateConfirmConfig] = useState<{routeId: string, configId: string} | null>(null);`

Find `activateConfigMutation.mutate(...)` (~line 547), change to set state. Add ConfirmDialog with variant "warning":

```tsx
<ConfirmDialog
  isOpen={!!activateConfirmConfig}
  onClose={() => setActivateConfirmConfig(null)}
  onConfirm={() => {
    if (activateConfirmConfig) activateConfigMutation.mutate(activateConfirmConfig);
    setActivateConfirmConfig(null);
  }}
  title="Activate Configuration"
  message="This will change the active configuration for live traffic routing. Are you sure?"
  confirmText="Activate"
  variant="warning"
  isLoading={activateConfigMutation.isPending}
/>
```

**Step 4: RouteEdit.tsx — Same pattern for config activation**

Find `activateConfigMutation.mutate(config.id)` (~line 619), replace with confirmation.

**Step 5: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/ApiKeys.tsx \
  apps/orthic-dashboard/src/pages/gateway/ApiKeysContent.tsx \
  apps/orthic-dashboard/src/pages/Routes.tsx \
  apps/orthic-dashboard/src/pages/RouteEdit.tsx
git commit -m "fix(dashboard): add confirmation dialogs for API key rotation and config activation"
```

---

### Task 2: Enhance Modal.tsx with Escape key, focus trap, and scroll lock

**Files:**
- Modify: `apps/orthic-dashboard/src/components/ui/Modal.tsx`

**Step 1: Add Escape key handler**

In the `Modal` component, add a `useEffect` that listens for Escape:

```tsx
useEffect(() => {
  const handleEscape = (e: KeyboardEvent) => {
    if (e.key === 'Escape') onClose();
  };
  if (isOpen) {
    document.addEventListener('keydown', handleEscape);
    return () => document.removeEventListener('keydown', handleEscape);
  }
}, [isOpen, onClose]);
```

**Step 2: Add body scroll lock**

```tsx
useEffect(() => {
  if (isOpen) {
    const originalOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => { document.body.style.overflow = originalOverflow; };
  }
}, [isOpen]);
```

**Step 3: Add focus trap**

Add a ref to the modal container. On open, focus the first focusable element. On Tab at last element, loop to first. On Shift+Tab at first, loop to last:

```tsx
const modalRef = useRef<HTMLDivElement>(null);

useEffect(() => {
  if (!isOpen || !modalRef.current) return;

  const modal = modalRef.current;
  const focusableSelector = 'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';
  const focusableElements = modal.querySelectorAll<HTMLElement>(focusableSelector);
  if (focusableElements.length > 0) focusableElements[0].focus();

  const handleTab = (e: KeyboardEvent) => {
    if (e.key !== 'Tab') return;
    const focusable = modal.querySelectorAll<HTMLElement>(focusableSelector);
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  };

  document.addEventListener('keydown', handleTab);
  return () => document.removeEventListener('keydown', handleTab);
}, [isOpen]);
```

Add `ref={modalRef}` to the modal content div.

**Step 4: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/components/ui/Modal.tsx
git commit -m "fix(dashboard): add Escape key, focus trap, and scroll lock to Modal component"
```

---

## Phase 2 — Usability

### Task 3: Convert 7 forms to use form onSubmit for Enter key support

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/RouteCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeyCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeyEdit.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ProviderCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Alerts.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Webhooks.tsx`

**Step 1: For each file, apply this pattern:**

Find the outermost container `<div>` that wraps the form content and the submit `<Button onClick={handleSubmit}>`.

1. Wrap the form area in `<form onSubmit={handleFormSubmit}>` (not the entire page — just the form section)
2. Change `<Button onClick={handleSubmit}>` to `<Button type="submit">`
3. Add a new handler:
```tsx
const handleFormSubmit = (e: React.FormEvent) => {
  e.preventDefault();
  handleSubmit();
};
```

IMPORTANT: Don't wrap the ENTIRE page in a form — only the section containing the form inputs and submit button. If the page has a back button or other non-form buttons outside the form, they should stay outside.

**Step 2: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/RouteCreate.tsx \
  apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx \
  apps/orthic-dashboard/src/pages/ApiKeyCreate.tsx \
  apps/orthic-dashboard/src/pages/ApiKeyEdit.tsx \
  apps/orthic-dashboard/src/pages/ProviderCreate.tsx \
  apps/orthic-dashboard/src/pages/Alerts.tsx \
  apps/orthic-dashboard/src/pages/Webhooks.tsx
git commit -m "fix(dashboard): convert forms to use onSubmit for Enter key submission support"
```

---

### Task 4: Fix responsive grids and misc UX issues

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Gateway.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/OverviewTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/SessionDetail.tsx`

**Step 1: Fix Gateway.tsx grid**

Find `grid-cols-3` (~line 117) and change to `grid-cols-1 sm:grid-cols-2 lg:grid-cols-3`.

Also find the settings gear button (~line 109) that has no onClick. Either:
- Add `onClick={() => navigate('/settings')}` (if `useNavigate` is already imported)
- Or remove the button entirely if it serves no purpose

**Step 2: Fix RouteCreate.tsx and RouteVersionCreate.tsx grids**

Find `grid-cols-4` for guardrail toggles (~line 1090 in RouteCreate, ~line 1153 in RouteVersionCreate). Change to `grid-cols-2 lg:grid-cols-4`.

**Step 3: Fix OverviewTab.tsx Chinese fallbacks**

Find:
- Line ~376: `t('metrics.requestMetrics', '请求指标')` → change to `t('metrics.requestMetrics', 'Request Metrics')`
- Line ~466: `t('metrics.costMetrics', '费用指标')` → change to `t('metrics.costMetrics', 'Cost Metrics')`

**Step 4: Fix SessionDetail.tsx loading state**

Replace plain text "Loading session..." with a proper skeleton:
```tsx
if (isLoading) {
  return (
    <div className="space-y-6 p-6">
      <div className="h-8 w-48 bg-slate-200 rounded animate-pulse" />
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {Array.from({ length: 6 }).map((_, i) => (
          <div key={i} className="h-24 bg-slate-200 rounded-xl animate-pulse" />
        ))}
      </div>
      <div className="h-96 bg-slate-200 rounded-xl animate-pulse" />
    </div>
  );
}
```

**Step 5: Verify and commit**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

```bash
git add apps/orthic-dashboard/src/pages/Gateway.tsx \
  apps/orthic-dashboard/src/pages/RouteCreate.tsx \
  apps/orthic-dashboard/src/pages/RouteVersionCreate.tsx \
  apps/orthic-dashboard/src/pages/metrics/OverviewTab.tsx \
  apps/orthic-dashboard/src/pages/SessionDetail.tsx
git commit -m "fix(dashboard): responsive grids, skeleton loading, and misc UX fixes"
```

---

## Phase 3 — i18n Long Tail

### Task 5: i18n for Sessions.tsx and SessionDetail.tsx

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Sessions.tsx`
- Modify: `apps/orthic-dashboard/src/pages/SessionDetail.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

Add `useTranslation` and replace ALL hardcoded strings with `t()` calls. Covers table headers, search placeholders, filter labels, stat card labels, empty states, loading text. Add keys under `sessions` namespace.

---

### Task 6: i18n for Register.tsx and ForgotPassword.tsx

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Register.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ForgotPassword.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

Add `useTranslation` and replace all hardcoded auth flow strings. Add keys under `auth` namespace.

---

### Task 7: i18n for ApiKeyCreate.tsx and ApiKeyEdit.tsx

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/ApiKeyCreate.tsx`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeyEdit.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

Add `useTranslation` and replace all hardcoded strings. Add keys under `apiKeys` namespace.

---

### Task 8: i18n for ApiKeys.tsx hardcoded English

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/ApiKeys.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

Replace ~30 hardcoded English strings (toast messages, table headers, button labels, empty state text, modal titles) with `t()`.

---

### Task 9: i18n for ErrorsTab.tsx, ProvidersTab.tsx, KeysTab.tsx

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/metrics/ErrorsTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/ProvidersTab.tsx`
- Modify: `apps/orthic-dashboard/src/pages/metrics/KeysTab.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

Replace hardcoded English metric labels, chart subtitles, empty state messages. Add keys under `errors`, `providers`, `keys` namespaces.

---

### Task 10: i18n for Alerts.tsx, Logs.tsx, Routes.tsx, RouteEdit.tsx remaining strings

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Alerts.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Logs.tsx`
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx`
- Modify: `apps/orthic-dashboard/src/pages/RouteEdit.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

Replace remaining hardcoded English strings: ALERT_METRICS labels, "selected"/"Compare"/"View details" in Logs, "Activate" buttons, toast messages.

---

### Task 11: Final verification

**Step 1:** `grep -rn "console\.\(log\|error\|warn\)" apps/orthic-dashboard/src/ --include="*.tsx" --include="*.ts" | grep -v node_modules | grep -v "\.test\."`
Expected: Only Sidebar, BuiltInDashboards, auth store.

**Step 2:** `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 3:** `/Users/phj/.cargo/bin/cargo test --workspace`

---

## Summary

```
Phase 1 — Safety (Tasks 1-2):
├── Task 1: ConfirmDialog for key rotation + config activation (4 files)
└── Task 2: Modal.tsx Escape + focus trap + scroll lock

Phase 2 — Usability (Tasks 3-4):
├── Task 3: 7 forms → onSubmit for Enter key
└── Task 4: Responsive grids + skeleton loading + misc fixes

Phase 3 — i18n Long Tail (Tasks 5-10):
├── Task 5: Sessions + SessionDetail
├── Task 6: Register + ForgotPassword
├── Task 7: ApiKeyCreate + ApiKeyEdit
├── Task 8: ApiKeys.tsx hardcoded English
├── Task 9: ErrorsTab + ProvidersTab + KeysTab
└── Task 10: Alerts + Logs + Routes + RouteEdit

Task 11: Final verification
```
