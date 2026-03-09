import { useState, useMemo, useEffect } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { providersApi, Provider, CreateProviderRequest, UpdateProviderRequest, ModelInfo, TestConnectionResponse } from '@/api/console';
import { useAuthStore } from '@/stores/auth';
import { Card, Button, Input, StatusBadge, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { Plus, Trash2, Edit2, Search, Eye, EyeOff, Server, Filter, X, ChevronLeft, ChevronRight, List, Loader2, CheckCircle, XCircle, Zap, Check, Square, CheckSquare, AlertCircle } from 'lucide-react';
import { formatDateTime } from '@/lib/utils';
import toast from 'react-hot-toast';

// Filter parameters for API
interface ProviderFilters {
  source?: string;
  provider_type?: string;
  enabled?: boolean;
  page?: number;
  per_page?: number;
}

const PROVIDER_TYPE_KEYS = [
  { value: 'openai', labelKey: 'providers.typeOpenai', descKey: 'providers.descOpenai' },
  { value: 'anthropic', labelKey: 'providers.typeAnthropic', descKey: 'providers.descAnthropic' },
  { value: 'azure_openai', labelKey: 'providers.typeAzureOpenai', descKey: 'providers.descAzureOpenai' },
  { value: 'openrouter', labelKey: 'providers.typeOpenRouter', descKey: 'providers.descOpenRouter' },
  { value: 'deepseek', labelKey: 'providers.typeDeepSeek', descKey: 'providers.descDeepSeek' },
  { value: 'custom', labelKey: 'providers.typeCustom', descKey: 'providers.descCustom' },
];

const DEFAULT_PER_PAGE = 20;

export function ProvidersPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const { isAuthenticated } = useAuthStore();

  const SOURCE_OPTIONS = [
    { value: '', label: t('providers.allSources') },
    { value: 'platform', label: t('providers.platform') },
    { value: 'byok', label: t('providers.byok') },
  ];

  const STATUS_OPTIONS = [
    { value: '', label: t('providers.allStatus') },
    { value: 'true', label: t('common.enabled') },
    { value: 'false', label: t('common.disabled') },
  ];

  const PROVIDER_TYPES = PROVIDER_TYPE_KEYS.map(pt => ({
    value: pt.value,
    label: t(pt.labelKey),
    description: t(pt.descKey),
  }));

  const FILTER_PROVIDER_TYPES = [
    { value: '', label: t('providers.allTypes') },
    ...PROVIDER_TYPES.map(pt => ({ value: pt.value, label: pt.label })),
  ];

  const [search, setSearch] = useState('');
  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [editModalOpen, setEditModalOpen] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [modelsModalOpen, setModelsModalOpen] = useState(false);
  const [selectedProvider, setSelectedProvider] = useState<Provider | null>(null);
  const [showApiKey, setShowApiKey] = useState(false);
  const [showFilters, setShowFilters] = useState(false);
  const [testConnectionResult, setTestConnectionResult] = useState<TestConnectionResponse | null>(null);

  // Model management state
  const [enabledModels, setEnabledModels] = useState<Set<string>>(new Set());
  const [modelsChanged, setModelsChanged] = useState(false);

  // Filter state
  const [filters, setFilters] = useState<ProviderFilters>({
    page: 1,
    per_page: DEFAULT_PER_PAGE,
  });

  // Form state
  const [formData, setFormData] = useState<CreateProviderRequest>({
    name: '',
    provider_type: 'openai',
    api_key: '',
    base_url: '',
  });
  const [formEnabled, setFormEnabled] = useState(true);

  // Build API params from filters (exclude empty values) - memoized for stable reference
  const apiParams = useMemo(() => ({
    ...(filters.source && { source: filters.source }),
    ...(filters.provider_type && { provider_type: filters.provider_type }),
    ...(filters.enabled !== undefined && { enabled: filters.enabled }),
    page: filters.page,
    per_page: filters.per_page,
  }), [filters.source, filters.provider_type, filters.enabled, filters.page, filters.per_page]);

  // Fetch providers - use primitive values in queryKey for proper change detection
  // The backend extracts workspace_id from JWT token, so we only need isAuthenticated
  const { data, isLoading, error, refetch } = useQuery({
    queryKey: [
      'providers',
      filters.source,
      filters.provider_type,
      filters.enabled,
      filters.page,
      filters.per_page,
    ],
    queryFn: () => providersApi.list(apiParams),
    enabled: isAuthenticated,
  });

  // Pagination info from response
  const pagination = data ? {
    page: data.page || 1,
    per_page: data.per_page || DEFAULT_PER_PAGE,
    total: data.total || 0,
    total_pages: Math.ceil((data.total || 0) / (data.per_page || DEFAULT_PER_PAGE)),
  } : null;

  // Fetch models for selected provider
  const { data: modelsData, isLoading: modelsLoading, error: modelsError } = useQuery({
    queryKey: ['provider-models', selectedProvider?.id],
    queryFn: () => providersApi.listModels(selectedProvider!.id),
    enabled: modelsModalOpen && !!selectedProvider?.id && selectedProvider.has_api_key,
  });

  // Initialize enabled models when modal opens or models data loads
  useEffect(() => {
    if (modelsModalOpen && selectedProvider && modelsData?.models) {
      const metadata = selectedProvider.metadata as { enabled_models?: string[]; all_models?: string[] } | null;
      const savedEnabled = metadata?.enabled_models;

      if (savedEnabled && Array.isArray(savedEnabled)) {
        // Use saved enabled models
        setEnabledModels(new Set(savedEnabled));
      } else {
        // Default: all models enabled
        setEnabledModels(new Set(modelsData.models.map(m => m.id)));
      }
      setModelsChanged(false);
    }
  }, [modelsModalOpen, selectedProvider, modelsData]);

  // Check if any filters are active
  const hasActiveFilters = !!(filters.source || filters.provider_type || filters.enabled !== undefined);

  const clearFilters = () => {
    setFilters({ page: 1, per_page: DEFAULT_PER_PAGE });
  };

  // Create mutation
  const createMutation = useMutation({
    mutationFn: (data: CreateProviderRequest) => providersApi.create(data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setCreateModalOpen(false);
      resetForm();
      toast.success(t('providers.createSuccess'));
    },
    onError: () => {
      toast.error(t('providers.createFailed'));
    },
  });

  // Update mutation
  const updateMutation = useMutation({
    mutationFn: ({ id, data }: { id: string; data: UpdateProviderRequest & { metadata?: unknown } }) =>
      providersApi.update(id, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setEditModalOpen(false);
      setSelectedProvider(null);
      resetForm();
      toast.success(t('providers.updateSuccess'));
    },
    onError: () => {
      toast.error(t('providers.updateFailed'));
    },
  });

  // Delete mutation
  const deleteMutation = useMutation({
    mutationFn: (id: string) => providersApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setDeleteConfirmOpen(false);
      setSelectedProvider(null);
      toast.success(t('providers.deleteSuccess'));
    },
    onError: () => {
      toast.error(t('providers.deleteFailed'));
    },
  });

  // Toggle enabled mutation
  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      providersApi.update(id, { enabled }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
    },
    onError: () => {
      toast.error(t('providers.toggleFailed'));
    },
  });

  // Test connection mutation
  const testConnectionMutation = useMutation({
    mutationFn: providersApi.testConnection,
    onSuccess: (data) => {
      setTestConnectionResult(data);
      if (data.success) {
        toast.success(t('providers.connectionSuccessModels', { num: data.models?.length || 0 }));
      } else {
        toast.error(data.error || t('providers.connectionFailed'));
      }
    },
    onError: () => {
      setTestConnectionResult({ success: false, error: t('providers.testConnectionFailed') });
      toast.error(t('providers.testConnectionFailed'));
    },
  });

  // Save enabled models mutation
  const saveModelsMutation = useMutation({
    mutationFn: async ({ providerId, enabledModels, allModels }: { providerId: string; enabledModels: string[]; allModels: string[] }) => {
      return providersApi.update(providerId, {
        metadata: {
          ...(selectedProvider?.metadata || {}),
          enabled_models: enabledModels,
          all_models: allModels,
        },
      });
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setModelsModalOpen(false);
      setSelectedProvider(null);
      setModelsChanged(false);
      toast.success(t('providers.modelSettingsSaved'));
    },
    onError: () => {
      toast.error(t('providers.modelSettingsFailed'));
    },
  });

  // Model toggle helpers
  const toggleModel = (modelId: string) => {
    setEnabledModels((prev) => {
      const newSet = new Set(prev);
      if (newSet.has(modelId)) {
        newSet.delete(modelId);
      } else {
        newSet.add(modelId);
      }
      return newSet;
    });
    setModelsChanged(true);
  };

  const toggleAllModels = () => {
    if (!modelsData?.models) return;
    const allIds = modelsData.models.map((m) => m.id);
    if (enabledModels.size === allIds.length) {
      // All selected, deselect all
      setEnabledModels(new Set());
    } else {
      // Select all
      setEnabledModels(new Set(allIds));
    }
    setModelsChanged(true);
  };

  const handleSaveModels = () => {
    if (!selectedProvider || !modelsData?.models) return;
    saveModelsMutation.mutate({
      providerId: selectedProvider.id,
      enabledModels: Array.from(enabledModels),
      allModels: modelsData.models.map((m) => m.id),
    });
  };

  const resetForm = () => {
    setFormData({
      name: '',
      provider_type: 'openai',
      api_key: '',
      base_url: '',
    });
    setFormEnabled(true);
    setShowApiKey(false);
    setTestConnectionResult(null);
  };

  const handleEdit = (provider: Provider) => {
    setSelectedProvider(provider);
    setFormData({
      name: provider.name,
      provider_type: provider.provider_type,
      api_key: '', // Don't show existing API key
      base_url: provider.base_url || '',
    });
    setFormEnabled(provider.enabled);
    setEditModalOpen(true);
  };

  const getProviderIcon = (type: string) => {
    switch (type) {
      case 'openai':
        return '🟢';
      case 'anthropic':
        return '🟠';
      case 'azure_openai':
        return '🔵';
      case 'deepseek':
        return '🟣';
      default:
        return '⚡';
    }
  };

  const filteredProviders = data?.data?.filter((provider) =>
    provider.name.toLowerCase().includes(search.toLowerCase())
  );

  return (
    <div className="space-y-6">
      {/* Header Actions */}
      <div className="flex flex-col gap-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="relative w-72">
              <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
              <input
                type="text"
                aria-label={t('common.search')}
                placeholder={t('providers.searchPlaceholder')}
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                className="input pl-9"
              />
            </div>
            <button
              onClick={() => setShowFilters(!showFilters)}
              className={`flex items-center gap-2 rounded-lg border px-3 py-2 text-sm transition-colors ${
                hasActiveFilters
                  ? 'border-primary-500 bg-primary-50 text-primary-700 dark:bg-primary-900/20 dark:text-primary-300'
                  : 'border-gray-200 text-gray-600 hover:border-gray-300 dark:border-gray-700 dark:text-gray-400'
              }`}
            >
              <Filter className="h-4 w-4" />
              {t('common.filters')}
              {hasActiveFilters && (
                <span className="flex h-5 w-5 items-center justify-center rounded-full bg-primary-500 text-xs text-white">
                  {[filters.source, filters.provider_type, filters.enabled !== undefined].filter(Boolean).length}
                </span>
              )}
            </button>
            {hasActiveFilters && (
              <button
                onClick={clearFilters}
                className="flex items-center gap-1 text-sm text-gray-500 hover:text-gray-700 dark:hover:text-gray-300"
              >
                <X className="h-4 w-4" />
                {t('providers.clear')}
              </button>
            )}
          </div>
          <Button onClick={() => setCreateModalOpen(true)} icon={<Plus className="h-4 w-4" />}>
            {t('providers.addProvider')}
          </Button>
        </div>

        {/* Filter Panel */}
        {showFilters && (
          <div className="flex flex-wrap items-center gap-4 rounded-lg border border-gray-200 bg-gray-50 p-4 dark:border-gray-700 dark:bg-gray-800/50">
            <div className="flex flex-col gap-1">
              <label className="text-xs font-medium text-gray-500 dark:text-gray-400">{t('providers.source')}</label>
              <select
                value={filters.source || ''}
                onChange={(e) => setFilters({ ...filters, source: e.target.value || undefined, page: 1 })}
                className="rounded-lg border border-gray-200 bg-white px-3 py-1.5 text-sm dark:border-gray-600 dark:bg-gray-700"
              >
                {SOURCE_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="flex flex-col gap-1">
              <label className="text-xs font-medium text-gray-500 dark:text-gray-400">{t('providers.providerType')}</label>
              <select
                value={filters.provider_type || ''}
                onChange={(e) => setFilters({ ...filters, provider_type: e.target.value || undefined, page: 1 })}
                className="rounded-lg border border-gray-200 bg-white px-3 py-1.5 text-sm dark:border-gray-600 dark:bg-gray-700"
              >
                {FILTER_PROVIDER_TYPES.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="flex flex-col gap-1">
              <label className="text-xs font-medium text-gray-500 dark:text-gray-400">{t('common.status')}</label>
              <select
                value={filters.enabled === undefined ? '' : String(filters.enabled)}
                onChange={(e) => {
                  const val = e.target.value;
                  setFilters({
                    ...filters,
                    enabled: val === '' ? undefined : val === 'true',
                    page: 1,
                  });
                }}
                className="rounded-lg border border-gray-200 bg-white px-3 py-1.5 text-sm dark:border-gray-600 dark:bg-gray-700"
              >
                {STATUS_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
        )}
      </div>

      {error && (
        <div role="alert" className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-700">
          <AlertCircle className="h-5 w-5 flex-shrink-0" />
          <span>{t('providers.loadFailed')}</span>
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

      {/* Providers Grid */}
      {isLoading ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {Array.from({ length: 6 }).map((_, i) => (
            <Card key={i}>
              <div className="space-y-3">
                <div className="h-6 w-1/2 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                <div className="h-4 w-full animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
              </div>
            </Card>
          ))}
        </div>
      ) : filteredProviders && filteredProviders.length > 0 ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filteredProviders.map((provider) => (
            <Card key={provider.id} className="group relative">
              <div className="flex items-start justify-between">
                <div className="flex items-start gap-3">
                  <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-gray-100 text-xl dark:bg-gray-800">
                    {getProviderIcon(provider.provider_type)}
                  </div>
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center gap-2">
                      <h3 className="font-semibold text-gray-900 dark:text-white truncate">
                        {provider.name}
                      </h3>
                      <StatusBadge status={provider.enabled ? 'active' : 'inactive'}>
                        {provider.enabled ? t('common.active') : t('common.inactive')}
                      </StatusBadge>
                    </div>
                    <p className="mt-1 text-sm text-gray-500 capitalize">
                      {provider.provider_type.replace(/_/g, ' ')}
                    </p>
                    {provider.base_url && (
                      <p className="mt-1 text-xs text-gray-400 truncate">{provider.base_url}</p>
                    )}
                    <p className="mt-2 text-xs text-gray-400">
                      {t('providers.added', { date: formatDateTime(provider.created_at) })}
                    </p>
                  </div>
                </div>
              </div>

              {/* Actions */}
              <div className="mt-4 flex items-center justify-end gap-2 border-t border-gray-200 pt-4 dark:border-gray-700">
                <button
                  onClick={() => toggleMutation.mutate({ id: provider.id, enabled: !provider.enabled })}
                  className="text-sm text-gray-500 hover:text-gray-700 dark:hover:text-gray-300"
                >
                  {provider.enabled ? t('common.disable') : t('common.enable')}
                </button>
                {provider.has_api_key && (
                  <button
                    onClick={() => {
                      setSelectedProvider(provider);
                      setModelsModalOpen(true);
                    }}
                    className="rounded p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-700"
                    title={t('providers.viewModels')}
                  >
                    <List className="h-4 w-4" />
                  </button>
                )}
                <button
                  onClick={() => handleEdit(provider)}
                  className="rounded p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-700"
                  title={t('common.edit')}
                >
                  <Edit2 className="h-4 w-4" />
                </button>
                <button
                  onClick={() => {
                    setSelectedProvider(provider);
                    setDeleteConfirmOpen(true);
                  }}
                  className="rounded p-1.5 text-gray-400 hover:bg-error-50 hover:text-error-600 dark:hover:bg-error-900/20"
                  title={t('common.delete')}
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            </Card>
          ))}
        </div>
      ) : (
        <Card>
          <div className="py-12 text-center">
            <div className="mx-auto h-12 w-12 rounded-xl bg-gray-100 p-3 dark:bg-gray-800">
              <Server className="h-6 w-6 text-gray-400" />
            </div>
            <h3 className="mt-4 text-lg font-medium text-gray-900 dark:text-white">
              {t('providers.noProvidersYet')}
            </h3>
            <p className="mt-2 text-sm text-gray-500">
              {t('providers.noProvidersDesc')}
            </p>
            <Button className="mt-4" onClick={() => setCreateModalOpen(true)}>
              {t('providers.addFirstProvider')}
            </Button>
          </div>
        </Card>
      )}

      {/* Pagination */}
      {pagination && pagination.total > 0 && (
        <div className="flex items-center justify-between border-t border-gray-200 pt-4 dark:border-gray-700">
          <div className="text-sm text-gray-500">
            {t('providers.showingPagination', {
              from: ((pagination.page - 1) * pagination.per_page) + 1,
              to: Math.min(pagination.page * pagination.per_page, pagination.total),
              total: pagination.total,
            })}
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={() => setFilters({ ...filters, page: pagination.page - 1 })}
              disabled={pagination.page <= 1}
              className="flex items-center gap-1 rounded-lg border border-gray-200 px-3 py-1.5 text-sm disabled:cursor-not-allowed disabled:opacity-50 dark:border-gray-700"
            >
              <ChevronLeft className="h-4 w-4" />
              {t('providers.previous')}
            </button>
            <div className="flex items-center gap-1">
              {Array.from({ length: Math.min(pagination.total_pages, 5) }, (_, i) => {
                let pageNum: number;
                if (pagination.total_pages <= 5) {
                  pageNum = i + 1;
                } else if (pagination.page <= 3) {
                  pageNum = i + 1;
                } else if (pagination.page >= pagination.total_pages - 2) {
                  pageNum = pagination.total_pages - 4 + i;
                } else {
                  pageNum = pagination.page - 2 + i;
                }
                return (
                  <button
                    key={pageNum}
                    onClick={() => setFilters({ ...filters, page: pageNum })}
                    className={`h-8 w-8 rounded-lg text-sm ${
                      pagination.page === pageNum
                        ? 'bg-primary-500 text-white'
                        : 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-700'
                    }`}
                  >
                    {pageNum}
                  </button>
                );
              })}
            </div>
            <button
              onClick={() => setFilters({ ...filters, page: pagination.page + 1 })}
              disabled={pagination.page >= pagination.total_pages}
              className="flex items-center gap-1 rounded-lg border border-gray-200 px-3 py-1.5 text-sm disabled:cursor-not-allowed disabled:opacity-50 dark:border-gray-700"
            >
              {t('common.next')}
              <ChevronRight className="h-4 w-4" />
            </button>
          </div>
        </div>
      )}

      {/* Create/Edit Modal */}
      <Modal
        isOpen={createModalOpen || editModalOpen}
        onClose={() => {
          setCreateModalOpen(false);
          setEditModalOpen(false);
          setSelectedProvider(null);
          resetForm();
        }}
        title={editModalOpen ? t('providers.editProvider') : t('providers.addProvider')}
        size="md"
      >
        <div className="space-y-4">
          <Input
            label={t('providers.providerName')}
            placeholder={t('providers.providerNamePlaceholder')}
            value={formData.name}
            onChange={(e) => setFormData({ ...formData, name: e.target.value })}
            hint={t('providers.providerNameHint')}
          />

          <div>
            <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-2">
              {t('providers.providerType')}
            </label>
            <div className="grid grid-cols-2 gap-2">
              {PROVIDER_TYPES.map((type) => (
                <button
                  key={type.value}
                  type="button"
                  onClick={() => setFormData({ ...formData, provider_type: type.value })}
                  className={`rounded-lg border p-3 text-left transition-colors ${
                    formData.provider_type === type.value
                      ? 'border-primary-500 bg-primary-50 dark:bg-primary-900/20'
                      : 'border-gray-200 hover:border-gray-300 dark:border-gray-700'
                  }`}
                >
                  <p className="font-medium text-gray-900 dark:text-white">{type.label}</p>
                  <p className="text-xs text-gray-500">{type.description}</p>
                </button>
              ))}
            </div>
          </div>

          <div className="relative">
            <Input
              label={editModalOpen ? t('providers.apiKeyKeepCurrent') : t('providers.apiKey')}
              type={showApiKey ? 'text' : 'password'}
              placeholder="sk-..."
              value={formData.api_key ?? ''}
              onChange={(e) => setFormData({ ...formData, api_key: e.target.value })}
              required={!editModalOpen}
            />
            <button
              type="button"
              onClick={() => setShowApiKey(!showApiKey)}
              className="absolute right-3 top-8 text-gray-400 hover:text-gray-600"
            >
              {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
            </button>
          </div>

          {(formData.provider_type === 'custom' || formData.provider_type === 'azure_openai') && (
            <Input
              label={t('providers.baseUrl')}
              placeholder="https://api.example.com/v1"
              value={formData.base_url}
              onChange={(e) => setFormData({ ...formData, base_url: e.target.value })}
              hint={t('providers.baseUrlHint')}
            />
          )}

          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={formEnabled}
              onChange={(e) => setFormEnabled(e.target.checked)}
              className="h-4 w-4 rounded border-gray-300 text-primary-600 focus:ring-primary-500"
            />
            <span className="text-sm text-gray-600 dark:text-gray-400">{t('providers.enableThisProvider')}</span>
          </label>

          {/* Test Connection Section */}
          <div className="border-t border-gray-200 pt-4 dark:border-gray-700">
            <div className="flex items-center justify-between">
              <div>
                <h4 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('providers.testConnection')}</h4>
                <p className="text-xs text-gray-500">{t('providers.testConnectionDesc')}</p>
              </div>
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  if (!formData.api_key) return;
                  setTestConnectionResult(null);
                  testConnectionMutation.mutate({
                    provider_type: formData.provider_type,
                    mode: 'openai',
                    base_url: formData.base_url || undefined,
                    api_key: formData.api_key,
                  });
                }}
                disabled={!formData.api_key || testConnectionMutation.isPending}
                icon={testConnectionMutation.isPending ? <Loader2 className="h-4 w-4 animate-spin" /> : <Zap className="h-4 w-4" />}
              >
                {testConnectionMutation.isPending ? t('providers.testing') : t('providers.testConnection')}
              </Button>
            </div>

            {/* Test Connection Result */}
            {testConnectionResult && (
              <div className={`mt-3 rounded-lg p-3 ${
                testConnectionResult.success
                  ? 'bg-success-50 dark:bg-success-900/20'
                  : 'bg-error-50 dark:bg-error-900/20'
              }`}>
                <div className="flex items-start gap-2">
                  {testConnectionResult.success ? (
                    <CheckCircle className="h-5 w-5 text-success-500" />
                  ) : (
                    <XCircle className="h-5 w-5 text-error-500" />
                  )}
                  <div className="flex-1">
                    <p className={`text-sm font-medium ${
                      testConnectionResult.success
                        ? 'text-success-700 dark:text-success-300'
                        : 'text-error-700 dark:text-error-300'
                    }`}>
                      {testConnectionResult.success
                        ? t('providers.connectionSuccessModels', { num: testConnectionResult.models?.length || 0 })
                        : t('providers.connectionFailed')}
                    </p>
                    {testConnectionResult.error && (
                      <p className="mt-1 text-xs text-error-600 dark:text-error-400">
                        {testConnectionResult.error}
                      </p>
                    )}
                    {testConnectionResult.success && testConnectionResult.models && testConnectionResult.models.length > 0 && (
                      <div className="mt-2">
                        <p className="text-xs text-gray-500 dark:text-gray-400 mb-1">{t('providers.availableModelsFirst5')}</p>
                        <div className="flex flex-wrap gap-1">
                          {testConnectionResult.models.slice(0, 5).map((model) => (
                            <span
                              key={model.id}
                              className="inline-flex items-center rounded bg-success-100 px-2 py-0.5 text-xs text-success-700 dark:bg-success-800/30 dark:text-success-300"
                            >
                              {model.id}
                            </span>
                          ))}
                          {testConnectionResult.models.length > 5 && (
                            <span className="text-xs text-gray-500">
                              {t('providers.moreModels', { num: testConnectionResult.models.length - 5 })}
                            </span>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              </div>
            )}
          </div>

          <ModalFooter>
            <Button
              variant="secondary"
              onClick={() => {
                setCreateModalOpen(false);
                setEditModalOpen(false);
                resetForm();
              }}
            >
              {t('common.cancel')}
            </Button>
            <Button
              onClick={() => {
                if (editModalOpen && selectedProvider) {
                  const updateData: UpdateProviderRequest = {
                    name: formData.name,
                    enabled: formEnabled,
                    ...(formData.api_key ? { api_key: formData.api_key } : {}),
                  };
                  updateMutation.mutate({ id: selectedProvider.id, data: updateData });
                } else {
                  if (!formData.name?.trim()) {
                    toast.error(t('providers.nameRequired'));
                    return;
                  }
                  if (!formData.api_key?.trim()) {
                    toast.error(t('providers.apiKeyRequired'));
                    return;
                  }
                  createMutation.mutate(formData);
                }
              }}
              loading={createMutation.isPending || updateMutation.isPending}
            >
              {editModalOpen ? t('providers.saveChanges') : t('providers.addProvider')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedProvider && deleteMutation.mutate(selectedProvider.id)}
        title={t('providers.deleteProvider')}
        description={t('providers.deleteProviderConfirm', { name: selectedProvider?.name })}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteMutation.isPending}
      />

      {/* Models Modal */}
      <Modal
        isOpen={modelsModalOpen}
        onClose={() => {
          setModelsModalOpen(false);
          setSelectedProvider(null);
          setModelsChanged(false);
        }}
        title={t('providers.modelsTitle', { name: selectedProvider?.name || '' })}
        size="md"
      >
        <div className="space-y-4">
          {modelsLoading ? (
            <div className="flex items-center justify-center py-12">
              <Loader2 className="h-8 w-8 animate-spin text-primary-500" />
              <span className="ml-3 text-gray-500">{t('providers.loadingModels')}</span>
            </div>
          ) : modelsError ? (
            <div className="rounded-lg border border-error-200 bg-error-50 p-4 dark:border-error-900 dark:bg-error-900/20">
              <p className="text-sm text-error-600 dark:text-error-400">
                {t('providers.modelsLoadFailed')}
              </p>
            </div>
          ) : modelsData?.models && modelsData.models.length > 0 ? (
            <>
              {/* Select All / Deselect All */}
              <div className="flex items-center justify-between border-b border-gray-200 pb-3 dark:border-gray-700">
                <button
                  onClick={toggleAllModels}
                  className="flex items-center gap-2 text-sm text-primary-600 hover:text-primary-700 dark:text-primary-400"
                >
                  {enabledModels.size === modelsData.models.length ? (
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
                <span className="text-sm text-gray-500">
                  {t('providers.enabledOfTotal', { enabled: enabledModels.size, total: modelsData.models.length })}
                </span>
              </div>

              {/* Models List */}
              <div className="max-h-96 overflow-y-auto">
                <div className="space-y-1">
                  {modelsData.models.map((model: ModelInfo) => {
                    const isEnabled = enabledModels.has(model.id);
                    return (
                      <button
                        key={model.id}
                        onClick={() => toggleModel(model.id)}
                        className={`flex w-full items-center gap-3 rounded-lg border p-3 text-left transition-colors ${
                          isEnabled
                            ? 'border-primary-200 bg-primary-50 dark:border-primary-800 dark:bg-primary-900/20'
                            : 'border-gray-200 bg-gray-50 opacity-60 dark:border-gray-700 dark:bg-gray-800/50'
                        }`}
                      >
                        <div
                          className={`flex h-5 w-5 items-center justify-center rounded border ${
                            isEnabled
                              ? 'border-primary-500 bg-primary-500 text-white'
                              : 'border-gray-300 dark:border-gray-600'
                          }`}
                        >
                          {isEnabled && <Check className="h-3 w-3" />}
                        </div>
                        <div className="flex-1 min-w-0">
                          <p className="font-mono text-sm text-gray-900 dark:text-white truncate">
                            {model.id}
                          </p>
                          {model.owned_by && (
                            <p className="text-xs text-gray-500">{model.owned_by}</p>
                          )}
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>
            </>
          ) : (
            <div className="py-8 text-center text-gray-500">
              {t('providers.noModelsAvailable')}
            </div>
          )}

          <div className="text-xs text-gray-400">
            {t('providers.modelsAvailableNum', { num: modelsData?.models?.length || 0 })}
            {modelsChanged && (
              <span className="ml-2 text-warning-600">{t('providers.unsavedChanges')}</span>
            )}
          </div>

          <ModalFooter>
            <Button
              variant="secondary"
              onClick={() => {
                setModelsModalOpen(false);
                setSelectedProvider(null);
                setModelsChanged(false);
              }}
            >
              {t('common.cancel')}
            </Button>
            <Button
              onClick={handleSaveModels}
              loading={saveModelsMutation.isPending}
              disabled={!modelsChanged || enabledModels.size === 0}
            >
              {t('providers.saveChanges')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>
    </div>
  );
}
