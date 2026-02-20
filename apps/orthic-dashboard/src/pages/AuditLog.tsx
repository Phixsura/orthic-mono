import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { consoleApi } from '@/api/client';
import { Card, Button, StatusBadge } from '@/components/ui';
import {
  Search,
  RefreshCw,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  Shield,
  User,
  Key,
  Settings,
  Globe,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

// ==================== Types ====================

interface AuditEntry {
  id: string;
  timestamp: string;
  user_id: string;
  user_email: string | null;
  action: string;
  resource_type: string;
  resource_id: string | null;
  ip_address: string | null;
  user_agent: string | null;
  status: string;
  details: Record<string, unknown> | null;
}

interface AuditLogResponse {
  data: AuditEntry[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

// ==================== Helpers ====================

function getActionIcon(action: string) {
  if (action.includes('login') || action.includes('auth')) return Shield;
  if (action.includes('key')) return Key;
  if (action.includes('user')) return User;
  if (action.includes('settings') || action.includes('config')) return Settings;
  return Globe;
}

function getStatusColor(status: string): 'active' | 'inactive' | 'pending' | 'error' {
  switch (status) {
    case 'success':
      return 'active';
    case 'failure':
    case 'error':
      return 'error';
    case 'warning':
    case 'pending':
      return 'pending';
    default:
      return 'inactive';
  }
}

// ==================== Component ====================

export function AuditLogPage() {
  const { t } = useTranslation();
  const [search, setSearch] = useState('');
  const [actionFilter, setActionFilter] = useState<string>('all');
  const [page, setPage] = useState(1);
  const pageSize = 20;

  // Fetch audit logs
  const { data, isLoading, refetch, isFetching } = useQuery({
    queryKey: ['audit-logs', page, pageSize, actionFilter],
    queryFn: async () => {
      try {
        const params: Record<string, string | number> = {
          page,
          per_page: pageSize,
        };
        if (actionFilter !== 'all') {
          params.action = actionFilter;
        }
        const response = await consoleApi.get<AuditLogResponse>('/audit-logs', { params });
        return response.data;
      } catch {
        // Return empty result if endpoint not yet available
        return {
          data: [],
          total: 0,
          page: 1,
          per_page: pageSize,
          total_pages: 0,
        } as AuditLogResponse;
      }
    },
    refetchInterval: 30000,
  });

  const filteredLogs = data?.data?.filter((entry) => {
    if (!search) return true;
    const s = search.toLowerCase();
    return (
      entry.action.toLowerCase().includes(s) ||
      entry.user_email?.toLowerCase().includes(s) ||
      entry.resource_type.toLowerCase().includes(s) ||
      entry.resource_id?.toLowerCase().includes(s) ||
      entry.ip_address?.toLowerCase().includes(s)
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
              placeholder={t('auditLog.search')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-10 w-full rounded-lg border border-slate-200 bg-white pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>
          <select
            value={actionFilter}
            onChange={(e) => {
              setActionFilter(e.target.value);
              setPage(1);
            }}
            className="h-10 w-40 rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
          >
            <option value="all">{t('auditLog.allActions')}</option>
            <option value="login">{t('auditLog.actionLogin')}</option>
            <option value="create">{t('auditLog.actionCreate')}</option>
            <option value="update">{t('auditLog.actionUpdate')}</option>
            <option value="delete">{t('auditLog.actionDelete')}</option>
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

      {/* Audit Log Table */}
      <Card padding="none">
        <div className="overflow-x-auto">
          <table className="w-full">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50">
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('auditLog.timestamp')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('auditLog.user')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('auditLog.action')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('auditLog.resource')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('auditLog.ipAddress')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('common.status')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {isLoading ? (
                Array.from({ length: 10 }).map((_, i) => (
                  <tr key={i}>
                    <td className="px-4 py-3">
                      <div className="h-4 w-28 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-32 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-24 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-28 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-24 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" />
                    </td>
                  </tr>
                ))
              ) : filteredLogs && filteredLogs.length > 0 ? (
                filteredLogs.map((entry) => {
                  const ActionIcon = getActionIcon(entry.action);
                  return (
                    <tr key={entry.id} className="hover:bg-slate-50 transition-colors">
                      <td className="px-4 py-3 text-sm text-slate-500">
                        <span title={formatDateTime(entry.timestamp)}>
                          {formatRelativeTime(entry.timestamp)}
                        </span>
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-2">
                          <div className="flex h-7 w-7 items-center justify-center rounded-full bg-slate-100">
                            <User className="h-3.5 w-3.5 text-slate-500" />
                          </div>
                          <span className="text-sm text-slate-900">
                            {entry.user_email || entry.user_id.slice(0, 8) + '...'}
                          </span>
                        </div>
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-2">
                          <ActionIcon className="h-4 w-4 text-slate-400" />
                          <span className="text-sm font-medium text-slate-700">{entry.action}</span>
                        </div>
                      </td>
                      <td className="px-4 py-3">
                        <div>
                          <span className="rounded bg-slate-100 px-1.5 py-0.5 text-xs font-medium text-slate-600">
                            {entry.resource_type}
                          </span>
                          {entry.resource_id && (
                            <code className="ml-1 text-xs text-slate-400">
                              {entry.resource_id.slice(0, 12)}...
                            </code>
                          )}
                        </div>
                      </td>
                      <td className="px-4 py-3">
                        <code className="text-xs text-slate-500">
                          {entry.ip_address || '--'}
                        </code>
                      </td>
                      <td className="px-4 py-3">
                        <StatusBadge status={getStatusColor(entry.status)}>
                          {entry.status}
                        </StatusBadge>
                      </td>
                    </tr>
                  );
                })
              ) : (
                <tr>
                  <td colSpan={6} className="px-6 py-12 text-center">
                    <div className="text-slate-500">
                      <ClipboardList className="mx-auto h-12 w-12 text-slate-300" />
                      <p className="mt-4 text-lg font-medium text-slate-900">
                        {t('auditLog.noLogs')}
                      </p>
                      <p className="mt-1 text-sm text-slate-500">
                        {t('auditLog.noLogsDesc')}
                      </p>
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
              {t('logs.page')} {page} {t('logs.of')} {Math.ceil(data.total / pageSize)} ({data.total}{' '}
              {t('common.total')})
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
  );
}

export default AuditLogPage;
