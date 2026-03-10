# UX Stickiness Enhancement Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Clean all dead UI elements from the dashboard, then enhance Session/Trace visualization to competitive parity.

**Architecture:** Two-phase approach — Phase 1 removes non-functional UI (search bar, export button, notification bell, etc.) and fixes misleading elements. Phase 2 adds `previous_response_id` and `response_id` fields through the Rust DTO chain, then builds a full-page Session detail view with timeline and call-chain tree on the frontend.

**Tech Stack:** React (TypeScript), Rust (orthic-console DTOs/service), i18n, react-router-dom, TanStack Query

---

## Phase 1: Dead UI Cleanup

### Task 1: Remove search bar, export button, and notification bell from Header

**Files:**
- Modify: `apps/orthic-dashboard/src/components/layout/Header.tsx`

**Step 1: Remove dead UI elements**

Remove the search bar (lines 24-39), notification bell (lines 51-56), and export button (lines 58-62). Keep the language switcher (it works). Also remove the `searchFocused` state and `Search`, `Bell`, `Download` imports that become unused.

After edit, `Header.tsx` should look like:

```tsx
import { useTranslation } from 'react-i18next';
import { Globe } from 'lucide-react';
import { HeaderWorkspaceSelector } from './HeaderWorkspaceSelector';

export function Header() {
  const { t, i18n } = useTranslation();

  const toggleLanguage = () => {
    const newLang = i18n.language === 'zh' ? 'en' : 'zh';
    i18n.changeLanguage(newLang);
  };

  return (
    <header className="bg-white border-b border-slate-200 px-6 py-4 flex-shrink-0 shadow-sm">
      <div className="flex justify-between items-center">
        <HeaderWorkspaceSelector />
        <div className="flex items-center gap-3">
          <button
            onClick={toggleLanguage}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-50 border border-slate-200 hover:bg-slate-100 transition-colors text-slate-600 text-sm font-medium"
            title={t('settings.selectLanguage')}
          >
            <Globe size={16} />
            <span>{i18n.language === 'zh' ? '中文' : 'EN'}</span>
          </button>
        </div>
      </div>
    </header>
  );
}
```

**Step 2: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 3: Commit**

```bash
git add apps/orthic-dashboard/src/components/layout/Header.tsx
git commit -m "fix(dashboard): remove non-functional search bar, export button, notification bell from Header"
```

---

### Task 2: Connect Sidebar health status to real API

**Files:**
- Modify: `apps/orthic-dashboard/src/components/layout/Sidebar.tsx`

**Step 1: Add health API call and replace static text**

Replace the static "System Operational" (lines 62-65) with a real `/health` check. Use `useQuery` with a 60-second refetch. Show green dot + "Operational" when healthy, red dot + "Degraded" when API fails.

Add imports at top:
```tsx
import { useQuery } from '@tanstack/react-query';
import { consoleApi } from '@/api/client';
```

Replace lines 62-65:
```tsx
{/* Old: static text */}
<div className="text-xs text-slate-500 flex items-center gap-1">
  <span className="w-2 h-2 rounded-full bg-emerald-500"></span>
  {t('nav.systemOperational')}
</div>
```

With:
```tsx
{(() => {
  const { data: isHealthy } = useQuery({
    queryKey: ['health'],
    queryFn: async () => {
      try {
        await consoleApi.get('/health');
        return true;
      } catch {
        return false;
      }
    },
    refetchInterval: 60000,
    staleTime: 30000,
  });
  return (
    <div className="text-xs text-slate-500 flex items-center gap-1">
      <span className={`w-2 h-2 rounded-full ${isHealthy === false ? 'bg-rose-500' : 'bg-emerald-500'}`} />
      {isHealthy === false ? t('nav.systemDegraded', 'Degraded') : t('nav.systemOperational')}
    </div>
  );
})()}
```

**Important:** The `useQuery` hook cannot be inside a callback. Instead, extract the health query to the top of the `Sidebar` component function body, then use the result in JSX.

Correct approach — add to Sidebar function body (after existing hooks):
```tsx
const { data: isHealthy } = useQuery({
  queryKey: ['health'],
  queryFn: async () => {
    try {
      await consoleApi.get('/health');
      return true;
    } catch {
      return false;
    }
  },
  refetchInterval: 60000,
  staleTime: 30000,
});
```

Then replace the JSX:
```tsx
<div className="text-xs text-slate-500 flex items-center gap-1">
  <span className={`w-2 h-2 rounded-full ${isHealthy === false ? 'bg-rose-500' : 'bg-emerald-500'}`} />
  {isHealthy === false ? t('nav.systemDegraded', 'Degraded') : t('nav.systemOperational')}
</div>
```

**Step 2: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 3: Commit**

```bash
git add apps/orthic-dashboard/src/components/layout/Sidebar.tsx
git commit -m "fix(dashboard): connect Sidebar health status to real /health API"
```

---

### Task 3: Replace hardcoded Chinese strings in OverviewTab with i18n keys

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/metrics/OverviewTab.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json` (add keys)
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json` (add keys)

**Step 1: Identify all hardcoded Chinese strings**

Strings to replace (found in lines 375-719+):
- MetricCard titles: `总请求数`, `成功请求`, `失败请求`, `成功率`, `服务 SLA`, `P99 延迟`
- ChartCard titles/subtitles: `总请求数`, `当前:`, `成功 vs 失败请求`, `成功:`, `失败:`, `成功率 / SLA`
- Tooltip formatters: `请求数`, `成功`, `失败`, `成功率`
- Legend formatters: `成功请求`, `失败请求`
- Section titles: `请求指标`, `费用指标`, `延迟指标`, `模型分布`
- Cost section: `总费用`, `平均费用`, `输入 Token`, `输出 Token`, `Token 费用`, `费用`
- Latency section: `平均延迟`, `TTFT`, `P99 延迟`, `延迟`, `延迟分布`, `时间`
- Model distribution: `请求分布`, `Token 分布`, `费用分布`, `请求`, `Token`, `费用`

**Step 2: Add i18n keys to locale files**

Add ~40 keys under `overview` namespace in both `en.json` and `zh.json`. Example keys:
```json
{
  "overview": {
    "totalRequests": "Total Requests",
    "successRequests": "Successful",
    "failedRequests": "Failed",
    "successRate": "Success Rate",
    "serviceSla": "Service SLA",
    "p99Latency": "P99 Latency",
    "current": "Current",
    "successVsFailed": "Success vs Failed",
    "requestCount": "Requests",
    "success": "Success",
    "failure": "Failure",
    "requestMetrics": "Request Metrics",
    "costMetrics": "Cost Metrics",
    "latencyMetrics": "Latency Metrics",
    "modelDistribution": "Model Distribution",
    "totalCost": "Total Cost",
    "avgCost": "Avg Cost",
    "inputTokens": "Input Tokens",
    "outputTokens": "Output Tokens",
    "tokenCost": "Token Cost",
    "cost": "Cost",
    "avgLatency": "Avg Latency",
    "ttft": "TTFT",
    "latency": "Latency",
    "latencyDistribution": "Latency Distribution",
    "time": "Time",
    "requestDistribution": "Request Distribution",
    "tokenDistribution": "Token Distribution",
    "costDistribution": "Cost Distribution",
    "requests": "Requests",
    "tokens": "Tokens"
  }
}
```

Chinese `zh.json` gets the same keys with Chinese values (the current hardcoded strings).

**Step 3: Replace all hardcoded strings in OverviewTab.tsx**

Replace every hardcoded Chinese string with `t('overview.keyName')`. Example:
```tsx
// Before:
<MetricCard title="总请求数" .../>
// After:
<MetricCard title={t('overview.totalRequests')} .../>

// Before (tooltip formatter):
formatter={(value: number) => [formatCompactNumber(value), '请求数']}
// After:
formatter={(value: number) => [formatCompactNumber(value), t('overview.requestCount')]}

// Before (legend):
formatter={(value) => value === 'success' ? '成功请求' : '失败请求'}
// After:
formatter={(value) => value === 'success' ? t('overview.successRequests') : t('overview.failedRequests')}
```

**Step 4: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 5: Commit**

```bash
git add apps/orthic-dashboard/src/pages/metrics/OverviewTab.tsx apps/orthic-dashboard/src/i18n/locales/en.json apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): replace hardcoded Chinese strings in OverviewTab with i18n keys"
```

---

### Task 4: Fix Gateway page silent error swallowing

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Gateway.tsx`

**Step 1: Remove try/catch from all three queries**

Replace all three queryFn blocks (lines 54-72) that silently return `{ data: [] }` on error. Let React Query handle error state natively.

```tsx
// Before (line 56-58):
queryFn: async () => {
  try { return await apiKeysApi.list(); } catch { return { data: [] }; }
},

// After:
queryFn: () => apiKeysApi.list(),
```

Apply the same change to `providersApi.list()` and `routesApi.list()`.

**Step 2: Add error property destructuring and error banner**

Add `error` to all three useQuery destructuring. Add an error banner above the tab content:

```tsx
const { data: keysData, error: keysError } = useQuery({...});
const { data: providersData, error: providersError } = useQuery({...});
const { data: routesData, error: routesError } = useQuery({...});

// Before {/* Tab Content */}, add:
{(keysError || providersError || routesError) && (
  <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
    {t('gateway.fetchError', 'Failed to load gateway data. Please check your connection and try again.')}
  </div>
)}
```

**Step 3: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 4: Commit**

```bash
git add apps/orthic-dashboard/src/pages/Gateway.tsx
git commit -m "fix(dashboard): show error banner instead of silently swallowing Gateway API errors"
```

---

### Task 5: Add confirmation dialog to Alert rule deletion

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Alerts.tsx`

**Step 1: Add ConfirmDialog state**

Add state near other state declarations (after line 97):
```tsx
const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);
```

**Step 2: Replace direct delete with confirmation trigger**

Change the delete button onClick (line 457):
```tsx
// Before:
onClick={() => deleteMutation.mutate(rule.id)}

// After:
onClick={() => setDeleteConfirmId(rule.id)}
```

**Step 3: Add ConfirmDialog component before closing `</div>`**

Add before the last `</div>` of the return (before the Create/Edit Modal):
```tsx
<ConfirmDialog
  isOpen={!!deleteConfirmId}
  onClose={() => setDeleteConfirmId(null)}
  onConfirm={() => {
    if (deleteConfirmId) {
      deleteMutation.mutate(deleteConfirmId, {
        onSuccess: () => setDeleteConfirmId(null),
      });
    }
  }}
  title={t('alerts.deleteRuleTitle', 'Delete Alert Rule')}
  description={t('alerts.deleteRuleConfirm', 'Are you sure you want to delete this alert rule? This action cannot be undone.')}
  confirmText={t('common.delete')}
  cancelText={t('common.cancel')}
  variant="danger"
  loading={deleteMutation.isPending}
/>
```

**Step 4: Add ConfirmDialog to imports**

Update the import from `@/components/ui`:
```tsx
import { Card, Button, StatusBadge, Modal, ModalFooter, Input, ConfirmDialog } from '@/components/ui';
```

**Step 5: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 6: Commit**

```bash
git add apps/orthic-dashboard/src/pages/Alerts.tsx
git commit -m "fix(dashboard): add confirmation dialog before deleting alert rules"
```

---

### Task 6: Fix misleading search placeholders in Logs and AuditLog

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Logs.tsx`
- Modify: `apps/orthic-dashboard/src/pages/AuditLog.tsx`
- Modify: `apps/orthic-dashboard/src/i18n/locales/en.json`
- Modify: `apps/orthic-dashboard/src/i18n/locales/zh.json`

**Step 1: Update Logs.tsx search placeholder**

The Logs search sends `logid` param (line 43), so the placeholder should say "Search by Log ID...":

Update or add i18n key `logs.searchLogs` to `"Search by Log ID..."` in `en.json` and `"按 Log ID 搜索..."` in `zh.json`.

**Step 2: Update AuditLog.tsx search placeholder**

The AuditLog search sends `resource_type` param (line 67), so the placeholder should say "Filter by resource type...":

Update or add i18n key `auditLog.search` to `"Filter by resource type..."` in `en.json` and `"按资源类型筛选..."` in `zh.json`.

**Step 3: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 4: Commit**

```bash
git add apps/orthic-dashboard/src/i18n/locales/en.json apps/orthic-dashboard/src/i18n/locales/zh.json
git commit -m "fix(dashboard): fix misleading search placeholders in Logs and AuditLog pages"
```

---

### Task 7: Remove dark mode option from Settings

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Settings.tsx`

**Step 1: Remove appearance tab and dark mode logic**

Remove `'appearance'` from the `SettingsTab` type. Remove the theme state (`useState` for theme, line 28-30), the `useEffect` for theme (lines 32-41), and the entire "appearance" tab content from JSX. Remove the `Palette` import if only used by appearance tab.

Update the `SettingsTab` type:
```tsx
type SettingsTab = 'profile' | 'security' | 'organization';
```

Remove the appearance tab button from the tab navigation. Remove the appearance tab content panel.

**Step 2: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 3: Commit**

```bash
git add apps/orthic-dashboard/src/pages/Settings.tsx
git commit -m "fix(dashboard): remove non-functional dark mode option from Settings"
```

---

## Phase 2: Session/Trace Enhancement

### Task 8: Add response_id and previous_response_id to ChatLogInfo (service layer)

**Files:**
- Modify: `crates/orthic-console/src/service/chat_log.rs`

**Step 1: Add fields to ChatLogInfo struct**

Add after `session_id` (line 110):
```rust
pub response_id: Option<String>,
pub previous_response_id: Option<String>,
```

**Step 2: Update From<ChatLog> for ChatLogInfo**

Add to the `From<ChatLog>` impl (around line 496, before `created_at`):
```rust
response_id: log.response_id,
previous_response_id: log.previous_response_id,
```

**Step 3: Update all test fixtures that construct ChatLogInfo**

Every test creating a `ChatLogInfo` needs the two new fields (set to `None`):
```rust
response_id: None,
previous_response_id: None,
```

**Step 4: Verify Rust compiles**

Run: `cargo check -p orthic-console`
Expected: No errors

**Step 5: Commit**

```bash
git add crates/orthic-console/src/service/chat_log.rs
git commit -m "feat(console): add response_id and previous_response_id to ChatLogInfo"
```

---

### Task 9: Add response_id and previous_response_id to ChatLogResponse (DTO layer)

**Files:**
- Modify: `crates/orthic-console/src/dto/chat_log.rs`

**Step 1: Add fields to ChatLogResponse struct**

Add after `session_id` (line 168):
```rust
/// Response ID for chaining (Responses API).
#[serde(skip_serializing_if = "Option::is_none")]
pub response_id: Option<String>,
/// Previous response ID for building call chains.
#[serde(skip_serializing_if = "Option::is_none")]
pub previous_response_id: Option<String>,
```

**Step 2: Update From<ChatLogInfo> for ChatLogResponse**

Add to the `From<ChatLogInfo>` impl (around line 275, before `created_at`):
```rust
response_id: info.response_id,
previous_response_id: info.previous_response_id,
```

**Step 3: Verify Rust compiles**

Run: `cargo check -p orthic-console`
Expected: No errors

**Step 4: Commit**

```bash
git add crates/orthic-console/src/dto/chat_log.rs
git commit -m "feat(console): add response_id and previous_response_id to ChatLogResponse DTO"
```

---

### Task 10: Regenerate OpenAPI spec and TypeScript types

**Files:**
- Regenerate: `apps/orthic-dashboard/openapi-console.json`
- Regenerate: `apps/orthic-dashboard/src/api/types/console.ts`

**Step 1: Generate OpenAPI spec from Rust**

Run:
```bash
cargo run --bin openapi-export --features openapi -p orthic-console -- -o apps/orthic-dashboard/openapi-console.json
```

Expected: OpenAPI JSON updated with `response_id` and `previous_response_id` in `ChatLogResponse` schema.

**Step 2: Generate TypeScript types**

Run:
```bash
cd apps/orthic-dashboard && pnpm run generate:types
```

Expected: TypeScript types updated.

**Step 3: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 4: Commit**

```bash
git add apps/orthic-dashboard/openapi-console.json apps/orthic-dashboard/src/api/types/console.ts
git commit -m "chore(dashboard): regenerate OpenAPI spec and TypeScript types with response_id fields"
```

---

### Task 11: Add Session detail page route and component

**Files:**
- Create: `apps/orthic-dashboard/src/pages/SessionDetail.tsx`
- Modify: `apps/orthic-dashboard/src/App.tsx`

**Step 1: Create SessionDetail page component**

Create `apps/orthic-dashboard/src/pages/SessionDetail.tsx`:

```tsx
import { useParams, useNavigate, Link } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { sessionsApi } from '@/api/console';
import { Card, Button } from '@/components/ui';
import { ArrowLeft, Hash, Coins, Clock, Zap, CheckCircle, XCircle } from 'lucide-react';
import { SessionTimeline } from '@/components/trace/SessionTimeline';

function costFmt(usd: number): string {
  if (usd < 0.01) return `$${usd.toFixed(6)}`;
  return `$${usd.toFixed(4)}`;
}

export function SessionDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { t } = useTranslation();

  const { data: detail, isLoading, error } = useQuery({
    queryKey: ['session-detail', id],
    queryFn: () => sessionsApi.get(id!),
    enabled: !!id,
  });

  if (isLoading) {
    return (
      <div className="flex h-64 items-center justify-center text-slate-400">
        Loading session...
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="space-y-4">
        <Button variant="secondary" onClick={() => navigate('/sessions')}>
          <ArrowLeft className="mr-1.5 h-4 w-4" /> Back to Sessions
        </Button>
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-8 text-center text-rose-700">
          Session not found or failed to load.
        </div>
      </div>
    );
  }

  const successRate = detail.request_count > 0
    ? ((detail.success_count / detail.request_count) * 100).toFixed(1)
    : '0';

  return (
    <div className="space-y-6">
      {/* Breadcrumb */}
      <div className="flex items-center gap-2 text-sm">
        <Link to="/sessions" className="text-indigo-600 hover:text-indigo-700">Sessions</Link>
        <span className="text-slate-400">/</span>
        <span className="font-mono text-slate-700 truncate max-w-xs" title={detail.session_id}>
          {detail.session_id.length > 24
            ? `${detail.session_id.slice(0, 12)}...${detail.session_id.slice(-8)}`
            : detail.session_id}
        </span>
      </div>

      {/* Summary stats */}
      <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-4">
        <Card>
          <div className="text-center">
            <Hash className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">Requests</p>
            <p className="text-xl font-semibold text-slate-900">{detail.request_count}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <Zap className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">Tokens</p>
            <p className="text-xl font-semibold text-slate-900">
              {(detail.total_tokens_in + detail.total_tokens_out).toLocaleString()}
            </p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <Coins className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">Cost</p>
            <p className="text-xl font-semibold text-slate-900">{costFmt(detail.total_cost_usd)}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <CheckCircle className="mx-auto h-5 w-5 text-emerald-500 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">Success</p>
            <p className="text-xl font-semibold text-emerald-600">{detail.success_count}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <XCircle className="mx-auto h-5 w-5 text-rose-500 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">Errors</p>
            <p className="text-xl font-semibold text-rose-600">{detail.error_count}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <Clock className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">Success Rate</p>
            <p className="text-xl font-semibold text-slate-900">{successRate}%</p>
          </div>
        </Card>
      </div>

      {/* Timeline */}
      <Card>
        <h3 className="text-sm font-semibold text-slate-900 mb-4">Request Timeline</h3>
        <SessionTimeline requests={detail.requests} />
      </Card>

      {/* Link to logs */}
      <div className="text-sm text-slate-500">
        <Link
          to={`/logs?session_id=${detail.session_id}`}
          className="text-indigo-600 hover:text-indigo-700"
        >
          View all logs for this session →
        </Link>
      </div>
    </div>
  );
}
```

**Step 2: Add route in App.tsx**

Add lazy import after SessionsPage (around line 59):
```tsx
const SessionDetailPage = lazy(() =>
  import('@/pages/SessionDetail').then((m) => ({ default: m.SessionDetailPage }))
);
```

Add route after the sessions route (around line 329):
```tsx
<Route
  path="sessions/:id"
  element={
    <Suspense fallback={<PageLoader />}>
      <SessionDetailPage />
    </Suspense>
  }
/>
```

**Step 3: Update Sessions page to navigate to detail page instead of modal**

In `apps/orthic-dashboard/src/pages/Sessions.tsx`, change the row click handler to navigate:

```tsx
// Add useNavigate import
import { useNavigate } from 'react-router-dom';

// In SessionsPage function:
const navigate = useNavigate();

// Change row onClick:
onClick={() => navigate(`/sessions/${s.session_id}`)}
```

Remove the modal-related code: `selectedSessionId` state, detail query, and the entire `<Modal>` block at the bottom.

**Step 4: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 5: Commit**

```bash
git add apps/orthic-dashboard/src/pages/SessionDetail.tsx apps/orthic-dashboard/src/App.tsx apps/orthic-dashboard/src/pages/Sessions.tsx
git commit -m "feat(dashboard): add full-page Session detail view at /sessions/:id"
```

---

### Task 12: Add filters to Sessions list page

**Files:**
- Modify: `apps/orthic-dashboard/src/pages/Sessions.tsx`

**Step 1: Add filter state**

Add state for model filter, status filter, and date range:
```tsx
const [modelFilter, setModelFilter] = useState('');
const [statusFilter, setStatusFilter] = useState<'all' | 'success' | 'error'>('all');
```

**Step 2: Add filter UI**

Add a filter bar between the header and the sessions table card:
```tsx
<div className="flex items-center gap-3">
  <input
    type="text"
    placeholder="Filter by model..."
    value={modelFilter}
    onChange={(e) => setModelFilter(e.target.value)}
    className="h-9 w-48 rounded-lg border border-slate-200 bg-white px-3 text-sm placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
  />
  <select
    value={statusFilter}
    onChange={(e) => setStatusFilter(e.target.value as 'all' | 'success' | 'error')}
    className="h-9 w-36 rounded-lg border border-slate-200 bg-white px-3 text-sm focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
  >
    <option value="all">All Status</option>
    <option value="success">Success Only</option>
    <option value="error">Has Errors</option>
  </select>
</div>
```

**Step 3: Apply client-side filtering**

Filter the sessions list before rendering:
```tsx
const filteredSessions = sessions?.filter((s: Session) => {
  if (modelFilter && !s.models.some(m => m.toLowerCase().includes(modelFilter.toLowerCase()))) {
    return false;
  }
  if (statusFilter === 'success' && s.error_count > 0) return false;
  if (statusFilter === 'error' && s.error_count === 0) return false;
  return true;
});
```

Use `filteredSessions` instead of `sessions` in the table render.

**Step 4: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 5: Commit**

```bash
git add apps/orthic-dashboard/src/pages/Sessions.tsx
git commit -m "feat(dashboard): add model and status filters to Sessions list"
```

---

### Task 13: Enhance SessionTimeline with call-chain tree and tool call markers

**Files:**
- Modify: `apps/orthic-dashboard/src/components/trace/SessionTimeline.tsx`

**Step 1: Read existing SessionTimeline component**

Read `apps/orthic-dashboard/src/components/trace/SessionTimeline.tsx` to understand current structure.

**Step 2: Add call-chain tree rendering**

Use the `previous_response_id` field from each request to build a parent-child relationship. Requests with the same `previous_response_id` pointing to another request's `response_id` are children.

Build a tree structure:
```tsx
interface TreeNode {
  request: ChatLog;
  children: TreeNode[];
  depth: number;
}
```

If `previous_response_id` is null/undefined for a request, it's a root node. Otherwise, find its parent by matching `response_id`.

**Step 3: Add tool call markers**

Check each request's `tools_used` field. If present and non-empty, show a tool icon badge next to the request in the timeline:

```tsx
{request.tools_used && request.tools_used.length > 0 && (
  <span className="inline-flex items-center gap-1 rounded-full bg-violet-100 px-2 py-0.5 text-[10px] font-medium text-violet-700">
    <Wrench className="h-3 w-3" />
    {request.tools_used.length} tool{request.tools_used.length > 1 ? 's' : ''}
  </span>
)}
```

**Step 4: Render tree with indentation**

Render requests with left margin based on depth level. Connect parent-child with a thin vertical line:

```tsx
{treeNodes.map((node) => (
  <div key={node.request.logid} style={{ marginLeft: `${node.depth * 24}px` }}>
    {node.depth > 0 && (
      <div className="absolute left-0 top-0 h-full w-px bg-slate-200" style={{ marginLeft: `${(node.depth - 1) * 24 + 12}px` }} />
    )}
    {/* existing request row */}
  </div>
))}
```

**Step 5: Verify TypeScript compiles**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 6: Commit**

```bash
git add apps/orthic-dashboard/src/components/trace/SessionTimeline.tsx
git commit -m "feat(dashboard): add call-chain tree and tool call markers to SessionTimeline"
```

---

### Task 14: Final verification

**Step 1: Run full TypeScript check**

Run: `cd apps/orthic-dashboard && npx tsc --noEmit`
Expected: No errors

**Step 2: Run Rust workspace check**

Run: `cargo check --workspace`
Expected: No errors

**Step 3: Run Rust tests**

Run: `cargo test --workspace`
Expected: All tests pass

**Step 4: Run clippy**

Run: `cargo clippy --workspace`
Expected: No warnings

**Step 5: Commit any remaining fixes**

If any verification step fails, fix and commit.

---

## Priority Summary

```
Phase 1 — Dead UI Cleanup (Tasks 1-7):
├── Task 1: Remove search/export/bell from Header
├── Task 2: Connect Sidebar health to /health API
├── Task 3: OverviewTab i18n (Chinese → keys)
├── Task 4: Gateway error banner (remove silent catch)
├── Task 5: Alert delete confirmation dialog
├── Task 6: Fix Logs/AuditLog search placeholders
└── Task 7: Remove dark mode from Settings

Phase 2 — Session/Trace Enhancement (Tasks 8-13):
├── Task 8: ChatLogInfo + response_id fields (service)
├── Task 9: ChatLogResponse + response_id fields (DTO)
├── Task 10: Regenerate OpenAPI + TypeScript types
├── Task 11: Session detail page /sessions/:id
├── Task 12: Sessions list filters
└── Task 13: SessionTimeline call-chain tree + tool markers

Task 14: Final verification
```

## Success Criteria

- Zero dead UI: every visible button/input has a real function
- Session detail page shows multi-step Agent call timeline
- Each request in timeline can expand to show PipelineWaterfall + details
- Sessions list supports model/status filtering
- Call chains visualized via previous_response_id → response_id tree
- Tool calls marked in timeline
