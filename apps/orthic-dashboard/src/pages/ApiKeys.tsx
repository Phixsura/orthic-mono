import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { apiKeysApi, ApiKey, CreateApiKeyRequest } from '@/api/console';
import { Card, Button, Input, StatusBadge, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { Plus, Copy, Trash2, RotateCw, Eye, EyeOff, Search, AlertCircle } from 'lucide-react';
import { formatDateTime, formatRelativeTime, copyToClipboard, maskApiKey } from '@/lib/utils';
import toast from 'react-hot-toast';

export function ApiKeysPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [selectedKey, setSelectedKey] = useState<ApiKey | null>(null);
  const [newKeySecret, setNewKeySecret] = useState<string | null>(null);
  const [showSecret, setShowSecret] = useState(false);
  const [rotateConfirmId, setRotateConfirmId] = useState<string | null>(null);

  // Form state
  const [newKeyName, setNewKeyName] = useState('');

  // Fetch API keys
  const { data, isLoading, error, refetch } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiKeysApi.list(),
  });

  // Create mutation
  const createMutation = useMutation({
    mutationFn: (data: CreateApiKeyRequest) => apiKeysApi.create(data),
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setNewKeySecret(result.secret);
      setNewKeyName('');
      toast.success(t('apiKeys.createSuccess'));
    },
    onError: () => {
      toast.error(t('apiKeys.createFailed'));
    },
  });

  // Delete mutation
  const deleteMutation = useMutation({
    mutationFn: (id: string) => apiKeysApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setDeleteConfirmOpen(false);
      setSelectedKey(null);
      toast.success(t('apiKeys.deleteSuccess'));
    },
    onError: () => {
      toast.error(t('apiKeys.deleteFailed'));
    },
  });

  // Toggle enabled mutation
  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      apiKeysApi.update(id, { enabled }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
    },
    onError: () => {
      toast.error(t('apiKeys.updateStatusFailed'));
    },
  });

  // Rotate mutation
  const rotateMutation = useMutation({
    mutationFn: (id: string) => apiKeysApi.rotate(id),
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setNewKeySecret(result.secret);
      setRotateConfirmId(null);
      toast.success(t('apiKeys.rotateSuccess'));
    },
    onError: () => {
      toast.error(t('apiKeys.rotateFailed'));
    },
  });

  const handleCreate = () => {
    if (!newKeyName.trim()) return;
    createMutation.mutate({ name: newKeyName });
  };

  const handleCopyKey = async (key: string) => {
    const success = await copyToClipboard(key);
    if (success) {
      toast.success(t('apiKeys.copiedToClipboard'));
    }
  };

  const filteredKeys = data?.data?.filter(
    (key) =>
      (key.name || '').toLowerCase().includes(search.toLowerCase()) ||
      key.key_prefix.toLowerCase().includes(search.toLowerCase())
  );

  return (
    <div className="space-y-6">
      {/* Header Actions */}
      <div className="flex items-center justify-between">
        <div className="relative w-72">
          <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
          <input
            type="text"
            aria-label={t('common.search')}
            placeholder={t('apiKeys.searchPlaceholder')}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="input pl-9"
          />
        </div>
        <Button onClick={() => setCreateModalOpen(true)} icon={<Plus className="h-4 w-4" />}>
          {t('apiKeys.createApiKey')}
        </Button>
      </div>

      {error && (
        <div role="alert" className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-700">
          <AlertCircle className="h-5 w-5 flex-shrink-0" />
          <span>{t('apiKeys.loadFailed')}</span>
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

      {/* API Keys Table */}
      <Card padding="none">
        <div className="overflow-x-auto">
          <table className="w-full">
            <thead>
              <tr className="border-b border-gray-200 bg-gray-50 dark:border-gray-700 dark:bg-gray-800/50">
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500 dark:text-gray-400">
                  {t('apiKeys.columnName')}
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500 dark:text-gray-400">
                  {t('apiKeys.columnKey')}
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500 dark:text-gray-400">
                  {t('apiKeys.columnStatus')}
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500 dark:text-gray-400">
                  {t('apiKeys.columnLastUsed')}
                </th>
                <th className="px-6 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500 dark:text-gray-400">
                  {t('apiKeys.columnCreated')}
                </th>
                <th className="px-6 py-3 text-right text-xs font-medium uppercase tracking-wider text-gray-500 dark:text-gray-400">
                  {t('apiKeys.columnActions')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-gray-200 dark:divide-gray-700">
              {isLoading ? (
                // Loading skeleton
                Array.from({ length: 3 }).map((_, i) => (
                  <tr key={i}>
                    <td className="px-6 py-4">
                      <div className="h-4 w-32 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-40 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-5 w-16 animate-pulse rounded-full bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-24 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-4 w-24 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                    <td className="px-6 py-4">
                      <div className="h-8 w-8 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                    </td>
                  </tr>
                ))
              ) : filteredKeys && filteredKeys.length > 0 ? (
                filteredKeys.map((key) => (
                  <tr key={key.id} className="hover:bg-gray-50 dark:hover:bg-gray-800/50">
                    <td className="px-6 py-4">
                      <span className="font-medium text-gray-900 dark:text-white">{key.name}</span>
                    </td>
                    <td className="px-6 py-4">
                      <div className="flex items-center gap-2">
                        <code className="rounded bg-gray-100 px-2 py-1 font-mono text-sm text-gray-700 dark:bg-gray-700 dark:text-gray-300">
                          {key.key_prefix}...
                        </code>
                        <button
                          onClick={() => handleCopyKey(key.key_prefix)}
                          className="text-gray-400 hover:text-gray-600 dark:hover:text-gray-300"
                        >
                          <Copy className="h-4 w-4" />
                        </button>
                      </div>
                    </td>
                    <td className="px-6 py-4">
                      <StatusBadge status={key.enabled ? 'active' : 'inactive'}>
                        {key.enabled ? t('apiKeys.statusActive') : t('apiKeys.statusInactive')}
                      </StatusBadge>
                    </td>
                    <td className="px-6 py-4 text-sm text-gray-500 dark:text-gray-400">
                      {key.last_used_at ? formatRelativeTime(key.last_used_at) : t('apiKeys.never')}
                    </td>
                    <td className="px-6 py-4 text-sm text-gray-500 dark:text-gray-400">
                      {formatDateTime(key.created_at)}
                    </td>
                    <td className="px-6 py-4">
                      <div className="flex items-center justify-end gap-2">
                        <button
                          onClick={() => toggleMutation.mutate({ id: key.id, enabled: !key.enabled })}
                          className="rounded p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-700"
                          title={key.enabled ? t('apiKeys.disable') : t('apiKeys.enable')}
                        >
                          {key.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                        </button>
                        <button
                          onClick={() => setRotateConfirmId(key.id)}
                          className="rounded p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-700"
                          title={t('apiKeys.rotateKey')}
                        >
                          <RotateCw className="h-4 w-4" />
                        </button>
                        <button
                          onClick={() => {
                            setSelectedKey(key);
                            setDeleteConfirmOpen(true);
                          }}
                          className="rounded p-1.5 text-gray-400 hover:bg-error-50 hover:text-error-600 dark:hover:bg-error-900/20"
                          title={t('apiKeys.delete')}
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
                    <div className="text-gray-500 dark:text-gray-400">
                      <p className="text-lg font-medium">{t('apiKeys.noKeysFound')}</p>
                      <p className="mt-1 text-sm">{t('apiKeys.createFirstKey')}</p>
                    </div>
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </Card>

      {/* Create Modal */}
      <Modal
        isOpen={createModalOpen}
        onClose={() => {
          setCreateModalOpen(false);
          setNewKeySecret(null);
          setNewKeyName('');
        }}
        title={newKeySecret ? t('apiKeys.keyCreatedTitle') : t('apiKeys.createApiKey')}
        size="md"
      >
        {newKeySecret ? (
          <div className="space-y-4">
            <div className="rounded-lg bg-warning-50 p-4 dark:bg-warning-500/10">
              <p className="text-sm text-warning-700 dark:text-warning-400">
                {t('apiKeys.copyKeyWarning')}
              </p>
            </div>
            <div className="relative">
              <code className="block w-full break-all rounded-lg bg-gray-100 p-4 font-mono text-sm text-gray-900 dark:bg-gray-700 dark:text-gray-100">
                {showSecret ? newKeySecret : maskApiKey(newKeySecret)}
              </code>
              <div className="absolute right-2 top-2 flex gap-1">
                <button
                  onClick={() => setShowSecret(!showSecret)}
                  className="rounded p-1.5 text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-600"
                >
                  {showSecret ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button
                  onClick={() => handleCopyKey(newKeySecret)}
                  className="rounded p-1.5 text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-600"
                >
                  <Copy className="h-4 w-4" />
                </button>
              </div>
            </div>
            <ModalFooter>
              <Button
                onClick={() => {
                  setCreateModalOpen(false);
                  setNewKeySecret(null);
                }}
              >
                {t('apiKeys.done')}
              </Button>
            </ModalFooter>
          </div>
        ) : (
          <div className="space-y-4">
            <Input
              label={t('apiKeys.keyNameLabel')}
              placeholder={t('apiKeys.keyNamePlaceholder')}
              value={newKeyName}
              onChange={(e) => setNewKeyName(e.target.value)}
              hint={t('apiKeys.keyNameHint')}
            />
            <ModalFooter>
              <Button variant="secondary" onClick={() => setCreateModalOpen(false)}>
                {t('common.cancel')}
              </Button>
              <Button onClick={handleCreate} loading={createMutation.isPending}>
                {t('apiKeys.createKey')}
              </Button>
            </ModalFooter>
          </div>
        )}
      </Modal>

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedKey && deleteMutation.mutate(selectedKey.id)}
        title={t('apiKeys.deleteApiKey')}
        description={t('apiKeys.deleteConfirm', { name: selectedKey?.name })}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteMutation.isPending}
      />

      {/* Rotate Confirmation */}
      <ConfirmDialog
        isOpen={!!rotateConfirmId}
        onClose={() => setRotateConfirmId(null)}
        onConfirm={() => {
          if (rotateConfirmId) rotateMutation.mutate(rotateConfirmId);
        }}
        title={t('apiKeys.rotateApiKey')}
        description={t('apiKeys.rotateConfirm')}
        confirmText={t('apiKeys.rotateKeyButton')}
        variant="danger"
        loading={rotateMutation.isPending}
      />
    </div>
  );
}
