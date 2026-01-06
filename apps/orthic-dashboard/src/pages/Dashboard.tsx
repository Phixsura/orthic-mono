import { useState, useMemo } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import { Card } from '@/components/ui';
import {
  usageApi,
  routesApi,
  providersApi,
  apiKeysApi,
} from '@/api/console';
import { formatNumber, cn } from '@/lib/utils';
import { useTheme } from '@/contexts/ThemeContext';
import {
  TimeRangeSelector,
  TimeRange,
  createTimeRange,
  getDateRangeParams,
  getGranularity,
} from '@/components/TimeRangeSelector';
import {
  Activity,
  Zap,
  DollarSign,
  CheckCircle,
  XCircle,
  Clock,
  GitBranch,
  Key,
  Cpu,
  ArrowRight,
  BarChart3,
  ArrowUpRight,
  ArrowDownRight,
  Layers,
  PieChart,
} from 'lucide-react';
import {
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  LineChart,
  Line,
  PieChart as RechartsPieChart,
  Pie,
  Cell,
  Legend,
} from 'recharts';

const COLORS = {
  primary: '#6366f1',
  success: '#22c55e',
  warning: '#f59e0b',
  error: '#ef4444',
  blue: '#3b82f6',
  purple: '#8b5cf6',
  cyan: '#06b6d4',
  pink: '#ec4899',
  orange: '#f97316',
  teal: '#14b8a6',
};

// Format cost from micro-cents to dollars
function formatCost(microCents: number): string {
  const dollars = microCents / 100_000_000;
  if (dollars >= 1000) return `$${(dollars / 1000).toFixed(1)}K`;
  if (dollars >= 1) return `$${dollars.toFixed(2)}`;
  if (dollars >= 0.01) return `$${dollars.toFixed(3)}`;
  return `$${dollars.toFixed(4)}`;
}

// Metric Card Component
function MetricCard({
  title,
  value,
  subtitle,
  icon: Icon,
  iconColor,
  iconBg,
  loading,
  trend,
  trendLabel,
}: {
  title: string;
  value: string | number;
  subtitle?: string;
  icon: React.ComponentType<{ className?: string }>;
  iconColor: string;
  iconBg: string;
  loading?: boolean;
  trend?: 'up' | 'down' | 'neutral';
  trendLabel?: string;
}) {
  const { theme } = useTheme();

  return (
    <Card className="p-4">
      <div className="flex items-start justify-between">
        <div className="flex-1">
          <p className={cn('text-xs font-medium uppercase tracking-wide', theme.text_tertiary)}>{title}</p>
          <p className={cn('mt-1.5 text-2xl font-bold tabular-nums', theme.text_primary)}>
            {loading ? (
              <span className="inline-block h-7 w-20 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
            ) : (
              value
            )}
          </p>
          {(subtitle || trendLabel) && (
            <div className="mt-1.5 flex items-center gap-2 text-xs">
              {trend && trendLabel && (
                <span
                  className={cn(
                    'flex items-center gap-0.5 font-medium',
                    trend === 'up' && 'text-emerald-600',
                    trend === 'down' && 'text-red-500',
                    trend === 'neutral' && theme.text_tertiary
                  )}
                >
                  {trend === 'up' && <ArrowUpRight className="h-3 w-3" />}
                  {trend === 'down' && <ArrowDownRight className="h-3 w-3" />}
                  {trendLabel}
                </span>
              )}
              {subtitle && <span className={theme.text_tertiary}>{subtitle}</span>}
            </div>
          )}
        </div>
        <div className={cn('flex h-10 w-10 items-center justify-center rounded-lg', iconBg)}>
          <Icon className={cn('h-5 w-5', iconColor)} />
        </div>
      </div>
    </Card>
  );
}

// Section Header Component
function SectionHeader({ title, subtitle, action }: { title: string; subtitle?: string; action?: React.ReactNode }) {
  const { theme } = useTheme();
  return (
    <div className="flex items-center justify-between">
      <div>
        <h2 className={cn('text-lg font-semibold', theme.text_primary)}>{title}</h2>
        {subtitle && <p className={cn('text-sm', theme.text_tertiary)}>{subtitle}</p>}
      </div>
      {action}
    </div>
  );
}

// Empty State Component
function EmptyState({ icon: Icon, title, description }: { icon: React.ComponentType<{ className?: string }>; title: string; description: string }) {
  const { theme } = useTheme();
  return (
    <div className="flex h-full flex-col items-center justify-center py-8">
      <div className="flex h-12 w-12 items-center justify-center rounded-full bg-gray-100 dark:bg-gray-800">
        <Icon className={cn('h-6 w-6', theme.text_tertiary)} />
      </div>
      <p className={cn('mt-3 font-medium', theme.text_secondary)}>{title}</p>
      <p className={cn('mt-1 text-sm text-center', theme.text_tertiary)}>{description}</p>
    </div>
  );
}

// Breakdown Table Component
interface BreakdownColumn<T> {
  key: keyof T;
  label: string;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  render?: (value: any, row: T) => React.ReactNode;
}

function BreakdownTable<T extends object>({
  data,
  columns,
  loading,
  emptyIcon,
  emptyTitle,
  emptyDescription,
}: {
  data: T[];
  columns: BreakdownColumn<T>[];
  loading?: boolean;
  emptyIcon: React.ComponentType<{ className?: string }>;
  emptyTitle: string;
  emptyDescription: string;
}) {
  const { theme } = useTheme();

  if (loading) {
    return (
      <div className="space-y-2 p-4">
        {[1, 2, 3].map((i) => (
          <div key={i} className="h-10 animate-pulse rounded bg-gray-100 dark:bg-gray-800" />
        ))}
      </div>
    );
  }

  if (!data || data.length === 0) {
    return <EmptyState icon={emptyIcon} title={emptyTitle} description={emptyDescription} />;
  }

  return (
    <div className="overflow-x-auto">
      <table className="w-full">
        <thead>
          <tr className="border-b border-gray-100 dark:border-gray-800">
            {columns.map((col) => (
              <th
                key={String(col.key)}
                className={cn('px-4 py-2 text-left text-xs font-medium uppercase tracking-wide', theme.text_tertiary)}
              >
                {col.label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {data.slice(0, 5).map((row, idx) => (
            <tr key={idx} className="border-b border-gray-50 dark:border-gray-800/50">
              {columns.map((col) => (
                <td key={String(col.key)} className={cn('px-4 py-2.5 text-sm', theme.text_primary)}>
                  {col.render ? col.render(row[col.key], row) : String(row[col.key] ?? '—')}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function DashboardPage() {
  const { theme } = useTheme();
  const navigate = useNavigate();
  const [timeRange, setTimeRange] = useState<TimeRange>(() => createTimeRange('24h'));
  const dateRangeParams = getDateRangeParams(timeRange);
  const rangeKey = `${timeRange.start.getTime()}-${timeRange.end.getTime()}`;
  const bucketSize = getGranularity(timeRange);

  // ==================== Data Fetching ====================

  // Usage overview
  const { data: overview, isLoading: overviewLoading } = useQuery({
    queryKey: ['usage', 'overview', rangeKey],
    queryFn: () => usageApi.getOverview(dateRangeParams),
  });

  // Time-series data
  const { data: timeseriesData, isLoading: timeseriesLoading } = useQuery({
    queryKey: ['usage', 'timeseries', rangeKey, bucketSize],
    queryFn: () => usageApi.getTimeseries({ ...dateRangeParams, bucket_size: bucketSize }),
  });

  // By model
  const { data: byModelData } = useQuery({
    queryKey: ['usage', 'by-model', rangeKey],
    queryFn: () => usageApi.getByModel(dateRangeParams),
  });

  // By route
  const { data: byRouteData } = useQuery({
    queryKey: ['usage', 'by-route', rangeKey],
    queryFn: () => usageApi.getByRoute(dateRangeParams),
  });

  // By API key
  const { data: byApiKeyData } = useQuery({
    queryKey: ['usage', 'by-api-key', rangeKey],
    queryFn: () => usageApi.getByApiKey(dateRangeParams),
  });

  // Resource counts
  const { data: routesData } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
  });

  const { data: providersData } = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
  });

  const { data: keysData } = useQuery({
    queryKey: ['keys'],
    queryFn: () => apiKeysApi.list(),
  });

  // ==================== Derived Data ====================

  const timeseries = timeseriesData?.data ?? [];
  const byModel = byModelData?.items ?? [];
  const byRoute = byRouteData?.items ?? [];
  const byApiKey = byApiKeyData?.items ?? [];

  const activeRoutes = routesData?.data?.filter((r) => r.enabled).length ?? 0;
  const totalRoutes = routesData?.data?.length ?? 0;
  const totalProviders = providersData?.data?.length ?? 0;
  const totalKeys = keysData?.data?.length ?? 0;

  // Prepare pie chart data for token distribution
  const tokenDistribution = useMemo(() => {
    if (!overview) return [];
    return [
      { name: 'Input', value: overview.total_input_tokens, color: COLORS.blue },
      { name: 'Output', value: overview.total_output_tokens, color: COLORS.purple },
    ].filter((d) => d.value > 0);
  }, [overview]);

  // Check if there's any data
  const hasData = overview && overview.total_requests > 0;

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h1 className={cn('text-2xl font-bold', theme.text_primary)}>Analytics Dashboard</h1>
          <p className={cn('mt-1 text-sm', theme.text_secondary)}>
            Comprehensive view of your AI gateway metrics
          </p>
        </div>
        <TimeRangeSelector value={timeRange} onChange={setTimeRange} showPresets={['1h', '6h', '24h', '7d', '30d']} />
      </div>

      {/* Primary Metrics - 8 cards */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4 xl:grid-cols-4">
        <MetricCard
          title="Total Requests"
          value={formatNumber(overview?.total_requests ?? 0)}
          icon={Activity}
          iconColor="text-blue-500"
          iconBg="bg-blue-50 dark:bg-blue-500/10"
          loading={overviewLoading}
          subtitle={hasData ? `${formatNumber(overview?.successful_requests ?? 0)} successful` : undefined}
        />
        <MetricCard
          title="Total Tokens"
          value={formatNumber(overview?.total_tokens ?? 0)}
          icon={Zap}
          iconColor="text-purple-500"
          iconBg="bg-purple-50 dark:bg-purple-500/10"
          loading={overviewLoading}
          subtitle={
            hasData
              ? `${formatNumber(overview?.total_input_tokens ?? 0)} in / ${formatNumber(overview?.total_output_tokens ?? 0)} out`
              : undefined
          }
        />
        <MetricCard
          title="Total Cost"
          value={overview ? formatCost(overview.total_cost) : '$0.00'}
          icon={DollarSign}
          iconColor="text-green-500"
          iconBg="bg-green-50 dark:bg-green-500/10"
          loading={overviewLoading}
        />
        <MetricCard
          title="Success Rate"
          value={hasData ? `${overview?.success_rate.toFixed(1)}%` : '—'}
          icon={CheckCircle}
          iconColor="text-emerald-500"
          iconBg="bg-emerald-50 dark:bg-emerald-500/10"
          loading={overviewLoading}
          subtitle={hasData ? `${formatNumber(overview?.failed_requests ?? 0)} failed` : undefined}
        />
      </div>

      {/* Secondary Metrics - 4 cards */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <MetricCard
          title="Avg Latency"
          value={overview?.avg_latency_ms ? `${Math.round(overview.avg_latency_ms)}ms` : '—'}
          icon={Clock}
          iconColor="text-orange-500"
          iconBg="bg-orange-50 dark:bg-orange-500/10"
          loading={overviewLoading}
        />
        <MetricCard
          title="Failed Requests"
          value={formatNumber(overview?.failed_requests ?? 0)}
          icon={XCircle}
          iconColor="text-red-500"
          iconBg="bg-red-50 dark:bg-red-500/10"
          loading={overviewLoading}
          subtitle={hasData ? `${(100 - (overview?.success_rate ?? 100)).toFixed(1)}% error rate` : undefined}
        />
        <MetricCard
          title="Active Routes"
          value={`${activeRoutes} / ${totalRoutes}`}
          icon={GitBranch}
          iconColor="text-indigo-500"
          iconBg="bg-indigo-50 dark:bg-indigo-500/10"
        />
        <MetricCard
          title="API Keys"
          value={totalKeys}
          icon={Key}
          iconColor="text-amber-500"
          iconBg="bg-amber-50 dark:bg-amber-500/10"
        />
      </div>

      {/* Charts Row 1: Request Volume + Token Distribution */}
      <div className="grid gap-6 lg:grid-cols-3">
        {/* Request Volume Chart */}
        <Card className="lg:col-span-2">
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader title="Request Volume" subtitle="Requests over time" />
          </div>
          <div className="p-5">
            <div className="h-64">
              {timeseriesLoading ? (
                <div className="flex h-full items-center justify-center">
                  <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
                </div>
              ) : timeseries.length > 0 ? (
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={timeseries}>
                    <defs>
                      <linearGradient id="colorRequests" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor={COLORS.primary} stopOpacity={0.2} />
                        <stop offset="95%" stopColor={COLORS.primary} stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid strokeDasharray="3 3" stroke={theme.mode === 'light' ? '#f3f4f6' : '#374151'} vertical={false} />
                    <XAxis
                      dataKey="time_bucket"
                      tickFormatter={(value) => {
                        const date = new Date(value);
                        return bucketSize === 'hour'
                          ? date.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit' })
                          : date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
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
                      labelFormatter={(label) => new Date(label).toLocaleString()}
                      formatter={(value: number) => [formatNumber(value), 'Requests']}
                    />
                    <Area
                      type="monotone"
                      dataKey="request_count"
                      stroke={COLORS.primary}
                      strokeWidth={2}
                      fillOpacity={1}
                      fill="url(#colorRequests)"
                    />
                  </AreaChart>
                </ResponsiveContainer>
              ) : (
                <EmptyState icon={BarChart3} title="No request data" description="Make API requests to see volume trends" />
              )}
            </div>
          </div>
        </Card>

        {/* Token Distribution Pie Chart */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader title="Token Distribution" subtitle="Input vs Output tokens" />
          </div>
          <div className="p-5">
            <div className="h-64">
              {overviewLoading ? (
                <div className="flex h-full items-center justify-center">
                  <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
                </div>
              ) : tokenDistribution.length > 0 ? (
                <ResponsiveContainer width="100%" height="100%">
                  <RechartsPieChart>
                    <Pie
                      data={tokenDistribution}
                      cx="50%"
                      cy="50%"
                      innerRadius={50}
                      outerRadius={80}
                      paddingAngle={2}
                      dataKey="value"
                    >
                      {tokenDistribution.map((entry, index) => (
                        <Cell key={`cell-${index}`} fill={entry.color} />
                      ))}
                    </Pie>
                    <Tooltip
                      formatter={(value: number) => formatNumber(value)}
                      contentStyle={{
                        backgroundColor: theme.mode === 'light' ? '#fff' : '#1f2937',
                        border: 'none',
                        borderRadius: '8px',
                      }}
                    />
                    <Legend />
                  </RechartsPieChart>
                </ResponsiveContainer>
              ) : (
                <EmptyState icon={PieChart} title="No token data" description="Token usage will appear here" />
              )}
            </div>
          </div>
        </Card>
      </div>

      {/* Charts Row 2: Token Usage + Cost Over Time */}
      <div className="grid gap-6 lg:grid-cols-2">
        {/* Token Usage Over Time */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader title="Token Usage" subtitle="Input and output tokens over time" />
          </div>
          <div className="p-5">
            <div className="h-56">
              {timeseriesLoading ? (
                <div className="flex h-full items-center justify-center">
                  <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
                </div>
              ) : timeseries.length > 0 ? (
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={timeseries}>
                    <defs>
                      <linearGradient id="colorInput" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor={COLORS.blue} stopOpacity={0.3} />
                        <stop offset="95%" stopColor={COLORS.blue} stopOpacity={0} />
                      </linearGradient>
                      <linearGradient id="colorOutput" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor={COLORS.purple} stopOpacity={0.3} />
                        <stop offset="95%" stopColor={COLORS.purple} stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid strokeDasharray="3 3" stroke={theme.mode === 'light' ? '#f3f4f6' : '#374151'} vertical={false} />
                    <XAxis
                      dataKey="time_bucket"
                      tickFormatter={(value) => {
                        const date = new Date(value);
                        return bucketSize === 'hour'
                          ? date.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit' })
                          : date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
                      }}
                      tick={{ fill: theme.mode === 'light' ? '#9ca3af' : '#6b7280', fontSize: 10 }}
                      axisLine={false}
                      tickLine={false}
                    />
                    <YAxis
                      tick={{ fill: theme.mode === 'light' ? '#9ca3af' : '#6b7280', fontSize: 10 }}
                      axisLine={false}
                      tickLine={false}
                      tickFormatter={(value) => formatNumber(value)}
                    />
                    <Tooltip
                      contentStyle={{
                        backgroundColor: theme.mode === 'light' ? '#fff' : '#1f2937',
                        border: 'none',
                        borderRadius: '8px',
                      }}
                      formatter={(value: number, name: string) => [formatNumber(value), name === 'input_tokens' ? 'Input' : 'Output']}
                    />
                    <Area type="monotone" dataKey="input_tokens" stroke={COLORS.blue} fillOpacity={1} fill="url(#colorInput)" />
                    <Area type="monotone" dataKey="output_tokens" stroke={COLORS.purple} fillOpacity={1} fill="url(#colorOutput)" />
                  </AreaChart>
                </ResponsiveContainer>
              ) : (
                <EmptyState icon={Zap} title="No token data" description="Token usage trends will appear here" />
              )}
            </div>
          </div>
        </Card>

        {/* Cost Over Time */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader title="Cost Over Time" subtitle="Spending trends" />
          </div>
          <div className="p-5">
            <div className="h-56">
              {timeseriesLoading ? (
                <div className="flex h-full items-center justify-center">
                  <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
                </div>
              ) : timeseries.length > 0 ? (
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart data={timeseries}>
                    <CartesianGrid strokeDasharray="3 3" stroke={theme.mode === 'light' ? '#f3f4f6' : '#374151'} vertical={false} />
                    <XAxis
                      dataKey="time_bucket"
                      tickFormatter={(value) => {
                        const date = new Date(value);
                        return bucketSize === 'hour'
                          ? date.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit' })
                          : date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
                      }}
                      tick={{ fill: theme.mode === 'light' ? '#9ca3af' : '#6b7280', fontSize: 10 }}
                      axisLine={false}
                      tickLine={false}
                    />
                    <YAxis
                      tick={{ fill: theme.mode === 'light' ? '#9ca3af' : '#6b7280', fontSize: 10 }}
                      axisLine={false}
                      tickLine={false}
                      tickFormatter={(value) => formatCost(value)}
                    />
                    <Tooltip
                      contentStyle={{
                        backgroundColor: theme.mode === 'light' ? '#fff' : '#1f2937',
                        border: 'none',
                        borderRadius: '8px',
                      }}
                      formatter={(value: number) => [formatCost(value), 'Cost']}
                    />
                    <Line type="monotone" dataKey="total_cost" stroke={COLORS.success} strokeWidth={2} dot={false} />
                  </LineChart>
                </ResponsiveContainer>
              ) : (
                <EmptyState icon={DollarSign} title="No cost data" description="Cost trends will appear here" />
              )}
            </div>
          </div>
        </Card>
      </div>

      {/* Breakdown Tables Row */}
      <div className="grid gap-6 lg:grid-cols-3">
        {/* Top Models */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader title="Top Models" subtitle="By request count" />
          </div>
          <BreakdownTable
            data={byModel}
            columns={[
              {
                key: 'model' as const,
                label: 'Model',
                render: (v: string | number | null) => (
                  <span className="font-mono text-xs">{String(v).length > 20 ? String(v).slice(0, 20) + '...' : String(v)}</span>
                ),
              },
              { key: 'request_count' as const, label: 'Requests', render: (v: number) => formatNumber(v) },
              { key: 'total_cost_formatted' as const, label: 'Cost', render: (v: string) => v ?? '—' },
            ]}
            emptyIcon={Cpu}
            emptyTitle="No model data"
            emptyDescription="Model usage will appear here"
          />
        </Card>

        {/* Top Routes */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader
              title="Top Routes"
              subtitle="By request count"
              action={
                <button
                  onClick={() => navigate('/gateway?tab=routes')}
                  className="text-xs font-medium text-primary-600 hover:text-primary-700"
                >
                  View all
                </button>
              }
            />
          </div>
          <BreakdownTable
            data={byRoute}
            columns={[
              {
                key: 'route_id' as const,
                label: 'Route',
                render: (v: string) => (
                  <span className="font-mono text-xs">{v.length > 15 ? v.slice(0, 15) + '...' : v}</span>
                ),
              },
              { key: 'request_count' as const, label: 'Requests', render: (v: number) => formatNumber(v) },
              { key: 'total_cost_formatted' as const, label: 'Cost', render: (v: string) => v ?? '—' },
            ]}
            emptyIcon={GitBranch}
            emptyTitle="No route data"
            emptyDescription="Route usage will appear here"
          />
        </Card>

        {/* Top API Keys */}
        <Card>
          <div className="border-b border-gray-100 px-5 py-4 dark:border-gray-800">
            <SectionHeader
              title="Top API Keys"
              subtitle="By request count"
              action={
                <button
                  onClick={() => navigate('/gateway?tab=api-keys')}
                  className="text-xs font-medium text-primary-600 hover:text-primary-700"
                >
                  View all
                </button>
              }
            />
          </div>
          <BreakdownTable
            data={byApiKey}
            columns={[
              {
                key: 'api_key_id' as const,
                label: 'API Key',
                render: (v: string) => (
                  <span className="font-mono text-xs">{v.length > 15 ? v.slice(0, 15) + '...' : v}</span>
                ),
              },
              { key: 'request_count' as const, label: 'Requests', render: (v: number) => formatNumber(v) },
              { key: 'total_cost_formatted' as const, label: 'Cost', render: (v: string) => v ?? '—' },
            ]}
            emptyIcon={Key}
            emptyTitle="No API key data"
            emptyDescription="API key usage will appear here"
          />
        </Card>
      </div>

      {/* Quick Links */}
      <div className="grid gap-4 sm:grid-cols-3">
        <button
          onClick={() => navigate('/gateway?tab=routes')}
          className={cn(
            'flex items-center gap-4 rounded-xl border p-4 text-left transition-all hover:shadow-sm',
            theme.border_base,
            theme.mode === 'light' ? 'bg-white hover:bg-gray-50' : 'bg-gray-900 hover:bg-gray-800'
          )}
        >
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-indigo-50 dark:bg-indigo-500/10">
            <GitBranch className="h-5 w-5 text-indigo-500" />
          </div>
          <div className="flex-1">
            <p className={cn('font-medium', theme.text_primary)}>Manage Routes</p>
            <p className={cn('text-sm', theme.text_tertiary)}>{totalRoutes} total routes</p>
          </div>
          <ArrowRight className={cn('h-5 w-5', theme.text_tertiary)} />
        </button>

        <button
          onClick={() => navigate('/gateway?tab=providers')}
          className={cn(
            'flex items-center gap-4 rounded-xl border p-4 text-left transition-all hover:shadow-sm',
            theme.border_base,
            theme.mode === 'light' ? 'bg-white hover:bg-gray-50' : 'bg-gray-900 hover:bg-gray-800'
          )}
        >
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-cyan-50 dark:bg-cyan-500/10">
            <Cpu className="h-5 w-5 text-cyan-500" />
          </div>
          <div className="flex-1">
            <p className={cn('font-medium', theme.text_primary)}>Manage Providers</p>
            <p className={cn('text-sm', theme.text_tertiary)}>{totalProviders} providers</p>
          </div>
          <ArrowRight className={cn('h-5 w-5', theme.text_tertiary)} />
        </button>

        <button
          onClick={() => navigate('/logs')}
          className={cn(
            'flex items-center gap-4 rounded-xl border p-4 text-left transition-all hover:shadow-sm',
            theme.border_base,
            theme.mode === 'light' ? 'bg-white hover:bg-gray-50' : 'bg-gray-900 hover:bg-gray-800'
          )}
        >
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-purple-50 dark:bg-purple-500/10">
            <Layers className="h-5 w-5 text-purple-500" />
          </div>
          <div className="flex-1">
            <p className={cn('font-medium', theme.text_primary)}>View Logs</p>
            <p className={cn('text-sm', theme.text_tertiary)}>Request & response logs</p>
          </div>
          <ArrowRight className={cn('h-5 w-5', theme.text_tertiary)} />
        </button>
      </div>
    </div>
  );
}
