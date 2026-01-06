import { useState, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { routesApi, usageApi, Route, RouteUsage } from '@/api/console';
import { Button, StatusBadge, ConfirmDialog } from '@/components/ui';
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
  BarChart3,
  ChevronRight,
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

export function RoutesContent({ onNavigateToCreate }: RoutesContentProps) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [selectedRoute, setSelectedRoute] = useState<Route | null>(null);

  // Fetch routes
  const { data, isLoading } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });

  // Fetch usage by route (last 24 hours)
  const { data: usageData } = useQuery({
    queryKey: ['usage-by-route', getLast24Hours()],
    queryFn: () => usageApi.getByRoute(getLast24Hours()),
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

  const filteredRoutes = useMemo(() => {
    let result =
      data?.data?.filter((route) => route.name.toLowerCase().includes(search.toLowerCase())) || [];

    result = [...result].sort((a, b) => {
      const dateA = new Date(a.created_at).getTime();
      const dateB = new Date(b.created_at).getTime();
      return sortOrder === 'desc' ? dateB - dateA : dateA - dateB;
    });

    return result;
  }, [data?.data, search, sortOrder]);

  const toggleSort = () => setSortOrder((prev) => (prev === 'desc' ? 'asc' : 'desc'));

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-4">
          <div className="relative">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
            <input
              type="text"
              placeholder="Search routes..."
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
        <Button onClick={onNavigateToCreate} icon={<Plus className="h-4 w-4" />}>
          Create Route
        </Button>
      </div>

      {/* Content */}
      {isLoading ? (
        <div className="space-y-3">
          {[1, 2, 3].map((i) => (
            <div
              key={i}
              className="flex items-center gap-4 rounded-xl border border-gray-100 bg-white p-5 dark:border-gray-800 dark:bg-gray-900"
            >
              <div className="h-10 w-10 animate-pulse rounded-lg bg-gray-100 dark:bg-gray-800" />
              <div className="flex-1 space-y-2">
                <div className="h-4 w-48 animate-pulse rounded bg-gray-100 dark:bg-gray-800" />
                <div className="h-3 w-32 animate-pulse rounded bg-gray-100 dark:bg-gray-800" />
              </div>
            </div>
          ))}
        </div>
      ) : filteredRoutes.length > 0 ? (
        <div className="space-y-3">
          {filteredRoutes.map((route) => {
            const usage = usageByRouteId.get(route.id);
            return (
              <div
                key={route.id}
                onClick={() => handleNavigateToDetail(route)}
                className="group cursor-pointer rounded-xl border border-gray-100 bg-white p-5 transition-all hover:border-gray-200 hover:shadow-sm dark:border-gray-800 dark:bg-gray-900 dark:hover:border-gray-700"
              >
                <div className="flex items-start gap-4">
                  {/* Icon */}
                  <div
                    className={cn(
                      'flex h-10 w-10 flex-shrink-0 items-center justify-center rounded-lg',
                      route.enabled
                        ? 'bg-primary-50 text-primary-600 dark:bg-primary-500/10 dark:text-primary-400'
                        : 'bg-gray-100 text-gray-400 dark:bg-gray-800'
                    )}
                  >
                    <GitBranch className="h-5 w-5" />
                  </div>

                  {/* Main Info */}
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-3">
                      <h3 className="font-medium text-gray-900 dark:text-white">{route.name}</h3>
                      <StatusBadge status={route.enabled ? 'active' : 'inactive'}>
                        {route.enabled ? 'Active' : 'Disabled'}
                      </StatusBadge>
                      {route.strategy && (
                        <span className="rounded-md bg-gray-100 px-2 py-0.5 text-xs font-medium text-gray-600 dark:bg-gray-800 dark:text-gray-400">
                          {route.strategy}
                        </span>
                      )}
                    </div>

                    {/* Route Details */}
                    <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-gray-500">
                      {route.primary_model && (
                        <span className="flex items-center gap-1">
                          <Zap className="h-3.5 w-3.5 text-gray-400" />
                          <code className="font-mono text-xs">{route.primary_model}</code>
                        </span>
                      )}
                      {(route.rpm_limit || route.tpm_limit) && (
                        <span className="flex items-center gap-1">
                          <Clock className="h-3.5 w-3.5 text-gray-400" />
                          {route.rpm_limit && `${route.rpm_limit} RPM`}
                          {route.rpm_limit && route.tpm_limit && ' / '}
                          {route.tpm_limit && `${formatNumber(route.tpm_limit)} TPM`}
                        </span>
                      )}
                      <span className="text-gray-400">Created {formatRelativeTime(route.created_at)}</span>
                    </div>

                    {/* Usage Stats (24h) */}
                    {usage && usage.request_count > 0 && (
                      <div className="mt-3 flex items-center gap-4">
                        <div className="flex items-center gap-1.5 rounded-md bg-blue-50 px-2 py-1 dark:bg-blue-500/10">
                          <Activity className="h-3.5 w-3.5 text-blue-500" />
                          <span className="text-xs font-medium text-blue-700 dark:text-blue-400">
                            {formatNumber(usage.request_count)} requests
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 rounded-md bg-purple-50 px-2 py-1 dark:bg-purple-500/10">
                          <BarChart3 className="h-3.5 w-3.5 text-purple-500" />
                          <span className="text-xs font-medium text-purple-700 dark:text-purple-400">
                            {formatNumber(usage.total_tokens)} tokens
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 rounded-md bg-green-50 px-2 py-1 dark:bg-green-500/10">
                          <DollarSign className="h-3.5 w-3.5 text-green-500" />
                          <span className="text-xs font-medium text-green-700 dark:text-green-400">
                            {usage.total_cost_formatted}
                          </span>
                        </div>
                        {usage.avg_latency_ms && (
                          <div className="flex items-center gap-1.5 rounded-md bg-orange-50 px-2 py-1 dark:bg-orange-500/10">
                            <Clock className="h-3.5 w-3.5 text-orange-500" />
                            <span className="text-xs font-medium text-orange-700 dark:text-orange-400">
                              {Math.round(usage.avg_latency_ms)}ms
                            </span>
                          </div>
                        )}
                        <span className="text-xs text-gray-400">24h</span>
                      </div>
                    )}
                  </div>

                  {/* Actions */}
                  <div className="flex items-center gap-1" onClick={(e) => e.stopPropagation()}>
                    <button
                      onClick={() => toggleMutation.mutate({ id: route.id, enabled: !route.enabled })}
                      className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
                      title={route.enabled ? 'Disable' : 'Enable'}
                    >
                      {route.enabled ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                    </button>
                    <button
                      onClick={() => {
                        setSelectedRoute(route);
                        setDeleteConfirmOpen(true);
                      }}
                      className="rounded-lg p-2 text-gray-400 transition-colors hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-500/10"
                      title="Delete"
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                    <ChevronRight className="h-5 w-5 text-gray-300 transition-colors group-hover:text-gray-400" />
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="flex flex-col items-center justify-center rounded-xl border-2 border-dashed border-gray-200 bg-gray-50/50 py-16 dark:border-gray-700 dark:bg-gray-800/30">
          <div className="flex h-14 w-14 items-center justify-center rounded-full bg-gray-100 dark:bg-gray-800">
            <GitBranch className="h-6 w-6 text-gray-400" />
          </div>
          <h3 className="mt-4 text-base font-medium text-gray-900 dark:text-white">No routes</h3>
          <p className="mt-1 text-sm text-gray-500">Create a route to direct requests to providers</p>
          <Button className="mt-5" onClick={onNavigateToCreate} icon={<Plus className="h-4 w-4" />}>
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
        description={`Delete "${selectedRoute?.name}"? All configurations will also be deleted.`}
        confirmText="Delete"
        variant="danger"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}
