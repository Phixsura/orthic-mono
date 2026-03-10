import { useState, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { providersApi, Provider, CreateProviderRequest, UpdateProviderRequest, ModelInfo, TestConnectionResponse } from '@/api/console';
import { useAuthStore } from '@/stores/auth';
import { Button, Input, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { ProviderIcon } from '@/components/icons';
import { Plus, Trash2, Edit2, Search, Eye, EyeOff, Cpu, List, CheckCircle, XCircle, ArrowUpDown, ExternalLink, Zap } from 'lucide-react';
import { formatRelativeTime, cn } from '@/lib/utils';
import toast from 'react-hot-toast';

type SortOrder = 'desc' | 'asc';

const PROVIDER_TYPES = [
  { value: 'openai', label: 'OpenAI', icon: '🟢', color: 'bg-green-50 text-green-700' },
  { value: 'anthropic', label: 'Anthropic', icon: '🟣', color: 'bg-purple-50 text-purple-700' },
  { value: 'azure_openai', label: 'Azure OpenAI', icon: '🔵', color: 'bg-blue-50 text-blue-700' },
  { value: 'openrouter', label: 'OpenRouter', icon: '🌐', color: 'bg-cyan-50 text-cyan-700' },
  { value: 'deepseek', label: 'DeepSeek', icon: '🔷', color: 'bg-indigo-50 text-indigo-700' },
  { value: 'custom', label: 'Custom', icon: '⚡', color: 'bg-amber-50 text-amber-700' },
];

const getProviderInfo = (type: string) => {
  return PROVIDER_TYPES.find(p => p.value === type) || { value: type, label: type, icon: '⚡', color: 'bg-slate-50 text-slate-700' };
};

export function ProvidersContent() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { isAuthenticated } = useAuthStore();
  const [search, setSearch] = useState('');
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');
  const [editModalOpen, setEditModalOpen] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [modelsModalOpen, setModelsModalOpen] = useState(false);
  const [selectedProvider, setSelectedProvider] = useState<Provider | null>(null);
  const [showApiKey, setShowApiKey] = useState(false);
  const [testResult, setTestResult] = useState<TestConnectionResponse | null>(null);
  const [testing, setTesting] = useState(false);
  const [providerModels, setProviderModels] = useState<ModelInfo[]>([]);

  const [formData, setFormData] = useState<CreateProviderRequest>({
    name: '',
    provider_type: 'openai',
    api_key: '',
    base_url: '',
  });

  const { data, isLoading, error } = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
    enabled: isAuthenticated,
  });

  const updateMutation = useMutation({
    mutationFn: ({ id, data }: { id: string; data: UpdateProviderRequest }) =>
      providersApi.update(id, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setEditModalOpen(false);
      setSelectedProvider(null);
      resetForm();
      toast.success(t('gateway.providerUpdated'));
    },
    onError: () => {
      toast.error(t('gateway.providerUpdateFailed'));
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => providersApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setDeleteConfirmOpen(false);
      setSelectedProvider(null);
      toast.success(t('gateway.providerDeleted'));
    },
    onError: () => {
      toast.error(t('gateway.providerDeleteFailed'));
    },
  });

  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      providersApi.update(id, { enabled }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['providers'] }),
    onError: () => {
      toast.error(t('gateway.providerStatusFailed'));
    },
  });

  const resetForm = () => {
    setFormData({ name: '', provider_type: 'openai', api_key: '', base_url: '' });
    setTestResult(null);
    setShowApiKey(false);
  };

  const handleEdit = (provider: Provider) => {
    // Navigate to provider edit page
    navigate(`/gateway/providers/${provider.id}`);
  };

  const handleViewModels = async (provider: Provider) => {
    try {
      const result = await providersApi.listModels(provider.id);
      setSelectedProvider(provider);
      setProviderModels(result.models || []);
      setModelsModalOpen(true);
    } catch {
      toast.error(t('gateway.modelsLoadFailed'));
    }
  };

  const handleTestConnection = async () => {
    if (!formData.api_key) {
      toast.error(t('gateway.apiKeyRequired'));
      return;
    }
    setTesting(true);
    try {
      const result = await providersApi.testConnection({
        provider_type: formData.provider_type,
        api_key: formData.api_key,
        base_url: formData.base_url || undefined,
      });
      setTestResult(result);
      if (result.success) {
        toast.success(t('gateway.connectedFoundModels', { num: result.models?.length || 0 }));
      } else {
        toast.error(result.error || t('gateway.connectionFailed'));
      }
    } catch {
      toast.error(t('gateway.connectionTestFailed'));
    } finally {
      setTesting(false);
    }
  };

  const filteredProviders = useMemo(() => {
    let result = data?.data?.filter((p) =>
      p.name.toLowerCase().includes(search.toLowerCase()) ||
      p.provider_type.toLowerCase().includes(search.toLowerCase())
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
              placeholder={t('gateway.searchProviders')}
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
        <Button onClick={() => navigate('/gateway/providers/create')} icon={<Plus className="h-4 w-4" />}>
          {t('gateway.addProvider')}
        </Button>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {t('gateway.providersLoadFailed')}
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
      ) : filteredProviders.length > 0 ? (
        <div className="space-y-3">
          {filteredProviders.map((provider) => {
            const providerInfo = getProviderInfo(provider.provider_type);
            return (
              <div
                key={provider.id}
                className="group flex items-center gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm transition-all hover:border-slate-300 hover:shadow-md"
              >
                {/* Icon */}
                <div className={cn(!provider.enabled && 'grayscale opacity-60')}>
                  <ProviderIcon provider={provider.provider_type} size="lg" />
                </div>

                {/* Info */}
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-3">
                    <h3 className="font-semibold text-slate-900">
                      {provider.name}
                    </h3>
                    <span className={cn(
                      'inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-medium',
                      provider.enabled
                        ? 'bg-emerald-50 text-emerald-700'
                        : 'bg-slate-100 text-slate-500'
                    )}>
                      {provider.enabled ? (
                        <>
                          <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                          {t('common.active')}
                        </>
                      ) : (
                        t('common.disabled')
                      )}
                    </span>
                    <span className={cn(
                      'inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium',
                      providerInfo.color
                    )}>
                      {providerInfo.label}
                    </span>
                  </div>
                  <div className="mt-1.5 flex items-center gap-4 text-sm">
                    {provider.base_url && (
                      <span className="flex items-center gap-1 text-slate-500">
                        <ExternalLink className="h-3.5 w-3.5" />
                        <code className="font-mono text-xs">{provider.base_url}</code>
                      </span>
                    )}
                    {provider.has_api_key && (
                      <span className="flex items-center gap-1 text-slate-500">
                        <Zap className="h-3.5 w-3.5 text-amber-500" />
                        {t('gateway.apiKeyConfigured')}
                      </span>
                    )}
                    <span className="text-slate-400">
                      {t('gateway.createdTime', { time: formatRelativeTime(provider.created_at) })}
                    </span>
                  </div>
                </div>

                {/* Actions */}
                <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                  {provider.has_api_key && (
                    <button
                      onClick={() => handleViewModels(provider)}
                      className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                      title={t('gateway.viewModels')}
                    >
                      <List className="h-4 w-4" />
                    </button>
                  )}
                  <button
                    onClick={() => toggleMutation.mutate({ id: provider.id, enabled: !provider.enabled })}
                    className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                    title={provider.enabled ? t('common.disable') : t('common.enable')}
                  >
                    {provider.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                  </button>
                  <button
                    onClick={() => handleEdit(provider)}
                    className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                    title={t('common.edit')}
                  >
                    <Edit2 className="h-4 w-4" />
                  </button>
                  <button
                    onClick={() => {
                      setSelectedProvider(provider);
                      setDeleteConfirmOpen(true);
                    }}
                    className="rounded-lg p-2 text-slate-400 hover:bg-red-50 hover:text-red-600 transition-colors"
                    title={t('common.delete')}
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-slate-300 bg-slate-50/50 py-16">
          <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-slate-100">
            <Cpu className="h-8 w-8 text-slate-400" />
          </div>
          <h3 className="mt-4 text-base font-semibold text-slate-900">{t('gateway.noProvidersEmpty')}</h3>
          <p className="mt-1 text-sm text-slate-500">{t('gateway.addProviderToStart')}</p>
          <Button className="mt-6" onClick={() => navigate('/gateway/providers/create')} icon={<Plus className="h-4 w-4" />}>
            {t('gateway.addProvider')}
          </Button>
        </div>
      )}

      {/* Edit Modal */}
      <Modal
        isOpen={editModalOpen}
        onClose={() => {
          setEditModalOpen(false);
          setSelectedProvider(null);
          resetForm();
        }}
        title={t('gateway.editProvider')}
        size="md"
      >
        <div className="space-y-4">
          <Input
            label={t('gateway.providerName')}
            placeholder={t('gateway.providerNamePlaceholder')}
            value={formData.name}
            onChange={(e) => setFormData({ ...formData, name: e.target.value })}
          />

          <div>
            <label className="mb-1.5 block text-sm font-medium text-slate-700">{t('gateway.providerType')}</label>
            <select
              value={formData.provider_type}
              onChange={(e) => setFormData({ ...formData, provider_type: e.target.value })}
              className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              disabled
            >
              {PROVIDER_TYPES.map((type) => (
                <option key={type.value} value={type.value}>
                  {type.icon} {type.label}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="mb-1.5 block text-sm font-medium text-slate-700">
              {t('gateway.apiKey')} <span className="text-slate-400">({t('gateway.apiKeyLeaveEmpty')})</span>
            </label>
            <div className="relative">
              <input
                type={showApiKey ? 'text' : 'password'}
                placeholder="sk-..."
                value={formData.api_key ?? ''}
                onChange={(e) => setFormData({ ...formData, api_key: e.target.value })}
                className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 pr-10 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              />
              <button
                type="button"
                onClick={() => setShowApiKey(!showApiKey)}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 text-slate-400 hover:text-slate-600"
              >
                {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
            </div>
          </div>

          {(formData.provider_type === 'custom' || formData.provider_type === 'azure_openai') && (
            <Input
              label={t('gateway.baseUrl')}
              placeholder="https://api.example.com/v1"
              value={formData.base_url}
              onChange={(e) => setFormData({ ...formData, base_url: e.target.value })}
            />
          )}

          {/* Test Connection */}
          {formData.api_key && (
            <div className="flex items-center gap-3 rounded-lg border border-slate-200 bg-slate-50 p-3">
              <Button
                variant="secondary"
                onClick={handleTestConnection}
                loading={testing}
                disabled={!formData.api_key}
                size="sm"
              >
                {t('gateway.testConnection')}
              </Button>
              {testResult && (
                <div className={cn(
                  'flex items-center gap-1.5 text-sm font-medium',
                  testResult.success ? 'text-emerald-600' : 'text-red-600'
                )}>
                  {testResult.success ? (
                    <>
                      <CheckCircle className="h-4 w-4" />
                      <span>{t('gateway.connectedModels', { num: testResult.models?.length })}</span>
                    </>
                  ) : (
                    <>
                      <XCircle className="h-4 w-4" />
                      <span>{testResult.error || t('gateway.connectionFailed')}</span>
                    </>
                  )}
                </div>
              )}
            </div>
          )}

          <ModalFooter>
            <Button
              variant="secondary"
              onClick={() => {
                setEditModalOpen(false);
                resetForm();
              }}
            >
              {t('common.cancel')}
            </Button>
            <Button
              onClick={() => {
                if (selectedProvider) {
                  updateMutation.mutate({
                    id: selectedProvider.id,
                    data: {
                      name: formData.name,
                      api_key: formData.api_key || undefined,
                    },
                  });
                }
              }}
              loading={updateMutation.isPending}
            >
              {t('common.save')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

      {/* Models Modal */}
      <Modal
        isOpen={modelsModalOpen}
        onClose={() => {
          setModelsModalOpen(false);
          setSelectedProvider(null);
          setProviderModels([]);
        }}
        title={t('gateway.modelsForProvider', { name: selectedProvider?.name })}
        size="md"
      >
        <div className="max-h-96 space-y-2 overflow-y-auto">
          {providerModels.length > 0 ? (
            providerModels.map((model) => (
              <div
                key={model.id}
                className="flex items-center justify-between rounded-lg border border-slate-200 bg-slate-50 px-3 py-2"
              >
                <code className="text-sm text-slate-700">{model.id}</code>
                {model.owned_by && (
                  <span className="text-xs text-slate-400">{model.owned_by}</span>
                )}
              </div>
            ))
          ) : (
            <p className="text-sm text-slate-500 text-center py-8">{t('gateway.noModelsAvailable')}</p>
          )}
        </div>
      </Modal>

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedProvider && deleteMutation.mutate(selectedProvider.id)}
        title={t('gateway.deleteProvider')}
        description={t('gateway.deleteProviderConfirmName', { name: selectedProvider?.name })}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}
