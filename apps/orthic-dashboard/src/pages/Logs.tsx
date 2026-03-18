import { useState, useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useSearchParams } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { chatLogsApi, ChatLog } from '@/api/console';
import { Card, Button, StatusBadge, StatusBadgeProps, Modal, ModalFooter } from '@/components/ui';
import { Search, RefreshCw, Eye, ChevronLeft, ChevronRight, Clock, AlertTriangle, X, GitCompare, ChevronDown, ChevronUp, MessageSquare, Zap, Activity, Copy, Check } from 'lucide-react';
import { PipelineWaterfall } from '@/components/trace/PipelineWaterfall';
import { RequestWaterfall } from '@/components/trace/RequestWaterfall';
import { TraceComparison } from '@/components/trace/TraceComparison';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

export function LogsPage() {
  const { t } = useTranslation();
  const [searchParams, setSearchParams] = useSearchParams();
  const [search, setSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [statusFilter, setStatusFilter] = useState<string>('all');
  const [sessionFilter, setSessionFilter] = useState<string>(searchParams.get('session_id') || '');
  const [page, setPage] = useState(1);
  const [selectedLog, setSelectedLog] = useState<ChatLog | null>(null);
  const [compareSelection, setCompareSelection] = useState<ChatLog[]>([]);
  const [showComparison, setShowComparison] = useState(false);
  const pageSize = 20;

  // Debounce search input and reset page
  useEffect(() => {
    const timer = setTimeout(() => {
      setDebouncedSearch(search);
      setPage(1);
    }, 300);
    return () => clearTimeout(timer);
  }, [search]);

  // Fetch logs
  const { data, isLoading, refetch, isFetching, error } = useQuery({
    queryKey: ['chat-logs', page, pageSize, statusFilter, debouncedSearch, sessionFilter],
    queryFn: () =>
      chatLogsApi.list({
        page,
        per_page: pageSize,
        ...(statusFilter !== 'all' && { status: statusFilter }),
        ...(debouncedSearch && { logid: debouncedSearch }),
        ...(sessionFilter && { session_id: sessionFilter }),
      }),
    refetchInterval: 30000,
  });

  const getStatusColor = (status: string): StatusBadgeProps['status'] => {
    switch (status) {
      case 'success':
        return 'active';
      case 'error':
        return 'error';
      case 'pending':
        return 'pending';
      default:
        return 'inactive';
    }
  };

  const logs = data?.data;
  const panelOpen = !!selectedLog;

  return (
    <div className="space-y-6">
      {/* Header Actions */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="relative w-64">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              placeholder={t('logs.searchLogs')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-10 w-full rounded-lg border border-slate-200 bg-white pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>
          <select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            className="h-10 w-32 rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
          >
            <option value="all">{t('logs.allStatus')}</option>
            <option value="success">{t('logs.success')}</option>
            <option value="error">{t('logs.error')}</option>
            <option value="pending">{t('logs.pending')}</option>
          </select>
        </div>
        <div className="flex items-center gap-2">
          {compareSelection.length > 0 && (
            <div className="flex items-center gap-2">
              <span className="text-xs text-slate-500">
                {compareSelection.length}/2 {t('logs.selected')}
              </span>
              {compareSelection.length === 2 && (
                <Button
                  variant="primary"
                  size="sm"
                  onClick={() => setShowComparison(true)}
                  icon={<GitCompare className="h-3.5 w-3.5" />}
                >
                  {t('logs.compare')}
                </Button>
              )}
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setCompareSelection([])}
              >
                {t('logs.clear')}
              </Button>
            </div>
          )}
          <Button
            variant="secondary"
            onClick={() => refetch()}
            loading={isFetching}
            icon={<RefreshCw className="h-4 w-4" />}
          >
            {t('common.refresh')}
          </Button>
        </div>
      </div>

      {/* Session filter badge */}
      {sessionFilter && (
        <div className="flex items-center gap-2 text-sm">
          <span className="text-slate-500">{t('logs.filteredBySession')}:</span>
          <span className="inline-flex items-center gap-1 rounded-full bg-indigo-50 px-3 py-1 font-mono text-xs text-indigo-700">
            {sessionFilter.length > 24 ? `${sessionFilter.slice(0, 12)}...${sessionFilter.slice(-8)}` : sessionFilter}
            <button
              onClick={() => {
                setSessionFilter('');
                setSearchParams({});
                setPage(1);
              }}
              className="ml-1 rounded-full p-0.5 hover:bg-indigo-100"
              title={t('common.close')}
            >
              <X className="h-3 w-3" />
            </button>
          </span>
        </div>
      )}

      {/* Error Banner */}
      {error && (
        <div className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          <AlertTriangle className="h-4 w-4 shrink-0" />
          <span>{t('logs.fetchError', 'Failed to load logs. Check that the console API is running.')}</span>
          <Button variant="secondary" size="sm" onClick={() => refetch()} className="ml-auto">
            {t('common.retry', 'Retry')}
          </Button>
        </div>
      )}

      {/* Main layout: table + side panel */}
      <div className="flex gap-0">
        {/* Logs Table */}
        <div className={`transition-all duration-300 ${panelOpen ? 'w-[45%] min-w-[400px]' : 'w-full'}`}>
          <Card padding="none">
            <div className="overflow-x-auto">
              <table className="w-full">
                <thead>
                  <tr className="border-b border-slate-200 bg-slate-50">
                    <th className="w-10 px-3 py-3">
                      <span className="sr-only">Compare</span>
                    </th>
                    <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.requestId')}</th>
                    <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.model')}</th>
                    <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('common.status')}</th>
                    {!panelOpen && (
                      <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.tokens')}</th>
                    )}
                    <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.latency')}</th>
                    <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.time')}</th>
                    {!panelOpen && (
                      <th className="px-4 py-3 text-right text-xs font-medium uppercase text-slate-500">{t('logs.actions')}</th>
                    )}
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {isLoading ? (
                    Array.from({ length: 10 }).map((_, i) => (
                      <tr key={i}>
                        <td className="px-3 py-3"><div className="h-3.5 w-3.5 animate-pulse rounded bg-slate-100" /></td>
                        <td className="px-4 py-3"><div className="h-4 w-32 animate-pulse rounded bg-slate-100" /></td>
                        <td className="px-4 py-3"><div className="h-4 w-24 animate-pulse rounded bg-slate-100" /></td>
                        <td className="px-4 py-3"><div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" /></td>
                        {!panelOpen && <td className="px-4 py-3"><div className="h-4 w-16 animate-pulse rounded bg-slate-100" /></td>}
                        <td className="px-4 py-3"><div className="h-4 w-12 animate-pulse rounded bg-slate-100" /></td>
                        <td className="px-4 py-3"><div className="h-4 w-20 animate-pulse rounded bg-slate-100" /></td>
                        {!panelOpen && <td className="px-4 py-3"><div className="h-8 w-8 animate-pulse rounded bg-slate-100" /></td>}
                      </tr>
                    ))
                  ) : logs && logs.length > 0 ? (
                    logs.map((log) => {
                      const isSelected = compareSelection.some((s) => s.logid === log.logid);
                      const isActive = selectedLog?.logid === log.logid;
                      return (
                      <tr
                        key={log.logid}
                        className={`hover:bg-slate-50 transition-colors cursor-pointer ${isSelected ? 'bg-indigo-50/50' : ''} ${isActive ? 'bg-indigo-50 border-l-2 border-l-indigo-500' : ''}`}
                        onClick={() => setSelectedLog(log)}
                      >
                        <td className="px-3 py-3" onClick={(e) => e.stopPropagation()}>
                          <input
                            type="checkbox"
                            checked={isSelected}
                            onChange={() => {
                              if (isSelected) {
                                setCompareSelection((prev) => prev.filter((s) => s.logid !== log.logid));
                              } else if (compareSelection.length < 2) {
                                setCompareSelection((prev) => [...prev, log]);
                              }
                            }}
                            disabled={!isSelected && compareSelection.length >= 2}
                            className="h-3.5 w-3.5 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                          />
                        </td>
                        <td className="px-4 py-3">
                          <code className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-xs text-slate-700 whitespace-nowrap" title={log.logid}>
                            {panelOpen && log.logid && log.logid.length > 16
                              ? `${log.logid.slice(0, 8)}…${log.logid.slice(-4)}`
                              : log.logid}
                          </code>
                        </td>
                        <td className="px-4 py-3 text-sm text-slate-900">{log.model}</td>
                        <td className="px-4 py-3">
                          <StatusBadge status={getStatusColor(log.status)}>{log.status}</StatusBadge>
                        </td>
                        {!panelOpen && (
                          <td className="px-4 py-3 text-sm text-slate-500">
                            {log.tokens_in != null || log.tokens_out != null ? (
                              <span title={`In: ${log.tokens_in ?? 0} / Out: ${log.tokens_out ?? 0}`}>
                                {((log.tokens_in ?? 0) + (log.tokens_out ?? 0)).toLocaleString()}
                              </span>
                            ) : log.tokens_total ? `${log.tokens_total.toLocaleString()}` : '—'}
                          </td>
                        )}
                        <td className="px-4 py-3 text-sm text-slate-500">
                          {log.latency_ms ? `${log.latency_ms}ms` : '—'}
                        </td>
                        <td className="px-4 py-3 text-sm text-slate-500">
                          <span title={formatDateTime(log.created_at)}>{formatRelativeTime(log.created_at)}</span>
                        </td>
                        {!panelOpen && (
                          <td className="px-4 py-3">
                            <div className="flex justify-end">
                              <button
                                onClick={(e) => { e.stopPropagation(); setSelectedLog(log); }}
                                className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                                title={t('logs.viewDetails')}
                              >
                                <Eye className="h-4 w-4" />
                              </button>
                            </div>
                          </td>
                        )}
                      </tr>
                      );
                    })
                  ) : (
                    <tr>
                      <td colSpan={panelOpen ? 6 : 8} className="px-6 py-12 text-center">
                        <div className="text-slate-500">
                          <Clock className="mx-auto h-12 w-12 text-slate-300" />
                          <p className="mt-4 text-lg font-medium text-slate-900">{t('logs.noLogsFound')}</p>
                          <p className="mt-1 text-sm text-slate-500">{t('logs.logsWillAppear')}</p>
                        </div>
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>

            {/* Pagination */}
            {data && data.total > pageSize && (
              <div className="flex items-center justify-between border-t border-slate-200 px-6 py-3">
                <p className="text-sm text-slate-500">
                  {t('logs.page')} {page} {t('logs.of')} {Math.ceil(data.total / pageSize)} ({data.total} {t('common.total')})
                </p>
                <div className="flex items-center gap-2">
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={page === 1}
                    onClick={() => setPage(page - 1)}
                    icon={<ChevronLeft className="h-4 w-4" />}
                  >
                    {t('logs.previousPage')}
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={page * pageSize >= data.total}
                    onClick={() => setPage(page + 1)}
                  >
                    {t('logs.nextPage')}
                    <ChevronRight className="ml-1 h-4 w-4" />
                  </Button>
                </div>
              </div>
            )}
          </Card>
        </div>

        {/* Right Detail Panel */}
        {panelOpen && selectedLog && (
          <div className="w-[55%] min-w-[500px] border-l border-slate-200 bg-white">
            <LogDetailPanel log={selectedLog} onClose={() => setSelectedLog(null)} />
          </div>
        )}
      </div>

      {/* Trace Comparison Modal */}
      <Modal
        isOpen={showComparison && compareSelection.length === 2}
        onClose={() => setShowComparison(false)}
        title={t('logs.traceComparison')}
        size="xl"
      >
        {compareSelection.length === 2 && (
          <div className="space-y-4">
            <div className="flex items-center gap-3 text-xs text-slate-500">
              <span className="inline-flex items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-full bg-indigo-500" />
                <span className="font-medium text-indigo-600">A:</span>
                <code className="font-mono">{compareSelection[0].logid?.slice(0, 12)}...</code>
              </span>
              <span className="text-slate-300">vs</span>
              <span className="inline-flex items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-full bg-amber-500" />
                <span className="font-medium text-amber-600">B:</span>
                <code className="font-mono">{compareSelection[1].logid?.slice(0, 12)}...</code>
              </span>
            </div>
            <TraceComparison logA={compareSelection[0]} logB={compareSelection[1]} />
            <ModalFooter>
              <Button variant="secondary" onClick={() => setShowComparison(false)}>
                {t('logs.close')}
              </Button>
            </ModalFooter>
          </div>
        )}
      </Modal>
    </div>
  );
}

/** Collapsible section used in log detail view. */
function DetailSection({ title, icon, children, defaultOpen = false }: {
  title: string;
  icon: React.ReactNode;
  children: React.ReactNode;
  defaultOpen?: boolean;
}) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <div className="rounded-lg border border-slate-200">
      <button
        onClick={() => setOpen(!open)}
        className="flex w-full items-center justify-between px-4 py-3 text-left hover:bg-slate-50 transition-colors"
      >
        <div className="flex items-center gap-2">
          {icon}
          <span className="text-sm font-medium text-slate-700">{title}</span>
        </div>
        {open ? <ChevronUp className="h-4 w-4 text-slate-400" /> : <ChevronDown className="h-4 w-4 text-slate-400" />}
      </button>
      {open && <div className="border-t border-slate-200 px-4 py-3">{children}</div>}
    </div>
  );
}

/** Format JSON content for display — pretty-print if valid JSON, otherwise show raw. */
function formatContent(content: string): string {
  try {
    const parsed = JSON.parse(content);
    return JSON.stringify(parsed, null, 2);
  } catch {
    return content;
  }
}

/** Copyable mono text — click to copy, shows a brief check icon. */
function CopyableText({ text, className }: { text: string; className?: string }) {
  const [copied, setCopied] = useState(false);
  const handleCopy = () => {
    navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  return (
    <button
      onClick={handleCopy}
      className={`group inline-flex items-center gap-1.5 font-mono text-xs text-slate-600 hover:text-slate-900 transition-colors ${className || ''}`}
      title="Click to copy"
    >
      <span className="break-all text-left">{text}</span>
      {copied ? (
        <Check className="h-3 w-3 text-emerald-500 shrink-0" />
      ) : (
        <Copy className="h-3 w-3 text-slate-300 group-hover:text-slate-500 shrink-0" />
      )}
    </button>
  );
}

/** Right-side detail panel for a single log entry. */
function LogDetailPanel({ log, onClose }: { log: ChatLog; onClose: () => void }) {
  const { t } = useTranslation();
  const panelRef = useRef<HTMLDivElement>(null);

  // Escape key closes panel
  useEffect(() => {
    const handleEscape = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', handleEscape);
    return () => document.removeEventListener('keydown', handleEscape);
  }, [onClose]);

  // Scroll to top when log changes
  useEffect(() => {
    panelRef.current?.scrollTo({ top: 0 });
  }, [log.logid]);

  const getStatusColor = (status: string): StatusBadgeProps['status'] => {
    switch (status) {
      case 'success': return 'active';
      case 'error': return 'error';
      case 'pending': return 'pending';
      default: return 'inactive';
    }
  };

  const costUsd = log.cost_usd != null ? `$${log.cost_usd.toFixed(6)}` : null;

  return (
    <div className="flex h-[calc(100vh-180px)] flex-col">
      {/* Panel Header */}
      <div className="flex items-center justify-between border-b border-slate-200 px-5 py-3 shrink-0">
        <div className="flex items-center gap-3">
          <h3 className="text-sm font-semibold text-slate-900">{t('logs.requestDetails')}</h3>
          <StatusBadge status={getStatusColor(log.status)}>{log.status}</StatusBadge>
        </div>
        <button
          onClick={onClose}
          className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
          title={t('common.close')}
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* Scrollable Content */}
      <div ref={panelRef} className="flex-1 overflow-y-auto px-5 py-4 space-y-4">
        {/* Summary Grid */}
        <div className="grid grid-cols-3 gap-2">
          <SummaryCard label={t('logs.model')} value={log.model || '—'} />
          <SummaryCard
            label={t('logs.tokens')}
            value={
              log.tokens_in != null || log.tokens_out != null
                ? `${(log.tokens_in ?? 0).toLocaleString()} / ${(log.tokens_out ?? 0).toLocaleString()}`
                : log.tokens_total ? log.tokens_total.toLocaleString() : '—'
            }
            sub={log.tokens_in != null ? 'in / out' : undefined}
          />
          <SummaryCard label={t('logs.latency')} value={log.latency_ms ? `${log.latency_ms}ms` : '—'} sub={log.ttft_ms ? `TTFT: ${log.ttft_ms}ms` : undefined} />
          <SummaryCard label={t('logs.cost')} value={costUsd || '—'} />
          <SummaryCard label={t('logs.provider')} value={log.provider || '—'} sub={log.is_streaming ? 'streaming' : undefined} />
          <SummaryCard label={t('logs.route')} value={log.route_id || '—'} mono />
        </div>

        {/* IDs */}
        <div className="space-y-2 rounded-lg bg-slate-50 px-4 py-3">
          <div className="flex items-start justify-between gap-2">
            <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">Log ID</span>
            <CopyableText text={log.logid} />
          </div>
          {log.api_key_id && (
            <div className="flex items-start justify-between gap-2">
              <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">API Key</span>
              <CopyableText text={log.api_key_id} />
            </div>
          )}
          <div className="flex items-start justify-between gap-2">
            <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">{t('logs.time')}</span>
            <span className="text-xs text-slate-600">{formatDateTime(log.created_at)}</span>
          </div>
        </div>

        {/* Error Message */}
        {log.error_message && (
          <div className="rounded-lg bg-rose-50 border border-rose-200 p-3">
            <div className="flex items-start gap-2">
              <AlertTriangle className="h-4 w-4 text-rose-500 mt-0.5 shrink-0" />
              <div>
                <p className="text-xs font-medium text-rose-700">{t('logs.error')}</p>
                <p className="mt-1 text-xs text-rose-600">{log.error_message}</p>
              </div>
            </div>
          </div>
        )}

        {/* Risk */}
        {log.risk_level && (
          <div className="rounded-lg bg-amber-50 border border-amber-200 p-3">
            <div className="flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 text-amber-500" />
              <span className="text-xs font-medium text-amber-700">Risk: {log.risk_level}</span>
              {log.risk_types && log.risk_types.length > 0 && (
                <div className="flex gap-1 ml-2">
                  {log.risk_types.map((rt) => (
                    <span key={rt} className="rounded-full bg-amber-100 px-2 py-0.5 text-[10px] text-amber-700">{rt}</span>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        {/* Prompt Content */}
        <DetailSection
          title={t('logs.promptRequest')}
          icon={<MessageSquare className="h-4 w-4 text-blue-500" />}
          defaultOpen={!!log.prompt_content}
        >
          {log.prompt_content ? (
            <pre className="max-h-80 overflow-auto rounded-lg bg-slate-50 p-3 text-xs text-slate-700 whitespace-pre-wrap break-words font-mono">
              {formatContent(log.prompt_content)}
            </pre>
          ) : (
            <p className="text-xs text-slate-400 italic">{t('logs.noPromptContent')}</p>
          )}
        </DetailSection>

        {/* Response Content */}
        <DetailSection
          title={t('logs.responseOutput')}
          icon={<Zap className="h-4 w-4 text-emerald-500" />}
          defaultOpen={!!log.response_content}
        >
          {log.response_content ? (
            <pre className="max-h-80 overflow-auto rounded-lg bg-slate-50 p-3 text-xs text-slate-700 whitespace-pre-wrap break-words font-mono">
              {formatContent(log.response_content)}
            </pre>
          ) : (
            <p className="text-xs text-slate-400 italic">{t('logs.noResponseContent')}</p>
          )}
        </DetailSection>

        {/* Timing & Performance */}
        {(log.pipeline_timing || log.handler_timings || log.lifecycle_timing) && (
          <DetailSection
            title={t('logs.timing', 'Timing')}
            icon={<Activity className="h-4 w-4 text-indigo-500" />}
            defaultOpen={false}
          >
            <div className="space-y-4">
              {/* Request lifecycle waterfall (user-friendly) */}
              <RequestWaterfall log={log} />

              {/* Simple phase summary (user-friendly) */}
              {log.pipeline_timing && Object.keys(log.pipeline_timing).length > 0 && (
                <div>
                  <p className="text-xs font-medium text-slate-500 mb-2">{t('logs.phaseSummary', 'Phase Summary')}</p>
                  <div className="flex flex-wrap gap-2">
                    {Object.entries(log.pipeline_timing).map(([phase, ms]) => {
                      const numMs = typeof ms === 'number' ? ms : 0;
                      const label = phase.replace(/_ms$/, '').replace(/_/g, ' ');
                      return (
                        <div key={phase} className="rounded-md bg-slate-50 border border-slate-200 px-3 py-1.5 text-center">
                          <p className="text-[10px] text-slate-400 capitalize">{label}</p>
                          <p className="text-sm font-mono font-semibold text-slate-700">{numMs}ms</p>
                        </div>
                      );
                    })}
                    {log.latency_ms && (
                      <div className="rounded-md bg-indigo-50 border border-indigo-200 px-3 py-1.5 text-center">
                        <p className="text-[10px] text-indigo-400">{t('logs.totalLatency', 'total')}</p>
                        <p className="text-sm font-mono font-semibold text-indigo-700">{log.latency_ms}ms</p>
                      </div>
                    )}
                  </div>
                </div>
              )}

              {/* Handler-level detail (debug, collapsed) */}
              {log.handler_timings && (log.handler_timings as unknown[]).length > 0 && (
                <details className="group">
                  <summary className="cursor-pointer text-xs text-slate-400 hover:text-slate-600 select-none flex items-center gap-1">
                    <ChevronDown className="h-3 w-3 group-open:rotate-180 transition-transform" />
                    {t('logs.handlerDetail', 'Handler detail (debug)')}
                  </summary>
                  <div className="mt-2">
                    <PipelineWaterfall log={log} />
                  </div>
                </details>
              )}
            </div>
          </DetailSection>
        )}

        {/* Trace Context */}
        {(log.session_id || log.span_id || log.response_id) && (
          <DetailSection
            title={t('logs.traceSession')}
            icon={<GitCompare className="h-4 w-4 text-violet-500" />}
            defaultOpen={false}
          >
            <div className="space-y-2">
              {log.session_id && (
                <div className="flex items-start justify-between gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">Session</span>
                  <CopyableText text={log.session_id} />
                </div>
              )}
              {log.span_id && (
                <div className="flex items-start justify-between gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">Span</span>
                  <CopyableText text={log.span_id} />
                </div>
              )}
              {log.response_id && (
                <div className="flex items-start justify-between gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">Response</span>
                  <CopyableText text={log.response_id} />
                </div>
              )}
              {log.previous_response_id && (
                <div className="flex items-start justify-between gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">Prev Response</span>
                  <CopyableText text={log.previous_response_id} />
                </div>
              )}
              {log.fallback_used && (
                <div className="flex items-start justify-between gap-2">
                  <span className="text-[10px] font-medium uppercase text-slate-400 shrink-0 pt-0.5">Fallback</span>
                  <span className="text-xs text-amber-600">Used (from {log.fallback_from_route_id || 'unknown'})</span>
                </div>
              )}
            </div>
          </DetailSection>
        )}
      </div>
    </div>
  );
}

/** Small summary card for the detail panel grid. */
function SummaryCard({ label, value, sub, mono }: { label: string; value: string; sub?: string; mono?: boolean }) {
  return (
    <div className="rounded-lg border border-slate-200 bg-white px-3 py-2">
      <p className="text-[10px] font-medium uppercase text-slate-400">{label}</p>
      <p className={`mt-0.5 text-sm font-semibold text-slate-900 truncate ${mono ? 'font-mono text-xs' : ''}`} title={value}>
        {value}
      </p>
      {sub && <p className="text-[10px] text-slate-400 mt-0.5">{sub}</p>}
    </div>
  );
}
