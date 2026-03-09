import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import {
  routesApi,
  usageApi,
  RouteConfig,
  UpdateRouteRequest,
} from '@/api/console';
import { Card, Button, StatusBadge, ConfirmDialog } from '@/components/ui';
import {
  ArrowLeft,
  Plus,
  Trash2,
  Edit2,
  Check,
  X,
  Tag,
  Copy,
  ChevronDown,
  ChevronRight,
  Loader2,
  AlertCircle,
  History,
  Activity,
  Zap,
  DollarSign,
  Clock,
  BarChart3,
} from 'lucide-react';
import { formatRelativeTime, copyToClipboard, formatNumber, formatCurrency, cn } from '@/lib/utils';
import { useTheme } from '@/contexts/ThemeContext';
import { getTimezone, getDateLocale } from '@/i18n';
import {
  TimeRangeSelector,
  TimeRange,
  createTimeRange,
  getDateRangeParams,
  getGranularity,
} from '@/components/TimeRangeSelector';
import {
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
} from 'recharts';
import toast from 'react-hot-toast';

const CHART_COLORS = {
  primary: '#6366f1',
};

const COMMON_TAGS = ['production', 'staging', 'internal', 'customer-facing', 'enterprise', 'dev', 'test', 'high-priority'];

// ============================================================================
// Main Component
// ============================================================================

// TODO: Add unsaved changes detection (e.g., beforeunload warning, dirty-form tracking)
// to prevent users from accidentally navigating away with unsaved route edits.
export function RouteEditPage() {
  const { t } = useTranslation();
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { theme } = useTheme();

  // ─────────────────────────────────────────────────────────────────────────
  // State
  // ─────────────────────────────────────────────────────────────────────────
  const [isEditingInfo, setIsEditingInfo] = useState(false);
  const [editForm, setEditForm] = useState({ name: '', description: '', tags: [] as string[] });
  const [tagInput, setTagInput] = useState('');
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [deleteConfigConfirmOpen, setDeleteConfigConfirmOpen] = useState(false);
  const [selectedConfigId, setSelectedConfigId] = useState<string | null>(null);
  const [expandedConfigs, setExpandedConfigs] = useState<Set<string>>(new Set());
  const [activateConfirmConfigId, setActivateConfirmConfigId] = useState<string | null>(null);
  const [timeRange, setTimeRange] = useState<TimeRange>(() => createTimeRange('24h'));

  const dateRangeParams = getDateRangeParams(timeRange);
  const rangeKey = `${timeRange.start.getTime()}-${timeRange.end.getTime()}`;

  // ─────────────────────────────────────────────────────────────────────────
  // Queries
  // ─────────────────────────────────────────────────────────────────────────
  const { data: route, isLoading, error } = useQuery({
    queryKey: ['route', id],
    queryFn: () => routesApi.get(id!),
    enabled: !!id,
  });

  // Usage overview for this route
  const { data: usageOverview, isLoading: usageLoading } = useQuery({
    queryKey: ['usage', 'overview', id, rangeKey],
    queryFn: () => usageApi.getOverview({ ...dateRangeParams, route_id: id }),
    enabled: !!id,
  });

  // Timeseries data for this route
  const { data: timeseriesData, isLoading: timeseriesLoading } = useQuery({
    queryKey: ['usage', 'timeseries', id, rangeKey],
    queryFn: () => usageApi.getTimeseries({ ...dateRangeParams, route_id: id, bucket_size: getGranularity(timeRange) }),
    enabled: !!id,
  });
  const timeseries = timeseriesData?.data ?? [];

  // ─────────────────────────────────────────────────────────────────────────
  // Mutations
  // ─────────────────────────────────────────────────────────────────────────
  const updateMutation = useMutation({
    mutationFn: (data: UpdateRouteRequest) => routesApi.update(id!, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['route', id] });
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      setIsEditingInfo(false);
      toast.success(t('routes.routeUpdated'));
    },
    onError: (err: Error) => toast.error(t('routes.updateFailed', { message: err.message })),
  });

  const deleteMutation = useMutation({
    mutationFn: () => routesApi.delete(id!),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      toast.success(t('routes.routeDeleted'));
      navigate('/gateway?tab=routes');
    },
    onError: () => {
      toast.error(t('routes.deleteFailed'));
    },
  });

  const toggleMutation = useMutation({
    mutationFn: (enabled: boolean) => routesApi.update(id!, { enabled }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['route', id] });
      queryClient.invalidateQueries({ queryKey: ['routes'] });
    },
    onError: () => {
      toast.error(t('routes.toggleFailed'));
    },
  });

  const activateConfigMutation = useMutation({
    mutationFn: (configId: string) => routesApi.activateConfig(id!, configId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['route', id] });
      setActivateConfirmConfigId(null);
      toast.success(t('routes.versionActivated'));
    },
    onError: () => {
      toast.error(t('routes.configActivateFailed'));
    },
  });

  const deleteConfigMutation = useMutation({
    mutationFn: (configId: string) => routesApi.deleteConfig(id!, configId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['route', id] });
      setDeleteConfigConfirmOpen(false);
      setSelectedConfigId(null);
      toast.success(t('routes.versionDeleted'));
    },
    onError: () => {
      toast.error(t('routes.configDeleteFailed'));
    },
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Handlers
  // ─────────────────────────────────────────────────────────────────────────
  const startEditingInfo = () => {
    if (route) {
      setEditForm({ name: route.name, description: route.description || '', tags: route.tags || [] });
      setTagInput('');
      setIsEditingInfo(true);
    }
  };

  const saveInfo = () => {
    if (!editForm.name.trim()) {
      toast.error(t('routes.nameRequired'));
      return;
    }
    updateMutation.mutate({
      name: editForm.name,
      description: editForm.description || undefined,
      tags: editForm.tags.length > 0 ? editForm.tags : undefined,
    });
  };

  const addTag = (tag: string) => {
    const newTag = tag.trim().toLowerCase();
    if (newTag && !editForm.tags.includes(newTag)) {
      setEditForm({ ...editForm, tags: [...editForm.tags, newTag] });
      setTagInput('');
    }
  };

  const removeTag = (tag: string) => {
    setEditForm({ ...editForm, tags: editForm.tags.filter((t) => t !== tag) });
  };

  const toggleConfigExpanded = (configId: string) => {
    setExpandedConfigs(prev => {
      const next = new Set(prev);
      if (next.has(configId)) next.delete(configId);
      else next.add(configId);
      return next;
    });
  };

  const handleCopy = async (text: string) => {
    const success = await copyToClipboard(text);
    if (success) toast.success(t('routes.copied'));
  };

  const handleCreateVersion = () => {
    navigate(`/gateway/routes/${id}/versions/create`);
  };

  const handleCopyFromVersion = (configId: string) => {
    navigate(`/gateway/routes/${id}/versions/create?from=${configId}`);
  };

  // ─────────────────────────────────────────────────────────────────────────
  // Render
  // ─────────────────────────────────────────────────────────────────────────
  if (isLoading) {
    return (
      <div className="flex h-64 items-center justify-center">
        <Loader2 className="h-8 w-8 animate-spin text-primary-500" />
      </div>
    );
  }

  if (error || !route) {
    return (
      <div className="flex flex-col items-center justify-center py-16">
        <AlertCircle className="h-12 w-12 text-gray-400" />
        <h2 className="mt-4 text-lg font-medium text-gray-900 dark:text-white">{t('routes.notFound')}</h2>
        <Button className="mt-4" onClick={() => navigate('/gateway?tab=routes')}>
          {t('routes.backToRoutes')}
        </Button>
      </div>
    );
  }

  // Sort configs by version (newest first)
  const sortedConfigs = [...route.configs].sort((a, b) => {
    if (a.is_active) return -1;
    if (b.is_active) return 1;
    return new Date(b.created_at).getTime() - new Date(a.created_at).getTime();
  });

  return (
    <div className="mx-auto max-w-5xl space-y-6">
      {/* Header */}
      <div className="flex items-start justify-between">
        <div className="flex items-center gap-4">
          <button
            onClick={() => navigate('/gateway?tab=routes')}
            className="rounded-lg p-2 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
          >
            <ArrowLeft className="h-5 w-5" />
          </button>
          <div>
            {isEditingInfo ? (
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    value={editForm.name}
                    onChange={e => setEditForm({ ...editForm, name: e.target.value })}
                    className="rounded-lg border border-gray-300 bg-white px-3 py-1.5 text-xl font-bold focus:border-primary-500 focus:outline-none dark:border-gray-600 dark:bg-gray-800"
                    autoFocus
                  />
                  <button onClick={saveInfo} className="rounded-lg p-1.5 text-green-600 hover:bg-green-50" title={t('common.save')}>
                    <Check className="h-5 w-5" />
                  </button>
                  <button onClick={() => setIsEditingInfo(false)} className="rounded-lg p-1.5 text-gray-400 hover:bg-gray-100" title={t('common.cancel')}>
                    <X className="h-5 w-5" />
                  </button>
                </div>
                {/* Tags Editor */}
                <div className="space-y-2">
                  <label className="text-xs font-medium text-gray-500">{t('routes.tags')}</label>
                  {editForm.tags.length > 0 && (
                    <div className="flex flex-wrap gap-1.5">
                      {editForm.tags.map((tag) => (
                        <span
                          key={tag}
                          className="inline-flex items-center gap-1 rounded-full bg-primary-100 px-2.5 py-0.5 text-xs font-medium text-primary-700 dark:bg-primary-900/30 dark:text-primary-400"
                        >
                          {tag}
                          <button
                            type="button"
                            onClick={() => removeTag(tag)}
                            className="ml-0.5 rounded-full p-0.5 hover:bg-primary-200 dark:hover:bg-primary-800"
                          >
                            <X className="h-3 w-3" />
                          </button>
                        </span>
                      ))}
                    </div>
                  )}
                  <div className="flex gap-2">
                    <input
                      type="text"
                      placeholder={t('routes.addTagPlaceholder')}
                      value={tagInput}
                      onChange={(e) => setTagInput(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          e.preventDefault();
                          addTag(tagInput);
                        }
                      }}
                      className="w-40 rounded-lg border border-gray-300 bg-white px-3 py-1.5 text-sm focus:border-primary-500 focus:outline-none dark:border-gray-600 dark:bg-gray-800"
                    />
                  </div>
                  <div className="flex flex-wrap gap-1">
                    {COMMON_TAGS.filter((t) => !editForm.tags.includes(t)).slice(0, 5).map((tag) => (
                      <button
                        key={tag}
                        type="button"
                        onClick={() => addTag(tag)}
                        className="rounded border border-gray-200 bg-gray-50 px-2 py-0.5 text-xs text-gray-600 hover:border-primary-300 hover:bg-primary-50 hover:text-primary-700 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-400"
                      >
                        + {tag}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            ) : (
              <div className="flex items-center gap-3">
                <h1 className="text-2xl font-bold text-gray-900 dark:text-white">{route.name}</h1>
                <StatusBadge status={route.enabled ? 'active' : 'inactive'}>
                  {route.enabled ? t('common.active') : t('common.disabled')}
                </StatusBadge>
                <button onClick={startEditingInfo} className="rounded-lg p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600" title={t('common.edit')}>
                  <Edit2 className="h-4 w-4" />
                </button>
              </div>
            )}
            <p className="mt-1 text-sm text-gray-500">
              {t('routes.versionCount', { count: route.configs.length })} • {t('routes.created')} {formatRelativeTime(route.created_at)}
            </p>
            {/* Tags Display (Read-only) */}
            {!isEditingInfo && route.tags && route.tags.length > 0 && (
              <div className="mt-2 flex flex-wrap gap-1.5">
                {route.tags.map((tag) => (
                  <span
                    key={tag}
                    className="inline-flex items-center rounded-full bg-gray-100 px-2.5 py-0.5 text-xs font-medium text-gray-600 dark:bg-gray-800 dark:text-gray-400"
                  >
                    {tag}
                  </span>
                ))}
              </div>
            )}
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="secondary" onClick={() => toggleMutation.mutate(!route.enabled)} loading={toggleMutation.isPending}>
            {route.enabled ? t('common.disable') : t('common.enable')}
          </Button>
          <Button variant="danger" onClick={() => setDeleteConfirmOpen(true)}>
            {t('common.delete')}
          </Button>
        </div>
      </div>

      {/* API Usage */}
      <Card>
        <div className="p-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.apiUsage')}</h3>
            <button onClick={() => handleCopy(`model="${route.name}"`)} className="rounded p-1 text-gray-400 hover:bg-gray-200 hover:text-gray-600">
              <Copy className="h-4 w-4" />
            </button>
          </div>
          <pre className="mt-2 overflow-x-auto rounded-lg bg-gray-900 p-3 text-xs text-gray-100">
            <code>{`curl https://api.orthic.io/v1/chat/completions \\
  -H "Authorization: Bearer $API_KEY" \\
  -d '{"model": "${route.name}", "messages": [...]}'`}</code>
          </pre>
        </div>
      </Card>

      {/* Usage Analytics */}
      <div className="space-y-4">
        {/* Time Range Selector */}
        <div className="flex items-center justify-between">
          <h2 className={cn('text-lg font-semibold', theme.text_primary)}>{t('routes.usageAnalytics')}</h2>
          <TimeRangeSelector
            value={timeRange}
            onChange={setTimeRange}
            showPresets={['1h', '24h', '7d', '30d']}
          />
        </div>

        {/* Metrics Grid */}
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {/* Requests */}
          <Card className="p-4">
            <div className="flex items-center justify-between">
              <div>
                <p className={cn('text-xs font-medium', theme.text_secondary)}>{t('routes.requestCount')}</p>
                <p className={cn('mt-1 text-2xl font-bold tabular-nums', theme.text_primary)}>
                  {usageLoading ? (
                    <span className="inline-block h-7 w-16 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                  ) : (
                    formatNumber(usageOverview?.total_requests ?? 0)
                  )}
                </p>
              </div>
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-blue-50 dark:bg-blue-500/10">
                <Activity className="h-4 w-4 text-blue-500" />
              </div>
            </div>
          </Card>

          {/* Tokens */}
          <Card className="p-4">
            <div className="flex items-center justify-between">
              <div>
                <p className={cn('text-xs font-medium', theme.text_secondary)}>{t('routes.tokens')}</p>
                <p className={cn('mt-1 text-2xl font-bold tabular-nums', theme.text_primary)}>
                  {usageLoading ? (
                    <span className="inline-block h-7 w-16 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                  ) : (
                    formatNumber(usageOverview?.total_tokens ?? 0)
                  )}
                </p>
              </div>
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-purple-50 dark:bg-purple-500/10">
                <Zap className="h-4 w-4 text-purple-500" />
              </div>
            </div>
          </Card>

          {/* Cost */}
          <Card className="p-4">
            <div className="flex items-center justify-between">
              <div>
                <p className={cn('text-xs font-medium', theme.text_secondary)}>{t('routes.cost')}</p>
                <p className={cn('mt-1 text-2xl font-bold tabular-nums', theme.text_primary)}>
                  {usageLoading ? (
                    <span className="inline-block h-7 w-16 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                  ) : (
                    formatCurrency(usageOverview?.total_cost ?? 0)
                  )}
                </p>
              </div>
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-green-50 dark:bg-green-500/10">
                <DollarSign className="h-4 w-4 text-green-500" />
              </div>
            </div>
          </Card>

          {/* Latency */}
          <Card className="p-4">
            <div className="flex items-center justify-between">
              <div>
                <p className={cn('text-xs font-medium', theme.text_secondary)}>{t('routes.avgLatency')}</p>
                <p className={cn('mt-1 text-2xl font-bold tabular-nums', theme.text_primary)}>
                  {usageLoading ? (
                    <span className="inline-block h-7 w-16 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                  ) : usageOverview?.avg_latency_ms ? (
                    `${Math.round(usageOverview.avg_latency_ms)}ms`
                  ) : (
                    '—'
                  )}
                </p>
              </div>
              <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-orange-50 dark:bg-orange-500/10">
                <Clock className="h-4 w-4 text-orange-500" />
              </div>
            </div>
          </Card>
        </div>

        {/* Request Volume Chart */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <h3 className={cn('font-semibold', theme.text_primary)}>{t('routes.requestVolume')}</h3>
            <p className={cn('text-sm', theme.text_tertiary)}>{t('routes.requestsOverTime')}</p>
          </div>
          <div className="p-5">
            <div className="h-56">
              {timeseriesLoading ? (
                <div className="flex h-full items-center justify-center">
                  <Loader2 className="h-8 w-8 animate-spin text-primary-500" />
                </div>
              ) : timeseries && timeseries.length > 0 ? (
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={timeseries}>
                    <defs>
                      <linearGradient id="colorRequestsRoute" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor={CHART_COLORS.primary} stopOpacity={0.2} />
                        <stop offset="95%" stopColor={CHART_COLORS.primary} stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid
                      strokeDasharray="3 3"
                      stroke={theme.mode === 'light' ? '#f3f4f6' : '#374151'}
                      vertical={false}
                    />
                    <XAxis
                      dataKey="time_bucket"
                      tickFormatter={(value) => {
                        const date = new Date(value);
                        const bucketSize = getGranularity(timeRange);
                        return bucketSize === 'hour'
                          ? date.toLocaleTimeString(getDateLocale(), { hour: '2-digit', minute: '2-digit', timeZone: getTimezone() })
                          : date.toLocaleDateString(getDateLocale(), { month: 'short', day: 'numeric', timeZone: getTimezone() });
                      }}
                      tick={{ fill: theme.mode === 'light' ? '#9ca3af' : '#6b7280', fontSize: 11 }}
                      axisLine={false}
                      tickLine={false}
                    />
                    <YAxis
                      tick={{ fill: theme.mode === 'light' ? '#9ca3af' : '#6b7280', fontSize: 11 }}
                      axisLine={false}
                      tickLine={false}
                      tickFormatter={(value) => formatNumber(value)}
                    />
                    <Tooltip
                      contentStyle={{
                        backgroundColor: theme.mode === 'light' ? '#fff' : '#1f2937',
                        border: 'none',
                        borderRadius: '8px',
                        boxShadow: '0 4px 12px rgba(0, 0, 0, 0.15)',
                      }}
                      labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                      formatter={(value: number) => [formatNumber(value), t('routes.requestCount')]}
                    />
                    <Area
                      type="monotone"
                      dataKey="request_count"
                      stroke={CHART_COLORS.primary}
                      strokeWidth={2}
                      fillOpacity={1}
                      fill="url(#colorRequestsRoute)"
                    />
                  </AreaChart>
                </ResponsiveContainer>
              ) : (
                <div className="flex h-full flex-col items-center justify-center">
                  <BarChart3 className={cn('h-10 w-10', theme.text_tertiary)} />
                  <p className={cn('mt-3 font-medium', theme.text_secondary)}>{t('routes.noDataYet')}</p>
                  <p className={cn('mt-1 text-sm', theme.text_tertiary)}>
                    {t('routes.noDataYetDesc')}
                  </p>
                </div>
              )}
            </div>
          </div>
        </Card>
      </div>

      {/* Version History */}
      <Card>
        <div className="border-b border-gray-200 px-5 py-4 dark:border-gray-700">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-3">
              <History className="h-5 w-5 text-gray-400" />
              <div>
                <h2 className="text-lg font-semibold text-gray-900 dark:text-white">{t('routes.versionHistory')}</h2>
                <p className="text-sm text-gray-500">{t('routes.manageVersions')}</p>
              </div>
            </div>
            <Button onClick={handleCreateVersion} icon={<Plus className="h-4 w-4" />}>
              {t('routes.newVersion')}
            </Button>
          </div>
        </div>

        <div className="divide-y divide-gray-200 dark:divide-gray-700">
          {sortedConfigs.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-12">
              <Tag className="h-10 w-10 text-gray-300" />
              <p className="mt-3 text-sm text-gray-500">{t('routes.noVersions')}</p>
              <Button className="mt-4" variant="secondary" onClick={handleCreateVersion} icon={<Plus className="h-4 w-4" />}>
                {t('routes.createFirstVersion')}
              </Button>
            </div>
          ) : (
            sortedConfigs.map((config: RouteConfig) => {
              const isExpanded = expandedConfigs.has(config.id);
              return (
                <div key={config.id} className="px-5 py-4">
                  {/* Version Header */}
                  <div className="flex items-center justify-between">
                    <button onClick={() => toggleConfigExpanded(config.id)} className="flex flex-1 items-center gap-3 text-left">
                      {isExpanded ? <ChevronDown className="h-4 w-4 text-gray-400" /> : <ChevronRight className="h-4 w-4 text-gray-400" />}
                      <Tag className="h-4 w-4 text-gray-400" />
                      <span className="font-mono font-medium text-gray-900 dark:text-white">{config.tag}</span>
                      <span className="rounded-md bg-gray-100 px-2 py-0.5 text-xs font-medium text-gray-600 dark:bg-gray-800 dark:text-gray-400">
                        {config.strategy}
                      </span>
                      {config.is_active && (
                        <span className="rounded bg-green-100 px-1.5 py-0.5 text-xs font-medium text-green-700 dark:bg-green-900/30 dark:text-green-400">
                          {t('common.active')}
                        </span>
                      )}
                      <span className="text-xs text-gray-400">{formatRelativeTime(config.created_at)}</span>
                    </button>
                    <div className="flex items-center gap-2">
                      <button
                        onClick={() => handleCopyFromVersion(config.id)}
                        className="rounded-lg p-1.5 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                        title={t('routes.createVersionFromThis')}
                      >
                        <Copy className="h-4 w-4" />
                      </button>
                      {!config.is_active && (
                        <Button variant="secondary" size="sm" onClick={() => setActivateConfirmConfigId(config.id)}>
                          {t('routes.activate')}
                        </Button>
                      )}
                      {!config.is_active && (
                        <button
                          onClick={() => { setSelectedConfigId(config.id); setDeleteConfigConfirmOpen(true); }}
                          className="rounded-lg p-1.5 text-gray-400 hover:bg-red-50 hover:text-red-600"
                          title={t('common.delete')}
                        >
                          <Trash2 className="h-4 w-4" />
                        </button>
                      )}
                    </div>
                  </div>

                  {/* Version Details (Expanded) */}
                  {isExpanded && (
                    <div className="mt-4 space-y-4 pl-7">
                      {(config.primary_provider_id || config.primary_model) && (
                        <div className="flex items-center gap-6 text-sm">
                          {config.primary_provider_id && (
                            <div>
                              <span className="text-gray-500">{t('routes.provider')}:</span>{' '}
                              <code className="rounded bg-gray-100 px-1.5 py-0.5 font-mono text-xs dark:bg-gray-800">{config.primary_provider_id}</code>
                            </div>
                          )}
                          {config.primary_model && (
                            <div>
                              <span className="text-gray-500">{t('routes.model')}:</span>{' '}
                              <code className="rounded bg-gray-100 px-1.5 py-0.5 font-mono text-xs dark:bg-gray-800">{config.primary_model}</code>
                            </div>
                          )}
                        </div>
                      )}
                      <div>
                        <div className="mb-2 flex items-center justify-between">
                          <label className="text-xs font-medium text-gray-500">{t('routes.configYaml')}</label>
                          <button onClick={() => handleCopy(config.config_yaml)} className="rounded p-1 text-gray-400 hover:bg-gray-100 hover:text-gray-600">
                            <Copy className="h-3.5 w-3.5" />
                          </button>
                        </div>
                        <pre className="max-h-64 overflow-auto rounded-lg bg-gray-900 p-3 text-xs text-gray-100">
                          <code>{config.config_yaml}</code>
                        </pre>
                      </div>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </Card>

      {/* Delete Route Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => deleteMutation.mutate()}
        title={t('routes.deleteRoute')}
        description={t('routes.deleteRouteConfirmVersions', { name: route.name })}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteMutation.isPending}
      />

      {/* Delete Version Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfigConfirmOpen}
        onClose={() => { setDeleteConfigConfirmOpen(false); setSelectedConfigId(null); }}
        onConfirm={() => selectedConfigId && deleteConfigMutation.mutate(selectedConfigId)}
        title={t('routes.deleteVersion')}
        description={t('routes.deleteVersionConfirm')}
        confirmText={t('common.delete')}
        variant="danger"
        loading={deleteConfigMutation.isPending}
      />

      {/* Activate Config Confirmation */}
      <ConfirmDialog
        isOpen={!!activateConfirmConfigId}
        onClose={() => setActivateConfirmConfigId(null)}
        onConfirm={() => {
          if (activateConfirmConfigId) activateConfigMutation.mutate(activateConfirmConfigId);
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
