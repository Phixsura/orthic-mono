import { useState, useMemo } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { providersApi, Provider, CreateProviderRequest, ModelInfo, TestConnectionResponse } from '@/api/console';
import { useAuthStore } from '@/stores/auth';
import { Button, Input, StatusBadge, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { Plus, Trash2, Edit2, Search, Eye, EyeOff, Cpu, List, CheckCircle, XCircle, ArrowUpDown } from 'lucide-react';
import { formatRelativeTime, cn } from '@/lib/utils';
import toast from 'react-hot-toast';

type SortOrder = 'desc' | 'asc';

const PROVIDER_TYPES = [
  { value: 'openai', label: 'OpenAI', icon: '🟢' },
  { value: 'anthropic', label: 'Anthropic', icon: '🟣' },
  { value: 'azure_openai', label: 'Azure OpenAI', icon: '🔵' },
  { value: 'openrouter', label: 'OpenRouter', icon: '🌐' },
  { value: 'deepseek', label: 'DeepSeek', icon: '🔷' },
  { value: 'custom', label: 'Custom', icon: '⚡' },
];

const getProviderIcon = (type: string) => {
  const provider = PROVIDER_TYPES.find(p => p.value === type);
  return provider?.icon || '⚡';
};

const getProviderLabel = (type: string) => {
  const provider = PROVIDER_TYPES.find(p => p.value === type);
  return provider?.label || type;
};

export function ProvidersContent() {
  const queryClient = useQueryClient();
  const { isAuthenticated } = useAuthStore();
  const [search, setSearch] = useState('');
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');
  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [editModalOpen, setEditModalOpen] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [modelsModalOpen, setModelsModalOpen] = useState(false);
  const [selectedProvider, setSelectedProvider] = useState<Provider | null>(null);
  const [showApiKey, setShowApiKey] = useState(false);
  const [testResult, setTestResult] = useState<TestConnectionResponse | null>(null);
  const [testing, setTesting] = useState(false);

  const [formData, setFormData] = useState<CreateProviderRequest>({
    name: '',
    provider_type: 'openai',
    api_key: '',
    base_url: '',
    enabled: true,
  });

  const { data, isLoading } = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
    enabled: isAuthenticated,
  });

  const createMutation = useMutation({
    mutationFn: (data: CreateProviderRequest) => providersApi.create(data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setCreateModalOpen(false);
      resetForm();
      toast.success('Provider created');
    },
    onError: () => toast.error('Failed to create provider'),
  });

  const updateMutation = useMutation({
    mutationFn: ({ id, data }: { id: string; data: Partial<CreateProviderRequest> }) =>
      providersApi.update(id, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setEditModalOpen(false);
      setSelectedProvider(null);
      resetForm();
      toast.success('Provider updated');
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => providersApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      setDeleteConfirmOpen(false);
      setSelectedProvider(null);
      toast.success('Provider deleted');
    },
  });

  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      providersApi.update(id, { enabled }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['providers'] }),
  });

  const resetForm = () => {
    setFormData({ name: '', provider_type: 'openai', api_key: '', base_url: '', enabled: true });
    setTestResult(null);
    setShowApiKey(false);
  };

  const handleEdit = (provider: Provider) => {
    setSelectedProvider(provider);
    setFormData({
      name: provider.name,
      provider_type: provider.provider_type,
      api_key: '',
      base_url: provider.base_url || '',
      enabled: provider.enabled,
    });
    setEditModalOpen(true);
  };

  const handleTestConnection = async () => {
    if (!formData.api_key) {
      toast.error('API key is required');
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
        toast.success(`Connected! Found ${result.models?.length || 0} models`);
      } else {
        toast.error(result.error || 'Connection failed');
      }
    } catch {
      toast.error('Connection test failed');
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
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-4">
          <div className="relative">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
            <input
              type="text"
              placeholder="Search providers..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-10 w-72 rounded-lg border border-gray-200 bg-white pl-10 pr-4 text-sm placeholder:text-gray-400 focus:border-primary-500 focus:outline-none focus:ring-1 focus:ring-primary-500 dark:border-gray-700 dark:bg-gray-800 dark:placeholder:text-gray-500"
            />
          </div>
          <button
            onClick={toggleSort}
            className="flex h-10 items-center gap-2 rounded-lg border border-gray-200 bg-white px-3 text-sm text-gray-600 transition-colors hover:bg-gray-50 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-400 dark:hover:bg-gray-700"
          >
            <ArrowUpDown className="h-4 w-4" />
            <span>{sortOrder === 'desc' ? 'Newest' : 'Oldest'}</span>
          </button>
        </div>
        <Button onClick={() => setCreateModalOpen(true)} icon={<Plus className="h-4 w-4" />}>
          Add Provider
        </Button>
      </div>

      {/* Content */}
      {isLoading ? (
        <div className="space-y-3">
          {[1, 2, 3].map((i) => (
            <div key={i} className="flex items-center gap-4 rounded-xl border border-gray-100 bg-white p-5 dark:border-gray-800 dark:bg-gray-900">
              <div className="h-10 w-10 animate-pulse rounded-lg bg-gray-100 dark:bg-gray-800" />
              <div className="flex-1 space-y-2">
                <div className="h-4 w-48 animate-pulse rounded bg-gray-100 dark:bg-gray-800" />
                <div className="h-3 w-32 animate-pulse rounded bg-gray-100 dark:bg-gray-800" />
              </div>
            </div>
          ))}
        </div>
      ) : filteredProviders.length > 0 ? (
        <div className="space-y-3">
          {filteredProviders.map((provider) => (
            <div
              key={provider.id}
              className="group flex items-center gap-4 rounded-xl border border-gray-100 bg-white p-5 transition-all hover:border-gray-200 hover:shadow-sm dark:border-gray-800 dark:bg-gray-900 dark:hover:border-gray-700"
            >
              {/* Icon */}
              <div className={cn(
                'flex h-10 w-10 items-center justify-center rounded-lg text-lg',
                provider.enabled
                  ? 'bg-primary-50 dark:bg-primary-500/10'
                  : 'bg-gray-100 dark:bg-gray-800'
              )}>
                {getProviderIcon(provider.provider_type)}
              </div>

              {/* Info */}
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-3">
                  <h3 className="font-medium text-gray-900 dark:text-white">
                    {provider.name}
                  </h3>
                  <StatusBadge status={provider.enabled ? 'active' : 'inactive'}>
                    {provider.enabled ? 'Active' : 'Disabled'}
                  </StatusBadge>
                </div>
                <div className="mt-1 flex items-center gap-4 text-sm text-gray-500">
                  <span className="inline-flex items-center gap-1">
                    <span className="text-gray-400">{getProviderLabel(provider.provider_type)}</span>
                  </span>
                  {provider.base_url && (
                    <>
                      <span className="text-gray-300">•</span>
                      <code className="font-mono text-xs text-gray-400">{provider.base_url}</code>
                    </>
                  )}
                  <span className="text-gray-300">•</span>
                  <span>Created {formatRelativeTime(provider.created_at)}</span>
                </div>
              </div>

              {/* Actions */}
              <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                {provider.has_api_key && (
                  <button
                    onClick={async () => {
                      setSelectedProvider(provider);
                      const models = await providersApi.listModels(provider.id);
                      setSelectedProvider({ ...provider, ...models } as any);
                      setModelsModalOpen(true);
                    }}
                    className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                    title="View models"
                  >
                    <List className="h-4 w-4" />
                  </button>
                )}
                <button
                  onClick={() => toggleMutation.mutate({ id: provider.id, enabled: !provider.enabled })}
                  className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                  title={provider.enabled ? 'Disable' : 'Enable'}
                >
                  {provider.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button
                  onClick={() => handleEdit(provider)}
                  className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                  title="Edit"
                >
                  <Edit2 className="h-4 w-4" />
                </button>
                <button
                  onClick={() => {
                    setSelectedProvider(provider);
                    setDeleteConfirmOpen(true);
                  }}
                  className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-500/10"
                  title="Delete"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="flex flex-col items-center justify-center rounded-xl border-2 border-dashed border-gray-200 bg-gray-50/50 py-16 dark:border-gray-700 dark:bg-gray-800/30">
          <div className="flex h-14 w-14 items-center justify-center rounded-full bg-gray-100 dark:bg-gray-800">
            <Cpu className="h-6 w-6 text-gray-400" />
          </div>
          <h3 className="mt-4 text-base font-medium text-gray-900 dark:text-white">
            No providers
          </h3>
          <p className="mt-1 text-sm text-gray-500">
            Add an LLM provider to get started
          </p>
          <Button className="mt-5" onClick={() => setCreateModalOpen(true)} icon={<Plus className="h-4 w-4" />}>
            Add Provider
          </Button>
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
        title={editModalOpen ? 'Edit Provider' : 'Add Provider'}
        size="md"
      >
        <div className="space-y-4">
          <Input
            label="Name"
            placeholder="My OpenAI Provider"
            value={formData.name}
            onChange={(e) => setFormData({ ...formData, name: e.target.value })}
          />

          <div>
            <label className="mb-1.5 block text-sm font-medium text-gray-700 dark:text-gray-300">
              Provider Type
            </label>
            <select
              value={formData.provider_type}
              onChange={(e) => setFormData({ ...formData, provider_type: e.target.value })}
              className="w-full rounded-lg border border-gray-200 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-800"
            >
              {PROVIDER_TYPES.map((type) => (
                <option key={type.value} value={type.value}>
                  {type.icon} {type.label}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="mb-1.5 block text-sm font-medium text-gray-700 dark:text-gray-300">
              API Key
            </label>
            <div className="relative">
              <input
                type={showApiKey ? 'text' : 'password'}
                placeholder="sk-..."
                value={formData.api_key}
                onChange={(e) => setFormData({ ...formData, api_key: e.target.value })}
                className="w-full rounded-lg border border-gray-200 bg-white px-3 py-2 pr-10 text-sm dark:border-gray-700 dark:bg-gray-800"
              />
              <button
                type="button"
                onClick={() => setShowApiKey(!showApiKey)}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 text-gray-400 hover:text-gray-600"
              >
                {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
            </div>
          </div>

          {(formData.provider_type === 'custom' || formData.provider_type === 'azure_openai') && (
            <Input
              label="Base URL"
              placeholder="https://api.example.com/v1"
              value={formData.base_url}
              onChange={(e) => setFormData({ ...formData, base_url: e.target.value })}
            />
          )}

          {/* Test Connection */}
          <div className="flex items-center gap-3">
            <Button
              variant="secondary"
              onClick={handleTestConnection}
              loading={testing}
              disabled={!formData.api_key}
            >
              Test Connection
            </Button>
            {testResult && (
              <div className={cn(
                'flex items-center gap-1.5 text-sm',
                testResult.success ? 'text-green-600' : 'text-red-600'
              )}>
                {testResult.success ? (
                  <>
                    <CheckCircle className="h-4 w-4" />
                    <span>Connected ({testResult.models?.length} models)</span>
                  </>
                ) : (
                  <>
                    <XCircle className="h-4 w-4" />
                    <span>{testResult.error || 'Failed'}</span>
                  </>
                )}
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
              Cancel
            </Button>
            <Button
              onClick={() => {
                if (editModalOpen && selectedProvider) {
                  updateMutation.mutate({
                    id: selectedProvider.id,
                    data: {
                      name: formData.name,
                      api_key: formData.api_key || undefined,
                      base_url: formData.base_url || undefined,
                      enabled: formData.enabled,
                    },
                  });
                } else {
                  createMutation.mutate(formData);
                }
              }}
              loading={createMutation.isPending || updateMutation.isPending}
            >
              {editModalOpen ? 'Save' : 'Create'}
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
        }}
        title={`Models - ${selectedProvider?.name}`}
        size="md"
      >
        <div className="max-h-96 space-y-2 overflow-y-auto">
          {(selectedProvider as any)?.models?.map((model: ModelInfo) => (
            <div
              key={model.id}
              className="rounded-lg border border-gray-100 bg-gray-50 px-3 py-2 dark:border-gray-700 dark:bg-gray-800"
            >
              <code className="text-sm">{model.id}</code>
            </div>
          )) || (
            <p className="text-sm text-gray-500">No models available</p>
          )}
        </div>
      </Modal>

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedProvider && deleteMutation.mutate(selectedProvider.id)}
        title="Delete Provider"
        description={`Delete "${selectedProvider?.name}"? This cannot be undone.`}
        confirmText="Delete"
        variant="danger"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}
