import { useState, useMemo } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { providersApi } from '@/api/console';
import { Card, Button, Input, StatusBadge, ConfirmDialog } from '@/components/ui';
import {
  ArrowLeft,
  Edit2,
  Trash2,
  RefreshCw,
  Save,
  X,
  Search,
  Check,
  Square,
  CheckSquare,
  Eye,
  EyeOff,
  Loader2,
  Server,
  AlertTriangle,
} from 'lucide-react';
import { formatDateTime } from '@/lib/utils';
import toast from 'react-hot-toast';

// Provider type icons and labels
const PROVIDER_INFO: Record<string, { label: string; color: string }> = {
  openai: { label: 'OpenAI', color: 'bg-emerald-500' },
  anthropic: { label: 'Anthropic', color: 'bg-orange-500' },
  azure_openai: { label: 'Azure OpenAI', color: 'bg-blue-500' },
  aws_bedrock: { label: 'AWS Bedrock', color: 'bg-yellow-500' },
  vertex_ai: { label: 'Vertex AI', color: 'bg-red-500' },
  deepseek: { label: 'DeepSeek', color: 'bg-purple-500' },
  groq: { label: 'Groq', color: 'bg-pink-500' },
  mistral: { label: 'Mistral', color: 'bg-indigo-500' },
  cohere: { label: 'Cohere', color: 'bg-teal-500' },
  together: { label: 'Together AI', color: 'bg-cyan-500' },
  fireworks: { label: 'Fireworks AI', color: 'bg-amber-500' },
  openrouter: { label: 'OpenRouter', color: 'bg-violet-500' },
  custom: { label: 'Custom', color: 'bg-gray-500' },
};

export function ProviderEditPage() {
  const { t } = useTranslation();
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  // State
  const [isEditing, setIsEditing] = useState(false);
  const [editForm, setEditForm] = useState<{
    name: string;
    api_key: string;
    enabled: boolean;
  }>({ name: '', api_key: '', enabled: true });
  const [showApiKey, setShowApiKey] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedModels, setSelectedModels] = useState<Set<string>>(new Set());

  // Queries
  const {
    data: provider,
    isLoading,
    error,
  } = useQuery({
    queryKey: ['provider', id],
    queryFn: () => providersApi.get(id!),
    enabled: !!id,
  });

  const {
    data: modelsData,
    isLoading: modelsLoading,
    error: modelsError,
  } = useQuery({
    queryKey: ['provider-models-persisted', id],
    queryFn: () => providersApi.listPersistedModels(id!),
    enabled: !!id,
  });

  // Mutations
  const updateMutation = useMutation({
    mutationFn: (data: { name?: string; api_key?: string; enabled?: boolean }) =>
      providersApi.update(id!, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['provider', id] });
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setIsEditing(false);
      toast.success(t('providers.updateSuccess'));
    },
    onError: () => {
      toast.error(t('providers.updateFailed'));
    },
  });

  const deleteMutation = useMutation({
    mutationFn: () => providersApi.delete(id!),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      toast.success(t('providers.deleteSuccess'));
      navigate('/gateway');
    },
    onError: () => {
      toast.error(t('providers.deleteFailed'));
    },
  });

  const refreshModelsMutation = useMutation({
    mutationFn: () => providersApi.refreshModels(id!),
    onSuccess: (data) => {
      queryClient.invalidateQueries({ queryKey: ['provider-models-persisted', id] });
      toast.success(t('providers.refreshedModels', { num: data.models.length }));
    },
    onError: () => {
      toast.error(t('providers.refreshFailed'));
    },
  });

  const toggleModelMutation = useMutation({
    mutationFn: ({ modelId, enabled }: { modelId: string; enabled: boolean }) =>
      providersApi.updateModelEnabled(id!, modelId, enabled),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['provider-models-persisted', id] });
    },
    onError: () => {
      toast.error(t('providers.updateModelFailed'));
    },
  });

  const batchToggleMutation = useMutation({
    mutationFn: ({ modelIds, enabled }: { modelIds: string[]; enabled: boolean }) =>
      providersApi.batchUpdateModels(id!, modelIds, enabled),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['provider-models-persisted', id] });
      setSelectedModels(new Set());
      toast.success(t('providers.modelsUpdated'));
    },
    onError: () => {
      toast.error(t('providers.updateModelsFailed'));
    },
  });

  // Filtered models
  const filteredModels = useMemo(() => {
    if (!modelsData?.models) return [];
    if (!searchQuery) return modelsData.models;
    const query = searchQuery.toLowerCase();
    return modelsData.models.filter(
      (m) =>
        m.model_id.toLowerCase().includes(query) ||
        m.display_name?.toLowerCase().includes(query) ||
        m.owned_by?.toLowerCase().includes(query)
    );
  }, [modelsData, searchQuery]);

  // Helpers
  const startEditing = () => {
    if (provider) {
      setEditForm({
        name: provider.name,
        api_key: '',
        enabled: provider.enabled,
      });
      setIsEditing(true);
    }
  };

  const handleSave = () => {
    const data: { name?: string; api_key?: string; enabled?: boolean } = {};
    if (editForm.name !== provider?.name) data.name = editForm.name;
    if (editForm.api_key) data.api_key = editForm.api_key;
    if (editForm.enabled !== provider?.enabled) data.enabled = editForm.enabled;
    if (Object.keys(data).length > 0) {
      updateMutation.mutate(data);
    } else {
      setIsEditing(false);
    }
  };

  const toggleModelSelection = (modelId: string) => {
    setSelectedModels((prev) => {
      const newSet = new Set(prev);
      if (newSet.has(modelId)) {
        newSet.delete(modelId);
      } else {
        newSet.add(modelId);
      }
      return newSet;
    });
  };

  const selectAllModels = () => {
    if (selectedModels.size === filteredModels.length) {
      setSelectedModels(new Set());
    } else {
      setSelectedModels(new Set(filteredModels.map((m) => m.id)));
    }
  };

  const handleBatchToggle = (enabled: boolean) => {
    if (selectedModels.size === 0) return;
    batchToggleMutation.mutate({
      modelIds: Array.from(selectedModels),
      enabled,
    });
  };

  if (isLoading) {
    return (
      <div className="flex h-96 items-center justify-center">
        <Loader2 className="h-8 w-8 animate-spin text-primary-500" />
      </div>
    );
  }

  if (error || !provider) {
    return (
      <div className="flex h-96 flex-col items-center justify-center gap-4">
        <AlertTriangle className="h-12 w-12 text-error-500" />
        <p className="text-gray-500">{t('providers.notFound')}</p>
        <Button onClick={() => navigate('/gateway')}>{t('providers.backToGateway')}</Button>
      </div>
    );
  }

  const providerInfo = PROVIDER_INFO[provider.provider_type] || PROVIDER_INFO.custom;
  const enabledCount = modelsData?.models.filter((m) => m.enabled).length || 0;
  const totalCount = modelsData?.models.length || 0;

  return (
    <div className="mx-auto max-w-4xl space-y-6 p-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-4">
          <button
            onClick={() => navigate('/gateway')}
            className="rounded-lg p-2 hover:bg-gray-100 dark:hover:bg-gray-800"
          >
            <ArrowLeft className="h-5 w-5" />
          </button>
          <div className="flex items-center gap-3">
            <div className={`h-10 w-10 rounded-lg ${providerInfo.color} flex items-center justify-center`}>
              <Server className="h-5 w-5 text-white" />
            </div>
            <div>
              <h1 className="text-xl font-semibold text-gray-900 dark:text-white">
                {provider.name}
              </h1>
              <p className="text-sm text-gray-500">{providerInfo.label}</p>
            </div>
          </div>
        </div>
        <StatusBadge status={provider.enabled ? 'active' : 'inactive'}>
          {provider.enabled ? t('common.enabled') : t('common.disabled')}
        </StatusBadge>
      </div>

      {/* Provider Info Card */}
      <Card>
        <div className="flex items-center justify-between border-b border-gray-200 px-6 py-4 dark:border-gray-700">
          <h2 className="font-semibold text-gray-900 dark:text-white">{t('providers.providerInformation')}</h2>
          {!isEditing && provider.source === 'byok' && (
            <Button variant="secondary" size="sm" onClick={startEditing}>
              <Edit2 className="mr-2 h-4 w-4" />
              {t('common.edit')}
            </Button>
          )}
        </div>
        <div className="p-6">
          {isEditing ? (
            <div className="space-y-4">
              <div>
                <label className="mb-1.5 block text-sm font-medium text-gray-700 dark:text-gray-300">
                  {t('providers.name')}
                </label>
                <Input
                  value={editForm.name}
                  onChange={(e) => setEditForm({ ...editForm, name: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1.5 block text-sm font-medium text-gray-700 dark:text-gray-300">
                  {t('providers.apiKeyKeepCurrent')}
                </label>
                <div className="relative">
                  <Input
                    type={showApiKey ? 'text' : 'password'}
                    value={editForm.api_key}
                    onChange={(e) => setEditForm({ ...editForm, api_key: e.target.value })}
                    placeholder="sk-..."
                    className="pr-10"
                  />
                  <button
                    type="button"
                    onClick={() => setShowApiKey(!showApiKey)}
                    className="absolute right-3 top-1/2 -translate-y-1/2 text-gray-400 hover:text-gray-600"
                  >
                    {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                  </button>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <input
                  type="checkbox"
                  id="enabled"
                  checked={editForm.enabled}
                  onChange={(e) => setEditForm({ ...editForm, enabled: e.target.checked })}
                  className="h-4 w-4 rounded border-gray-300"
                />
                <label htmlFor="enabled" className="text-sm text-gray-700 dark:text-gray-300">
                  {t('common.enabled')}
                </label>
              </div>
              <div className="flex gap-2 pt-2">
                <Button onClick={handleSave} loading={updateMutation.isPending}>
                  <Save className="mr-2 h-4 w-4" />
                  {t('common.save')}
                </Button>
                <Button variant="secondary" onClick={() => setIsEditing(false)}>
                  <X className="mr-2 h-4 w-4" />
                  {t('common.cancel')}
                </Button>
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-2 gap-4">
              <div>
                <dt className="text-sm text-gray-500">{t('providers.providerType')}</dt>
                <dd className="mt-1 text-gray-900 dark:text-white">{providerInfo.label}</dd>
              </div>
              <div>
                <dt className="text-sm text-gray-500">{t('providers.source')}</dt>
                <dd className="mt-1">
                  <span
                    className={`inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium ${
                      provider.source === 'platform'
                        ? 'bg-blue-100 text-blue-800 dark:bg-blue-900/30 dark:text-blue-400'
                        : 'bg-gray-100 text-gray-800 dark:bg-gray-700 dark:text-gray-300'
                    }`}
                  >
                    {provider.source === 'platform' ? t('providers.platform') : t('providers.byokShort')}
                  </span>
                </dd>
              </div>
              <div>
                <dt className="text-sm text-gray-500">{t('providers.baseUrl')}</dt>
                <dd className="mt-1 font-mono text-sm text-gray-900 dark:text-white">
                  {provider.base_url}
                </dd>
              </div>
              <div>
                <dt className="text-sm text-gray-500">{t('providers.apiKey')}</dt>
                <dd className="mt-1 text-gray-900 dark:text-white">
                  {provider.has_api_key ? '••••••••••••' : t('providers.notConfigured')}
                </dd>
              </div>
              <div>
                <dt className="text-sm text-gray-500">{t('providers.created')}</dt>
                <dd className="mt-1 text-gray-900 dark:text-white">
                  {formatDateTime(provider.created_at)}
                </dd>
              </div>
              <div>
                <dt className="text-sm text-gray-500">{t('providers.updated')}</dt>
                <dd className="mt-1 text-gray-900 dark:text-white">
                  {formatDateTime(provider.updated_at)}
                </dd>
              </div>
            </div>
          )}
        </div>
      </Card>

      {/* Models Card */}
      <Card>
        <div className="flex items-center justify-between border-b border-gray-200 px-6 py-4 dark:border-gray-700">
          <div>
            <h2 className="font-semibold text-gray-900 dark:text-white">{t('providers.models')}</h2>
            <p className="text-sm text-gray-500">
              {t('providers.enabledOfTotal', { enabled: enabledCount, total: totalCount })}
            </p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => refreshModelsMutation.mutate()}
            loading={refreshModelsMutation.isPending}
            disabled={!provider.has_api_key}
          >
            <RefreshCw className="mr-2 h-4 w-4" />
            {t('common.refresh')}
          </Button>
        </div>
        <div className="p-6">
          {modelsLoading ? (
            <div className="flex items-center justify-center py-12">
              <Loader2 className="h-8 w-8 animate-spin text-primary-500" />
            </div>
          ) : modelsError ? (
            <div className="rounded-lg border border-error-200 bg-error-50 p-4 dark:border-error-900 dark:bg-error-900/20">
              <p className="text-sm text-error-600 dark:text-error-400">
                {t('providers.modelsLoadFailedRefresh')}
              </p>
            </div>
          ) : modelsData?.models && modelsData.models.length > 0 ? (
            <div className="space-y-4">
              {/* Search and actions */}
              <div className="flex items-center gap-4">
                <div className="relative flex-1">
                  <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
                  <Input
                    placeholder={t('providers.searchModels')}
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    className="pl-10"
                  />
                </div>
                <button
                  onClick={selectAllModels}
                  className="flex items-center gap-2 text-sm text-primary-600 hover:text-primary-700"
                >
                  {selectedModels.size === filteredModels.length ? (
                    <>
                      <Square className="h-4 w-4" />
                      {t('providers.deselectAll')}
                    </>
                  ) : (
                    <>
                      <CheckSquare className="h-4 w-4" />
                      {t('providers.selectAll')}
                    </>
                  )}
                </button>
              </div>

              {/* Batch actions */}
              {selectedModels.size > 0 && (
                <div className="flex items-center gap-2 rounded-lg bg-gray-50 p-3 dark:bg-gray-800">
                  <span className="text-sm text-gray-600 dark:text-gray-400">
                    {t('providers.numSelected', { num: selectedModels.size })}
                  </span>
                  <div className="ml-auto flex gap-2">
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => handleBatchToggle(true)}
                      loading={batchToggleMutation.isPending}
                    >
                      {t('common.enable')}
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => handleBatchToggle(false)}
                      loading={batchToggleMutation.isPending}
                    >
                      {t('common.disable')}
                    </Button>
                  </div>
                </div>
              )}

              {/* Models list */}
              <div className="max-h-96 space-y-1 overflow-y-auto">
                {filteredModels.map((model) => (
                  <div
                    key={model.id}
                    className={`flex items-center gap-3 rounded-lg border p-3 transition-colors ${
                      model.enabled
                        ? 'border-gray-200 bg-white dark:border-gray-700 dark:bg-gray-800'
                        : 'border-gray-200 bg-gray-50 opacity-60 dark:border-gray-700 dark:bg-gray-800/50'
                    }`}
                  >
                    {/* Selection checkbox */}
                    <button
                      onClick={() => toggleModelSelection(model.id)}
                      className={`flex h-5 w-5 items-center justify-center rounded border ${
                        selectedModels.has(model.id)
                          ? 'border-primary-500 bg-primary-500 text-white'
                          : 'border-gray-300 dark:border-gray-600'
                      }`}
                    >
                      {selectedModels.has(model.id) && <Check className="h-3 w-3" />}
                    </button>

                    {/* Model info */}
                    <div className="flex-1 min-w-0">
                      <p className="font-mono text-sm text-gray-900 dark:text-white truncate">
                        {model.model_id}
                      </p>
                      {model.owned_by && (
                        <p className="text-xs text-gray-500">{model.owned_by}</p>
                      )}
                    </div>

                    {/* Toggle */}
                    <button
                      onClick={() =>
                        toggleModelMutation.mutate({
                          modelId: model.id,
                          enabled: !model.enabled,
                        })
                      }
                      disabled={toggleModelMutation.isPending}
                      className={`relative h-6 w-11 rounded-full transition-colors ${
                        model.enabled ? 'bg-primary-500' : 'bg-gray-300 dark:bg-gray-600'
                      }`}
                    >
                      <span
                        className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform ${
                          model.enabled ? 'left-5' : 'left-0.5'
                        }`}
                      />
                    </button>
                  </div>
                ))}
              </div>
            </div>
          ) : (
            <div className="py-8 text-center">
              <p className="text-gray-500">{t('providers.noModelsDiscovered')}</p>
              {provider.has_api_key && (
                <Button
                  variant="secondary"
                  size="sm"
                  className="mt-4"
                  onClick={() => refreshModelsMutation.mutate()}
                  loading={refreshModelsMutation.isPending}
                >
                  <RefreshCw className="mr-2 h-4 w-4" />
                  {t('providers.discoverModels')}
                </Button>
              )}
            </div>
          )}
        </div>
      </Card>

      {/* Danger Zone */}
      {provider.source === 'byok' && (
        <Card className="border-error-200 dark:border-error-900">
          <div className="px-6 py-4">
            <h2 className="font-semibold text-error-600 dark:text-error-400">{t('providers.dangerZone')}</h2>
          </div>
          <div className="border-t border-error-200 px-6 py-4 dark:border-error-900">
            <div className="flex items-center justify-between">
              <div>
                <p className="text-sm font-medium text-gray-900 dark:text-white">
                  {t('providers.deleteThisProvider')}
                </p>
                <p className="text-sm text-gray-500">
                  {t('providers.deleteWarning')}
                </p>
              </div>
              <Button variant="danger" onClick={() => setDeleteConfirmOpen(true)}>
                <Trash2 className="mr-2 h-4 w-4" />
                {t('common.delete')}
              </Button>
            </div>
          </div>
        </Card>
      )}

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => deleteMutation.mutate()}
        title={t('providers.deleteProvider')}
        description={t('providers.deleteProviderConfirm', { name: provider.name })}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}
