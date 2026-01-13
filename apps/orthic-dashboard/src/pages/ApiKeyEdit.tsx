import { useState, useEffect } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { apiKeysApi, routesApi, ApiKey } from '@/api/console';
import { Button, Input } from '@/components/ui';
import {
  ArrowLeft,
  Key,
  Clock,
  GitBranch,
  Info,
  Save,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import toast from 'react-hot-toast';

export function ApiKeyEditPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { id } = useParams<{ id: string }>();
  const queryClient = useQueryClient();

  // Form state
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [selectedRoutes, setSelectedRoutes] = useState<string[]>([]);
  const [rpmLimit, setRpmLimit] = useState('');
  const [tpmLimit, setTpmLimit] = useState('');
  const [rpdLimit, setRpdLimit] = useState('');
  const [tpdLimit, setTpdLimit] = useState('');

  // Fetch current API key
  const { data: apiKey, isLoading: isLoadingKey } = useQuery({
    queryKey: ['api-key', id],
    queryFn: () => apiKeysApi.get(id!),
    enabled: !!id,
  });

  // Fetch routes for selection
  const { data: routesData } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });
  const routes = routesData?.data || [];

  // Initialize form with existing data
  useEffect(() => {
    if (apiKey) {
      setName(apiKey.name || '');
      setDescription(apiKey.description || '');
      // Load from direct fields first, then fallback to metadata
      setSelectedRoutes(apiKey.allowed_route_ids || (apiKey.metadata?.allowed_route_ids as string[]) || []);
      setRpmLimit(String(apiKey.rpm_limit || (apiKey.metadata?.rpm_limit as number) || ''));
      setTpmLimit(String(apiKey.tpm_limit || (apiKey.metadata?.tpm_limit as number) || ''));
      setRpdLimit(String(apiKey.rpd_limit || (apiKey.metadata?.rpd_limit as number) || ''));
      setTpdLimit(String(apiKey.tpd_limit || (apiKey.metadata?.tpd_limit as number) || ''));
    }
  }, [apiKey]);

  // Update mutation
  const updateMutation = useMutation({
    mutationFn: (data: Partial<Pick<ApiKey, 'name' | 'description' | 'enabled' | 'expires_at' | 'metadata'>>) =>
      apiKeysApi.update(id!, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      queryClient.invalidateQueries({ queryKey: ['api-key', id] });
      toast.success(t('gateway.apiKeyUpdated'));
      navigate('/gateway?tab=api-keys');
    },
    onError: (error: Error) => {
      toast.error(`${t('gateway.apiKeyUpdateFailed')}: ${error.message}`);
    },
  });

  const handleSubmit = () => {
    if (!name.trim()) {
      toast.error(t('gateway.nameRequired'));
      return;
    }

    const metadata: Record<string, unknown> = {
      ...(apiKey?.metadata || {}),
      ...(selectedRoutes.length > 0 && { allowed_route_ids: selectedRoutes }),
      ...(rpmLimit && { rpm_limit: parseInt(rpmLimit) }),
      ...(tpmLimit && { tpm_limit: parseInt(tpmLimit) }),
      ...(rpdLimit && { rpd_limit: parseInt(rpdLimit) }),
      ...(tpdLimit && { tpd_limit: parseInt(tpdLimit) }),
    };

    // Remove undefined/empty values from metadata
    if (selectedRoutes.length === 0) delete metadata.allowed_route_ids;
    if (!rpmLimit) delete metadata.rpm_limit;
    if (!tpmLimit) delete metadata.tpm_limit;
    if (!rpdLimit) delete metadata.rpd_limit;
    if (!tpdLimit) delete metadata.tpd_limit;

    updateMutation.mutate({
      name: name.trim(),
      description: description.trim() || undefined,
      metadata,
    });
  };

  if (isLoadingKey) {
    return (
      <div className="flex h-64 items-center justify-center">
        <div className="h-8 w-8 animate-spin rounded-full border-4 border-indigo-200 border-t-indigo-600" />
      </div>
    );
  }

  if (!apiKey) {
    return (
      <div className="mx-auto max-w-3xl">
        <div className="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
          <Key className="mx-auto h-12 w-12 text-slate-300" />
          <h2 className="mt-4 text-lg font-semibold text-slate-900">{t('gateway.apiKeyNotFound')}</h2>
          <p className="mt-2 text-sm text-slate-500">{t('gateway.apiKeyNotFoundDesc')}</p>
          <Button className="mt-6" onClick={() => navigate('/gateway?tab=api-keys')}>
            {t('gateway.backToApiKeys')}
          </Button>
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
          <h1 className="text-2xl font-bold text-slate-900">{t('gateway.editApiKey')}</h1>
          <p className="mt-1 text-sm text-slate-600">{t('gateway.editApiKeyDesc')}</p>
        </div>
      </div>

      <div className="space-y-6">
        {/* Key Info (read-only) */}
        <div className="rounded-xl border border-slate-200 bg-slate-50 p-4">
          <div className="flex items-center gap-3">
            <code className="rounded bg-slate-200 px-2 py-1 font-mono text-sm text-slate-700">
              {apiKey.key_prefix}...
            </code>
            <span className={cn(
              'inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-medium',
              apiKey.enabled
                ? 'bg-emerald-100 text-emerald-700'
                : 'bg-slate-200 text-slate-600'
            )}>
              {apiKey.enabled ? t('common.active') : t('common.disabled')}
            </span>
          </div>
        </div>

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
            <Input
              label={t('gateway.keyName')}
              placeholder={t('gateway.keyNamePlaceholder')}
              value={name}
              onChange={(e) => setName(e.target.value)}
              required
            />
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
          <Button variant="secondary" onClick={() => navigate('/gateway?tab=api-keys')}>
            {t('common.cancel')}
          </Button>
          <Button
            onClick={handleSubmit}
            loading={updateMutation.isPending}
            icon={<Save className="h-4 w-4" />}
          >
            {t('common.save')}
          </Button>
        </div>
      </div>
    </div>
  );
}
