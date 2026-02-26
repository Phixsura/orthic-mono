import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { sessionsApi, Session } from '@/api/console';
import { Card, Button, Modal, ModalFooter } from '@/components/ui';
import {
  RefreshCw,
  ChevronLeft,
  ChevronRight,
  MessageSquare,
  Clock,
  Hash,
} from 'lucide-react';
import { SessionTimeline } from '@/components/trace/SessionTimeline';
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
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const pageSize = 20;

  // Fetch sessions list
  const { data, isLoading, refetch, isFetching } = useQuery({
    queryKey: ['sessions', page, pageSize],
    queryFn: () => sessionsApi.list({ page, per_page: pageSize }),
    refetchInterval: 30000,
  });

  // Fetch session detail when selected
  const { data: detail, isLoading: detailLoading } = useQuery({
    queryKey: ['session-detail', selectedSessionId],
    queryFn: () => sessionsApi.get(selectedSessionId!),
    enabled: !!selectedSessionId,
  });

  const sessions = data?.data;

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold text-slate-900">Sessions</h2>
          <p className="text-sm text-slate-500">
            Multi-request conversation sessions grouped by session ID
          </p>
        </div>
        <Button
          variant="secondary"
          size="sm"
          onClick={() => refetch()}
          disabled={isFetching}
        >
          <RefreshCw className={`mr-1.5 h-3.5 w-3.5 ${isFetching ? 'animate-spin' : ''}`} />
          Refresh
        </Button>
      </div>

      {/* Sessions table */}
      <Card>
        {isLoading ? (
          <div className="flex h-48 items-center justify-center text-slate-400">
            Loading sessions...
          </div>
        ) : !sessions || sessions.length === 0 ? (
          <div className="flex h-48 flex-col items-center justify-center text-slate-400">
            <MessageSquare className="mb-2 h-8 w-8" />
            <p>No sessions found</p>
            <p className="text-xs mt-1">Sessions appear when requests include an X-Session-Id header</p>
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b border-slate-100 text-left text-xs font-medium uppercase text-slate-400">
                  <th className="px-4 py-3">Session</th>
                  <th className="px-4 py-3">Requests</th>
                  <th className="px-4 py-3">Models</th>
                  <th className="px-4 py-3">Tokens</th>
                  <th className="px-4 py-3">Cost</th>
                  <th className="px-4 py-3">Avg Latency</th>
                  <th className="px-4 py-3">Duration</th>
                  <th className="px-4 py-3">Success</th>
                  <th className="px-4 py-3">Last Active</th>
                </tr>
              </thead>
              <tbody>
                {sessions.map((s: Session) => {
                  const successRate = s.request_count > 0
                    ? ((s.success_count / s.request_count) * 100).toFixed(0)
                    : '0';

                  return (
                    <tr
                      key={s.session_id}
                      className="border-b border-slate-50 transition-colors hover:bg-slate-50 cursor-pointer"
                      onClick={() => setSelectedSessionId(s.session_id)}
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
                            ({s.error_count} err)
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
              Page {page} of {data.total_pages} ({data.total} sessions)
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

      {/* Session detail modal */}
      <Modal
        isOpen={!!selectedSessionId}
        onClose={() => setSelectedSessionId(null)}
        title={`Session: ${selectedSessionId ? (selectedSessionId.length > 24 ? `${selectedSessionId.slice(0, 12)}...${selectedSessionId.slice(-8)}` : selectedSessionId) : ''}`}
        size="xl"
      >
        {detailLoading ? (
          <div className="flex h-48 items-center justify-center text-slate-400">
            Loading session detail...
          </div>
        ) : detail ? (
          <div className="space-y-4">
            {/* Summary stats */}
            <div className="grid grid-cols-4 gap-3">
              <div className="rounded-lg bg-slate-50 p-3 text-center">
                <p className="text-[10px] font-medium uppercase text-slate-400">Requests</p>
                <p className="text-lg font-semibold text-slate-900">{detail.request_count}</p>
              </div>
              <div className="rounded-lg bg-slate-50 p-3 text-center">
                <p className="text-[10px] font-medium uppercase text-slate-400">Tokens</p>
                <p className="text-lg font-semibold text-slate-900">
                  {(detail.total_tokens_in + detail.total_tokens_out).toLocaleString()}
                </p>
              </div>
              <div className="rounded-lg bg-slate-50 p-3 text-center">
                <p className="text-[10px] font-medium uppercase text-slate-400">Cost</p>
                <p className="text-lg font-semibold text-slate-900">{costFmt(detail.total_cost_usd)}</p>
              </div>
              <div className="rounded-lg bg-slate-50 p-3 text-center">
                <p className="text-[10px] font-medium uppercase text-slate-400">Success Rate</p>
                <p className="text-lg font-semibold text-slate-900">
                  {detail.request_count > 0
                    ? `${((detail.success_count / detail.request_count) * 100).toFixed(0)}%`
                    : '-'}
                </p>
              </div>
            </div>

            {/* Request timeline */}
            <div>
              <p className="mb-2 text-xs font-medium uppercase text-slate-500">Request Timeline</p>
              <SessionTimeline requests={detail.requests} />
            </div>
          </div>
        ) : null}
        <ModalFooter>
          <Button variant="secondary" onClick={() => setSelectedSessionId(null)}>
            Close
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  );
}
