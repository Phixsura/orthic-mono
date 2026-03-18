import { useState, useEffect, useRef, Fragment } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { sessionsApi, Session, ChatLog } from '@/api/console';
import { Card, Button } from '@/components/ui';
import { PipelineWaterfall } from '@/components/trace/PipelineWaterfall';
import { RequestWaterfall } from '@/components/trace/RequestWaterfall';
import {
  RefreshCw,
  ChevronLeft,
  ChevronRight,
  MessageSquare,
  Clock,
  Hash,
  X,
  Zap,
  Coins,
  CheckCircle,
  XCircle,
  Activity,
  ChevronDown,
  ChevronRight as ChevronRightIcon,
  Wrench,
  Copy,
  Check,
  Bot,
  ArrowRight,
  ArrowDown,
  Timer,
  TrendingUp,
  User,
  Sparkles,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

/* ────────────────── Utilities ────────────────── */

function costFmt(usd: number): string {
  if (usd === 0) return '$0';
  if (usd < 0.01) return `$${usd.toFixed(6)}`;
  return `$${usd.toFixed(4)}`;
}

function durationFmt(first: string, last: string): string {
  const ms = new Date(last).getTime() - new Date(first).getTime();
  if (ms < 1000) return `${ms}ms`;
  if (ms < 60000) return `${(ms / 1000).toFixed(1)}s`;
  return `${(ms / 60000).toFixed(1)}m`;
}

function tokenFmt(n: number): string {
  if (n >= 1000000) return `${(n / 1000000).toFixed(1)}M`;
  if (n >= 1000) return `${(n / 1000).toFixed(1)}K`;
  return n.toLocaleString();
}

function fmt(ms: number | undefined | null): string {
  if (ms === undefined || ms === null) return '-';
  if (ms < 1) return '<1ms';
  return `${ms}ms`;
}

function formatContent(content: string): string {
  try {
    return JSON.stringify(JSON.parse(content), null, 2);
  } catch {
    return content;
  }
}

/**
 * Extract a human-readable snippet from prompt/response content.
 * Handles JSON arrays of messages (OpenAI format) and plain text.
 */
function extractSnippet(raw: string | null | undefined, maxLen = 80): string | null {
  if (!raw || !raw.trim()) return null;
  try {
    const parsed = JSON.parse(raw);
    // OpenAI message array: [{ role, content }, ...]
    if (Array.isArray(parsed)) {
      const msgs = parsed.filter(
        (m: { role?: string; content?: string }) => m.role && m.content
      );
      if (msgs.length > 0) {
        const last = msgs[msgs.length - 1];
        const text = typeof last.content === 'string' ? last.content : JSON.stringify(last.content);
        return text.length > maxLen ? text.slice(0, maxLen) + '...' : text;
      }
    }
    // Single message object
    if (parsed.content) {
      const text = typeof parsed.content === 'string' ? parsed.content : JSON.stringify(parsed.content);
      return text.length > maxLen ? text.slice(0, maxLen) + '...' : text;
    }
    // Responses API: { output: [...] }
    if (Array.isArray(parsed.output)) {
      for (const item of parsed.output) {
        if (item.type === 'message' && Array.isArray(item.content)) {
          for (const c of item.content) {
            if (c.type === 'output_text' && c.text) {
              const text = c.text;
              return text.length > maxLen ? text.slice(0, maxLen) + '...' : text;
            }
          }
        }
      }
    }
    if (parsed.thinking) {
      return null;
    }
  } catch {
    // Plain text
  }
  const text = raw.trim();
  return text.length > maxLen ? text.slice(0, maxLen) + '...' : text;
}

/* ────────────────── Main Page ────────────────── */

export function SessionsPage() {
  const [page, setPage] = useState(1);
  const [modelFilter, setModelFilter] = useState('');
  const [statusFilter, setStatusFilter] = useState<'all' | 'success' | 'error'>('all');
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const { t } = useTranslation();
  const pageSize = 20;

  const { data, isLoading, error, refetch, isFetching } = useQuery({
    queryKey: ['sessions', page, pageSize],
    queryFn: () => sessionsApi.list({ page, per_page: pageSize }),
    refetchInterval: 30000,
  });

  const sessions = data?.data;
  const filteredSessions = sessions?.filter((s: Session) => {
    if (modelFilter && !s.models.some((m) => m.toLowerCase().includes(modelFilter.toLowerCase())))
      return false;
    if (statusFilter === 'success' && s.error_count > 0) return false;
    if (statusFilter === 'error' && s.error_count === 0) return false;
    return true;
  });

  const panelOpen = !!selectedSessionId;

  return (
    <div className="space-y-4">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold text-slate-900">{t('sessions.title')}</h2>
          <p className="text-sm text-slate-500">{t('sessions.subtitle')}</p>
        </div>
        <Button variant="secondary" size="sm" onClick={() => refetch()} disabled={isFetching}>
          <RefreshCw className={`mr-1.5 h-3.5 w-3.5 ${isFetching ? 'animate-spin' : ''}`} />
          {t('common.refresh')}
        </Button>
      </div>

      {/* Filters */}
      <div className="flex items-center gap-3">
        <input
          type="text"
          placeholder={t('sessions.filterByModel')}
          value={modelFilter}
          onChange={(e) => { setModelFilter(e.target.value); setPage(1); }}
          className="h-9 w-48 rounded-lg border border-slate-200 bg-white px-3 text-sm placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
        />
        <select
          value={statusFilter}
          onChange={(e) => { setStatusFilter(e.target.value as 'all' | 'success' | 'error'); setPage(1); }}
          className="h-9 w-36 rounded-lg border border-slate-200 bg-white px-3 text-sm focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
        >
          <option value="all">{t('sessions.allStatus')}</option>
          <option value="success">{t('sessions.successOnly')}</option>
          <option value="error">{t('sessions.hasErrors')}</option>
        </select>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {t('sessions.loadError')}
        </div>
      )}

      {/* Master-detail layout */}
      <div className="flex gap-0">
        {/* Sessions Table (left) */}
        <div className={`transition-all duration-300 ${panelOpen ? 'w-[40%] min-w-[360px]' : 'w-full'}`}>
          <Card padding="none">
            {isLoading ? (
              <div className="divide-y divide-slate-100">
                {Array.from({ length: 8 }).map((_, i) => (
                  <div key={i} className="flex items-center gap-4 px-4 py-3">
                    <div className="h-9 w-9 rounded-lg bg-slate-100 animate-pulse" />
                    <div className="flex-1 space-y-1.5">
                      <div className="h-3.5 w-32 bg-slate-100 rounded animate-pulse" />
                      <div className="h-3 w-48 bg-slate-50 rounded animate-pulse" />
                    </div>
                    <div className="h-3 w-16 bg-slate-100 rounded animate-pulse" />
                  </div>
                ))}
              </div>
            ) : !sessions || sessions.length === 0 ? (
              <div className="flex h-64 flex-col items-center justify-center text-slate-400">
                <MessageSquare className="mb-2 h-8 w-8" />
                <p>{t('sessions.noSessions')}</p>
                <p className="text-xs mt-1">{t('sessions.noSessionsHint')}</p>
              </div>
            ) : !filteredSessions || filteredSessions.length === 0 ? (
              <div className="flex h-64 flex-col items-center justify-center text-slate-400">
                <MessageSquare className="mb-2 h-8 w-8" />
                <p>{t('sessions.noMatchingFilters')}</p>
              </div>
            ) : (
              <div className="divide-y divide-slate-100">
                {filteredSessions.map((s: Session) => {
                  const successRate = s.request_count > 0
                    ? ((s.success_count / s.request_count) * 100).toFixed(0)
                    : '0';
                  const totalTokens = s.total_tokens_in + s.total_tokens_out;
                  const isActive = selectedSessionId === s.session_id;

                  return (
                    <button
                      key={s.session_id}
                      onClick={() => setSelectedSessionId(isActive ? null : s.session_id)}
                      className={`flex w-full items-start gap-3 px-4 py-3 text-left transition-all hover:bg-slate-50 ${
                        isActive ? 'bg-indigo-50/70 border-l-2 border-l-indigo-500' : 'border-l-2 border-l-transparent'
                      }`}
                    >
                      {/* Status indicator */}
                      <div className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg ${
                        s.error_count > 0
                          ? 'bg-rose-50 text-rose-500'
                          : 'bg-emerald-50 text-emerald-500'
                      }`}>
                        {s.error_count > 0 ? (
                          <XCircle className="h-4.5 w-4.5" />
                        ) : (
                          <CheckCircle className="h-4.5 w-4.5" />
                        )}
                      </div>

                      {/* Session info */}
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <span className="font-mono text-xs font-medium text-slate-800 truncate" title={s.session_id}>
                            {s.session_id.length > 20
                              ? `${s.session_id.slice(0, 10)}...${s.session_id.slice(-6)}`
                              : s.session_id}
                          </span>
                          <span className={`shrink-0 text-[10px] font-semibold ${
                            Number(successRate) >= 90 ? 'text-emerald-600' : Number(successRate) >= 50 ? 'text-amber-600' : 'text-rose-600'
                          }`}>
                            {successRate}%
                          </span>
                        </div>
                        <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-500">
                          <span className="inline-flex items-center gap-1">
                            <Hash className="h-3 w-3" />
                            {s.request_count} reqs
                          </span>
                          <span className="inline-flex items-center gap-1">
                            <Zap className="h-3 w-3" />
                            {tokenFmt(totalTokens)}
                          </span>
                          {s.avg_latency_ms != null && (
                            <span className="inline-flex items-center gap-1">
                              <Clock className="h-3 w-3" />
                              {Math.round(s.avg_latency_ms)}ms
                            </span>
                          )}
                        </div>
                        <div className="mt-1 flex flex-wrap gap-1">
                          {(() => {
                            const sessionColors = assignModelColors(s.models);
                            return s.models.slice(0, 3).map((m) => {
                              const mc = sessionColors.get(m) || FALLBACK_MODEL_COLOR;
                              return (
                                <span key={m} className={`inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] font-medium ring-1 ${mc.badge}`}>
                                  <span className={`inline-block h-1.5 w-1.5 rounded-full ${mc.dot}`} />
                                  {m}
                                </span>
                              );
                            });
                          })()}
                          {s.models.length > 3 && (
                            <span className="text-[10px] text-slate-400">+{s.models.length - 3}</span>
                          )}
                        </div>
                      </div>

                      {/* Time */}
                      <div className="shrink-0 text-right">
                        <span className="text-[10px] text-slate-400" title={formatDateTime(s.last_request_at)}>
                          {formatRelativeTime(s.last_request_at)}
                        </span>
                        <div className="mt-0.5 text-[10px] font-mono text-slate-400">
                          {durationFmt(s.first_request_at, s.last_request_at)}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}

            {/* Pagination */}
            {data && data.total_pages > 1 && (
              <div className="flex items-center justify-between border-t border-slate-100 px-4 py-2.5">
                <span className="text-[11px] text-slate-500">
                  {t('sessions.pagination', { page, totalPages: data.total_pages, total: data.total })}
                </span>
                <div className="flex items-center gap-1.5">
                  <Button variant="secondary" size="sm" onClick={() => setPage((p) => Math.max(1, p - 1))} disabled={page <= 1}>
                    <ChevronLeft className="h-3.5 w-3.5" />
                  </Button>
                  <Button variant="secondary" size="sm" onClick={() => setPage((p) => Math.min(data.total_pages, p + 1))} disabled={page >= data.total_pages}>
                    <ChevronRight className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            )}
          </Card>
        </div>

        {/* Session Detail Panel (right) */}
        {panelOpen && selectedSessionId && (
          <div className="w-[60%] min-w-[520px] border-l border-slate-200 bg-white">
            <SessionDetailPanel
              sessionId={selectedSessionId}
              onClose={() => setSelectedSessionId(null)}
            />
          </div>
        )}
      </div>
    </div>
  );
}

/* ────────────────── Session Detail Panel ────────────────── */

function SessionDetailPanel({ sessionId, onClose }: { sessionId: string; onClose: () => void }) {
  const panelRef = useRef<HTMLDivElement>(null);

  const { data: detail, isLoading } = useQuery({
    queryKey: ['session-detail', sessionId],
    queryFn: () => sessionsApi.get(sessionId),
    enabled: !!sessionId,
  });

  // Escape to close
  useEffect(() => {
    const handleEscape = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    document.addEventListener('keydown', handleEscape);
    return () => document.removeEventListener('keydown', handleEscape);
  }, [onClose]);

  // Scroll to top on session change
  useEffect(() => {
    panelRef.current?.scrollTo({ top: 0 });
  }, [sessionId]);

  if (isLoading || !detail) {
    return (
      <div className="flex h-[calc(100vh-180px)] flex-col">
        <div className="flex items-center justify-between border-b border-slate-200 px-5 py-3 shrink-0">
          <div className="h-4 w-40 bg-slate-200 rounded animate-pulse" />
          <button onClick={onClose} className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600">
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="flex-1 p-5 space-y-4">
          <div className="grid grid-cols-3 gap-2">
            {Array.from({ length: 6 }).map((_, i) => (
              <div key={i} className="h-16 bg-slate-100 rounded-lg animate-pulse" />
            ))}
          </div>
          <div className="h-64 bg-slate-100 rounded-lg animate-pulse" />
        </div>
      </div>
    );
  }

  const successRate = detail.request_count > 0
    ? ((detail.success_count / detail.request_count) * 100).toFixed(1)
    : '0';
  const totalTokens = detail.total_tokens_in + detail.total_tokens_out;

  return (
    <div className="flex h-[calc(100vh-180px)] flex-col">
      {/* Header */}
      <div className="flex items-center justify-between border-b border-slate-200 px-5 py-3 shrink-0">
        <div className="flex items-center gap-3 min-w-0">
          <h3 className="text-sm font-semibold text-slate-900 shrink-0">Session</h3>
          <code className="rounded bg-slate-100 px-2 py-0.5 font-mono text-xs text-slate-600 truncate" title={detail.session_id}>
            {detail.session_id.length > 28
              ? `${detail.session_id.slice(0, 14)}...${detail.session_id.slice(-8)}`
              : detail.session_id}
          </code>
          <CopyButton text={detail.session_id} />
        </div>
        <button onClick={onClose} className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors" title="Close (Esc)">
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* Scrollable content */}
      <div ref={panelRef} className="flex-1 overflow-y-auto px-5 py-4 space-y-5">
        {/* Summary stats */}
        <div className="grid grid-cols-3 gap-2">
          <StatCard icon={<Hash className="h-3.5 w-3.5" />} label="Requests" value={String(detail.request_count)} color="slate" />
          <StatCard icon={<Zap className="h-3.5 w-3.5" />} label="Tokens" value={tokenFmt(totalTokens)} sub={`${tokenFmt(detail.total_tokens_in)} in / ${tokenFmt(detail.total_tokens_out)} out`} color="indigo" />
          <StatCard icon={<Coins className="h-3.5 w-3.5" />} label="Cost" value={costFmt(detail.total_cost_usd)} color="amber" />
          <StatCard icon={<CheckCircle className="h-3.5 w-3.5" />} label="Success" value={String(detail.success_count)} color="emerald" />
          <StatCard icon={<XCircle className="h-3.5 w-3.5" />} label="Errors" value={String(detail.error_count)} color={detail.error_count > 0 ? 'rose' : 'slate'} />
          <StatCard icon={<TrendingUp className="h-3.5 w-3.5" />} label="Success Rate" value={`${successRate}%`} color={Number(successRate) >= 90 ? 'emerald' : Number(successRate) >= 50 ? 'amber' : 'rose'} />
        </div>

        {/* Trace timeline */}
        <div>
          <div className="flex items-center gap-2 mb-3">
            <Activity className="h-4 w-4 text-indigo-500" />
            <h4 className="text-sm font-semibold text-slate-800">Trace Timeline</h4>
            <span className="ml-auto text-[11px] text-slate-400">{detail.requests.length} steps</span>
          </div>
          <TraceTimeline requests={detail.requests} />
        </div>
      </div>
    </div>
  );
}

/* ────────────────── Stat Card ────────────────── */

const colorMap: Record<string, { bg: string; icon: string; value: string }> = {
  slate:   { bg: 'bg-slate-50',   icon: 'text-slate-400',   value: 'text-slate-900' },
  indigo:  { bg: 'bg-indigo-50',  icon: 'text-indigo-500',  value: 'text-indigo-900' },
  amber:   { bg: 'bg-amber-50',   icon: 'text-amber-500',   value: 'text-amber-900' },
  emerald: { bg: 'bg-emerald-50', icon: 'text-emerald-500', value: 'text-emerald-900' },
  rose:    { bg: 'bg-rose-50',    icon: 'text-rose-500',    value: 'text-rose-900' },
};

function StatCard({ icon, label, value, sub, color }: {
  icon: React.ReactNode;
  label: string;
  value: string;
  sub?: string;
  color: string;
}) {
  const c = colorMap[color] || colorMap.slate;
  return (
    <div className={`rounded-lg ${c.bg} border border-slate-100 px-3 py-2.5`}>
      <div className="flex items-center gap-1.5 mb-1">
        <span className={c.icon}>{icon}</span>
        <span className="text-[10px] font-medium uppercase text-slate-400">{label}</span>
      </div>
      <p className={`text-lg font-bold ${c.value} leading-tight`}>{value}</p>
      {sub && <p className="text-[10px] text-slate-400 mt-0.5">{sub}</p>}
    </div>
  );
}

/* ────────────────── Copy Button ────────────────── */

function CopyButton({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <button
      onClick={(e) => { e.stopPropagation(); navigator.clipboard.writeText(text); setCopied(true); setTimeout(() => setCopied(false), 1500); }}
      className="shrink-0 rounded p-1 text-slate-300 hover:text-slate-500 hover:bg-slate-100 transition-colors"
      title="Copy"
    >
      {copied ? <Check className="h-3 w-3 text-emerald-500" /> : <Copy className="h-3 w-3" />}
    </button>
  );
}

/* ────────────────── Tree / Grouping Infrastructure ────────────────── */

interface TreeNode {
  request: ChatLog;
  children: TreeNode[];
  depth: number;
}

/**
 * Build a call-chain tree from a flat request list.
 *
 * Linear chains (A→B→C, each parent has exactly 1 child)
 * stay at the SAME depth — only true branching (parent has 2+ children)
 * increases depth.
 */
function buildCallTree(requests: ChatLog[]): TreeNode[] {
  const byResponseId = new Map<string, ChatLog>();
  for (const req of requests) {
    if (req.response_id) byResponseId.set(req.response_id, req);
  }

  const roots: ChatLog[] = [];
  const childMap = new Map<string, ChatLog[]>();

  for (const req of requests) {
    if (!req.previous_response_id || !byResponseId.has(req.previous_response_id)) {
      roots.push(req);
    } else {
      const parentId = req.previous_response_id;
      if (!childMap.has(parentId)) childMap.set(parentId, []);
      childMap.get(parentId)!.push(req);
    }
  }

  function buildNode(req: ChatLog, depth: number): TreeNode {
    const children = (req.response_id ? childMap.get(req.response_id) : undefined) ?? [];
    const childDepth = children.length > 1 ? depth + 1 : depth;
    return { request: req, depth, children: children.map((c) => buildNode(c, childDepth)) };
  }

  return roots.map((r) => buildNode(r, 0));
}

function flattenTree(nodes: TreeNode[]): TreeNode[] {
  const result: TreeNode[] = [];
  for (const node of nodes) {
    result.push(node);
    result.push(...flattenTree(node.children));
  }
  return result;
}

/** Per-model color palette — cycles for >8 models. */
const MODEL_COLORS = [
  { bar: 'bg-indigo-400',  badge: 'bg-indigo-50 text-indigo-700 ring-indigo-200',  dot: 'bg-indigo-400' },
  { bar: 'bg-sky-400',     badge: 'bg-sky-50 text-sky-700 ring-sky-200',           dot: 'bg-sky-400' },
  { bar: 'bg-violet-400',  badge: 'bg-violet-50 text-violet-700 ring-violet-200',  dot: 'bg-violet-400' },
  { bar: 'bg-amber-400',   badge: 'bg-amber-50 text-amber-700 ring-amber-200',     dot: 'bg-amber-400' },
  { bar: 'bg-teal-400',    badge: 'bg-teal-50 text-teal-700 ring-teal-200',        dot: 'bg-teal-400' },
  { bar: 'bg-pink-400',    badge: 'bg-pink-50 text-pink-700 ring-pink-200',        dot: 'bg-pink-400' },
  { bar: 'bg-orange-400',  badge: 'bg-orange-50 text-orange-700 ring-orange-200',  dot: 'bg-orange-400' },
  { bar: 'bg-cyan-400',    badge: 'bg-cyan-50 text-cyan-700 ring-cyan-200',        dot: 'bg-cyan-400' },
];
const FALLBACK_MODEL_COLOR = { bar: 'bg-slate-300', badge: 'bg-slate-100 text-slate-600 ring-slate-200', dot: 'bg-slate-300' };

type ModelColor = typeof MODEL_COLORS[0];

/** Assign colors to models — sorted alphabetically for consistent mapping across views. */
function assignModelColors(models: string[]): Map<string, ModelColor> {
  const map = new Map<string, ModelColor>();
  const unique = [...new Set(models)].sort();
  unique.forEach((m, i) => map.set(m, MODEL_COLORS[i % MODEL_COLORS.length]));
  return map;
}

/** Build a stable model→color map from the request list. */
function buildModelColorMap(requests: ChatLog[]): Map<string, ModelColor> {
  const seen: string[] = [];
  for (const req of requests) {
    const model = req.model || '';
    if (model && !seen.includes(model)) seen.push(model);
  }
  return assignModelColors(seen);
}

/* ────────────────── Model Segments (grouped view) ────────────────── */

interface ModelSegment {
  model: string;
  items: { node: TreeNode; globalIdx: number }[];
  totalTokens: number;
  totalCost: number;
  successCount: number;
  avgLatencyMs: number;
}

/** Group consecutive same-model requests into segments for the "By Model" view. */
function buildModelSegments(flat: TreeNode[]): ModelSegment[] {
  const segments: ModelSegment[] = [];
  let cur: ModelSegment | null = null;

  flat.forEach((node, idx) => {
    const m = node.request.model || 'unknown';
    if (!cur || cur.model !== m) {
      cur = { model: m, items: [], totalTokens: 0, totalCost: 0, successCount: 0, avgLatencyMs: 0 };
      segments.push(cur);
    }
    cur.items.push({ node, globalIdx: idx });
    cur.totalTokens += node.request.tokens_total ?? 0;
    cur.totalCost += node.request.cost_usd ?? 0;
    if (node.request.status === 'success') cur.successCount++;
  });

  for (const seg of segments) {
    const lats = seg.items.map((i) => i.node.request.latency_ms).filter((l): l is number => l != null);
    seg.avgLatencyMs = lats.length ? lats.reduce((a, b) => a + b, 0) / lats.length : 0;
  }

  return segments;
}

/* ────────────────── Trace Timeline (dual view) ────────────────── */

function TraceTimeline({ requests }: { requests: ChatLog[] }) {
  const [expandedCardIdx, setExpandedCardIdx] = useState<number | null>(null);
  const [viewMode, setViewMode] = useState<'timeline' | 'grouped'>('grouped');
  const [hiddenModels, setHiddenModels] = useState<Set<string>>(new Set());
  const [expandedSegs, setExpandedSegs] = useState<Set<number>>(() => new Set([0]));

  if (!requests || requests.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center py-12 text-slate-400">
        <MessageSquare className="h-8 w-8 mb-2" />
        <p className="text-sm">No requests in this session</p>
      </div>
    );
  }

  const tree = buildCallTree(requests);
  const flat = flattenTree(tree);
  const modelColors = buildModelColorMap(requests);
  const multiModel = modelColors.size > 1;
  // Single-model sessions always use timeline; multi-model defaults to grouped
  const effectiveView = multiModel ? viewMode : 'timeline';

  const toggleModel = (model: string) => {
    setHiddenModels((prev) => {
      const next = new Set(prev);
      next.has(model) ? next.delete(model) : next.add(model);
      return next;
    });
  };

  const toggleSeg = (sIdx: number) => {
    setExpandedSegs((prev) => {
      const next = new Set(prev);
      next.has(sIdx) ? next.delete(sIdx) : next.add(sIdx);
      return next;
    });
  };

  const visibleFlat = hiddenModels.size > 0
    ? flat.filter((n) => !hiddenModels.has(n.request.model || ''))
    : flat;

  const segments = buildModelSegments(visibleFlat);

  return (
    <div className="relative">
      {/* Model legend + view toggle (multi-model only) */}
      {multiModel && (
        <div className="flex items-center gap-3 mb-3 pb-2 border-b border-slate-100">
          {/* Clickable model filter chips */}
          <div className="flex flex-wrap items-center gap-1.5 flex-1">
            {Array.from(modelColors.entries()).map(([model, mc]) => {
              const hidden = hiddenModels.has(model);
              return (
                <button
                  key={model}
                  onClick={() => toggleModel(model)}
                  className={`flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-medium transition-all ${
                    hidden ? 'opacity-30 line-through bg-slate-50 text-slate-400' : `ring-1 ${mc.badge}`
                  }`}
                >
                  <div className={`h-2 w-2 rounded-full ${hidden ? 'bg-slate-300' : mc.dot}`} />
                  {model}
                </button>
              );
            })}
            {hiddenModels.size > 0 && (
              <button onClick={() => setHiddenModels(new Set())} className="text-[10px] text-indigo-500 hover:text-indigo-700 ml-1">
                Reset
              </button>
            )}
          </div>
          {/* View mode toggle */}
          <div className="flex items-center rounded-lg border border-slate-200 bg-slate-50 p-0.5 shrink-0">
            {(['timeline', 'grouped'] as const).map((mode) => (
              <button
                key={mode}
                onClick={() => setViewMode(mode)}
                className={`rounded-md px-2.5 py-1 text-[10px] font-medium transition-all ${
                  effectiveView === mode ? 'bg-white text-slate-700 shadow-sm' : 'text-slate-400 hover:text-slate-600'
                }`}
              >
                {mode === 'timeline' ? 'Timeline' : 'By Model'}
              </button>
            ))}
          </div>
        </div>
      )}

      {/* ─── Grouped view ─── */}
      {effectiveView === 'grouped' && multiModel ? (
        <div className="space-y-1">
          {segments.map((seg, sIdx) => {
            const mc = modelColors.get(seg.model) || FALLBACK_MODEL_COLOR;
            const isOpen = expandedSegs.has(sIdx);
            const prevSeg = sIdx > 0 ? segments[sIdx - 1] : null;
            const firstPrompt = extractSnippet(seg.items[0]?.node.request.prompt_content, 50);
            const lastResponse = extractSnippet(seg.items[seg.items.length - 1]?.node.request.response_content, 50);
            const successPct = seg.items.length > 0 ? Math.round((seg.successCount / seg.items.length) * 100) : 0;

            return (
              <Fragment key={sIdx}>
                {/* Handoff indicator between model switches */}
                {prevSeg && (
                  <div className="flex items-center gap-2 py-1 px-3">
                    <ArrowDown className="h-3 w-3 text-slate-300" />
                    <span className="text-[10px] text-slate-400">
                      {prevSeg.model} → {seg.model}
                    </span>
                  </div>
                )}

                {/* Segment card */}
                <div className={`rounded-lg border overflow-hidden transition-all ${
                  isOpen ? 'border-slate-200 shadow-sm' : 'border-slate-150'
                }`}>
                  {/* Segment header */}
                  <button
                    onClick={() => toggleSeg(sIdx)}
                    className="flex w-full items-center gap-2.5 px-3.5 py-2.5 text-left bg-slate-50/60 hover:bg-slate-50 transition-colors"
                  >
                    {/* Model dot */}
                    <div className={`h-3 w-3 rounded-full shrink-0 ${mc.dot}`} />
                    {/* Model name */}
                    <span className="text-xs font-semibold text-slate-800">{seg.model}</span>
                    {/* Turn count badge */}
                    <span className="rounded-full bg-slate-200 px-1.5 py-0.5 text-[10px] font-medium text-slate-600">
                      {seg.items.length} {seg.items.length === 1 ? 'turn' : 'turns'}
                    </span>

                    {/* Collapsed preview: first prompt → last response */}
                    {!isOpen && firstPrompt && (
                      <span className="flex-1 min-w-0 truncate text-[11px] text-slate-400 italic">
                        &ldquo;{firstPrompt}&rdquo;
                        {lastResponse && seg.items.length > 1 ? ` → "${lastResponse}"` : ''}
                      </span>
                    )}
                    {isOpen && <span className="flex-1" />}

                    {/* Aggregate stats */}
                    <div className="flex items-center gap-2.5 shrink-0 text-[10px] text-slate-400">
                      {seg.totalTokens > 0 && (
                        <span className="inline-flex items-center gap-0.5">
                          <Zap className="h-2.5 w-2.5" />{tokenFmt(seg.totalTokens)}
                        </span>
                      )}
                      {seg.avgLatencyMs > 0 && (
                        <span className="inline-flex items-center gap-0.5">
                          <Timer className="h-2.5 w-2.5" />{Math.round(seg.avgLatencyMs)}ms
                        </span>
                      )}
                      {seg.totalCost > 0 && <span>{costFmt(seg.totalCost)}</span>}
                      <span className={successPct === 100 ? 'text-emerald-500' : successPct >= 50 ? 'text-amber-500' : 'text-rose-500'}>
                        {successPct}%
                      </span>
                    </div>

                    {/* Chevron */}
                    <div className="shrink-0 text-slate-300">
                      {isOpen ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRightIcon className="h-3.5 w-3.5" />}
                    </div>
                  </button>

                  {/* Expanded: individual trace cards within this segment */}
                  {isOpen && (
                    <div className="border-t border-slate-100 p-2 space-y-1.5 bg-white">
                      {seg.items.map(({ node, globalIdx }) => (
                        <TraceNodeCard
                          key={node.request.logid || globalIdx}
                          node={node}
                          idx={globalIdx}
                          expanded={expandedCardIdx === globalIdx}
                          onToggle={() => setExpandedCardIdx(expandedCardIdx === globalIdx ? null : globalIdx)}
                          mc={mc}
                          multiModel={false}
                          showTreeConnectors={false}
                          isLast={false}
                        />
                      ))}
                    </div>
                  )}
                </div>
              </Fragment>
            );
          })}
        </div>
      ) : (
        /* ─── Flat timeline view ─── */
        <div>
          {visibleFlat.map((node, idx) => {
            const mc = (node.request.model && modelColors.get(node.request.model)) || FALLBACK_MODEL_COLOR;
            return (
              <TraceNodeCard
                key={node.request.logid || idx}
                node={node}
                idx={idx}
                expanded={expandedCardIdx === idx}
                onToggle={() => setExpandedCardIdx(expandedCardIdx === idx ? null : idx)}
                mc={mc}
                multiModel={multiModel}
                showTreeConnectors={true}
                isLast={idx === visibleFlat.length - 1}
              />
            );
          })}
        </div>
      )}
    </div>
  );
}

/* ────────────────── Trace Node Card ────────────────── */

function TraceNodeCard({ node, idx, expanded, onToggle, mc, multiModel, showTreeConnectors, isLast }: {
  node: TreeNode;
  idx: number;
  expanded: boolean;
  onToggle: () => void;
  mc: ModelColor;
  multiModel: boolean;
  showTreeConnectors: boolean;
  isLast: boolean;
}) {
  const log = node.request;
  const isSuccess = log.status === 'success';
  const toolCount = log.tools_used?.length ?? 0;

  return (
    <div className="relative" style={{ paddingLeft: showTreeConnectors ? `${node.depth * 28}px` : undefined }}>
      {/* Vertical connector line */}
      {showTreeConnectors && !isLast && (
        <div
          className="absolute w-px bg-slate-200"
          style={{
            left: `${node.depth * 28 + 16}px`,
            top: '40px',
            bottom: expanded ? '-12px' : '0px',
          }}
        />
      )}

      {/* Horizontal connector for child nodes */}
      {showTreeConnectors && node.depth > 0 && (
        <div
          className="absolute h-px bg-slate-200"
          style={{
            left: `${(node.depth - 1) * 28 + 16}px`,
            top: '20px',
            width: '12px',
          }}
        />
      )}

      {/* Card */}
      <div className={`relative mb-2 rounded-lg border transition-all ${
        expanded
          ? 'border-indigo-200 bg-white shadow-sm'
          : 'border-slate-150 bg-white hover:border-slate-300 hover:shadow-sm'
      }`}>
        {/* Left accent bar */}
        <div className={`absolute left-0 top-0 bottom-0 w-[3px] rounded-l-lg ${
          multiModel ? mc.bar : (isSuccess ? 'bg-emerald-400' : 'bg-rose-400')
        }`} />

        {/* Header (clickable) */}
        <button onClick={onToggle} className="flex w-full items-start gap-3 px-4 py-3 text-left">
          {/* Step number */}
          <div className={`mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[10px] font-bold ${
            isSuccess
              ? 'bg-emerald-50 text-emerald-600 ring-1 ring-emerald-200'
              : 'bg-rose-50 text-rose-600 ring-1 ring-rose-200'
          }`}>
            {idx + 1}
          </div>

          <div className="flex-1 min-w-0">
            {/* Badges row */}
            <div className="flex items-center gap-2 flex-wrap">
              {log.model && (
                <span className={`inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium ring-1 ${mc.badge}`}>
                  <Bot className="h-3 w-3" />
                  {log.model}
                </span>
              )}
              {toolCount > 0 && (
                <span className="inline-flex items-center gap-1 rounded-md bg-violet-50 px-2 py-0.5 text-[10px] font-medium text-violet-700 ring-1 ring-violet-100">
                  <Wrench className="h-2.5 w-2.5" />
                  {toolCount} tool{toolCount > 1 ? 's' : ''}
                </span>
              )}
              {!isSuccess && log.error_message && (
                <span className="text-[10px] text-rose-500 truncate max-w-[150px]" title={log.error_message}>
                  {log.error_message}
                </span>
              )}
            </div>

            {/* Prompt / Response preview */}
            <SnippetPreview prompt={log.prompt_content} response={log.response_content} />

            {/* Metrics row */}
            <div className="mt-1.5 flex items-center gap-3 text-[11px] text-slate-400">
              {log.latency_ms != null && (
                <span className="inline-flex items-center gap-0.5">
                  <Timer className="h-3 w-3" />{fmt(log.latency_ms)}
                </span>
              )}
              {log.tokens_total != null && (
                <span className="inline-flex items-center gap-0.5">
                  <Zap className="h-3 w-3" />{log.tokens_total.toLocaleString()} tok
                </span>
              )}
              {log.cost_usd != null && log.cost_usd > 0 && <span>{costFmt(log.cost_usd)}</span>}
              <span className="ml-auto text-[10px] text-slate-300">
                {formatDateTime(log.created_at)}
              </span>
            </div>
          </div>

          {/* Expand chevron */}
          <div className="mt-1 shrink-0 text-slate-300">
            {expanded ? <ChevronDown className="h-4 w-4" /> : <ChevronRightIcon className="h-4 w-4" />}
          </div>
        </button>

        {/* Expanded detail */}
        {expanded && (
          <div className="border-t border-slate-100 px-4 py-3 space-y-4">
            {/* Token breakdown */}
            {(log.tokens_in != null || log.tokens_out != null) && (
              <div className="flex items-center gap-4 text-xs">
                <div className="flex items-center gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400">Input</span>
                  <span className="font-mono text-slate-700">{(log.tokens_in ?? 0).toLocaleString()}</span>
                </div>
                <ArrowRight className="h-3 w-3 text-slate-300" />
                <div className="flex items-center gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400">Output</span>
                  <span className="font-mono text-slate-700">{(log.tokens_out ?? 0).toLocaleString()}</span>
                </div>
                {log.cost_usd != null && (
                  <>
                    <span className="text-slate-200">|</span>
                    <div className="flex items-center gap-2">
                      <span className="text-[10px] font-medium uppercase text-slate-400">Cost</span>
                      <span className="font-mono text-slate-700">{costFmt(log.cost_usd)}</span>
                    </div>
                  </>
                )}
              </div>
            )}

            {/* Tools used */}
            {toolCount > 0 && (
              <div>
                <p className="text-[10px] font-medium uppercase text-slate-400 mb-1.5">Tools</p>
                <div className="flex flex-wrap gap-1.5">
                  {log.tools_used!.map((tool, tIdx) => (
                    <span key={tIdx} className="inline-flex items-center gap-1 rounded-md bg-violet-50 border border-violet-100 px-2 py-1 text-[11px] font-mono text-violet-700">
                      <Wrench className="h-3 w-3 text-violet-400" />
                      {tool.name}
                    </span>
                  ))}
                </div>
              </div>
            )}

            {/* Timing waterfall */}
            {(log.lifecycle_timing || log.handler_timings) && (
              <div>
                <RequestWaterfall log={log} />
                {log.handler_timings && (log.handler_timings as unknown[]).length > 0 && (
                  <details className="mt-2 group">
                    <summary className="cursor-pointer text-[11px] text-slate-400 hover:text-slate-600 select-none flex items-center gap-1">
                      <ChevronRightIcon className="h-3 w-3 group-open:rotate-90 transition-transform" />
                      Handler detail
                    </summary>
                    <div className="mt-2">
                      <PipelineWaterfall log={log} />
                    </div>
                  </details>
                )}
              </div>
            )}

            {/* Prompt content */}
            {log.prompt_content && (
              <ExpandableContent title="Prompt / Input" content={log.prompt_content} variant="blue" />
            )}

            {/* Response content */}
            {log.response_content && (
              <ExpandableContent title="Response / Output" content={log.response_content} variant="green" />
            )}

            {/* Trace IDs */}
            {(log.trace_id || log.span_id || log.response_id) && (
              <div className="flex flex-wrap gap-x-4 gap-y-1 text-[10px] text-slate-400 pt-2 border-t border-slate-100">
                {log.trace_id && <span>trace: <code className="font-mono text-slate-500">{log.trace_id}</code></span>}
                {log.span_id && <span>span: <code className="font-mono text-slate-500">{log.span_id}</code></span>}
                {log.response_id && <span>resp: <code className="font-mono text-slate-500">{log.response_id}</code></span>}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

/* ────────────────── Expandable Content Block ────────────────── */

function ExpandableContent({ title, content, variant }: {
  title: string;
  content: string;
  variant: 'blue' | 'green';
}) {
  const [expanded, setExpanded] = useState(false);
  const formatted = formatContent(content);
  const isLong = formatted.length > 300;
  const colors = variant === 'blue'
    ? { border: 'border-blue-100', bg: 'bg-blue-50/50', title: 'text-blue-600', dot: 'bg-blue-400' }
    : { border: 'border-emerald-100', bg: 'bg-emerald-50/50', title: 'text-emerald-600', dot: 'bg-emerald-400' };

  return (
    <div>
      <div className="flex items-center gap-2 mb-1.5">
        <div className={`h-2 w-2 rounded-full ${colors.dot}`} />
        <span className={`text-[10px] font-semibold uppercase ${colors.title}`}>{title}</span>
        {isLong && (
          <button
            onClick={() => setExpanded(!expanded)}
            className="ml-auto text-[10px] text-slate-400 hover:text-slate-600"
          >
            {expanded ? 'Collapse' : 'Expand'}
          </button>
        )}
      </div>
      <pre className={`rounded-lg ${colors.border} border ${colors.bg} p-3 text-[11px] text-slate-700 font-mono whitespace-pre-wrap break-words overflow-auto ${
        expanded ? 'max-h-[500px]' : 'max-h-32'
      } transition-all`}>
        {formatted}
      </pre>
    </div>
  );
}

/* ────────────────── Snippet Preview (inline in card) ────────────────── */

/** Shows a compact prompt→response preview so each turn is distinguishable. */
function SnippetPreview({ prompt, response }: { prompt?: string | null; response?: string | null }) {
  const promptSnippet = extractSnippet(prompt, 72);
  const responseSnippet = extractSnippet(response, 72);

  if (!promptSnippet && !responseSnippet) return null;

  return (
    <div className="mt-1.5 space-y-1 text-[11px]">
      {promptSnippet && (
        <div className="flex items-start gap-1.5">
          <User className="mt-px h-3 w-3 shrink-0 text-blue-400" />
          <span className="text-slate-600 line-clamp-1">{promptSnippet}</span>
        </div>
      )}
      {responseSnippet && (
        <div className="flex items-start gap-1.5">
          <Sparkles className="mt-px h-3 w-3 shrink-0 text-emerald-400" />
          <span className="text-slate-500 line-clamp-1">{responseSnippet}</span>
        </div>
      )}
    </div>
  );
}
