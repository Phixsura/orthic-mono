/**
 * KeysTab - API Key usage monitoring dashboard
 *
 * Displays metrics about API key usage:
 * - Active keys count
 * - Total requests by key
 * - Total tokens by key
 * - Error rates by key
 * - Usage trends and detailed breakdown
 */

import { useState, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import {
  LineChart, Line, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, Legend,
  PieChart, Pie, Cell,
} from 'recharts';
import {
  Key, Activity, Zap, AlertTriangle, Search,
  ChevronDown, ChevronRight, TrendingUp, TrendingDown, Minus,
  CheckCircle,
} from 'lucide-react';
import { apiKeysApi, usageApi } from '@/api/console';
import { cn } from '@/lib/utils';
import { DemoMetrics } from '@/hooks/useDemoMetrics';

// --- Types ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';

interface KeysTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}

interface KeyMetrics {
  api_key_id: string;
  api_key_name: string;
  request_count: number;
  total_tokens: number;
  input_tokens: number;
  output_tokens: number;
  error_count: number;
  success_rate: number;
  total_cost_micro_cents: number;
  avg_latency_ms: number;
  trend: number[];
  change_pct: number | null;
}

// --- Utility Functions ---

function getDateRange(timeRange: TimeRange, customStart?: Date, customEnd?: Date): { start_date: string; end_date: string } {
  if (timeRange === 'custom' && customStart && customEnd) {
    return { start_date: customStart.toISOString(), end_date: customEnd.toISOString() };
  }
  const end = new Date();
  const start = new Date();
  switch (timeRange) {
    case '15m': start.setMinutes(start.getMinutes() - 15); break;
    case '1h': start.setHours(start.getHours() - 1); break;
    case '6h': start.setHours(start.getHours() - 6); break;
    case '24h': start.setHours(start.getHours() - 24); break;
    case '7d': start.setDate(start.getDate() - 7); break;
    case '30d': start.setDate(start.getDate() - 30); break;
  }
  return { start_date: start.toISOString(), end_date: end.toISOString() };
}

function formatCompactNumber(n: number): string {
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(1)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toFixed(0);
}

function microCentsToDollars(microCents: number): number {
  return microCents / 100_000_000;
}

function formatDollars(dollars: number): string {
  if (dollars >= 1000) return `$${(dollars / 1000).toFixed(2)}K`;
  if (dollars >= 1) return `$${dollars.toFixed(2)}`;
  if (dollars >= 0.01) return `$${dollars.toFixed(4)}`;
  return `$${dollars.toFixed(6)}`;
}

function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`;
}

// --- Constants ---

const PIE_COLORS = ['#6366F1', '#10B981', '#F59E0B', '#EF4444', '#8B5CF6', '#EC4899', '#06B6D4', '#64748B'];

const tooltipStyle = {
  backgroundColor: '#fff',
  border: '1px solid #e2e8f0',
  borderRadius: '8px',
  boxShadow: '0 4px 6px -1px rgb(0 0 0 / 0.1)',
  fontSize: '12px',
  padding: '8px 12px',
};

// --- Sub Components ---

function MetricCard({
  title,
  value,
  subtitle,
  icon: Icon,
  trend,
  trendLabel,
  loading = false,
  variant = 'default',
}: {
  title: string;
  value: string | number;
  subtitle?: string;
  icon: React.ElementType;
  trend?: 'up' | 'down' | 'neutral';
  trendLabel?: string;
  loading?: boolean;
  variant?: 'default' | 'success' | 'error' | 'warning';
}) {
  const variantStyles = {
    default: 'text-slate-900',
    success: 'text-emerald-600',
    error: 'text-rose-600',
    warning: 'text-amber-600',
  };

  const TrendIcon = trend === 'up' ? TrendingUp : trend === 'down' ? TrendingDown : Minus;

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow">
      <div className="flex items-center justify-between mb-2">
        <div className="flex items-center gap-2 text-slate-500 text-xs">
          <Icon className="w-4 h-4" />
          <span>{title}</span>
        </div>
        {trend && (
          <div className={cn(
            "flex items-center gap-1 text-xs",
            trend === 'up' ? 'text-emerald-600' : trend === 'down' ? 'text-rose-600' : 'text-slate-500'
          )}>
            <TrendIcon className="w-3 h-3" />
            {trendLabel && <span>{trendLabel}</span>}
          </div>
        )}
      </div>
      {loading ? (
        <div className="h-8 w-24 bg-slate-200 rounded animate-pulse" />
      ) : (
        <div className={cn("text-2xl font-bold", variantStyles[variant])}>
          {value}
        </div>
      )}
      {subtitle && (
        <div className="text-xs text-slate-500 mt-1">{subtitle}</div>
      )}
    </div>
  );
}

function CollapsibleSection({
  title,
  icon: Icon,
  children,
  defaultOpen = true,
}: {
  title: string;
  icon: React.ElementType;
  children: React.ReactNode;
  defaultOpen?: boolean;
}) {
  const [isOpen, setIsOpen] = useState(defaultOpen);

  return (
    <div className="border border-slate-200 rounded-xl bg-white shadow-sm overflow-hidden">
      <button
        onClick={() => setIsOpen(!isOpen)}
        className="w-full flex items-center justify-between px-4 py-3 bg-slate-50 hover:bg-slate-100 transition-colors"
      >
        <div className="flex items-center gap-2">
          <Icon className="w-4 h-4 text-slate-500" />
          <span className="font-semibold text-slate-700">{title}</span>
        </div>
        {isOpen ? (
          <ChevronDown className="w-4 h-4 text-slate-400" />
        ) : (
          <ChevronRight className="w-4 h-4 text-slate-400" />
        )}
      </button>
      {isOpen && <div className="p-4">{children}</div>}
    </div>
  );
}

function ChartCard({
  title,
  subtitle,
  children,
  height = 280,
  loading = false,
}: {
  title: string;
  subtitle?: string;
  children: React.ReactNode;
  height?: number;
  loading?: boolean;
}) {
  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow">
      <div className="mb-3">
        <h4 className="text-sm font-semibold text-slate-700">{title}</h4>
        {subtitle && <p className="text-xs text-slate-500 mt-0.5">{subtitle}</p>}
      </div>
      {loading ? (
        <div className="animate-pulse" style={{ height }}>
          <div className="h-full bg-slate-100 rounded" />
        </div>
      ) : (
        <div style={{ height }}>{children}</div>
      )}
    </div>
  );
}

// --- Main Component ---

export function KeysTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo = false,
  demoData: _demoData,
}: KeysTabProps) {
  const { t } = useTranslation();
  const [searchQuery, setSearchQuery] = useState('');

  // Suppress unused variable warning
  void _demoData;

  // Date range
  const dateRange = useMemo(
    () => getDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch API keys list
  const { data: keysListData, isLoading: keysListLoading } = useQuery({
    queryKey: ['apiKeys', 'list'],
    queryFn: () => apiKeysApi.list(),
    enabled: !isDemo,
  });

  // Fetch usage by key
  const { data: usageByKeyData, isLoading: usageLoading } = useQuery({
    queryKey: ['metrics', 'byKey', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByApiKey(queryParams),
    enabled: !isDemo,
  });

  // Process data
  const keysList = keysListData?.data ?? [];
  const usageByKey = usageByKeyData?.items ?? [];

  // Map usage to key metrics
  const keyMetrics: KeyMetrics[] = useMemo(() => {
    const metricsMap = new Map<string, KeyMetrics>();

    // Initialize from keys list
    keysList.forEach((key) => {
      metricsMap.set(key.id, {
        api_key_id: key.id,
        api_key_name: key.name || 'Unnamed Key',
        request_count: 0,
        total_tokens: 0,
        input_tokens: 0,
        output_tokens: 0,
        error_count: 0,
        success_rate: 100,
        total_cost_micro_cents: 0,
        avg_latency_ms: 0,
        trend: [],
        change_pct: 0,
      });
    });

    // Aggregate usage data
    usageByKey.forEach((usage: { api_key_id: string; request_count?: number; input_tokens?: number; output_tokens?: number; total_cost?: number }) => {
      const existing = metricsMap.get(usage.api_key_id);
      if (existing) {
        existing.request_count += usage.request_count ?? 0;
        existing.total_tokens += (usage.input_tokens ?? 0) + (usage.output_tokens ?? 0);
        existing.input_tokens += usage.input_tokens ?? 0;
        existing.output_tokens += usage.output_tokens ?? 0;
        existing.total_cost_micro_cents += usage.total_cost ?? 0;
      }
    });

    // Calculate success rates
    metricsMap.forEach((metric) => {
      if (metric.request_count > 0) {
        metric.success_rate = ((metric.request_count - metric.error_count) / metric.request_count) * 100;
      }
      // Trend and change_pct not available from API
    });

    return Array.from(metricsMap.values()).sort((a, b) => b.request_count - a.request_count);
  }, [keysList, usageByKey]);

  // Filter keys by search
  const filteredKeys = useMemo(() => {
    if (!searchQuery) return keyMetrics;
    const query = searchQuery.toLowerCase();
    return keyMetrics.filter(
      (k) => k.api_key_name.toLowerCase().includes(query) || k.api_key_id.toLowerCase().includes(query)
    );
  }, [keyMetrics, searchQuery]);

  // Summary stats
  const summary = useMemo(() => {
    const activeKeys = keyMetrics.filter((k) => k.request_count > 0).length;
    const totalRequests = keyMetrics.reduce((sum, k) => sum + k.request_count, 0);
    const totalTokens = keyMetrics.reduce((sum, k) => sum + k.total_tokens, 0);
    const totalErrors = keyMetrics.reduce((sum, k) => sum + k.error_count, 0);
    const totalCost = keyMetrics.reduce((sum, k) => sum + k.total_cost_micro_cents, 0);
    const avgSuccessRate = keyMetrics.length > 0
      ? keyMetrics.reduce((sum, k) => sum + k.success_rate, 0) / keyMetrics.length
      : 100;

    return {
      activeKeys,
      totalKeys: keysList.length,
      totalRequests,
      totalTokens,
      totalErrors,
      totalCost: microCentsToDollars(totalCost),
      avgSuccessRate,
    };
  }, [keyMetrics, keysList]);

  // Pie chart data - top 5 keys by requests
  const pieData = useMemo(() => {
    const top5 = filteredKeys.slice(0, 5);
    const othersRequests = filteredKeys.slice(5).reduce((sum, k) => sum + k.request_count, 0);
    const data = top5.map((k) => ({
      name: k.api_key_name,
      value: k.request_count,
    }));
    if (othersRequests > 0) {
      data.push({ name: 'Others', value: othersRequests });
    }
    return data;
  }, [filteredKeys]);

  // Token usage pie chart
  const tokenPieData = useMemo(() => {
    const top5 = filteredKeys.slice(0, 5);
    const othersTokens = filteredKeys.slice(5).reduce((sum, k) => sum + k.total_tokens, 0);
    const data = top5.map((k) => ({
      name: k.api_key_name,
      value: k.total_tokens,
    }));
    if (othersTokens > 0) {
      data.push({ name: 'Others', value: othersTokens });
    }
    return data;
  }, [filteredKeys]);

  // Trend data for top keys
  const trendData = useMemo(() => {
    const days = ['Day 1', 'Day 2', 'Day 3', 'Day 4', 'Day 5', 'Day 6', 'Day 7'];
    const top5 = filteredKeys.slice(0, 5);
    return days.map((day, idx) => {
      const data: Record<string, string | number> = { day };
      top5.forEach((k) => {
        data[k.api_key_name] = k.trend[idx] || 0;
      });
      return data;
    });
  }, [filteredKeys]);

  const loading = keysListLoading || usageLoading;
  const chartLoading = usageLoading && !isDemo;

  return (
    <div className="space-y-6 animate-in fade-in duration-300">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-xl font-bold text-slate-900">{t('metrics.apiKeysTab', 'API Keys')}</h2>
          <p className="text-sm text-slate-500">{t('metrics.keysDescription', 'Monitor API key usage and performance')}</p>
        </div>
        <div className="relative">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 w-4 h-4" />
          <input
            type="text"
            placeholder={t('metrics.searchKeys', 'Search keys...')}
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            className="pl-9 pr-4 py-2 border border-slate-300 rounded-lg text-sm focus:ring-2 focus:ring-indigo-500 outline-none w-64"
          />
        </div>
      </div>

      {/* Summary Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-4">
        <MetricCard
          title={t('metrics.activeKeys', 'Active Keys')}
          value={summary.activeKeys}
          subtitle={t('metrics.keys.ofTotal', 'of {{total}} total', { total: summary.totalKeys })}
          icon={Key}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.totalRequests', 'Total Requests')}
          value={formatCompactNumber(summary.totalRequests)}
          icon={Activity}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.totalTokens', 'Total Tokens')}
          value={formatCompactNumber(summary.totalTokens)}
          icon={Zap}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.totalErrors', 'Total Errors')}
          value={formatCompactNumber(summary.totalErrors)}
          icon={AlertTriangle}
          variant={summary.totalErrors > 0 ? 'error' : 'default'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.avgSuccessRate', 'Avg Success Rate')}
          value={formatPercent(summary.avgSuccessRate)}
          icon={CheckCircle}
          variant={summary.avgSuccessRate >= 99 ? 'success' : summary.avgSuccessRate >= 95 ? 'warning' : 'error'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.totalCost', 'Total Cost')}
          value={formatDollars(summary.totalCost)}
          icon={Zap}
          loading={loading}
        />
      </div>

      {/* Request Trends */}
      <CollapsibleSection title={t('metrics.requestTrends', 'Request Trends')} icon={Activity}>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard
            title={t('metrics.requestsByKey', 'Requests by Key (Top 5)')}
            loading={chartLoading}
          >
            {filteredKeys.some((k) => k.trend.length > 0) ? (
              <ResponsiveContainer width="100%" height="100%">
                <LineChart data={trendData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                  <XAxis dataKey="day" tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                  <YAxis tickFormatter={formatCompactNumber} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={50} />
                  <RechartsTooltip contentStyle={tooltipStyle} />
                  <Legend wrapperStyle={{ fontSize: '12px' }} />
                  {filteredKeys.slice(0, 5).map((k, idx) => (
                    <Line
                      key={k.api_key_id}
                      type="monotone"
                      dataKey={k.api_key_name}
                      stroke={PIE_COLORS[idx]}
                      strokeWidth={2}
                      dot={false}
                    />
                  ))}
                </LineChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex items-center justify-center h-full text-sm text-slate-400">
                {t('metrics.keys.noTrendData', 'Trend data not available')}
              </div>
            )}
          </ChartCard>

          <ChartCard
            title={t('metrics.requestDistribution', 'Request Distribution')}
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <PieChart>
                <Pie
                  data={pieData}
                  dataKey="value"
                  nameKey="name"
                  cx="50%"
                  cy="50%"
                  outerRadius={100}
                  label={({ name, percent }) => `${name}: ${(percent * 100).toFixed(0)}%`}
                  labelLine={false}
                >
                  {pieData.map((_, idx) => (
                    <Cell key={`cell-${idx}`} fill={PIE_COLORS[idx % PIE_COLORS.length]} />
                  ))}
                </Pie>
                <RechartsTooltip contentStyle={tooltipStyle} />
              </PieChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>
      </CollapsibleSection>

      {/* Token Usage */}
      <CollapsibleSection title={t('metrics.tokenUsage', 'Token Usage')} icon={Zap}>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard
            title={t('metrics.tokensByKey', 'Tokens by Key')}
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <PieChart>
                <Pie
                  data={tokenPieData}
                  dataKey="value"
                  nameKey="name"
                  cx="50%"
                  cy="50%"
                  outerRadius={100}
                  label={({ name, percent }) => `${name}: ${(percent * 100).toFixed(0)}%`}
                  labelLine={false}
                >
                  {tokenPieData.map((_, idx) => (
                    <Cell key={`cell-${idx}`} fill={PIE_COLORS[idx % PIE_COLORS.length]} />
                  ))}
                </Pie>
                <RechartsTooltip contentStyle={tooltipStyle} />
              </PieChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* Top keys table */}
          <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
            <div className="px-4 py-3 bg-slate-50 border-b border-slate-200">
              <h4 className="text-sm font-semibold text-slate-700">{t('metrics.topKeys', 'Top Keys by Usage')}</h4>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <thead className="bg-slate-50 text-slate-500">
                  <tr>
                    <th className="px-4 py-2 text-left font-medium">{t('metrics.keys.keyColumn', 'Key')}</th>
                    <th className="px-4 py-2 text-right font-medium">{t('metrics.keys.requestsColumn', 'Requests')}</th>
                    <th className="px-4 py-2 text-right font-medium">{t('metrics.keys.tokensColumn', 'Tokens')}</th>
                    <th className="px-4 py-2 text-right font-medium">{t('metrics.keys.successColumn', 'Success')}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {filteredKeys.slice(0, 10).map((key) => (
                    <tr key={key.api_key_id} className="hover:bg-slate-50">
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-2">
                          <Key className="w-4 h-4 text-amber-500" />
                          <span className="font-medium text-slate-900">{key.api_key_name}</span>
                        </div>
                      </td>
                      <td className="px-4 py-3 text-right font-mono text-slate-700">
                        {formatCompactNumber(key.request_count)}
                      </td>
                      <td className="px-4 py-3 text-right font-mono text-slate-700">
                        {formatCompactNumber(key.total_tokens)}
                      </td>
                      <td className="px-4 py-3 text-right">
                        <span className={cn(
                          "font-mono",
                          key.success_rate >= 99 ? 'text-emerald-600' :
                          key.success_rate >= 95 ? 'text-amber-600' : 'text-rose-600'
                        )}>
                          {formatPercent(key.success_rate)}
                        </span>
                      </td>
                    </tr>
                  ))}
                  {filteredKeys.length === 0 && (
                    <tr>
                      <td colSpan={4} className="px-4 py-8 text-center text-slate-400">
                        {searchQuery ? t('metrics.keys.noMatchingKeys', 'No matching keys found') : t('metrics.keys.noData', 'No API keys data available')}
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      </CollapsibleSection>
    </div>
  );
}
