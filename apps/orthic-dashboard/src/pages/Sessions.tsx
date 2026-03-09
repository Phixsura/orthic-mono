import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { sessionsApi, Session } from '@/api/console';
import { Card, Button } from '@/components/ui';
import {
  RefreshCw,
  ChevronLeft,
  ChevronRight,
  MessageSquare,
  Clock,
  Hash,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

function costFmt(usd: number): string {
  if (usd < 0.01) return `$${usd.toFixed(6)}`;
  return `$${usd.toFixed(4)}`;
}

function durationFmt(first: string, last: string): string {
  const ms = new Date(last).getTime() - new Date(first).getTime();
  if (ms < 1000) return `${ms}ms`;
  if (ms < 60000) return `${(ms / 1000).toFixed(1)}s`;
  return `${(ms / 60000).toFixed(1)}m`;
}

export function SessionsPage() {
  const [page, setPage] = useState(1);
  const [modelFilter, setModelFilter] = useState('');
  const [statusFilter, setStatusFilter] = useState<'all' | 'success' | 'error'>('all');
  const navigate = useNavigate();
  const { t } = useTranslation();
  const pageSize = 20;

  // Fetch sessions list
  const { data, isLoading, error, refetch, isFetching } = useQuery({
    queryKey: ['sessions', page, pageSize],
    queryFn: () => sessionsApi.list({ page, per_page: pageSize }),
    refetchInterval: 30000,
  });

  const sessions = data?.data;

  const filteredSessions = sessions?.filter((s: Session) => {
    if (modelFilter && !s.models.some((m) => m.toLowerCase().includes(modelFilter.toLowerCase()))) {
      return false;
    }
    if (statusFilter === 'success' && s.error_count > 0) return false;
    if (statusFilter === 'error' && s.error_count === 0) return false;
    return true;
  });

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold text-slate-900">{t('sessions.title')}</h2>
          <p className="text-sm text-slate-500">
            {t('sessions.subtitle')}
          </p>
        </div>
        <Button
          variant="secondary"
          size="sm"
          onClick={() => refetch()}
          disabled={isFetching}
        >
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
          onChange={(e) => {
            setModelFilter(e.target.value);
            setPage(1);
          }}
          className="h-9 w-48 rounded-lg border border-slate-200 bg-white px-3 text-sm placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
        />
        <select
          value={statusFilter}
          onChange={(e) => {
            setStatusFilter(e.target.value as 'all' | 'success' | 'error');
            setPage(1);
          }}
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

      {/* Sessions table */}
      <Card>
        {isLoading ? (
          <div className="flex h-48 items-center justify-center text-slate-400">
            {t('sessions.loading')}
          </div>
        ) : !sessions || sessions.length === 0 ? (
          <div className="flex h-48 flex-col items-center justify-center text-slate-400">
            <MessageSquare className="mb-2 h-8 w-8" />
            <p>{t('sessions.noSessions')}</p>
            <p className="text-xs mt-1">{t('sessions.noSessionsHint')}</p>
          </div>
        ) : !filteredSessions || filteredSessions.length === 0 ? (
          <div className="flex h-48 flex-col items-center justify-center text-slate-400">
            <MessageSquare className="mb-2 h-8 w-8" />
            <p>{t('sessions.noMatchingFilters')}</p>
            <p className="text-xs mt-1">{t('sessions.noMatchingFiltersHint')}</p>
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b border-slate-100 text-left text-xs font-medium uppercase text-slate-400">
                  <th className="px-4 py-3">{t('sessions.columnSession')}</th>
                  <th className="px-4 py-3">{t('sessions.columnRequests')}</th>
                  <th className="px-4 py-3">{t('sessions.columnModels')}</th>
                  <th className="px-4 py-3">{t('sessions.columnTokens')}</th>
                  <th className="px-4 py-3">{t('sessions.columnCost')}</th>
                  <th className="px-4 py-3">{t('sessions.columnAvgLatency')}</th>
                  <th className="px-4 py-3">{t('sessions.columnDuration')}</th>
                  <th className="px-4 py-3">{t('sessions.columnSuccess')}</th>
                  <th className="px-4 py-3">{t('sessions.columnLastActive')}</th>
                </tr>
              </thead>
              <tbody>
                {filteredSessions.map((s: Session) => {
                  const successRate = s.request_count > 0
                    ? ((s.success_count / s.request_count) * 100).toFixed(0)
                    : '0';

                  return (
                    <tr
                      key={s.session_id}
                      className="border-b border-slate-50 transition-colors hover:bg-slate-50 cursor-pointer"
                      onClick={() => navigate(`/sessions/${s.session_id}`)}
                    >
                      <td className="px-4 py-3">
                        <span className="font-mono text-xs text-slate-700 truncate max-w-[180px] inline-block" title={s.session_id}>
                          {s.session_id.length > 20
                            ? `${s.session_id.slice(0, 8)}...${s.session_id.slice(-8)}`
                            : s.session_id}
                        </span>
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-1.5">
                          <Hash className="h-3 w-3 text-slate-400" />
                          <span className="font-medium">{s.request_count}</span>
                        </div>
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex flex-wrap gap-1">
                          {s.models.slice(0, 2).map((m) => (
                            <span
                              key={m}
                              className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600"
                            >
                              {m}
                            </span>
                          ))}
                          {s.models.length > 2 && (
                            <span className="text-[10px] text-slate-400">+{s.models.length - 2}</span>
                          )}
                        </div>
                      </td>
                      <td className="px-4 py-3 font-mono text-xs text-slate-600">
                        {(s.total_tokens_in + s.total_tokens_out).toLocaleString()}
                      </td>
                      <td className="px-4 py-3 font-mono text-xs text-slate-600">
                        {costFmt(s.total_cost_usd)}
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-1">
                          <Clock className="h-3 w-3 text-slate-400" />
                          <span className="font-mono text-xs text-slate-600">
                            {s.avg_latency_ms != null ? `${Math.round(s.avg_latency_ms)}ms` : '-'}
                          </span>
                        </div>
                      </td>
                      <td className="px-4 py-3 font-mono text-xs text-slate-500">
                        {durationFmt(s.first_request_at, s.last_request_at)}
                      </td>
                      <td className="px-4 py-3">
                        <span
                          className={`text-xs font-medium ${
                            Number(successRate) >= 90
                              ? 'text-emerald-600'
                              : Number(successRate) >= 50
                                ? 'text-amber-600'
                                : 'text-rose-600'
                          }`}
                        >
                          {successRate}%
                        </span>
                        {s.error_count > 0 && (
                          <span className="ml-1 text-[10px] text-rose-400">
                            ({s.error_count} {t('sessions.errLabel')})
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-3 text-xs text-slate-500" title={formatDateTime(s.last_request_at)}>
                        {formatRelativeTime(s.last_request_at)}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}

        {/* Pagination */}
        {data && data.total_pages > 1 && (
          <div className="flex items-center justify-between border-t border-slate-100 px-4 py-3">
            <span className="text-xs text-slate-500">
              {t('sessions.pagination', { page, totalPages: data.total_pages, total: data.total })}
            </span>
            <div className="flex items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setPage((p) => Math.max(1, p - 1))}
                disabled={page <= 1}
              >
                <ChevronLeft className="h-4 w-4" />
              </Button>
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setPage((p) => Math.min(data.total_pages, p + 1))}
                disabled={page >= data.total_pages}
              >
                <ChevronRight className="h-4 w-4" />
              </Button>
            </div>
          </div>
        )}
      </Card>

    </div>
  );
}
