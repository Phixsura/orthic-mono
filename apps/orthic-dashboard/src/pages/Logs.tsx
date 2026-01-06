import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { chatLogsApi, ChatLog } from '@/api/console';
import { Card, Button, StatusBadge, Modal, ModalFooter } from '@/components/ui';
import { Search, RefreshCw, Eye, ChevronLeft, ChevronRight, Clock } from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

export function LogsPage() {
  const [search, setSearch] = useState('');
  const [statusFilter, setStatusFilter] = useState<string>('all');
  const [page, setPage] = useState(1);
  const [selectedLog, setSelectedLog] = useState<ChatLog | null>(null);
  const pageSize = 20;

  // Fetch logs
  const { data, isLoading, refetch, isFetching } = useQuery({
    queryKey: ['chat-logs', page, pageSize, statusFilter],
    queryFn: () =>
      chatLogsApi.list({
        page,
        per_page: pageSize,
      }),
    refetchInterval: 30000, // Auto-refresh every 30 seconds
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
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
            <input
              type="text"
              placeholder="Search logs..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="input pl-9"
            />
          </div>
          <select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            className="input w-32"
          >
            <option value="all">All Status</option>
            <option value="success">Success</option>
            <option value="error">Error</option>
            <option value="pending">Pending</option>
          </select>
        </div>
        <Button
          variant="secondary"
          onClick={() => refetch()}
          loading={isFetching}
          icon={<RefreshCw className="h-4 w-4" />}
        >
          Refresh
        </Button>
      </div>

      {/* Logs Table */}
      <Card padding="none">
        <div className="overflow-x-auto">
          <table className="w-full">
            <thead>
              <tr className="border-b border-gray-200 bg-gray-50 dark:border-gray-700 dark:bg-gray-800/50">
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                  Request ID
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                  Model
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                  Status
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                  Tokens
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                  Latency
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                  Time
                </th>
                <th className="px-6 py-3 text-right text-xs font-medium uppercase tracking-wider text-gray-500">
                  Actions
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-gray-200 dark:divide-gray-700">
              {isLoading ? (
                Array.from({ length: 10 }).map((_, i) => (
                  <tr key={i}>
                    <td className="px-6 py-4">
                      <div className="h-4 w-32 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-24 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-5 w-16 animate-pulse rounded-full bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-16 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-12 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-20 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-8 w-8 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                  </tr>
                ))
              ) : filteredLogs && filteredLogs.length > 0 ? (
                filteredLogs.map((log) => (
                  <tr key={log.logid} className="hover:bg-gray-50 dark:hover:bg-gray-800/50">
                    <td className="px-6 py-4">
                      <code className="rounded bg-gray-100 px-2 py-1 font-mono text-xs text-gray-700 dark:bg-gray-700 dark:text-gray-300">
                        {log.logid?.slice(0, 12)}...
                      </code>
                    </td>
                    <td className="px-6 py-4 text-sm text-gray-900 dark:text-white">{log.model}</td>
                    <td className="px-6 py-4">
                      <StatusBadge status={getStatusColor(log.status) as any}>
                        {log.status}
                      </StatusBadge>
                    </td>
                    <td className="px-6 py-4 text-sm text-gray-500 dark:text-gray-400">
                      {log.tokens_total ? `${log.tokens_total.toLocaleString()}` : '—'}
                    </td>
                    <td className="px-6 py-4 text-sm text-gray-500 dark:text-gray-400">
                      {log.latency_ms ? `${log.latency_ms}ms` : '—'}
                    </td>
                    <td className="px-6 py-4 text-sm text-gray-500 dark:text-gray-400">
                      <span title={formatDateTime(log.created_at)}>
                        {formatRelativeTime(log.created_at)}
                      </span>
                    </td>
                    <td className="px-6 py-4">
                      <div className="flex justify-end">
                        <button
                          onClick={() => setSelectedLog(log)}
                          className="rounded p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-700"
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
                    <div className="text-gray-500 dark:text-gray-400">
                      <Clock className="mx-auto h-12 w-12 text-gray-300" />
                      <p className="mt-4 text-lg font-medium">No logs found</p>
                      <p className="mt-1 text-sm">Logs will appear here once you make API requests</p>
                    </div>
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        {/* Pagination */}
        {data && data.total > pageSize && (
          <div className="flex items-center justify-between border-t border-gray-200 px-6 py-3 dark:border-gray-700">
            <p className="text-sm text-gray-500">
              Showing {(page - 1) * pageSize + 1} to {Math.min(page * pageSize, data.total)} of{' '}
              {data.total} results
            </p>
            <div className="flex items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                disabled={page === 1}
                onClick={() => setPage(page - 1)}
                icon={<ChevronLeft className="h-4 w-4" />}
              >
                Previous
              </Button>
              <Button
                variant="secondary"
                size="sm"
                disabled={page * pageSize >= data.total}
                onClick={() => setPage(page + 1)}
              >
                Next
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
        title="Request Details"
        size="lg"
      >
        {selectedLog && (
          <div className="space-y-6">
            {/* Summary */}
            <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Status</p>
                <StatusBadge status={getStatusColor(selectedLog.status) as any} className="mt-1">
                  {selectedLog.status}
                </StatusBadge>
              </div>
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Model</p>
                <p className="mt-1 text-sm font-medium text-gray-900 dark:text-white">
                  {selectedLog.model}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Tokens</p>
                <p className="mt-1 text-sm font-medium text-gray-900 dark:text-white">
                  {selectedLog.tokens_total?.toLocaleString() || '—'}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Latency</p>
                <p className="mt-1 text-sm font-medium text-gray-900 dark:text-white">
                  {selectedLog.latency_ms ? `${selectedLog.latency_ms}ms` : '—'}
                </p>
              </div>
            </div>

            {/* Log ID */}
            <div>
              <p className="text-xs font-medium uppercase text-gray-500">Log ID</p>
              <code className="mt-1 block rounded bg-gray-100 p-2 font-mono text-sm dark:bg-gray-700">
                {selectedLog.logid}
              </code>
            </div>

            {/* Timestamps */}
            <div className="grid grid-cols-2 gap-4">
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Created</p>
                <p className="mt-1 text-sm text-gray-600 dark:text-gray-400">
                  {formatDateTime(selectedLog.created_at)}
                </p>
              </div>
              {selectedLog.latency_ms && (
                <div>
                  <p className="text-xs font-medium uppercase text-gray-500">TTFT</p>
                  <p className="mt-1 text-sm text-gray-600 dark:text-gray-400">
                    {selectedLog.ttft_ms ? `${selectedLog.ttft_ms}ms` : '—'}
                  </p>
                </div>
              )}
            </div>

            {/* Error Message */}
            {selectedLog.error_message && (
              <div>
                <p className="text-xs font-medium uppercase text-error-500">Error</p>
                <div className="mt-1 rounded-lg bg-error-50 p-3 text-sm text-error-700 dark:bg-error-900/20 dark:text-error-400">
                  {selectedLog.error_message}
                </div>
              </div>
            )}

            {/* Request/Response Content */}
            {selectedLog.prompt_content && (
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Prompt Content</p>
                <pre className="mt-1 max-h-40 overflow-auto rounded-lg bg-gray-100 p-3 text-xs dark:bg-gray-700">
                  {selectedLog.prompt_content}
                </pre>
              </div>
            )}

            {selectedLog.response_content && (
              <div>
                <p className="text-xs font-medium uppercase text-gray-500">Response Content</p>
                <pre className="mt-1 max-h-40 overflow-auto rounded-lg bg-gray-100 p-3 text-xs dark:bg-gray-700">
                  {selectedLog.response_content}
                </pre>
              </div>
            )}

            <ModalFooter>
              <Button variant="secondary" onClick={() => setSelectedLog(null)}>
                Close
              </Button>
            </ModalFooter>
          </div>
        )}
      </Modal>
    </div>
  );
}
