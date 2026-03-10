import { useState, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { apiKeysApi, ApiKey } from '@/api/console';
import { Button, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { Plus, Copy, Trash2, RotateCw, Eye, EyeOff, Search, Key, ArrowUpDown, Shield, Clock, CheckCircle, Pencil } from 'lucide-react';
import { formatRelativeTime, copyToClipboard, maskApiKey, cn } from '@/lib/utils';
import toast from 'react-hot-toast';

type SortOrder = 'desc' | 'asc';

export function ApiKeysContent() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [selectedKey, setSelectedKey] = useState<ApiKey | null>(null);
  const [rotatedKeySecret, setRotatedKeySecret] = useState<string | null>(null);
  const [showSecret, setShowSecret] = useState(false);
  const [rotateConfirmId, setRotateConfirmId] = useState<string | null>(null);
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');

  const { data, isLoading, error } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiKeysApi.list(),
  });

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

  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      apiKeysApi.update(id, { enabled }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['api-keys'] }),
    onError: () => {
      toast.error(t('apiKeys.updateStatusFailed'));
    },
  });

  const rotateMutation = useMutation({
    mutationFn: (id: string) => apiKeysApi.rotate(id),
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setRotatedKeySecret(result.secret);
      setRotateConfirmId(null);
      toast.success(t('apiKeys.rotateSuccess'));
    },
    onError: () => {
      toast.error(t('apiKeys.rotateFailed'));
    },
  });

  const handleCopyKey = async (key: string) => {
    const success = await copyToClipboard(key);
    if (success) toast.success(t('apiKeys.copiedToClipboard'));
  };

  const filteredKeys = useMemo(() => {
    let result = data?.data?.filter(
      (key) =>
        (key.name || '').toLowerCase().includes(search.toLowerCase()) ||
        key.key_prefix.toLowerCase().includes(search.toLowerCase())
    ) || [];

    result = [...result].sort((a, b) => {
      const dateA = new Date(a.created_at).getTime();
      const dateB = new Date(b.created_at).getTime();
      return sortOrder === 'desc' ? dateB - dateA : dateA - dateB;
    });

    return result;
  }, [data?.data, search, sortOrder]);

  const toggleSort = () => setSortOrder(prev => prev === 'desc' ? 'asc' : 'desc');

  return (
    <div className="space-y-4">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="relative">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              placeholder={t('gateway.searchKeys')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-10 w-72 rounded-lg border border-slate-200 bg-white pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>
          <button
            onClick={toggleSort}
            className="inline-flex h-10 items-center gap-2 rounded-lg border border-slate-200 bg-white px-3 text-sm font-medium text-slate-700 hover:bg-slate-50 transition-colors"
          >
            <ArrowUpDown className="h-4 w-4" />
            <span>{sortOrder === 'desc' ? t('gateway.newest') : t('gateway.oldest')}</span>
          </button>
        </div>
        <Button onClick={() => navigate('/gateway/api-keys/create')} icon={<Plus className="h-4 w-4" />}>
          {t('apiKeys.createKey')}
        </Button>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {t('apiKeys.loadFailed')}
        </div>
      )}

      {/* Content */}
      {isLoading ? (
        <div className="space-y-3">
          {[1, 2, 3].map((i) => (
            <div key={i} className="flex items-center gap-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
              <div className="h-12 w-12 animate-pulse rounded-xl bg-slate-100" />
              <div className="flex-1 space-y-2">
                <div className="h-4 w-48 animate-pulse rounded bg-slate-100" />
                <div className="h-3 w-32 animate-pulse rounded bg-slate-100" />
              </div>
            </div>
          ))}
        </div>
      ) : filteredKeys.length > 0 ? (
        <div className="space-y-3">
          {filteredKeys.map((key) => (
            <div
              key={key.id}
              className="group flex items-center gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm transition-all hover:border-slate-300 hover:shadow-md"
            >
              {/* Icon */}
              <div className={cn(
                'flex h-12 w-12 items-center justify-center rounded-xl',
                key.enabled
                  ? 'bg-amber-50 text-amber-600'
                  : 'bg-slate-100 text-slate-400'
              )}>
                <Key className="h-6 w-6" />
              </div>

              {/* Info */}
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-3">
                  <h3 className="font-semibold text-slate-900">
                    {key.name || t('gateway.unnamedKey')}
                  </h3>
                  <span className={cn(
                    'inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-medium',
                    key.enabled
                      ? 'bg-emerald-50 text-emerald-700'
                      : 'bg-slate-100 text-slate-500'
                  )}>
                    {key.enabled ? (
                      <>
                        <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                        {t('common.active')}
                      </>
                    ) : (
                      t('common.disabled')
                    )}
                  </span>
                </div>
                <div className="mt-1.5 flex items-center gap-4 text-sm">
                  <code className="rounded bg-slate-100 px-2 py-0.5 font-mono text-xs text-slate-600">
                    {key.key_prefix}...
                  </code>
                  <span className="flex items-center gap-1 text-slate-500">
                    <Clock className="h-3.5 w-3.5" />
                    {key.last_used_at ? t('gateway.usedTime', { time: formatRelativeTime(key.last_used_at) }) : t('gateway.neverUsed')}
                  </span>
                  <span className="text-slate-400">
                    {t('gateway.createdTime', { time: formatRelativeTime(key.created_at) })}
                  </span>
                </div>
              </div>

              {/* Actions */}
              <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                <button
                  onClick={() => handleCopyKey(key.key_prefix)}
                  className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                  title={t('gateway.copyPrefix')}
                >
                  <Copy className="h-4 w-4" />
                </button>
                <button
                  onClick={() => navigate(`/gateway/api-keys/${key.id}/edit`)}
                  className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                  title={t('common.edit')}
                >
                  <Pencil className="h-4 w-4" />
                </button>
                <button
                  onClick={() => toggleMutation.mutate({ id: key.id, enabled: !key.enabled })}
                  className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                  title={key.enabled ? t('common.disable') : t('common.enable')}
                >
                  {key.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button
                  onClick={() => setRotateConfirmId(key.id)}
                  className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                  title={t('apiKeys.rotateKey')}
                >
                  <RotateCw className="h-4 w-4" />
                </button>
                <button
                  onClick={() => {
                    setSelectedKey(key);
                    setDeleteConfirmOpen(true);
                  }}
                  className="rounded-lg p-2 text-slate-400 hover:bg-red-50 hover:text-red-600 transition-colors"
                  title={t('common.delete')}
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-slate-300 bg-slate-50/50 py-16">
          <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-slate-100">
            <Key className="h-8 w-8 text-slate-400" />
          </div>
          <h3 className="mt-4 text-base font-semibold text-slate-900">{t('gateway.noApiKeysEmpty')}</h3>
          <p className="mt-1 text-sm text-slate-500">{t('gateway.createKeyToAuth')}</p>
          <Button className="mt-6" onClick={() => navigate('/gateway/api-keys/create')} icon={<Plus className="h-4 w-4" />}>
            {t('gateway.createApiKey')}
          </Button>
        </div>
      )}

      {/* Rotated Key Modal */}
      <Modal
        isOpen={!!rotatedKeySecret}
        onClose={() => {
          setRotatedKeySecret(null);
          setShowSecret(false);
        }}
        title={t('gateway.newApiKey')}
        size="md"
      >
        <div className="space-y-4">
          <div className="flex items-start gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4">
            <Shield className="h-5 w-5 text-amber-600 mt-0.5" />
            <div>
              <p className="text-sm font-medium text-amber-800">{t('apiKeys.saveKeySecurely')}</p>
              <p className="mt-0.5 text-sm text-amber-700">
                {t('apiKeys.keyNotVisibleAgain')}
              </p>
            </div>
          </div>
          <div className="relative overflow-hidden rounded-lg border border-slate-200 bg-slate-900 p-4">
            <code className="block break-all font-mono text-sm text-slate-100">
              {showSecret ? rotatedKeySecret : maskApiKey(rotatedKeySecret || '')}
            </code>
            <div className="absolute right-2 top-2 flex gap-1">
              <button
                onClick={() => setShowSecret(!showSecret)}
                className="rounded p-1.5 text-slate-400 hover:bg-slate-800 hover:text-white transition-colors"
              >
                {showSecret ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
              <button
                onClick={() => rotatedKeySecret && handleCopyKey(rotatedKeySecret)}
                className="rounded p-1.5 text-slate-400 hover:bg-slate-800 hover:text-white transition-colors"
              >
                <Copy className="h-4 w-4" />
              </button>
            </div>
          </div>
          <ModalFooter>
            <Button
              onClick={() => {
                setRotatedKeySecret(null);
                setShowSecret(false);
              }}
              icon={<CheckCircle className="h-4 w-4" />}
            >
              {t('apiKeys.done')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedKey && deleteMutation.mutate(selectedKey.id)}
        title={t('apiKeys.deleteApiKey')}
        description={t('apiKeys.deleteConfirm', { name: selectedKey?.name || t('gateway.unnamedKey') })}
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
