import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { chatLogsApi, ChatLog } from '@/api/console';
import { Card, Button, StatusBadge, Modal, ModalFooter } from '@/components/ui';
import { Search, RefreshCw, Eye, ChevronLeft, ChevronRight, Clock } from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

export function LogsPage() {
  const { t } = useTranslation();
  const [search, setSearch] = useState('');
  const [statusFilter, setStatusFilter] = useState<string>('all');
  const [page, setPage] = useState(1);
  const [selectedLog, setSelectedLog] = useState<ChatLog | null>(null);
  const pageSize = 20;

  // Fetch logs
  const { data, isLoading, refetch, isFetching } = useQuery({
    queryKey: ['chat-logs', page, pageSize, statusFilter],
    queryFn: async () => {
      try {
        return await chatLogsApi.list({
          page,
          per_page: pageSize,
          ...(statusFilter !== 'all' && { status: statusFilter }),
        });
      } catch {
        return { data: [], total: 0, page: 1, per_page: pageSize, total_pages: 0 };
      }
    },
    refetchInterval: 30000,
  });

  const getStatusColor = (status: string) => {
    switch (status) {
      case 'success':
        return 'success';
      case 'error':
        return 'error';
      case 'pending':
        return 'warning';
      default:
        return 'default';
    }
  };

  const filteredLogs = data?.data?.filter((log) => {
    if (!search) return true;
    const searchLower = search.toLowerCase();
    return (
      log.logid?.toLowerCase().includes(searchLower) ||
      log.model?.toLowerCase().includes(searchLower) ||
      log.api_key_id?.toLowerCase().includes(searchLower)
    );
  });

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
        <Button
          variant="secondary"
          onClick={() => refetch()}
          loading={isFetching}
          icon={<RefreshCw className="h-4 w-4" />}
        >
          {t('common.refresh')}
        </Button>
      </div>

      {/* Logs Table */}
      <Card padding="none">
        <div className="overflow-x-auto">
          <table className="w-full">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50">
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.requestId')}</th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.model')}</th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('common.status')}</th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.tokens')}</th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.latency')}</th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">{t('logs.time')}</th>
                <th className="px-4 py-3 text-right text-xs font-medium uppercase text-slate-500">{t('logs.actions')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {isLoading ? (
                Array.from({ length: 10 }).map((_, i) => (
                  <tr key={i}>
                    <td className="px-4 py-3"><div className="h-4 w-32 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-24 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-16 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-12 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-20 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-8 w-8 animate-pulse rounded bg-slate-100" /></td>
                  </tr>
                ))
              ) : filteredLogs && filteredLogs.length > 0 ? (
                filteredLogs.map((log) => (
                  <tr key={log.logid} className="hover:bg-slate-50 transition-colors">
                    <td className="px-4 py-3">
                      <code className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-xs text-slate-700">{log.logid?.slice(0, 12)}...</code>
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-900">{log.model}</td>
                    <td className="px-4 py-3">
                      <StatusBadge status={getStatusColor(log.status) as any}>{log.status}</StatusBadge>
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-500">
                      {log.tokens_total ? `${log.tokens_total.toLocaleString()}` : '—'}
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-500">
                      {log.latency_ms ? `${log.latency_ms}ms` : '—'}
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-500">
                      <span title={formatDateTime(log.created_at)}>{formatRelativeTime(log.created_at)}</span>
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex justify-end">
                        <button
                          onClick={() => setSelectedLog(log)}
                          className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                          title="View details"
                        >
                          <Eye className="h-4 w-4" />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td colSpan={7} className="px-6 py-12 text-center">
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

      {/* Log Detail Modal */}
      <Modal
        isOpen={!!selectedLog}
        onClose={() => setSelectedLog(null)}
        title={t('logs.requestDetails')}
        size="lg"
      >
        {selectedLog && (
          <div className="space-y-6">
            {/* Summary */}
            <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('common.status')}</p>
                <StatusBadge status={getStatusColor(selectedLog.status) as any} className="mt-1">
                  {selectedLog.status}
                </StatusBadge>
              </div>
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('logs.model')}</p>
                <p className="mt-1 text-sm font-medium text-slate-900">
                  {selectedLog.model}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('logs.tokens')}</p>
                <p className="mt-1 text-sm font-medium text-slate-900">
                  {selectedLog.tokens_total?.toLocaleString() || '—'}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('logs.latency')}</p>
                <p className="mt-1 text-sm font-medium text-slate-900">
                  {selectedLog.latency_ms ? `${selectedLog.latency_ms}ms` : '—'}
                </p>
              </div>
            </div>

            {/* Log ID */}
            <div>
              <p className="text-xs font-medium uppercase text-slate-500">{t('logs.requestId')}</p>
              <code className="mt-1 block rounded bg-slate-100 p-2 font-mono text-sm text-slate-700">
                {selectedLog.logid}
              </code>
            </div>

            {/* Timestamps */}
            <div className="grid grid-cols-2 gap-4">
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('logs.timestamp')}</p>
                <p className="mt-1 text-sm text-slate-600">
                  {formatDateTime(selectedLog.created_at)}
                </p>
              </div>
              {selectedLog.latency_ms && (
                <div>
                  <p className="text-xs font-medium uppercase text-slate-500">TTFT</p>
                  <p className="mt-1 text-sm text-slate-600">
                    {selectedLog.ttft_ms ? `${selectedLog.ttft_ms}ms` : '—'}
                  </p>
                </div>
              )}
            </div>

            {/* Error Message */}
            {selectedLog.error_message && (
              <div>
                <p className="text-xs font-medium uppercase text-rose-600">{t('logs.errorMessage')}</p>
                <div className="mt-1 rounded-lg bg-rose-50 border border-rose-200 p-3 text-sm text-rose-700">
                  {selectedLog.error_message}
                </div>
              </div>
            )}

            {/* Request/Response Content */}
            {selectedLog.prompt_content && (
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('logs.requestBody')}</p>
                <pre className="mt-1 max-h-40 overflow-auto rounded-lg bg-slate-100 p-3 text-xs text-slate-700">
                  {selectedLog.prompt_content}
                </pre>
              </div>
            )}

            {selectedLog.response_content && (
              <div>
                <p className="text-xs font-medium uppercase text-slate-500">{t('logs.responseBody')}</p>
                <pre className="mt-1 max-h-40 overflow-auto rounded-lg bg-slate-100 p-3 text-xs text-slate-700">
                  {selectedLog.response_content}
                </pre>
              </div>
            )}

            <ModalFooter>
              <Button variant="secondary" onClick={() => setSelectedLog(null)}>
                {t('common.cancel')}
              </Button>
            </ModalFooter>
          </div>
        )}
      </Modal>
    </div>
  );
}
