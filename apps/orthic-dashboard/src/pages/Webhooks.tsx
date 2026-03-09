import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { consoleApi } from '@/api/client';
import { Card, Button, StatusBadge, Modal, ModalFooter, Input } from '@/components/ui';
import {
  Search,
  RefreshCw,
  Plus,
  Trash2,
  Edit3,
  Play,
  Link2,
  ChevronLeft,
  ChevronRight,
  Webhook,
  AlertCircle,
  Check,
  X,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';
import toast from 'react-hot-toast';

// ==================== Types ====================

interface WebhookItem {
  id: string;
  workspace_id: string;
  name: string;
  url: string;
  secret?: string;
  events: string[];
  enabled: boolean;
  retry_count: number;
  timeout_seconds: number;
  headers?: Record<string, unknown> | null;
  last_triggered_at: string | null;
  last_success_at: string | null;
  last_failure_at: string | null;
  failure_count: number;
  created_at: string;
  updated_at: string;
}

interface WebhookListResponse {
  items: WebhookItem[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

interface CreateWebhookRequest {
  name: string;
  url: string;
  events: string[];
  secret?: string;
  retry_count?: number;
  timeout_seconds?: number;
}

interface UpdateWebhookRequest {
  name?: string;
  url?: string;
  events?: string[];
  enabled?: boolean;
  retry_count?: number;
  timeout_seconds?: number;
}

interface TestWebhookResponse {
  success: boolean;
  status_code: number | null;
  response_time_ms: number;
  error_message: string | null;
}

// Available webhook event types
const WEBHOOK_EVENTS = [
  'usage.recorded',
  'quota.exceeded',
  'key.created',
  'key.revoked',
  'route.updated',
  'provider.error',
  'billing.threshold',
  'guardrail.triggered',
];

// ==================== API ====================

const webhooksApi = {
  list: async (params?: { page?: number; per_page?: number; enabled?: boolean }) => {
    const response = await consoleApi.get<WebhookListResponse>('/webhooks', { params });
    return response.data;
  },
  get: async (id: string) => {
    const response = await consoleApi.get<WebhookItem>(`/webhooks/${id}`);
    return response.data;
  },
  create: async (data: CreateWebhookRequest) => {
    const response = await consoleApi.post<WebhookItem>('/webhooks', data);
    return response.data;
  },
  update: async (id: string, data: UpdateWebhookRequest) => {
    const response = await consoleApi.patch<WebhookItem>(`/webhooks/${id}`, data);
    return response.data;
  },
  delete: async (id: string) => {
    await consoleApi.delete(`/webhooks/${id}`);
  },
  test: async (id: string) => {
    const response = await consoleApi.post<TestWebhookResponse>(`/webhooks/${id}/test`);
    return response.data;
  },
};

// ==================== Component ====================

export function WebhooksPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [page, setPage] = useState(1);
  const [modalOpen, setModalOpen] = useState(false);
  const [editingWebhook, setEditingWebhook] = useState<WebhookItem | null>(null);
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);
  const pageSize = 20;

  // Form state
  const [formName, setFormName] = useState('');
  const [formUrl, setFormUrl] = useState('');
  const [formEvents, setFormEvents] = useState<string[]>([]);
  const [formRetryCount, setFormRetryCount] = useState(3);
  const [formTimeout, setFormTimeout] = useState(30);

  // Fetch webhooks
  const { data, isLoading, isError, refetch, isFetching } = useQuery({
    queryKey: ['webhooks', page, pageSize],
    queryFn: async () => {
      return await webhooksApi.list({ page, per_page: pageSize });
    },
  });

  // Create mutation
  const createMutation = useMutation({
    mutationFn: (data: CreateWebhookRequest) => webhooksApi.create(data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['webhooks'] });
      closeModal();
      toast.success(t('webhooks.created'));
    },
    onError: () => {
      toast.error(t('webhooks.createFailed'));
    },
  });

  // Update mutation
  const updateMutation = useMutation({
    mutationFn: ({ id, data }: { id: string; data: UpdateWebhookRequest }) =>
      webhooksApi.update(id, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['webhooks'] });
      closeModal();
      toast.success(t('webhooks.updated'));
    },
    onError: () => {
      toast.error(t('webhooks.updateFailed'));
    },
  });

  // Delete mutation
  const deleteMutation = useMutation({
    mutationFn: (id: string) => webhooksApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['webhooks'] });
      setDeleteConfirmId(null);
      toast.success(t('webhooks.deleted'));
    },
    onError: () => {
      toast.error(t('webhooks.deleteFailed'));
    },
  });

  // Test mutation
  const testMutation = useMutation({
    mutationFn: (id: string) => webhooksApi.test(id),
    onSuccess: (result) => {
      if (result.success) {
        toast.success(`${t('webhooks.testSuccess')} (${result.response_time_ms}ms)`);
      } else {
        toast.error(`${t('webhooks.testFailed')}: ${result.error_message || 'Unknown error'}`);
      }
    },
    onError: () => {
      toast.error(t('webhooks.testFailed'));
    },
  });

  // Toggle enabled mutation
  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      webhooksApi.update(id, { enabled }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['webhooks'] });
    },
    onError: () => {
      toast.error(t('webhooks.updateStatusFailed'));
    },
  });

  const openCreateModal = () => {
    setEditingWebhook(null);
    setFormName('');
    setFormUrl('');
    setFormEvents([]);
    setFormRetryCount(3);
    setFormTimeout(30);
    setModalOpen(true);
  };

  const openEditModal = (webhook: WebhookItem) => {
    setEditingWebhook(webhook);
    setFormName(webhook.name);
    setFormUrl(webhook.url);
    setFormEvents([...webhook.events]);
    setFormRetryCount(webhook.retry_count);
    setFormTimeout(webhook.timeout_seconds);
    setModalOpen(true);
  };

  const closeModal = () => {
    setModalOpen(false);
    setEditingWebhook(null);
  };

  const handleFormSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    handleSubmit();
  };

  const handleSubmit = () => {
    if (!formName.trim() || !formUrl.trim() || formEvents.length === 0) {
      toast.error(t('webhooks.validationError'));
      return;
    }
    try {
      new URL(formUrl);
    } catch {
      toast.error(t('webhooks.invalidUrl'));
      return;
    }
    if (editingWebhook) {
      updateMutation.mutate({
        id: editingWebhook.id,
        data: {
          name: formName,
          url: formUrl,
          events: formEvents,
          retry_count: formRetryCount,
          timeout_seconds: formTimeout,
        },
      });
    } else {
      createMutation.mutate({
        name: formName,
        url: formUrl,
        events: formEvents,
        retry_count: formRetryCount,
        timeout_seconds: formTimeout,
      });
    }
  };

  const toggleEvent = (event: string) => {
    setFormEvents((prev) =>
      prev.includes(event) ? prev.filter((e) => e !== event) : [...prev, event]
    );
  };

  const filteredWebhooks = data?.items?.filter((wh) => {
    if (!search) return true;
    const s = search.toLowerCase();
    return wh.name.toLowerCase().includes(s) || wh.url.toLowerCase().includes(s);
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
              aria-label={t('common.search')}
              placeholder={t('webhooks.search')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-10 w-full rounded-lg border border-slate-200 bg-white pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="secondary"
            onClick={() => refetch()}
            loading={isFetching}
            icon={<RefreshCw className="h-4 w-4" />}
          >
            {t('common.refresh')}
          </Button>
          <Button onClick={openCreateModal} icon={<Plus className="h-4 w-4" />}>
            {t('webhooks.create')}
          </Button>
        </div>
      </div>

      {/* Error Banner */}
      {isError && (
        <div className="flex items-center gap-3 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
          <AlertCircle className="h-5 w-5 flex-shrink-0" />
          <span>{t('webhooks.loadFailed')}</span>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => refetch()}
            className="ml-auto"
          >
            {t('common.tryAgain')}
          </Button>
        </div>
      )}

      {/* Webhooks Table */}
      <Card padding="none">
        <div className="overflow-x-auto">
          <table className="w-full">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50">
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('webhooks.name')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('webhooks.url')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('webhooks.events')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('common.status')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('webhooks.lastTriggered')}
                </th>
                <th className="px-4 py-3 text-right text-xs font-medium uppercase text-slate-500">
                  {t('logs.actions')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {isLoading ? (
                Array.from({ length: 5 }).map((_, i) => (
                  <tr key={i}>
                    <td className="px-4 py-3">
                      <div className="h-4 w-32 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-48 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-24 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-20 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-8 w-24 animate-pulse rounded bg-slate-100" />
                    </td>
                  </tr>
                ))
              ) : filteredWebhooks && filteredWebhooks.length > 0 ? (
                filteredWebhooks.map((wh) => (
                  <tr key={wh.id} className="hover:bg-slate-50 transition-colors">
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-2">
                        <Link2 className="h-4 w-4 text-slate-400" />
                        <span className="text-sm font-medium text-slate-900">{wh.name}</span>
                      </div>
                    </td>
                    <td className="px-4 py-3">
                      <code className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-xs text-slate-700">
                        {wh.url.length > 50 ? wh.url.slice(0, 50) + '...' : wh.url}
                      </code>
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex flex-wrap gap-1">
                        {wh.events.slice(0, 2).map((ev) => (
                          <span
                            key={ev}
                            className="rounded-full bg-indigo-50 px-2 py-0.5 text-xs text-indigo-700"
                          >
                            {ev}
                          </span>
                        ))}
                        {wh.events.length > 2 && (
                          <span className="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-500">
                            +{wh.events.length - 2}
                          </span>
                        )}
                      </div>
                    </td>
                    <td className="px-4 py-3">
                      <button
                        onClick={() => toggleMutation.mutate({ id: wh.id, enabled: !wh.enabled })}
                        className="cursor-pointer"
                      >
                        <StatusBadge status={wh.enabled ? 'active' : 'inactive'}>
                          {wh.enabled ? t('common.active') : t('common.inactive')}
                        </StatusBadge>
                      </button>
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-500">
                      {wh.last_triggered_at ? (
                        <span title={formatDateTime(wh.last_triggered_at)}>
                          {formatRelativeTime(wh.last_triggered_at)}
                        </span>
                      ) : (
                        <span className="text-slate-400">--</span>
                      )}
                      {wh.failure_count > 0 && (
                        <span className="ml-2 text-xs text-rose-500">
                          {wh.failure_count} {t('webhooks.failures')}
                        </span>
                      )}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex items-center justify-end gap-1">
                        <button
                          onClick={() => testMutation.mutate(wh.id)}
                          className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                          title={t('webhooks.test')}
                          disabled={testMutation.isPending}
                        >
                          <Play className="h-4 w-4" />
                        </button>
                        <button
                          onClick={() => openEditModal(wh)}
                          className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                          title={t('common.edit')}
                        >
                          <Edit3 className="h-4 w-4" />
                        </button>
                        <button
                          onClick={() => setDeleteConfirmId(wh.id)}
                          className="rounded-lg p-2 text-slate-400 hover:bg-rose-50 hover:text-rose-600 transition-colors"
                          title={t('common.delete')}
                        >
                          <Trash2 className="h-4 w-4" />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td colSpan={6} className="px-6 py-12 text-center">
                    <div className="text-slate-500">
                      <Webhook className="mx-auto h-12 w-12 text-slate-300" />
                      <p className="mt-4 text-lg font-medium text-slate-900">
                        {t('webhooks.noWebhooks')}
                      </p>
                      <p className="mt-1 text-sm text-slate-500">
                        {t('webhooks.noWebhooksDesc')}
                      </p>
                      <Button onClick={openCreateModal} className="mt-4" icon={<Plus className="h-4 w-4" />}>
                        {t('webhooks.create')}
                      </Button>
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

      {/* Create/Edit Modal */}
      <Modal
        isOpen={modalOpen}
        onClose={closeModal}
        title={editingWebhook ? t('webhooks.editWebhook') : t('webhooks.createWebhook')}
        size="lg"
      >
        <form onSubmit={handleFormSubmit} className="space-y-4">
          <Input
            label={t('webhooks.name')}
            placeholder={t('webhooks.namePlaceholder')}
            value={formName}
            onChange={(e) => setFormName(e.target.value)}
            required
          />
          <Input
            label={t('webhooks.url')}
            placeholder="https://example.com/webhook"
            value={formUrl}
            onChange={(e) => setFormUrl(e.target.value)}
            required
          />

          {/* Events Selection */}
          <div>
            <label className="mb-2 block text-sm font-medium text-slate-700">
              {t('webhooks.events')} *
            </label>
            <div className="grid grid-cols-2 gap-2">
              {WEBHOOK_EVENTS.map((event) => (
                <button
                  key={event}
                  type="button"
                  onClick={() => toggleEvent(event)}
                  className={`flex items-center gap-2 rounded-lg border px-3 py-2 text-sm transition-colors ${
                    formEvents.includes(event)
                      ? 'border-indigo-500 bg-indigo-50 text-indigo-700'
                      : 'border-slate-200 text-slate-600 hover:border-slate-300'
                  }`}
                >
                  {formEvents.includes(event) ? (
                    <Check className="h-4 w-4 text-indigo-600" />
                  ) : (
                    <X className="h-4 w-4 text-slate-300" />
                  )}
                  {event}
                </button>
              ))}
            </div>
          </div>

          {/* Advanced Settings */}
          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="mb-1 block text-sm font-medium text-slate-700">
                {t('webhooks.retryCount')}
              </label>
              <input
                type="number"
                min={0}
                max={10}
                value={formRetryCount}
                onChange={(e) => setFormRetryCount(parseInt(e.target.value) || 0)}
                className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              />
            </div>
            <div>
              <label className="mb-1 block text-sm font-medium text-slate-700">
                {t('webhooks.timeout')}
              </label>
              <input
                type="number"
                min={1}
                max={120}
                value={formTimeout}
                onChange={(e) => setFormTimeout(parseInt(e.target.value) || 30)}
                className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              />
            </div>
          </div>

          <ModalFooter>
            <Button type="button" variant="secondary" onClick={closeModal}>
              {t('common.cancel')}
            </Button>
            <Button
              type="submit"
              loading={createMutation.isPending || updateMutation.isPending}
            >
              {editingWebhook ? t('common.save') : t('common.create')}
            </Button>
          </ModalFooter>
        </form>
      </Modal>

      {/* Delete Confirmation */}
      <Modal
        isOpen={!!deleteConfirmId}
        onClose={() => setDeleteConfirmId(null)}
        title={t('webhooks.deleteWebhook')}
        size="sm"
      >
        <div className="space-y-4">
          <div className="flex items-start gap-3">
            <AlertCircle className="h-5 w-5 text-rose-500 mt-0.5" />
            <p className="text-sm text-slate-600">{t('webhooks.deleteConfirm')}</p>
          </div>
          <ModalFooter>
            <Button variant="secondary" onClick={() => setDeleteConfirmId(null)}>
              {t('common.cancel')}
            </Button>
            <Button
              variant="danger"
              onClick={() => deleteConfirmId && deleteMutation.mutate(deleteConfirmId)}
              loading={deleteMutation.isPending}
            >
              {t('common.delete')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>
    </div>
  );
}

export default WebhooksPage;
