import { useState, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { routesApi, usageApi, Route, RouteUsage } from '@/api/console';
import { Button, ConfirmDialog } from '@/components/ui';
import {
  Plus,
  Trash2,
  Search,
  GitBranch,
  Clock,
  ArrowUpDown,
  Eye,
  EyeOff,
  Activity,
  Zap,
  DollarSign,
  ChevronRight,
  Shield,
  Database,
  ScrollText,
  Tag,
  MessageSquare,
  RefreshCw,
  Repeat,
} from 'lucide-react';
import { formatRelativeTime, cn } from '@/lib/utils';
import toast from 'react-hot-toast';

type SortOrder = 'desc' | 'asc';

interface RoutesContentProps {
  onNavigateToCreate: () => void;
}

// Format large numbers
function formatNumber(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toString();
}

// Get date range for last 24 hours (ISO 8601 format)
function getLast24Hours() {
  const end = new Date();
  const start = new Date(end.getTime() - 24 * 60 * 60 * 1000);
  return {
    start_date: start.toISOString(),
    end_date: end.toISOString(),
  };
}

// Strategy badge colors and labels
const STRATEGY_CONFIG: Record<string, { color: string; label: string; description: string }> = {
  single: { color: 'bg-slate-100 text-slate-700 dark:bg-slate-800 dark:text-slate-300', label: 'Single', description: '单一目标' },
  fallback: { color: 'bg-amber-50 text-amber-700 dark:bg-amber-900/30 dark:text-amber-400', label: 'Fallback', description: '故障转移' },
  weighted: { color: 'bg-blue-50 text-blue-700 dark:bg-blue-900/30 dark:text-blue-400', label: 'Weighted', description: '权重分配' },
  round_robin: { color: 'bg-green-50 text-green-700 dark:bg-green-900/30 dark:text-green-400', label: 'Round Robin', description: '轮询' },
  semantic: { color: 'bg-purple-50 text-purple-700 dark:bg-purple-900/30 dark:text-purple-400', label: 'Semantic', description: '语义路由' },
  smart: { color: 'bg-indigo-50 text-indigo-700 dark:bg-indigo-900/30 dark:text-indigo-400', label: 'Smart', description: '智能路由' },
};

// Feature badges - parsed from backend or inferred from route data
interface FeatureBadge {
  key: string;
  label: string;
  icon: React.ReactNode;
  color: string;
}

// Feature definitions for consistent styling
const FEATURE_DEFINITIONS: Record<string, Omit<FeatureBadge, 'key'>> = {
  guardrails: {
    label: 'Guardrails',
    icon: <Shield className="h-3 w-3" />,
    color: 'bg-rose-50 text-rose-600 dark:bg-rose-900/30 dark:text-rose-400',
  },
  cache: {
    label: 'Cache',
    icon: <Database className="h-3 w-3" />,
    color: 'bg-cyan-50 text-cyan-600 dark:bg-cyan-900/30 dark:text-cyan-400',
  },
  quota: {
    label: 'Quota',
    icon: <Clock className="h-3 w-3" />,
    color: 'bg-orange-50 text-orange-600 dark:bg-orange-900/30 dark:text-orange-400',
  },
  prompt: {
    label: 'Prompt',
    icon: <MessageSquare className="h-3 w-3" />,
    color: 'bg-blue-50 text-blue-600 dark:bg-blue-900/30 dark:text-blue-400',
  },
  transform: {
    label: 'Transform',
    icon: <Repeat className="h-3 w-3" />,
    color: 'bg-purple-50 text-purple-600 dark:bg-purple-900/30 dark:text-purple-400',
  },
  logging: {
    label: 'Logging',
    icon: <ScrollText className="h-3 w-3" />,
    color: 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400',
  },
  retry: {
    label: 'Retry',
    icon: <RefreshCw className="h-3 w-3" />,
    color: 'bg-green-50 text-green-600 dark:bg-green-900/30 dark:text-green-400',
  },
};

function getRouteFeatures(route: Route): FeatureBadge[] {
  const features: FeatureBadge[] = [];

  // If backend returns features, use them directly
  if (route.features) {
    const f = route.features;
    if (f.has_guardrails) features.push({ key: 'guardrails', ...FEATURE_DEFINITIONS.guardrails });
    if (f.has_cache) features.push({ key: 'cache', ...FEATURE_DEFINITIONS.cache });
    if (f.has_quota) features.push({ key: 'quota', ...FEATURE_DEFINITIONS.quota });
    if (f.has_prompt) features.push({ key: 'prompt', ...FEATURE_DEFINITIONS.prompt });
    if (f.has_transform) features.push({ key: 'transform', ...FEATURE_DEFINITIONS.transform });
    if (f.has_logging) features.push({ key: 'logging', ...FEATURE_DEFINITIONS.logging });
    if (f.has_retry) features.push({ key: 'retry', ...FEATURE_DEFINITIONS.retry });
    return features;
  }

  // Fallback: infer features from route fields (for backward compatibility)
  const metadata = route.metadata as Record<string, unknown> | null;

  // Guardrails (PII protection or other guards)
  if (route.pii_action && route.pii_action !== 'allow') {
    features.push({ key: 'guardrails', ...FEATURE_DEFINITIONS.guardrails });
  } else if (metadata?.guardrails_enabled || metadata?.injection_detection || metadata?.content_filter) {
    features.push({ key: 'guardrails', ...FEATURE_DEFINITIONS.guardrails });
  }

  // Quota / Rate limiting
  if (route.rpm_limit || route.tpm_limit || route.rpd_limit || route.tpd_limit) {
    features.push({ key: 'quota', ...FEATURE_DEFINITIONS.quota });
  }

  // Cache (from metadata)
  if (metadata?.cache_enabled || metadata?.exact_cache || metadata?.semantic_cache) {
    features.push({ key: 'cache', ...FEATURE_DEFINITIONS.cache });
  }

  // Logging (from metadata, default to showing if not explicitly disabled)
  if (metadata?.logging_enabled) {
    features.push({ key: 'logging', ...FEATURE_DEFINITIONS.logging });
  }

  // Prompt (from metadata)
  if (metadata?.prompt_enabled || metadata?.system_prompt) {
    features.push({ key: 'prompt', ...FEATURE_DEFINITIONS.prompt });
  }

  // Transform (from metadata)
  if (metadata?.transform_enabled) {
    features.push({ key: 'transform', ...FEATURE_DEFINITIONS.transform });
  }

  // Retry (from metadata)
  if (metadata?.retry_enabled) {
    features.push({ key: 'retry', ...FEATURE_DEFINITIONS.retry });
  }

  return features;
}

export function RoutesContent({ onNavigateToCreate }: RoutesContentProps) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');
  const [selectedTags, setSelectedTags] = useState<Set<string>>(new Set());
  const [selectedStrategy, setSelectedStrategy] = useState<string | null>(null);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [selectedRoute, setSelectedRoute] = useState<Route | null>(null);

  // Memoize date range to prevent infinite re-renders
  const dateRange = useMemo(() => getLast24Hours(), []);

  // Fetch routes
  const { data, isLoading } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });

  // Fetch usage by route (last 24 hours)
  const { data: usageData } = useQuery({
    queryKey: ['usage-by-route', 'last24h'],
    queryFn: () => usageApi.getByRoute(dateRange),
    staleTime: 60 * 1000, // Consider data fresh for 1 minute
  });

  // Create usage map for quick lookup
  const usageByRouteId = useMemo(() => {
    const map = new Map<string, RouteUsage>();
    usageData?.items?.forEach((item) => {
      map.set(item.route_id, item);
    });
    return map;
  }, [usageData]);

  const deleteMutation = useMutation({
    mutationFn: (id: string) => routesApi.delete(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      setDeleteConfirmOpen(false);
      setSelectedRoute(null);
      toast.success('Route deleted');
    },
  });

  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) => routesApi.update(id, { enabled }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['routes'] }),
  });

  const handleNavigateToDetail = (route: Route) => {
    navigate(`/gateway/routes/${route.id}`);
  };

  // Collect all unique tags and strategies from routes
  const { allTags, allStrategies } = useMemo(() => {
    const tags = new Set<string>();
    const strategies = new Set<string>();
    data?.data?.forEach((route) => {
      route.tags?.forEach((tag) => tags.add(tag));
      if (route.strategy) strategies.add(route.strategy);
    });
    return { allTags: Array.from(tags).sort(), allStrategies: Array.from(strategies).sort() };
  }, [data?.data]);

  const filteredRoutes = useMemo(() => {
    let result = data?.data || [];

    // Text search
    if (search) {
      const searchLower = search.toLowerCase();
      result = result.filter((route) =>
        route.name.toLowerCase().includes(searchLower) ||
        route.description?.toLowerCase().includes(searchLower) ||
        route.tags?.some((tag) => tag.toLowerCase().includes(searchLower))
      );
    }

    // Tag filter
    if (selectedTags.size > 0) {
      result = result.filter((route) =>
        route.tags?.some((tag) => selectedTags.has(tag))
      );
    }

    // Strategy filter
    if (selectedStrategy) {
      result = result.filter((route) => route.strategy === selectedStrategy);
    }

    // Sort
    result = [...result].sort((a, b) => {
      const dateA = new Date(a.created_at).getTime();
      const dateB = new Date(b.created_at).getTime();
      return sortOrder === 'desc' ? dateB - dateA : dateA - dateB;
    });

    return result;
  }, [data?.data, search, selectedTags, selectedStrategy, sortOrder]);

  const toggleSort = () => setSortOrder((prev) => (prev === 'desc' ? 'asc' : 'desc'));

  const toggleTag = (tag: string) => {
    setSelectedTags((prev) => {
      const next = new Set(prev);
      if (next.has(tag)) next.delete(tag);
      else next.add(tag);
      return next;
    });
  };

  const clearFilters = () => {
    setSelectedTags(new Set());
    setSelectedStrategy(null);
    setSearch('');
  };

  const hasActiveFilters = selectedTags.size > 0 || selectedStrategy !== null;

  return (
    <div className="space-y-4">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="relative">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              placeholder="Search routes..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="h-10 w-64 rounded-lg border border-slate-200 bg-white pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20 dark:border-slate-700 dark:bg-slate-900 dark:text-white"
            />
          </div>
          <button
            onClick={toggleSort}
            className="inline-flex h-10 items-center gap-2 rounded-lg border border-slate-200 bg-white px-3 text-sm font-medium text-slate-700 hover:bg-slate-50 transition-colors dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            <ArrowUpDown className="h-4 w-4" />
            <span>{sortOrder === 'desc' ? 'Newest' : 'Oldest'}</span>
          </button>
        </div>
        <Button onClick={onNavigateToCreate} icon={<Plus className="h-4 w-4" />}>
          Create Route
        </Button>
      </div>

      {/* Filters Row */}
      {(allTags.length > 0 || allStrategies.length > 0) && (
        <div className="flex flex-wrap items-center gap-2">
          {/* Strategy Filter */}
          {allStrategies.length > 0 && (
            <div className="flex items-center gap-1">
              <span className="text-xs font-medium text-slate-500 dark:text-slate-400 mr-1">Strategy:</span>
              {allStrategies.map((strategy) => {
                const config = STRATEGY_CONFIG[strategy];
                const isSelected = selectedStrategy === strategy;
                return (
                  <button
                    key={strategy}
                    onClick={() => setSelectedStrategy(isSelected ? null : strategy)}
                    className={cn(
                      'inline-flex items-center rounded-md px-2 py-1 text-xs font-medium transition-all',
                      isSelected
                        ? config?.color || 'bg-indigo-100 text-indigo-700'
                        : 'bg-slate-100 text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-400 dark:hover:bg-slate-700'
                    )}
                  >
                    {config?.label || strategy}
                  </button>
                );
              })}
            </div>
          )}

          {/* Divider */}
          {allStrategies.length > 0 && allTags.length > 0 && (
            <div className="h-4 w-px bg-slate-200 dark:bg-slate-700 mx-1" />
          )}

          {/* Tag Filter */}
          {allTags.length > 0 && (
            <div className="flex items-center gap-1 flex-wrap">
              <Tag className="h-3.5 w-3.5 text-slate-400 mr-0.5" />
              {allTags.slice(0, 8).map((tag) => {
                const isSelected = selectedTags.has(tag);
                return (
                  <button
                    key={tag}
                    onClick={() => toggleTag(tag)}
                    className={cn(
                      'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium transition-all',
                      isSelected
                        ? 'bg-indigo-100 text-indigo-700 dark:bg-indigo-900/50 dark:text-indigo-400'
                        : 'bg-slate-100 text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-400 dark:hover:bg-slate-700'
                    )}
                  >
                    {tag}
                  </button>
                );
              })}
              {allTags.length > 8 && (
                <span className="text-xs text-slate-400">+{allTags.length - 8} more</span>
              )}
            </div>
          )}

          {/* Clear Filters */}
          {hasActiveFilters && (
            <button
              onClick={clearFilters}
              className="ml-2 text-xs text-slate-500 hover:text-slate-700 dark:text-slate-400 dark:hover:text-slate-300"
            >
              Clear filters
            </button>
          )}
        </div>
      )}

      {/* Results count when filtered */}
      {hasActiveFilters && (
        <div className="text-sm text-slate-500 dark:text-slate-400">
          Showing {filteredRoutes.length} of {data?.data?.length || 0} routes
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
      ) : filteredRoutes.length > 0 ? (
        <div className="space-y-3">
          {filteredRoutes.map((route) => {
            const usage = usageByRouteId.get(route.id);
            const features = getRouteFeatures(route);
            const strategyConfig = route.strategy ? STRATEGY_CONFIG[route.strategy] : null;

            return (
              <div
                key={route.id}
                onClick={() => handleNavigateToDetail(route)}
                className="group flex cursor-pointer rounded-xl border border-slate-200 bg-white p-4 shadow-sm transition-all hover:border-slate-300 hover:shadow-md dark:border-slate-700 dark:bg-slate-900"
              >
                <div className="flex items-start gap-4 flex-1">
                  {/* Icon */}
                  <div className={cn(
                    'flex h-12 w-12 items-center justify-center rounded-xl',
                    route.enabled
                      ? 'bg-indigo-50 text-indigo-600 dark:bg-indigo-900/30 dark:text-indigo-400'
                      : 'bg-slate-100 text-slate-400 dark:bg-slate-800'
                  )}>
                    <GitBranch className="h-6 w-6" />
                  </div>

                  {/* Main Info */}
                  <div className="min-w-0 flex-1">
                    {/* Row 1: Name + Status + Strategy */}
                    <div className="flex items-center gap-2 flex-wrap">
                      <h3 className="font-semibold text-slate-900 dark:text-white">{route.name}</h3>
                      <span className={cn(
                        'inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium',
                        route.enabled
                          ? 'bg-emerald-50 text-emerald-700 dark:bg-emerald-900/30 dark:text-emerald-400'
                          : 'bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400'
                      )}>
                        {route.enabled ? (
                          <>
                            <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                            Active
                          </>
                        ) : (
                          'Disabled'
                        )}
                      </span>
                      {strategyConfig && (
                        <span
                          className={cn(
                            'inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium',
                            strategyConfig.color
                          )}
                          title={strategyConfig.description}
                        >
                          {strategyConfig.label}
                        </span>
                      )}
                    </div>

                    {/* Row 2: Model + Features + Created */}
                    <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
                      {route.primary_model && (
                        <span className="flex items-center gap-1 text-slate-600 dark:text-slate-400">
                          <Zap className="h-3.5 w-3.5 text-purple-500" />
                          <code className="font-mono text-xs">{route.primary_model}</code>
                        </span>
                      )}
                      {/* Feature badges */}
                      {features.length > 0 && (
                        <div className="flex items-center gap-1">
                          {features.map((feature) => (
                            <span
                              key={feature.key}
                              className={cn(
                                'inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-xs font-medium',
                                feature.color
                              )}
                              title={feature.label}
                            >
                              {feature.icon}
                              <span className="hidden sm:inline">{feature.label}</span>
                            </span>
                          ))}
                        </div>
                      )}
                      <span className="text-slate-400 dark:text-slate-500">
                        {formatRelativeTime(route.created_at)}
                      </span>
                    </div>

                    {/* Row 3: Tags */}
                    {route.tags && route.tags.length > 0 && (
                      <div className="mt-2 flex flex-wrap items-center gap-1.5">
                        <Tag className="h-3 w-3 text-slate-400" />
                        {route.tags.map((tag) => (
                          <span
                            key={tag}
                            className="inline-flex items-center rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-400"
                          >
                            {tag}
                          </span>
                        ))}
                      </div>
                    )}

                    {/* Row 4: Usage Stats (24h) */}
                    {usage && usage.request_count > 0 && (
                      <div className="mt-2.5 flex items-center gap-2 flex-wrap">
                        <div className="flex items-center gap-1.5 rounded-md bg-blue-50 px-2 py-0.5 dark:bg-blue-900/30">
                          <Activity className="h-3 w-3 text-blue-600 dark:text-blue-400" />
                          <span className="text-xs font-medium text-blue-700 dark:text-blue-400">
                            {formatNumber(usage.request_count)}
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 rounded-md bg-purple-50 px-2 py-0.5 dark:bg-purple-900/30">
                          <Zap className="h-3 w-3 text-purple-600 dark:text-purple-400" />
                          <span className="text-xs font-medium text-purple-700 dark:text-purple-400">
                            {formatNumber(usage.total_tokens)}
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 rounded-md bg-green-50 px-2 py-0.5 dark:bg-green-900/30">
                          <DollarSign className="h-3 w-3 text-green-600 dark:text-green-400" />
                          <span className="text-xs font-medium text-green-700 dark:text-green-400">
                            {usage.total_cost_formatted}
                          </span>
                        </div>
                        {usage.avg_latency_ms && (
                          <div className="flex items-center gap-1.5 rounded-md bg-orange-50 px-2 py-0.5 dark:bg-orange-900/30">
                            <Clock className="h-3 w-3 text-orange-600 dark:text-orange-400" />
                            <span className="text-xs font-medium text-orange-700 dark:text-orange-400">
                              {Math.round(usage.avg_latency_ms)}ms
                            </span>
                          </div>
                        )}
                        <span className="text-xs text-slate-400">24h</span>
                      </div>
                    )}
                  </div>

                  {/* Actions */}
                  <div className="flex items-center gap-1" onClick={(e) => e.stopPropagation()}>
                    <button
                      onClick={() => toggleMutation.mutate({ id: route.id, enabled: !route.enabled })}
                      className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors dark:hover:bg-slate-800"
                      title={route.enabled ? 'Disable' : 'Enable'}
                    >
                      {route.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                    </button>
                    <button
                      onClick={() => {
                        setSelectedRoute(route);
                        setDeleteConfirmOpen(true);
                      }}
                      className="rounded-lg p-2 text-slate-400 hover:bg-red-50 hover:text-red-600 transition-colors dark:hover:bg-red-900/20"
                      title="Delete"
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                    <ChevronRight className="h-5 w-5 text-slate-300 transition-colors group-hover:text-slate-500" />
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-slate-300 bg-slate-50/50 py-16">
          <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-slate-100">
            <GitBranch className="h-8 w-8 text-slate-400" />
          </div>
          <h3 className="mt-4 text-base font-semibold text-slate-900">No routes</h3>
          <p className="mt-1 text-sm text-slate-500">Create a route to direct requests to providers</p>
          <Button className="mt-6" onClick={onNavigateToCreate} icon={<Plus className="h-4 w-4" />}>
            Create Route
          </Button>
        </div>
      )}

      {/* Delete Confirmation */}
      <ConfirmDialog
        isOpen={deleteConfirmOpen}
        onClose={() => setDeleteConfirmOpen(false)}
        onConfirm={() => selectedRoute && deleteMutation.mutate(selectedRoute.id)}
        title="Delete Route"
        description={`Are you sure you want to delete "${selectedRoute?.name}"? All configurations will also be deleted. This action cannot be undone.`}
        confirmText="Delete"
        variant="danger"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}
