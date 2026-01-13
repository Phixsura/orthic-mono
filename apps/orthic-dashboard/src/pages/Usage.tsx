import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { usageApi } from '@/api/console';
import { Card, CardHeader, Button } from '@/components/ui';
import { formatNumber } from '@/lib/utils';
import { Download, FlaskConical } from 'lucide-react';
import {
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  BarChart,
  Bar,
  PieChart,
  Pie,
  Cell,
  Legend,
} from 'recharts';

const COLORS = ['#0ea5e9', '#22c55e', '#f59e0b', '#ef4444', '#8b5cf6', '#ec4899'];

type TimeRange = '7d' | '30d' | '90d';
type BucketSize = 'hour' | 'day' | 'week';

// Format cost from micro-cents to dollars
function formatCost(microCents: number): string {
  const dollars = microCents / 100_000_000;
  if (dollars >= 1000) return `$${(dollars / 1000).toFixed(1)}K`;
  if (dollars >= 1) return `$${dollars.toFixed(2)}`;
  if (dollars >= 0.01) return `$${dollars.toFixed(3)}`;
  return `$${dollars.toFixed(4)}`;
}

export function UsagePage() {
  const [timeRange, setTimeRange] = useState<TimeRange>('30d');
  const [bucketSize, setBucketSize] = useState<BucketSize>('day');
  const [includeSynthetic, setIncludeSynthetic] = useState(false);

  // Common query params
  const queryParams = { include_synthetic: includeSynthetic };

  // Fetch usage overview
  const { data: overview, isLoading: overviewLoading } = useQuery({
    queryKey: ['usage', 'overview', timeRange, includeSynthetic],
    queryFn: () => usageApi.getOverview(queryParams),
  });

  // Fetch timeseries data
  const { data: timeseriesData, isLoading: timeseriesLoading } = useQuery({
    queryKey: ['usage', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
  });
  const timeseries = timeseriesData?.data ?? [];

  // Fetch by model data
  const { data: byModelData, isLoading: modelLoading } = useQuery({
    queryKey: ['usage', 'by-model', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByModel(queryParams),
  });
  const byModel = byModelData?.items ?? [];

  // Fetch by API key data
  const { data: byApiKeyData } = useQuery({
    queryKey: ['usage', 'by-api-key', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByApiKey(queryParams),
  });
  const byApiKey = byApiKeyData?.items ?? [];

  const stats = [
    {
      name: 'Total Requests',
      value: overview ? formatNumber(overview.total_requests) : '—',
      subtitle: overview ? `${formatNumber(overview.successful_requests)} successful` : undefined,
    },
    {
      name: 'Total Tokens',
      value: overview ? formatNumber(overview.total_tokens) : '—',
      subtitle: overview
        ? `${formatNumber(overview.total_input_tokens)} in / ${formatNumber(overview.total_output_tokens)} out`
        : undefined,
    },
    {
      name: 'Total Cost',
      value: overview ? formatCost(overview.total_cost) : '—',
    },
    {
      name: 'Avg Latency',
      value: overview?.avg_latency_ms ? `${Math.round(overview.avg_latency_ms)}ms` : '—',
    },
  ];

  return (
    <div className="space-y-6">
      {/* Header with filters */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-2">
          <div className="flex rounded-lg border border-gray-200 dark:border-gray-700">
            {(['7d', '30d', '90d'] as TimeRange[]).map((range) => (
              <button
                key={range}
                onClick={() => setTimeRange(range)}
                className={`px-4 py-2 text-sm font-medium transition-colors ${
                  timeRange === range
                    ? 'bg-primary-50 text-primary-600 dark:bg-primary-900/20 dark:text-primary-400'
                    : 'text-gray-500 hover:text-gray-700 dark:text-gray-400'
                } ${range === '7d' ? 'rounded-l-lg' : ''} ${range === '90d' ? 'rounded-r-lg' : ''}`}
              >
                {range === '7d' ? '7 Days' : range === '30d' ? '30 Days' : '90 Days'}
              </button>
            ))}
          </div>
          <div className="flex rounded-lg border border-gray-200 dark:border-gray-700">
            {(['hour', 'day', 'week'] as BucketSize[]).map((g) => (
              <button
                key={g}
                onClick={() => setBucketSize(g)}
                className={`px-3 py-2 text-sm font-medium transition-colors ${
                  bucketSize === g
                    ? 'bg-primary-50 text-primary-600 dark:bg-primary-900/20 dark:text-primary-400'
                    : 'text-gray-500 hover:text-gray-700 dark:text-gray-400'
                } ${g === 'hour' ? 'rounded-l-lg' : ''} ${g === 'week' ? 'rounded-r-lg' : ''}`}
              >
                {g.charAt(0).toUpperCase() + g.slice(1)}
              </button>
            ))}
          </div>
        </div>
        <div className="flex items-center gap-3">
          <button
            onClick={() => setIncludeSynthetic(!includeSynthetic)}
            className={`flex items-center gap-2 rounded-lg border px-3 py-2 text-sm font-medium transition-colors ${
              includeSynthetic
                ? 'border-amber-500 bg-amber-50 text-amber-700 dark:border-amber-400 dark:bg-amber-900/20 dark:text-amber-400'
                : 'border-gray-200 text-gray-500 hover:border-gray-300 dark:border-gray-700 dark:text-gray-400'
            }`}
            title={includeSynthetic ? 'Showing synthetic traffic' : 'Synthetic traffic hidden'}
          >
            <FlaskConical className="h-4 w-4" />
            {includeSynthetic ? 'Synthetic' : 'Real only'}
          </button>
          <Button variant="secondary" icon={<Download className="h-4 w-4" />}>
            Export CSV
          </Button>
        </div>
      </div>

      {/* Stats Grid */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {stats.map((stat) => (
          <Card key={stat.name}>
            <div>
              <p className="text-sm font-medium text-gray-500 dark:text-gray-400">{stat.name}</p>
              <p className="mt-1 text-2xl font-semibold text-gray-900 dark:text-white">
                {overviewLoading ? (
                  <span className="inline-block h-8 w-24 animate-pulse rounded bg-gray-200 dark:bg-gray-700" />
                ) : (
                  stat.value
                )}
              </p>
              {stat.subtitle && (
                <p className="mt-1 text-xs text-gray-500 dark:text-gray-400">{stat.subtitle}</p>
              )}
            </div>
          </Card>
        ))}
      </div>

      {/* Main Charts */}
      <div className="grid gap-6 lg:grid-cols-3">
        {/* Requests Over Time */}
        <Card className="lg:col-span-2">
          <CardHeader title="Requests Over Time" />
          <div className="mt-4 h-80">
            {timeseriesLoading ? (
              <div className="flex h-full items-center justify-center">
                <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
              </div>
            ) : timeseries.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart data={timeseries}>
                  <defs>
                    <linearGradient id="colorReqs" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="5%" stopColor="#0ea5e9" stopOpacity={0.3} />
                      <stop offset="95%" stopColor="#0ea5e9" stopOpacity={0} />
                    </linearGradient>
                  </defs>
                  <CartesianGrid strokeDasharray="3 3" stroke="#e5e7eb" />
                  <XAxis
                    dataKey="time_bucket"
                    tickFormatter={(value) =>
                      new Date(value).toLocaleDateString('zh-CN', { month: 'short', day: 'numeric', timeZone: 'Asia/Shanghai' })
                    }
                    tick={{ fill: '#6b7280', fontSize: 12 }}
                  />
                  <YAxis tick={{ fill: '#6b7280', fontSize: 12 }} />
                  <Tooltip
                    contentStyle={{
                      backgroundColor: '#fff',
                      border: '1px solid #e5e7eb',
                      borderRadius: '8px',
                    }}
                    labelFormatter={(value) => new Date(value).toLocaleString('zh-CN', { timeZone: 'Asia/Shanghai' })}
                  />
                  <Area
                    type="monotone"
                    dataKey="request_count"
                    stroke="#0ea5e9"
                    strokeWidth={2}
                    fillOpacity={1}
                    fill="url(#colorReqs)"
                  />
                </AreaChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full flex-col items-center justify-center text-gray-500">
                <p>No data available</p>
              </div>
            )}
          </div>
        </Card>

        {/* Usage by Model */}
        <Card>
          <CardHeader title="Usage by Model" />
          <div className="mt-4 h-80">
            {modelLoading ? (
              <div className="flex h-full items-center justify-center">
                <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
              </div>
            ) : byModel.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <PieChart>
                  <Pie
                    data={byModel}
                    cx="50%"
                    cy="50%"
                    innerRadius={60}
                    outerRadius={100}
                    paddingAngle={2}
                    dataKey="total_tokens"
                    nameKey="model"
                  >
                    {byModel.map((_, index) => (
                      <Cell key={`cell-${index}`} fill={COLORS[index % COLORS.length]} />
                    ))}
                  </Pie>
                  <Tooltip formatter={(value: number) => formatNumber(value)} />
                </PieChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full flex-col items-center justify-center text-gray-500">
                <p>No data available</p>
              </div>
            )}
          </div>
          {/* Legend */}
          {byModel.length > 0 && (
            <div className="mt-4 space-y-2">
              {byModel.slice(0, 5).map((item, index) => (
                <div key={item.model} className="flex items-center justify-between text-sm">
                  <div className="flex items-center gap-2">
                    <div
                      className="h-3 w-3 rounded-full"
                      style={{ backgroundColor: COLORS[index % COLORS.length] }}
                    />
                    <span className="max-w-[120px] truncate text-gray-600 dark:text-gray-400">
                      {item.model}
                    </span>
                  </div>
                  <span className="font-medium text-gray-900 dark:text-white">
                    {formatNumber(item.total_tokens)}
                  </span>
                </div>
              ))}
            </div>
          )}
        </Card>
      </div>

      {/* Token Usage Chart */}
      <Card>
        <CardHeader title="Token Usage" description="Input vs output tokens over time" />
        <div className="mt-4 h-64">
          {timeseriesLoading ? (
            <div className="flex h-full items-center justify-center">
              <div className="h-8 w-8 animate-spin rounded-full border-4 border-primary-200 border-t-primary-600" />
            </div>
          ) : timeseries.length > 0 ? (
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={timeseries}>
                <CartesianGrid strokeDasharray="3 3" stroke="#e5e7eb" />
                <XAxis
                  dataKey="time_bucket"
                  tickFormatter={(value) =>
                    new Date(value).toLocaleDateString('zh-CN', { month: 'short', day: 'numeric', timeZone: 'Asia/Shanghai' })
                  }
                  tick={{ fill: '#6b7280', fontSize: 12 }}
                />
                <YAxis tick={{ fill: '#6b7280', fontSize: 12 }} />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#fff',
                    border: '1px solid #e5e7eb',
                    borderRadius: '8px',
                  }}
                  formatter={(value: number) => formatNumber(value)}
                />
                <Legend />
                <Bar dataKey="input_tokens" name="Input Tokens" fill="#0ea5e9" radius={[4, 4, 0, 0]} />
                <Bar dataKey="output_tokens" name="Output Tokens" fill="#22c55e" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full flex-col items-center justify-center text-gray-500">
              <p>No data available</p>
            </div>
          )}
        </div>
      </Card>

      {/* Usage by API Key */}
      {byApiKey.length > 0 && (
        <Card>
          <CardHeader title="Usage by API Key" />
          <div className="mt-4 overflow-x-auto">
            <table className="w-full">
              <thead>
                <tr className="border-b border-gray-200 dark:border-gray-700">
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase tracking-wider text-gray-500">
                    API Key
                  </th>
                  <th className="px-4 py-3 text-right text-xs font-medium uppercase tracking-wider text-gray-500">
                    Requests
                  </th>
                  <th className="px-4 py-3 text-right text-xs font-medium uppercase tracking-wider text-gray-500">
                    Tokens
                  </th>
                  <th className="px-4 py-3 text-right text-xs font-medium uppercase tracking-wider text-gray-500">
                    Cost
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-gray-200 dark:divide-gray-700">
                {byApiKey.map((item) => (
                  <tr key={item.api_key_id}>
                    <td className="px-4 py-3">
                      <code className="rounded bg-gray-100 px-2 py-1 text-sm dark:bg-gray-700">
                        {item.api_key_id.slice(0, 12)}...
                      </code>
                    </td>
                    <td className="px-4 py-3 text-right text-sm text-gray-600 dark:text-gray-400">
                      {formatNumber(item.request_count)}
                    </td>
                    <td className="px-4 py-3 text-right text-sm text-gray-600 dark:text-gray-400">
                      {formatNumber(item.total_tokens)}
                    </td>
                    <td className="px-4 py-3 text-right text-sm font-medium text-gray-900 dark:text-white">
                      {item.total_cost_formatted}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
      )}
    </div>
  );
}
