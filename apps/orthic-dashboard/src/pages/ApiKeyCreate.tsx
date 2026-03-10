import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { apiKeysApi, routesApi, CreateApiKeyRequest } from '@/api/console';
import { Button, Input } from '@/components/ui';
import {
  ArrowLeft,
  Key,
  Shield,
  Copy,
  Eye,
  EyeOff,
  CheckCircle,
  Clock,
  GitBranch,
  Info,
} from 'lucide-react';
import { copyToClipboard, maskApiKey, cn } from '@/lib/utils';
import toast from 'react-hot-toast';

export function ApiKeyCreatePage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  // Form state
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [expiresAt, setExpiresAt] = useState('');
  const [selectedRoutes, setSelectedRoutes] = useState<string[]>([]);
  const [rpmLimit, setRpmLimit] = useState('');
  const [tpmLimit, setTpmLimit] = useState('');
  const [rpdLimit, setRpdLimit] = useState('');
  const [tpdLimit, setTpdLimit] = useState('');

  // Created key state
  const [createdKey, setCreatedKey] = useState<string | null>(null);
  const [showSecret, setShowSecret] = useState(false);

  // Fetch routes for selection
  const { data: routesData } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });
  const routes = routesData?.data || [];

  // Create mutation
  const createMutation = useMutation({
    mutationFn: (data: CreateApiKeyRequest) => apiKeysApi.create(data),
    onSuccess: (result) => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      setCreatedKey(result.secret);
      toast.success(t('apiKeys.createSuccess'));
    },
    onError: (error: Error) => {
      toast.error(`${t('apiKeys.createFailed')}: ${error.message}`);
    },
  });

  const handleFormSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    handleSubmit();
  };

  const handleSubmit = () => {
    if (!name.trim()) {
      toast.error(t('gateway.nameRequired'));
      return;
    }

    const request: CreateApiKeyRequest = {
      name: name.trim(),
      expires_at: expiresAt || undefined,
      allowed_route_ids: selectedRoutes.length > 0 ? selectedRoutes : undefined,
      rpm_limit: rpmLimit ? parseInt(rpmLimit) : undefined,
      tpm_limit: tpmLimit ? parseInt(tpmLimit) : undefined,
      rpd_limit: rpdLimit ? parseInt(rpdLimit) : undefined,
      tpd_limit: tpdLimit ? parseInt(tpdLimit) : undefined,
      metadata: {
        ...(description.trim() && { description: description.trim() }),
      },
    };

    createMutation.mutate(request);
  };

  const handleCopyKey = async () => {
    if (createdKey) {
      const success = await copyToClipboard(createdKey);
      if (success) toast.success(t('apiKeys.copiedToClipboard'));
    }
  };

  const handleDone = () => {
    navigate('/gateway?tab=api-keys');
  };

  // If key was created, show success screen
  if (createdKey) {
    return (
      <div className="mx-auto max-w-2xl">
        <div className="rounded-xl border border-slate-200 bg-white p-8 shadow-sm">
          <div className="text-center">
            <div className="mx-auto flex h-16 w-16 items-center justify-center rounded-full bg-emerald-100">
              <CheckCircle className="h-8 w-8 text-emerald-600" />
            </div>
            <h1 className="mt-4 text-2xl font-bold text-slate-900">{t('apiKeys.keyCreatedTitle')}</h1>
            <p className="mt-2 text-slate-600">{t('apiKeys.keyCreatedDesc')}</p>
          </div>

          <div className="mt-8 space-y-4">
            <div className="flex items-start gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4">
              <Shield className="h-5 w-5 text-amber-600 mt-0.5 flex-shrink-0" />
              <div>
                <p className="text-sm font-medium text-amber-800">{t('apiKeys.saveKeySecurely')}</p>
                <p className="mt-0.5 text-sm text-amber-700">
                  {t('apiKeys.keyNotVisibleAgain')}
                </p>
              </div>
            </div>

            <div className="relative overflow-hidden rounded-lg border border-slate-200 bg-slate-900 p-4">
              <code className="block break-all font-mono text-sm text-slate-100">
                {showSecret ? createdKey : maskApiKey(createdKey)}
              </code>
              <div className="absolute right-2 top-2 flex gap-1">
                <button
                  onClick={() => setShowSecret(!showSecret)}
                  className="rounded p-1.5 text-slate-400 hover:bg-slate-800 hover:text-white transition-colors"
                  title={showSecret ? t('common.hide') : t('common.show')}
                >
                  {showSecret ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                </button>
                <button
                  onClick={handleCopyKey}
                  className="rounded p-1.5 text-slate-400 hover:bg-slate-800 hover:text-white transition-colors"
                  title={t('common.copy')}
                >
                  <Copy className="h-4 w-4" />
                </button>
              </div>
            </div>

            <div className="rounded-lg border border-slate-200 bg-slate-50 p-4">
              <h3 className="text-sm font-medium text-slate-700">{t('apiKeys.usageExample')}</h3>
              <pre className="mt-2 overflow-x-auto rounded bg-slate-900 p-3 text-xs text-slate-100">
                <code>{`curl https://api.orthic.io/v1/chat/completions \\
  -H "Authorization: Bearer ${showSecret ? createdKey : 'YOUR_API_KEY'}" \\
  -H "Content-Type: application/json" \\
  -d '{"model": "your-route", "messages": [...]}'`}</code>
              </pre>
            </div>
          </div>

          <div className="mt-8 flex justify-center">
            <Button onClick={handleDone} icon={<CheckCircle className="h-4 w-4" />}>
              {t('apiKeys.done')}
            </Button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-3xl">
      {/* Header */}
      <div className="flex items-center gap-4 mb-6">
        <button
          onClick={() => navigate('/gateway?tab=api-keys')}
          className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
        >
          <ArrowLeft className="h-5 w-5" />
        </button>
        <div>
          <h1 className="text-2xl font-bold text-slate-900">{t('gateway.createApiKey')}</h1>
          <p className="mt-1 text-sm text-slate-600">{t('apiKeys.createDesc')}</p>
        </div>
      </div>

      <form onSubmit={handleFormSubmit} className="space-y-6">
        {/* Basic Information */}
        <div className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
          <div className="flex items-center gap-3 mb-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-amber-100">
              <Key className="h-5 w-5 text-amber-600" />
            </div>
            <div>
              <h2 className="font-semibold text-slate-900">{t('gateway.basicInfo')}</h2>
              <p className="text-sm text-slate-500">{t('gateway.basicInfoDesc')}</p>
            </div>
          </div>

          <div className="space-y-4">
            <div className="grid gap-4 sm:grid-cols-2">
              <Input
                label={t('gateway.keyName')}
                placeholder={t('gateway.keyNamePlaceholder')}
                value={name}
                onChange={(e) => setName(e.target.value)}
                hint={t('gateway.keyNameHint')}
                required
              />
              <div>
                <label className="mb-1.5 block text-sm font-medium text-slate-700">
                  {t('gateway.expiresAt')} <span className="text-slate-400">({t('common.optional')})</span>
                </label>
                <input
                  type="datetime-local"
                  value={expiresAt}
                  onChange={(e) => setExpiresAt(e.target.value)}
                  className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
                />
                <p className="mt-1 text-xs text-slate-500">{t('gateway.expiresAtHint')}</p>
              </div>
            </div>
            <div>
              <label className="mb-1.5 block text-sm font-medium text-slate-700">
                {t('gateway.description')} <span className="text-slate-400">({t('common.optional')})</span>
              </label>
              <textarea
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder={t('gateway.descriptionPlaceholder')}
                rows={3}
                className="w-full rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20 resize-none"
              />
            </div>
          </div>
        </div>

        {/* Rate Limits */}
        <div className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
          <div className="flex items-center gap-3 mb-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-blue-100">
              <Clock className="h-5 w-5 text-blue-600" />
            </div>
            <div>
              <h2 className="font-semibold text-slate-900">{t('gateway.rateLimits')}</h2>
              <p className="text-sm text-slate-500">{t('gateway.rateLimitsDesc')}</p>
            </div>
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <Input
              label={t('gateway.rpmLimit')}
              type="number"
              placeholder={t('gateway.rpmPlaceholder')}
              value={rpmLimit}
              onChange={(e) => setRpmLimit(e.target.value)}
            />
            <Input
              label={t('gateway.tpmLimit')}
              type="number"
              placeholder={t('gateway.tpmPlaceholder')}
              value={tpmLimit}
              onChange={(e) => setTpmLimit(e.target.value)}
            />
            <Input
              label={t('gateway.rpdLimit')}
              type="number"
              placeholder={t('gateway.rpdPlaceholder')}
              value={rpdLimit}
              onChange={(e) => setRpdLimit(e.target.value)}
            />
            <Input
              label={t('gateway.tpdLimit')}
              type="number"
              placeholder={t('gateway.tpdPlaceholder')}
              value={tpdLimit}
              onChange={(e) => setTpdLimit(e.target.value)}
            />
          </div>
        </div>

        {/* Route Restrictions */}
        <div className="rounded-xl border border-slate-200 bg-white p-6 shadow-sm">
          <div className="flex items-center gap-3 mb-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-indigo-100">
              <GitBranch className="h-5 w-5 text-indigo-600" />
            </div>
            <div>
              <h2 className="font-semibold text-slate-900">{t('gateway.routeRestrictions')}</h2>
              <p className="text-sm text-slate-500">{t('gateway.routeRestrictionsDesc')}</p>
            </div>
          </div>

          {routes.length > 0 ? (
            <div className="space-y-2">
              <div className="flex items-center gap-2 mb-3">
                <Info className="h-4 w-4 text-slate-400" />
                <span className="text-sm text-slate-500">
                  {selectedRoutes.length === 0
                    ? t('gateway.noRouteRestrictions')
                    : t('gateway.routesSelected', { count: selectedRoutes.length })}
                </span>
              </div>
              <div className="grid gap-2 sm:grid-cols-2">
                {routes.map((route) => (
                  <label
                    key={route.id}
                    className={cn(
                      'flex items-center gap-3 rounded-lg border p-3 cursor-pointer transition-colors',
                      selectedRoutes.includes(route.id)
                        ? 'border-indigo-500 bg-indigo-50'
                        : 'border-slate-200 hover:border-slate-300'
                    )}
                  >
                    <input
                      type="checkbox"
                      checked={selectedRoutes.includes(route.id)}
                      onChange={(e) => {
                        if (e.target.checked) {
                          setSelectedRoutes([...selectedRoutes, route.id]);
                        } else {
                          setSelectedRoutes(selectedRoutes.filter((id) => id !== route.id));
                        }
                      }}
                      className="h-4 w-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                    />
                    <div className="min-w-0 flex-1">
                      <p className="font-medium text-slate-900 truncate">{route.name}</p>
                      {route.primary_model && (
                        <p className="text-xs text-slate-500 truncate">{route.primary_model}</p>
                      )}
                    </div>
                    <span
                      className={cn(
                        'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium',
                        route.enabled ? 'bg-emerald-50 text-emerald-700' : 'bg-slate-100 text-slate-500'
                      )}
                    >
                      {route.enabled ? t('common.active') : t('common.disabled')}
                    </span>
                  </label>
                ))}
              </div>
            </div>
          ) : (
            <div className="rounded-lg border border-dashed border-slate-300 bg-slate-50 p-6 text-center">
              <GitBranch className="mx-auto h-8 w-8 text-slate-400" />
              <p className="mt-2 text-sm text-slate-600">{t('gateway.noRoutesAvailable')}</p>
              <p className="text-xs text-slate-500">{t('gateway.createRoutesFirst')}</p>
            </div>
          )}
        </div>

        {/* Actions */}
        <div className="flex items-center justify-end gap-3 border-t border-slate-200 pt-6">
          <Button type="button" variant="secondary" onClick={() => navigate('/gateway?tab=api-keys')}>
            {t('common.cancel')}
          </Button>
          <Button type="submit" loading={createMutation.isPending}>
            {t('gateway.createApiKey')}
          </Button>
        </div>
      </form>
    </div>
  );
}
