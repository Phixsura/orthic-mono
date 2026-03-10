# Round 8: Production Stability Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Harden the Orthic dashboard for production: auth resilience, error containment, form validation, accessibility, and cleanup.

**Architecture:** Interceptor-based token refresh with queue lock; top-level + public route ErrorBoundary; htmlFor/id association on shared Input components; role="alert" on error surfaces.

**Tech Stack:** React 18, TypeScript, Axios, Zustand, React Query, react-i18next

---

### Task 1: Token Refresh on 401 (P0)

**Files:**
- Modify: `apps/orthic-dashboard/src/api/client.ts:52-96`

**Context:** Currently, 401 → immediate `logout()`. Users lose unsaved work. We need to attempt `refreshAuth()` first, with a lock to prevent concurrent refresh attempts.

**Step 1: Implement the refresh interceptor**

Add module-scope variables above `createClient()` and rewrite the 401 handler:

```typescript
// Module-scope refresh lock
let refreshPromise: Promise<boolean> | null = null;

// Auth endpoints that should NOT trigger refresh
const AUTH_PATHS = ['/auth/login', '/auth/refresh', '/auth/register', '/auth/forgot-password'];
```

In the 401 branch of the response interceptor, replace the current code (`useAuthStore.getState().logout()`) with:

```typescript
if (status === 401) {
  const originalRequest = error.config;
  // Don't retry auth endpoints
  if (originalRequest && AUTH_PATHS.some(p => originalRequest.url?.includes(p))) {
    return Promise.reject(error);
  }

  // Attempt token refresh (with lock to prevent concurrent refreshes)
  if (!refreshPromise) {
    refreshPromise = useAuthStore.getState().refreshAuth().finally(() => {
      refreshPromise = null;
    });
  }

  try {
    const success = await refreshPromise;
    if (success && originalRequest) {
      // Retry with new token
      const newToken = useAuthStore.getState().accessToken;
      originalRequest.headers.Authorization = `Bearer ${newToken}`;
      return axios(originalRequest);
    }
  } catch {
    // Refresh failed
  }

  // Refresh failed or no config to retry
  useAuthStore.getState().logout();
  return Promise.reject(error);
}
```

Add `import axios from 'axios'` is already present at the top.

**Step 2: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: 0 errors

**Step 3: Commit**

```
fix(dashboard): attempt token refresh before logout on 401
```

---

### Task 2: Login Post-Auth Data Loading (P1)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Login.tsx:52-60,74-78`

**Context:** After login, only orgs are fetched — not workspaces. The `initialize()` method already fetches user + orgs + workspaces. Replace the manual fetch with `initialize()`.

**Step 1: Replace manual org fetch with initialize()**

In `handleLogin` (around line 52-60), replace:
```typescript
const authResponse = response as AuthResponse;
setAuth(authResponse);

// Fetch organizations after login
const orgs = await authApi.getOrganizations();
useAuthStore.getState().setOrganizations(orgs);
```

With:
```typescript
const authResponse = response as AuthResponse;
setAuth(authResponse);

// Load user, orgs, and workspaces
await useAuthStore.getState().initialize();
```

Do the same in `handleMfaVerify` (around line 74-78), replace:
```typescript
setAuth(response);

const orgs = await authApi.getOrganizations();
useAuthStore.getState().setOrganizations(orgs);
```

With:
```typescript
setAuth(response);
await useAuthStore.getState().initialize();
```

**Step 2: Remove unused imports**

Remove `Organization` and `Workspace` from the auth import if no longer used. Remove `authApi` import if only `authApi.login` and `authApi.verifyMfa` remain (check — `authApi.login` is still used at line 43, `authApi.verifyMfa` at line 74, so keep `authApi`).

**Step 3: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: 0 errors

**Step 4: Commit**

```
fix(dashboard): load workspaces after login via initialize()
```

---

### Task 3: Top-Level ErrorBoundary (P1)

**Files:**
- Modify: `apps/orthic-dashboard/src/components/ErrorBoundary.tsx`
- Modify: `apps/orthic-dashboard/src/main.tsx:23-44`

**Context:** ErrorBoundary only wraps `<Outlet />`. Login crash or Layout crash = white screen.

**Step 1: Add optional props to ErrorBoundary**

Extend the Props interface and add a "Go to Dashboard" link:

```typescript
interface Props {
  children: ReactNode;
  fullScreen?: boolean;  // For root-level boundary
}
```

In `render()`, change the outer div height based on `fullScreen`:
```typescript
<div className={`flex ${this.props.fullScreen ? 'h-screen' : 'h-64'} flex-col items-center justify-center gap-4 text-center`}>
```

After the "Try Again" button, add:
```html
<a
  href="/"
  className="text-sm text-slate-500 hover:text-indigo-600"
>
  {i18n.t('errorBoundary.goHome')}
</a>
```

Add i18n key `errorBoundary.goHome: "Go to Dashboard"` in `src/i18n/locales/en.json`.

**Step 2: Wrap App in main.tsx**

In `main.tsx`, import ErrorBoundary and wrap `<App />`:

```typescript
import { ErrorBoundary } from './components/ErrorBoundary';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ErrorBoundary fullScreen>
      <QueryClientProvider client={queryClient}>
        <BrowserRouter>
          <App />
          <Toaster ... />
        </BrowserRouter>
      </QueryClientProvider>
    </ErrorBoundary>
  </React.StrictMode>
);
```

**Step 3: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 4: Commit**

```
fix(dashboard): add top-level ErrorBoundary with fullScreen mode
```

---

### Task 4: Usage API Error Surfacing (P1)

**Files:**
- Modify: `apps/orthic-dashboard/src/api/console.ts:483-497,547-549`

**Context:** `usageApi.getOverview` and `usageApi.getTimeseries` catch all errors and return empty data. Users can't tell "no traffic" from "API down".

**Step 1: Remove silent error swallowing**

In `getOverview` (around line 483-497), remove the entire `catch` block. Let the error propagate to React Query which will surface it via `isError` in the component.

In `getTimeseries` (around line 547-549), remove the `catch` block. Also remove the surrounding `try {`.

Similarly check `getByRoute`, `getByProvider`, `getByModel`, `getByKey` — if they follow the same pattern, remove their catch blocks too.

**Step 2: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 3: Commit**

```
fix(dashboard): let usage API errors propagate to React Query
```

---

### Task 5: Provider Create + Route Edit Validation (P1)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx:772-783`
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx:197-206`

**Context:** Provider create submits without validation. Route edit can submit empty name.

**Step 1: Add Provider create validation**

In the submit handler (line 772-783), before `createMutation.mutate(formData)`, add:

```typescript
} else {
  // Validate required fields
  if (!formData.name?.trim()) {
    toast.error(t('providers.nameRequired'));
    return;
  }
  if (!formData.api_key?.trim()) {
    toast.error(t('providers.apiKeyRequired'));
    return;
  }
  createMutation.mutate(formData);
}
```

Add i18n keys in en.json:
- `providers.nameRequired: "Provider name is required"`
- `providers.apiKeyRequired: "API key is required"`

**Step 2: Add Route edit name validation**

In `handleUpdateRoute` (line 197-206), after `if (!selectedRoute) return;`, add:

```typescript
if (!routeForm.name.trim()) {
  toast.error(t('routes.nameRequired'));
  return;
}
```

Add i18n key: `routes.nameRequired: "Route name is required"`

**Step 3: Add Webhook URL format validation (P2)**

In `handleSubmit` (Webhooks.tsx:242-246), after the existing `!formUrl.trim()` check, add a URL format check:

```typescript
if (!formName.trim() || !formUrl.trim() || formEvents.length === 0) {
  toast.error(t('webhooks.validationError'));
  return;
}
try {
  new URL(formUrl);
} catch {
  toast.error(t('webhooks.invalidUrl'));
  return;
}
```

Add i18n key: `webhooks.invalidUrl: "Please enter a valid URL (e.g., https://example.com/webhook)"`

**Step 4: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 5: Commit**

```
fix(dashboard): add client-side validation to Provider create, Route edit, Webhook URL
```

---

### Task 6: Input Label Association (P1)

**Files:**
- Modify: `apps/orthic-dashboard/src/components/ui/Input.tsx`

**Context:** `<label>` elements are not connected to their `<input>` via `htmlFor`/`id`. This affects every form in the app. Screen readers cannot associate labels with fields.

**Step 1: Add useId to Input component**

Import `useId` from React. In the Input component body:

```typescript
const Input = forwardRef<HTMLInputElement, InputProps>(
  ({ className, label, error, hint, leftIcon, rightIcon, id: externalId, ...props }, ref) => {
    const generatedId = useId();
    const inputId = externalId || generatedId;

    return (
      <div className="w-full">
        {label && (
          <label htmlFor={inputId} className="mb-1.5 block text-sm font-medium text-slate-700">{label}</label>
        )}
        <div className="relative">
          ...
          <input
            ref={ref}
            id={inputId}
            ...
          />
```

**Step 2: Same for Textarea**

```typescript
const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ className, label, error, hint, id: externalId, ...props }, ref) => {
    const generatedId = useId();
    const textareaId = externalId || generatedId;

    return (
      <div className="w-full">
        {label && (
          <label htmlFor={textareaId} className="mb-1.5 block text-sm font-medium text-slate-700">{label}</label>
        )}
        <textarea
          ref={ref}
          id={textareaId}
          ...
```

**Step 3: Same for Select**

```typescript
const Select = forwardRef<HTMLSelectElement, SelectProps>(
  ({ className, label, error, hint, options, id: externalId, ...props }, ref) => {
    const generatedId = useId();
    const selectId = externalId || generatedId;

    return (
      <div className="w-full">
        {label && (
          <label htmlFor={selectId} className="mb-1.5 block text-sm font-medium text-slate-700">{label}</label>
        )}
        <select
          ref={ref}
          id={selectId}
          ...
```

**Step 4: Add role="alert" to error messages**

In all three components, change the error `<p>` to include `role="alert"`:

```typescript
{error && (
  <p role="alert" className="mt-1.5 flex items-center gap-1 text-sm text-rose-600">
    <AlertCircle className="h-4 w-4" />
    {error}
  </p>
)}
```

**Step 5: Update import**

Add `useId` to the React import:
```typescript
import { forwardRef, useId, InputHTMLAttributes, TextareaHTMLAttributes, SelectHTMLAttributes } from 'react';
```

**Step 6: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 7: Commit**

```
fix(dashboard): associate labels with inputs via htmlFor/id, add role="alert" to errors
```

---

### Task 7: Search Input + Error Banner Accessibility (P1)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx:237-243`
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx:334-340`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeys.tsx:108-114`
- Modify: `apps/orthic-dashboard/src/pages/Users.tsx:208-214`
- Modify: `apps/orthic-dashboard/src/pages/Webhooks.tsx:288-294`
- Modify: `apps/orthic-dashboard/src/pages/Login.tsx:172-176`
- Modify: `apps/orthic-dashboard/src/pages/Register.tsx:111-116`

**Context:** Search inputs have no accessible label. Error messages have no `role="alert"`.

**Step 1: Add aria-label to all search inputs**

For each search `<input>` listed above, add `aria-label={t('common.search')}`. Example for Routes.tsx:

```html
<input
  type="text"
  aria-label={t('common.search')}
  placeholder={t('routes.searchRoutes')}
  ...
/>
```

Do the same for all 5 search inputs.

**Step 2: Add role="alert" to error banners**

For each error banner in list pages (Routes.tsx:250-254, Providers.tsx:431-435, ApiKeys.tsx:121-125, Users.tsx:232-236), add `role="alert"` to the error div:

```html
<div role="alert" className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
```

**Step 3: Add role="alert" to Login/Register error messages**

Login.tsx:172-176:
```html
<div role="alert" className="mb-4 flex items-center gap-2 rounded-lg bg-error-50 p-3 text-sm text-error-600 border border-error-100">
```

Register.tsx:111-116:
```html
<div role="alert" className="mb-4 flex items-center gap-2 rounded-lg bg-error-50 p-3 text-sm text-error-600 ...">
```

**Step 4: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 5: Commit**

```
fix(dashboard): add aria-label to search inputs, role="alert" to error messages
```

---

### Task 8: Error Banner Retry Buttons (P2)

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Routes.tsx:250-254`
- Modify: `apps/orthic-dashboard/src/pages/Providers.tsx:431-435`
- Modify: `apps/orthic-dashboard/src/pages/ApiKeys.tsx:121-125`
- Modify: `apps/orthic-dashboard/src/pages/Users.tsx:232-236`

**Context:** Error banners show text but no retry button. Webhooks has a retry button pattern to follow.

**Step 1: Upgrade error banners to include retry**

Replace the simple error div in each page with the Webhooks pattern. Each page already has `refetch` from React Query (via `useQuery`). Find the query hook destructuring and ensure `refetch` is available.

Pattern to use (matching Webhooks):
```html
{isError && (
  <div role="alert" className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-700">
    <AlertCircle className="h-5 w-5 flex-shrink-0" />
    <span>{t('xxx.loadFailed')}</span>
    <Button
      variant="secondary"
      size="sm"
      onClick={() => refetch()}
      className="ml-auto"
    >
      {t('common.tryAgain')}
    </Button>
  </div>
)}
```

Import `AlertCircle` from lucide-react and `Button` from `@/components/ui` if not already imported. Each page already has these imports — verify before adding.

Note: Some pages use `error` variable (from `const { data, isLoading, error } = useQuery(...)`), others use `isError`. Adapt to each page's existing pattern. If they use `error` instead of `isError`, the condition `{error && (...)}` still works.

**Step 2: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 3: Commit**

```
fix(dashboard): add retry buttons to error banners in list pages
```

---

### Task 9: setTimeout Cleanup in TimeRangePicker (P2)

**Files:**
- Modify: `apps/orthic-dashboard/src/components/TimeRangePicker.tsx:577,591,651,679`

**Context:** 4 setTimeout calls without cleanup. Low-risk but could cause state updates on unmounted component.

**Step 1: Add a cleanup ref**

At the top of the component, add:
```typescript
const confirmTimerRef = useRef<ReturnType<typeof setTimeout>>();
```

**Step 2: Replace bare setTimeout calls**

For lines 591, 651, 679 (all `setTimeout(() => setSelectionConfirmed(false), 600)`):
```typescript
clearTimeout(confirmTimerRef.current);
confirmTimerRef.current = setTimeout(() => setSelectionConfirmed(false), 600);
```

For line 577 (`setTimeout(() => searchInputRef.current?.focus(), 100)`), this one is inside a useEffect that already has a cleanup return. Add to its cleanup:
```typescript
const focusTimer = setTimeout(() => searchInputRef.current?.focus(), 100);
return () => clearTimeout(focusTimer);
```

Wait — line 577 is inside a useEffect. Check if there's already a cleanup return. If so, add clearTimeout to it. If not, add one.

**Step 3: Add unmount cleanup**

Add a useEffect for the confirm timer:
```typescript
useEffect(() => {
  return () => clearTimeout(confirmTimerRef.current);
}, []);
```

**Step 4: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 5: Commit**

```
fix(dashboard): clean up setTimeout timers in TimeRangePicker
```

---

### Task 10: Remove framer-motion + Add uplot to manualChunks (P2)

**Files:**
- Modify: `apps/orthic-dashboard/package.json`
- Modify: `apps/orthic-dashboard/vite.config.ts:40-44`

**Context:** framer-motion is in dependencies but never imported. uplot should be in manualChunks.

**Step 1: Remove framer-motion**

In `package.json`, remove `"framer-motion"` from `dependencies`.

**Step 2: Add uplot to manualChunks**

In `vite.config.ts`, update manualChunks:
```typescript
manualChunks: {
  vendor: ['react', 'react-dom', 'react-router-dom'],
  query: ['@tanstack/react-query'],
  charts: ['recharts', 'uplot'],
},
```

**Step 3: Install to update lockfile**

Run: `cd apps/orthic-dashboard && pnpm install`

**Step 4: Verify**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`

**Step 5: Commit**

```
chore(dashboard): remove unused framer-motion, add uplot to manualChunks
```

---

### Task 11: Final Verification

**Step 1: TypeScript check**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: 0 errors

**Step 2: Check no remaining alert()**

Run: `grep -rn 'alert(' --include='*.tsx' --include='*.ts' src/ | grep -v '// ' | grep -v AlertCircle | grep -v alertModal | grep -v 'role="alert"'`
Expected: 0 results (or only false positives like variable names)

**Step 3: Check no bare search inputs without aria-label**

Verify all search `<input>` elements have `aria-label`.

**Step 4: Check no error messages missing role="alert"**

Spot check Login.tsx, Register.tsx, Routes.tsx error surfaces.

**Step 5: Commit any stragglers**

```
fix(dashboard): final verification fixes for round 8
```
