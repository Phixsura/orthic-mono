import { useState, useMemo } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { apiKeysApi, ApiKey, CreateApiKeyRequest } from '@/api/console';
import { Button, Input, StatusBadge, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { Plus, Copy, Trash2, RotateCw, Eye, EyeOff, Search, Key, ArrowUpDown } from 'lucide-react';
import { formatRelativeTime, copyToClipboard, maskApiKey, cn } from '@/lib/utils';
import toast from 'react-hot-toast';

type SortOrder = 'desc' | 'asc';

export function ApiKeysContent() {
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [selectedKey, setSelectedKey] = useState<ApiKey | null>(null);
  const [newKeySecret, setNewKeySecret] = useState<string | null>(null);
  const [showSecret, setShowSecret] = useState(false);
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');
  const [newKeyName, setNewKeyName] = useState('');

  const { data, isLoading } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiKeysApi.list(),
  });

  const createMutation = useMutation({
    mutationFn: (data: CreateApiKeyRequest) => apiKeysApi.create(data),
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setNewKeySecret(result.secret);
      setNewKeyName('');
      toast.success('API key created');
    },
    onError: () => toast.error('Failed to create API key'),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => apiKeysApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setDeleteConfirmOpen(false);
      setSelectedKey(null);
      toast.success('API key deleted');
    },
  });

  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      apiKeysApi.update(id, { enabled }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['api-keys'] }),
  });

  const rotateMutation = useMutation({
    mutationFn: (id: string) => apiKeysApi.rotate(id),
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setNewKeySecret(result.secret);
      toast.success('API key rotated');
    },
  });

  const handleCreate = () => {
    if (!newKeyName.trim()) return;
    createMutation.mutate({ name: newKeyName });
  };

  const handleCopyKey = async (key: string) => {
    const success = await copyToClipboard(key);
    if (success) toast.success('Copied');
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
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-4">
          <div className="relative">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
            <input
              type="text"
              placeholder="Search keys..."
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
          Create Key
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
      ) : filteredKeys.length > 0 ? (
        <div className="space-y-3">
          {filteredKeys.map((key) => (
            <div
              key={key.id}
              className="group flex items-center gap-4 rounded-xl border border-gray-100 bg-white p-5 transition-all hover:border-gray-200 hover:shadow-sm dark:border-gray-800 dark:bg-gray-900 dark:hover:border-gray-700"
            >
              {/* Icon */}
              <div className={cn(
                'flex h-10 w-10 items-center justify-center rounded-lg',
                key.enabled
                  ? 'bg-primary-50 text-primary-600 dark:bg-primary-500/10 dark:text-primary-400'
                  : 'bg-gray-100 text-gray-400 dark:bg-gray-800'
              )}>
                <Key className="h-5 w-5" />
              </div>

              {/* Info */}
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-3">
                  <h3 className="font-medium text-gray-900 dark:text-white">
                    {key.name || 'Unnamed Key'}
                  </h3>
                  <StatusBadge status={key.enabled ? 'active' : 'inactive'}>
                    {key.enabled ? 'Active' : 'Disabled'}
                  </StatusBadge>
                </div>
                <div className="mt-1 flex items-center gap-4 text-sm text-gray-500">
                  <code className="rounded bg-gray-50 px-1.5 py-0.5 font-mono text-xs dark:bg-gray-800">
                    {key.key_prefix}•••
                  </code>
                  <span>
                    {key.last_used_at ? `Used ${formatRelativeTime(key.last_used_at)}` : 'Never used'}
                  </span>
                  <span className="text-gray-400">•</span>
                  <span>Created {formatRelativeTime(key.created_at)}</span>
                </div>
              </div>

              {/* Actions */}
              <div className="flex items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                <button
                  onClick={() => handleCopyKey(key.key_prefix)}
                  className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                  title="Copy prefix"
                >
                  <Copy className="h-4 w-4" />
                </button>
                <button
                  onClick={() => toggleMutation.mutate({ id: key.id, enabled: !key.enabled })}
                  className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                  title={key.enabled ? 'Disable' : 'Enable'}
                >
                  {key.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button
                  onClick={() => rotateMutation.mutate(key.id)}
                  className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                  title="Rotate"
                >
                  <RotateCw className="h-4 w-4" />
                </button>
                <button
                  onClick={() => {
                    setSelectedKey(key);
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
            <Key className="h-6 w-6 text-gray-400" />
          </div>
          <h3 className="mt-4 text-base font-medium text-gray-900 dark:text-white">
            No API keys
          </h3>
          <p className="mt-1 text-sm text-gray-500">
            Create a key to authenticate your API requests
          </p>
          <Button className="mt-5" onClick={() => setCreateModalOpen(true)} icon={<Plus className="h-4 w-4" />}>
            Create API Key
          </Button>
        </div>
      )}

      {/* Create Modal */}
      <Modal
        isOpen={createModalOpen}
        onClose={() => {
          setCreateModalOpen(false);
          setNewKeySecret(null);
          setNewKeyName('');
          setShowSecret(false);
        }}
        title={newKeySecret ? 'Your API Key' : 'Create API Key'}
        size="md"
      >
        {newKeySecret ? (
          <div className="space-y-4">
            <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 dark:border-amber-500/30 dark:bg-amber-500/10">
              <p className="text-sm text-amber-700 dark:text-amber-400">
                Copy this key now — you won't see it again.
              </p>
            </div>
            <div className="relative overflow-hidden rounded-lg bg-gray-900 p-4">
              <code className="block break-all font-mono text-sm text-gray-100">
                {showSecret ? newKeySecret : maskApiKey(newKeySecret)}
              </code>
              <div className="absolute right-2 top-2 flex gap-1">
                <button
                  onClick={() => setShowSecret(!showSecret)}
                  className="rounded p-1.5 text-gray-400 hover:bg-gray-800 hover:text-white"
                >
                  {showSecret ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button
                  onClick={() => handleCopyKey(newKeySecret)}
                  className="rounded p-1.5 text-gray-400 hover:bg-gray-800 hover:text-white"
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
                  setShowSecret(false);
                }}
              >
                Done
              </Button>
            </ModalFooter>
          </div>
        ) : (
          <div className="space-y-4">
            <Input
              label="Name"
              placeholder="Production API Key"
              value={newKeyName}
              onChange={(e) => setNewKeyName(e.target.value)}
              hint="A name to identify this key"
            />
            <ModalFooter>
              <Button variant="secondary" onClick={() => setCreateModalOpen(false)}>
                Cancel
              </Button>
              <Button onClick={handleCreate} loading={createMutation.isPending}>
                Create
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
        title="Delete API Key"
        description={`Delete "${selectedKey?.name || 'this key'}"? This cannot be undone.`}
        confirmText="Delete"
        variant="danger"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}
