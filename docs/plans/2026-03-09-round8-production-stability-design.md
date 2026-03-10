# Round 8: Production Stability Design

## Problem

Dashboard frontend passes code quality checks (i18n, a11y basics, code structure) but lacks production stability guarantees: token refresh on 401, error boundaries, form validation, and deep accessibility.

## Audit Summary

- 1 P0, 9 P1, 11 P2 across 10 categories
- Focus areas: auth resilience, error containment, form safety, accessibility

---

## Phase 1: Auth Resilience (P0)

### 1.1 Token Refresh on 401

**Current:** `client.ts:64-69` — 401 triggers immediate `logout()`. Users lose unsaved work mid-session.

**Fix:** Response interceptor attempts `refreshAuth()` before logout. Uses a refresh lock to prevent concurrent refresh attempts.

```
401 received
  → Is refresh already in progress?
    → YES: Queue this request, wait for refresh result
    → NO: Set refreshing lock, call refreshAuth()
      → Success: Retry original request with new token
      → Failure: logout(), reject all queued requests
```

Key details:
- Store a `refreshPromise` variable in module scope (not state)
- On 401, if `refreshPromise` exists, await it; otherwise create one
- On refresh success, clear `refreshPromise`, retry original request
- On refresh failure, clear `refreshPromise`, call `logout()`, reject all queued
- Skip refresh attempt for auth endpoints themselves (`/auth/login`, `/auth/refresh`, `/auth/register`)

### 1.2 Login Post-Auth Data Loading

**Current:** `Login.tsx:55-57` fetches orgs but not workspaces after login. Workspace-scoped APIs may fail.

**Fix:** After `setAuth()`, call `initialize()` which already fetches user + orgs + workspaces. Replace the manual org fetch with `initialize()`.

---

## Phase 2: Error Containment (P1 + P2)

### 2.1 Top-Level ErrorBoundary

**Current:** ErrorBoundary only wraps `<Outlet />` inside Layout. Login page crash or Layout crash = white screen.

**Fix:**
- Wrap entire `<App />` in `main.tsx` with a new `RootErrorBoundary`
- RootErrorBoundary shows a full-screen recovery UI with "Reload Page" button (calls `window.location.reload()`)
- Reuse existing `ErrorBoundary` component but add optional `onReset` prop and "Go Home" navigation link

### 2.2 Usage API Error Surfacing

**Current:** `console.ts:483-497` catch blocks silently return empty/zero data.

**Fix:** Let errors propagate (remove try/catch wrapping in the API layer). React Query will handle the error state. Pages already show error banners when queries fail.

### 2.3 ErrorBoundary Reset Enhancement (P2)

Add a "Go to Dashboard" link next to "Try Again" that navigates to `/` via `window.location.href` (can't use React Router inside error boundary since the tree is broken).

### 2.4 Error Banner Retry Buttons (P2)

For pages that show error banners (Routes, Providers, ApiKeys, Users), add a "Retry" button that calls `refetch()` from React Query. Follow the Webhooks pattern.

---

## Phase 3: Form Safety (P1 + P2)

### 3.1 Provider Create Validation

**Current:** `Providers.tsx:772-788` submits without checking name/api_key.

**Fix:** Add validation before `createMutation.mutate()`:
- Name: required, min 2 chars
- API Key: required for non-custom providers

Show field-level errors using existing Input `error` prop.

### 3.2 Route Edit Name Validation

**Current:** `Routes.tsx:197-206` can submit empty name.

**Fix:** Check `routeForm.name.trim()` before submit. Show toast error if empty.

### 3.3 Webhook URL Format Validation (P2)

**Current:** Only checks `!formUrl.trim()`.

**Fix:** Add URL format check: must start with `http://` or `https://`.

---

## Phase 4: Accessibility Deep Fix (P1 + P2)

### 4.1 Input/Textarea/Select Label Association

**Current:** `<label>` text exists but no `htmlFor`/`id` connection. Affects every form in the app.

**Fix:** In `Input.tsx`:
- Accept optional `id` prop (already in `InputHTMLAttributes`)
- Generate a stable id via `useId()` when not provided
- Set `htmlFor={inputId}` on `<label>` and `id={inputId}` on `<input>`
- Same pattern for Textarea and Select

### 4.2 Search Input Accessible Labels

**Current:** Bare `<input>` elements with only `placeholder` for identification.

**Fix:** Add `aria-label={t('common.search')}` to all search inputs across pages (Routes, Providers, Users, Webhooks, Logs, AuditLog, Sessions).

### 4.3 Error Messages role="alert"

**Current:** Error banners and inline errors are not announced to screen readers.

**Fix:**
- Add `role="alert"` to the error `<p>` in Input.tsx (affects all form field errors)
- Add `role="alert"` to error banners in list pages
- Add `role="alert"` to login/register error messages

### 4.4 Password Strength Accessibility (P2)

Add `aria-label` to password requirement items indicating pass/fail state.

---

## Phase 5: Cleanup (P2)

### 5.1 Remove Unused framer-motion

Remove from package.json. Verify no imports exist.

### 5.2 setTimeout Cleanup in TimeRangePicker

Wrap the 4 setTimeout calls (lines 577, 591, 651, 679) in useEffect cleanup or use refs to track and clear on unmount.

### 5.3 uplot in manualChunks

Add `uplot` to Vite's `manualChunks` config for explicit chunk control.

---

## Success Criteria

- 401 mid-session triggers token refresh, not immediate logout
- No white screen possible (ErrorBoundary covers all routes)
- All forms validate before submit
- All `<label>` elements associated with their inputs via htmlFor
- All search inputs have accessible labels
- Error messages announced to screen readers
- Zero unused dependencies
- `tsc --noEmit` passes
