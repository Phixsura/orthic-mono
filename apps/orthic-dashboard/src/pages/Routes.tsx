import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import {
  routesApi,
  Route,
  RouteWithConfigs,
  CreateRouteConfigRequest,
  UpdateRouteRequest,
  RoutingStrategy,
  providersApi,
} from '@/api/console';
import { Card, Button, Input, StatusBadge, Modal, ModalFooter, ConfirmDialog } from '@/components/ui';
import { Plus, Trash2, Edit2, Search, Settings2, Play, Tag, Zap, AlertCircle } from 'lucide-react';
import { formatDateTime } from '@/lib/utils';
import toast from 'react-hot-toast';

const STRATEGY_OPTIONS: { value: RoutingStrategy; labelKey: string; descKey: string }[] = [
  { value: 'single', labelKey: 'routes.strategySingle', descKey: 'routes.strategySingleDesc' },
  { value: 'fallback', labelKey: 'routes.strategyFallback', descKey: 'routes.strategyFallbackDesc' },
  { value: 'weighted', labelKey: 'routes.strategyWeighted', descKey: 'routes.strategyWeightedDesc' },
  { value: 'round_robin', labelKey: 'routes.strategyRoundRobin', descKey: 'routes.strategyRoundRobinDesc' },
  { value: 'semantic', labelKey: 'routes.strategySemantic', descKey: 'routes.strategySemanticDesc' },
  { value: 'smart', labelKey: 'routes.strategySmart', descKey: 'routes.strategySmartDesc' },
];

// Default YAML template for single strategy
const DEFAULT_CONFIG_YAML = `routing:
  targets:
    - provider_id: ""
      model: ""
      weight: 100
`;

interface RouteFormData {
  name: string;
  description: string;
}

interface ConfigFormData {
  tag: string;
  strategy: RoutingStrategy;
  config_yaml: string;
}

export function RoutesPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [editModalOpen, setEditModalOpen] = useState(false);
  const [configModalOpen, setConfigModalOpen] = useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [selectedRoute, setSelectedRoute] = useState<Route | null>(null);
  const [selectedRouteDetail, setSelectedRouteDetail] = useState<RouteWithConfigs | null>(null);
  const [activateConfirmConfig, setActivateConfirmConfig] = useState<{routeId: string, configId: string} | null>(null);

  // Form state for route
  const [routeForm, setRouteForm] = useState<RouteFormData>({
    name: '',
    description: '',
  });

  // Form state for config
  const [configForm, setConfigForm] = useState<ConfigFormData>({
    tag: 'latest',
    strategy: 'single',
    config_yaml: DEFAULT_CONFIG_YAML,
  });

  // Include initial config in create
  const [includeInitialConfig, setIncludeInitialConfig] = useState(true);

  // Fetch routes
  const { data, isLoading, error: routesError, refetch } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });

  // Fetch providers for reference
  const { data: providersData, error: providersError } = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
  });

  // Note: Create functionality moved to RouteCreate page

  // Update mutation
  const updateMutation = useMutation({
    mutationFn: ({ id, data }: { id: string; data: UpdateRouteRequest }) => routesApi.update(id, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      setEditModalOpen(false);
      setSelectedRoute(null);
      resetForms();
      toast.success(t('routes.routeUpdated'));
    },
    onError: (error: Error) => {
      toast.error(t('routes.updateFailed', { message: error.message }));
    },
  });

  // Delete mutation
  const deleteMutation = useMutation({
    mutationFn: (id: string) => routesApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      setDeleteConfirmOpen(false);
      setSelectedRoute(null);
      toast.success(t('routes.routeDeleted'));
    },
    onError: () => {
      toast.error(t('routes.deleteFailed'));
    },
  });

  // Toggle enabled mutation
  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) => routesApi.update(id, { enabled }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
    },
    onError: () => {
      toast.error(t('routes.toggleFailed'));
    },
  });

  // Create config mutation
  const createConfigMutation = useMutation({
    mutationFn: ({ routeId, data }: { routeId: string; data: CreateRouteConfigRequest }) =>
      routesApi.createConfig(routeId, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      queryClient.invalidateQueries({ queryKey: ['route', selectedRouteDetail?.id] });
      setConfigModalOpen(false);
      resetConfigForm();
      toast.success(t('routes.configCreated'));
    },
    onError: (error: Error) => {
      toast.error(t('routes.configCreateFailed', { message: error.message }));
    },
  });

  // Activate config mutation
  const activateConfigMutation = useMutation({
    mutationFn: ({ routeId, configId }: { routeId: string; configId: string }) =>
      routesApi.activateConfig(routeId, configId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      queryClient.invalidateQueries({ queryKey: ['route', selectedRouteDetail?.id] });
      setActivateConfirmConfig(null);
      toast.success(t('routes.configActivated'));
    },
    onError: () => {
      toast.error(t('routes.configActivateFailed'));
    },
  });

  const resetForms = () => {
    setRouteForm({
      name: '',
      description: '',
    });
    resetConfigForm();
  };

  const resetConfigForm = () => {
    setConfigForm({
      tag: 'latest',
      strategy: 'single',
      config_yaml: DEFAULT_CONFIG_YAML,
    });
  };

  const handleEdit = (route: Route) => {
    setSelectedRoute(route);
    setRouteForm({
      name: route.name,
      description: route.description || '',
    });
    setEditModalOpen(true);
  };

  const handleViewConfigs = async (route: Route) => {
    try {
      const detail = await routesApi.get(route.id);
      setSelectedRouteDetail(detail);
      setConfigModalOpen(true);
    } catch {
      toast.error(t('routes.configLoadFailed'));
    }
  };

  // Note: Route creation is now handled by the RouteCreate page

  const handleUpdateRoute = () => {
    if (!selectedRoute) return;
    if (!routeForm.name.trim()) {
      toast.error(t('routes.nameRequired'));
      return;
    }

    const request: UpdateRouteRequest = {
      name: routeForm.name,
      description: routeForm.description || undefined,
    };

    updateMutation.mutate({ id: selectedRoute.id, data: request });
  };

  const handleCreateConfig = () => {
    if (!selectedRouteDetail) return;

    createConfigMutation.mutate({
      routeId: selectedRouteDetail.id,
      data: {
        tag: configForm.tag || undefined,
        strategy: configForm.strategy,
        config_yaml: configForm.config_yaml,
      },
    });
  };

  const getProviderName = (providerId: string | null) => {
    if (!providerId || !providersData?.data) return 'Unknown';
    const provider = providersData.data.find((p) => p.id === providerId);
    return provider?.name || `${providerId.substring(0, 8)}...`;
  };

  const filteredRoutes = data?.data?.filter((route) =>
    route.name.toLowerCase().includes(search.toLowerCase())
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
            placeholder={t('routes.searchRoutes')}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="input pl-9"
          />
        </div>
        <Button onClick={() => navigate('/routes/create')} icon={<Plus className="h-4 w-4" />}>
          {t('routes.createRoute')}
        </Button>
      </div>

      {(routesError || providersError) && (
        <div role="alert" className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-700">
          <AlertCircle className="h-5 w-5 flex-shrink-0" />
          <span>{t('routes.loadFailed')}</span>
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

      {/* Routes Grid */}
      {isLoading ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {Array.from({ length: 6 }).map((_, i) => (
            <Card key={i}>
              <div className="space-y-3">
                <div className="h-6 w-1/2 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                <div className="h-4 w-full animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                <div className="h-4 w-3/4 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
              </div>
            </Card>
          ))}
        </div>
      ) : filteredRoutes && filteredRoutes.length > 0 ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filteredRoutes.map((route) => (
            <Card key={route.id} className="group relative">
              <div className="flex items-start justify-between">
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <h3 className="font-semibold text-gray-900 dark:text-white truncate">{route.name}</h3>
                    <StatusBadge status={route.enabled ? 'active' : 'inactive'}>
                      {route.enabled ? t('common.active') : t('common.inactive')}
                    </StatusBadge>
                  </div>

                  {route.description && (
                    <p className="mt-1 text-sm text-gray-500 dark:text-gray-400 line-clamp-2">
                      {route.description}
                    </p>
                  )}

                  {/* Strategy and Model info */}
                  <div className="mt-3 flex flex-wrap items-center gap-2">
                    {route.strategy && (
                      <span className="inline-flex items-center gap-1 rounded-full bg-primary-50 px-2 py-0.5 text-xs font-medium text-primary-700 dark:bg-primary-900/30 dark:text-primary-400">
                        <Zap className="h-3 w-3" />
                        {route.strategy}
                      </span>
                    )}
                    {route.primary_model && (
                      <span className="inline-flex items-center gap-1 rounded bg-gray-100 px-2 py-0.5 text-xs text-gray-600 dark:bg-gray-700 dark:text-gray-300">
                        {route.primary_model}
                      </span>
                    )}
                  </div>

                  <p className="mt-2 text-xs text-gray-400">{t('routes.created')} {formatDateTime(route.created_at)}</p>
                </div>
              </div>

              {/* Actions */}
              <div className="mt-4 flex items-center justify-between border-t border-gray-200 pt-4 dark:border-gray-700">
                <button
                  onClick={() => handleViewConfigs(route)}
                  className="flex items-center gap-1 text-sm text-primary-600 hover:text-primary-700 dark:text-primary-400"
                >
                  <Settings2 className="h-4 w-4" />
                  {t('routes.configs')}
                </button>
                <div className="flex items-center gap-2">
                  <button
                    onClick={() => toggleMutation.mutate({ id: route.id, enabled: !route.enabled })}
                    className="text-sm text-gray-500 hover:text-gray-700 dark:hover:text-gray-300"
                  >
                    {route.enabled ? t('common.disable') : t('common.enable')}
                  </button>
                  <button
                    onClick={() => handleEdit(route)}
                    className="rounded p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-700"
                    title={t('common.edit')}
                  >
                    <Edit2 className="h-4 w-4" />
                  </button>
                  <button
                    onClick={() => {
                      setSelectedRoute(route);
                      setDeleteConfirmOpen(true);
                    }}
                    className="rounded p-1.5 text-gray-400 hover:bg-error-50 hover:text-error-600 dark:hover:bg-error-900/20"
                    title={t('common.delete')}
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              </div>
            </Card>
          ))}
        </div>
      ) : (
        <Card>
          <div className="py-12 text-center">
            <div className="mx-auto h-12 w-12 rounded-xl bg-gray-100 p-3 dark:bg-gray-800">
              <Zap className="h-6 w-6 text-gray-400" />
            </div>
            <h3 className="mt-4 text-lg font-medium text-gray-900 dark:text-white">{t('routes.noRoutes')}</h3>
            <p className="mt-2 text-sm text-gray-500">
              {t('routes.noRoutesDesc')}
            </p>
            <Button className="mt-4" onClick={() => navigate('/routes/create')}>
              {t('routes.createFirstRoute')}
            </Button>
          </div>
        </Card>
      )}

      {/* Edit Route Modal */}
      <Modal
        isOpen={editModalOpen}
        onClose={() => {
          setEditModalOpen(false);
          setSelectedRoute(null);
          resetForms();
        }}
        title={t('routes.editRoute')}
        size="lg"
      >
        <div className="space-y-6">
          {/* Basic Info */}
          <div className="space-y-4">
            <h4 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.basicInfo')}</h4>
            <Input
              label={t('routes.routeNameLabel')}
              placeholder={t('routes.routeNamePlaceholder')}
              value={routeForm.name}
              onChange={(e) => setRouteForm({ ...routeForm, name: e.target.value })}
              hint={t('routes.routeNameHint')}
            />
            <div>
              <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                {t('routes.description')}
              </label>
              <textarea
                placeholder={t('routes.descriptionPlaceholder')}
                value={routeForm.description}
                onChange={(e) => setRouteForm({ ...routeForm, description: e.target.value })}
                className="input min-h-[80px]"
              />
            </div>
          </div>

          {/* Initial Config (only for create) */}
          {!editModalOpen && (
            <div className="space-y-4 border-t border-gray-200 pt-6 dark:border-gray-700">
              <div className="flex items-center justify-between">
                <h4 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.initialConfig')}</h4>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={includeInitialConfig}
                    onChange={(e) => setIncludeInitialConfig(e.target.checked)}
                    className="h-4 w-4 rounded border-gray-300 text-primary-600 focus:ring-primary-500"
                  />
                  <span className="text-sm text-gray-600 dark:text-gray-400">{t('routes.includeConfig')}</span>
                </label>
              </div>

              {includeInitialConfig && (
                <div className="space-y-4">
                  <div className="grid grid-cols-2 gap-4">
                    <Input
                      label={t('routes.tag')}
                      placeholder={t('routes.tagPlaceholder')}
                      value={configForm.tag}
                      onChange={(e) => setConfigForm({ ...configForm, tag: e.target.value })}
                    />
                    <div>
                      <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                        {t('routes.strategyLabel')}
                      </label>
                      <select
                        value={configForm.strategy}
                        onChange={(e) =>
                          setConfigForm({ ...configForm, strategy: e.target.value as RoutingStrategy })
                        }
                        className="input"
                      >
                        {STRATEGY_OPTIONS.map((opt) => (
                          <option key={opt.value} value={opt.value}>
                            {t(opt.labelKey)}
                          </option>
                        ))}
                      </select>
                    </div>
                  </div>

                  <div>
                    <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                      {t('routes.configYaml')}
                    </label>
                    <textarea
                      value={configForm.config_yaml}
                      onChange={(e) => setConfigForm({ ...configForm, config_yaml: e.target.value })}
                      className="input font-mono text-sm min-h-[200px]"
                      placeholder="routing:
  targets:
    - provider_id: 'prov_xxx'
      model: 'gpt-4'
      weight: 100"
                    />
                    <p className="mt-1 text-xs text-gray-500">
                      {t('routes.configYamlHint')}
                    </p>
                  </div>
                </div>
              )}
            </div>
          )}

          <ModalFooter>
            <Button
              variant="secondary"
              onClick={() => {
                setEditModalOpen(false);
                resetForms();
              }}
            >
              {t('common.cancel')}
            </Button>
            <Button
              onClick={handleUpdateRoute}
              loading={updateMutation.isPending}
            >
              {t('routes.saveChanges')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

      {/* Configs Modal */}
      <Modal
        isOpen={configModalOpen}
        onClose={() => {
          setConfigModalOpen(false);
          setSelectedRouteDetail(null);
          resetConfigForm();
        }}
        title={`${t('routes.configurations')}: ${selectedRouteDetail?.name}`}
        size="lg"
      >
        {selectedRouteDetail && (
          <div className="space-y-6">
            {/* Active Config */}
            {selectedRouteDetail.active_config && (
              <div className="rounded-lg border border-primary-200 bg-primary-50 p-4 dark:border-primary-800 dark:bg-primary-900/20">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <Play className="h-4 w-4 text-primary-600" />
                    <span className="font-medium text-primary-700 dark:text-primary-400">{t('common.active')}</span>
                    <span className="rounded bg-primary-100 px-2 py-0.5 text-xs font-medium text-primary-700 dark:bg-primary-800 dark:text-primary-300">
                      {selectedRouteDetail.active_config.tag}
                    </span>
                  </div>
                  <span className="text-sm text-primary-600">
                    {selectedRouteDetail.active_config.strategy}
                  </span>
                </div>
                {selectedRouteDetail.active_config.primary_model && (
                  <p className="mt-2 text-sm text-primary-600">
                    Model: {selectedRouteDetail.active_config.primary_model}
                  </p>
                )}
              </div>
            )}

            {/* All Configs */}
            <div className="space-y-3">
              <h4 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.allConfigurations')}</h4>
              {selectedRouteDetail.configs.length === 0 ? (
                <p className="text-sm text-gray-500">{t('routes.noConfigurations')}</p>
              ) : (
                <div className="space-y-2">
                  {selectedRouteDetail.configs.map((config) => (
                    <div
                      key={config.id}
                      className={`rounded-lg border p-3 ${
                        config.is_active
                          ? 'border-primary-300 bg-primary-50/50 dark:border-primary-700 dark:bg-primary-900/10'
                          : 'border-gray-200 dark:border-gray-700'
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <Tag className="h-4 w-4 text-gray-400" />
                          <span className="font-medium">{config.tag}</span>
                          <span className="text-sm text-gray-500">{config.strategy}</span>
                          {config.is_active && (
                            <span className="rounded-full bg-success-100 px-2 py-0.5 text-xs text-success-700 dark:bg-success-900/30 dark:text-success-400">
                              {t('common.active')}
                            </span>
                          )}
                        </div>
                        {!config.is_active && (
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() =>
                              setActivateConfirmConfig({
                                routeId: selectedRouteDetail.id,
                                configId: config.id,
                              })
                            }
                          >
                            {t('routes.activate')}
                          </Button>
                        )}
                      </div>
                      {config.primary_model && (
                        <p className="mt-1 text-sm text-gray-500">
                          {getProviderName(config.primary_provider_id ?? null)} / {config.primary_model}
                        </p>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Add New Config */}
            <div className="space-y-4 border-t border-gray-200 pt-6 dark:border-gray-700">
              <h4 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.addNewConfig')}</h4>
              <div className="grid grid-cols-2 gap-4">
                <Input
                  label={t('routes.tag')}
                  placeholder={t('routes.tagPlaceholderAlt')}
                  value={configForm.tag}
                  onChange={(e) => setConfigForm({ ...configForm, tag: e.target.value })}
                />
                <div>
                  <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                    {t('routes.strategyLabel')}
                  </label>
                  <select
                    value={configForm.strategy}
                    onChange={(e) =>
                      setConfigForm({ ...configForm, strategy: e.target.value as RoutingStrategy })
                    }
                    className="input"
                  >
                    {STRATEGY_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {t(opt.labelKey)} - {t(opt.descKey)}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
              <div>
                <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                  {t('routes.configYaml')}
                </label>
                <textarea
                  value={configForm.config_yaml}
                  onChange={(e) => setConfigForm({ ...configForm, config_yaml: e.target.value })}
                  className="input font-mono text-sm min-h-[150px]"
                />
              </div>
              <Button
                onClick={handleCreateConfig}
                loading={createConfigMutation.isPending}
                icon={<Plus className="h-4 w-4" />}
              >
                {t('routes.addConfiguration')}
              </Button>
            </div>
          </div>
        )}
      </Modal>

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedRoute && deleteMutation.mutate(selectedRoute.id)}
        title={t('routes.deleteRoute')}
        description={t('routes.deleteRouteConfirm', { name: selectedRoute?.name })}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteMutation.isPending}
      />

      {/* Activate Config Confirmation */}
      <ConfirmDialog
        isOpen={!!activateConfirmConfig}
        onClose={() => setActivateConfirmConfig(null)}
        onConfirm={() => {
          if (activateConfirmConfig) activateConfigMutation.mutate(activateConfirmConfig);
        }}
        title={t('routes.activateConfig')}
        description={t('routes.activateConfigConfirm')}
        confirmText={t('routes.activate')}
        variant="warning"
        loading={activateConfigMutation.isPending}
      />
    </div>
  );
}
