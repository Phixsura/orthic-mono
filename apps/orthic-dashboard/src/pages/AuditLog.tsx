import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { auditLogsApi } from '@/api/console';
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
  AlertTriangle,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';

const ACTION_ICON_KEYWORDS: [string, typeof Globe][] = [
  ['login', Shield],
  ['auth', Shield],
  ['key', Key],
  ['user', User],
  ['settings', Settings],
  ['config', Settings],
];

function getActionIcon(action: string) {
  for (const [keyword, icon] of ACTION_ICON_KEYWORDS) {
    if (action.includes(keyword)) return icon;
  }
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

export function AuditLogPage() {
  const { t } = useTranslation();
  const [search, setSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [actionFilter, setActionFilter] = useState<string>('all');
  const [page, setPage] = useState(1);
  const pageSize = 20;

  useEffect(() => {
    const timer = setTimeout(() => {
      setDebouncedSearch(search);
      setPage(1);
    }, 300);
    return () => clearTimeout(timer);
  }, [search]);

  const { data, isLoading, refetch, isFetching, error } = useQuery({
    queryKey: ['audit-logs', page, pageSize, actionFilter, debouncedSearch],
    queryFn: () =>
      auditLogsApi.list({
        page,
        per_page: pageSize,
        ...(actionFilter !== 'all' && { action: actionFilter }),
        ...(debouncedSearch && { resource_type: debouncedSearch }),
      }),
    refetchInterval: 30000,
  });

  const logs = data?.data;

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

      {/* Error Banner */}
      {error && (
        <div className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          <AlertTriangle className="h-4 w-4 shrink-0" />
          <span>{t('auditLog.fetchError', 'Failed to load audit logs. Check that the console API is running.')}</span>
          <Button variant="secondary" size="sm" onClick={() => refetch()} className="ml-auto">
            {t('common.retry', 'Retry')}
          </Button>
        </div>
      )}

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
                    <td className="px-4 py-3"><div className="h-4 w-28 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-32 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-24 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-28 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-24 animate-pulse rounded bg-slate-100" /></td>
                    <td className="px-4 py-3"><div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" /></td>
                  </tr>
                ))
              ) : logs && logs.length > 0 ? (
                logs.map((entry) => {
                  const ActionIcon = getActionIcon(entry.action);
                  return (
                    <tr key={entry.id} className="hover:bg-slate-50 transition-colors">
                      <td className="px-4 py-3 text-sm text-slate-500">
                        <span title={formatDateTime(entry.created_at)}>
                          {formatRelativeTime(entry.created_at)}
                        </span>
                      </td>
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-2">
                          <div className="flex h-7 w-7 items-center justify-center rounded-full bg-slate-100">
                            <User className="h-3.5 w-3.5 text-slate-500" />
                          </div>
                          <span className="text-sm text-slate-900 font-mono cursor-help" title={entry.actor_id}>
                            {entry.actor_id.slice(0, 8)}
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
                            <span className="text-sm text-slate-500 font-mono cursor-help" title={entry.resource_id}>
                              {entry.resource_id.slice(0, 8)}
                            </span>
                          )}
                        </div>
                      </td>
                      <td className="px-4 py-3">
                        <code className="text-xs text-slate-500">
                          {entry.actor_ip || '--'}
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
