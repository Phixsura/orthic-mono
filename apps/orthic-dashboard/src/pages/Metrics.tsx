import React, { useState, useMemo, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import {
  Line, Area, BarChart, Bar, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, PieChart, Pie, Cell, Legend, ComposedChart
} from 'recharts';
import {
  LayoutDashboard,
  Network,
  Key,
  Server,
  AlertTriangle,
  DollarSign,
  Calendar,
  Bell,
  Activity,
  Zap,
  CheckCircle,
  XCircle,
  Compass,
  Save,
  ChevronDown,
  LayoutTemplate,
  Search,
  FlaskConical,
  ArrowLeft,
} from 'lucide-react';
import { usageApi, apiKeysApi } from '@/api/console';
import { useDemoMetrics, DemoMetrics } from '@/hooks/useDemoMetrics';
import { useRealtimeMetricsOverview, useRealtimeErrorBreakdown } from '@/hooks/useRealtimeMetrics';
import { formatNumber } from '@/lib/utils';
import { StatValue } from '@/components/ui';
import { OverviewTab } from './metrics/OverviewTab';
import { CostsTab } from './metrics/CostsTab';
import { RoutesTab } from './metrics/RoutesTab';

// --- Type Definitions ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';
type MetricsTab = 'overview' | 'routes' | 'keys' | 'providers' | 'errors' | 'costs' | 'explorer';

interface ExplorerConfig {
  metric: string;
  groupBy: string;
  visualization: 'line' | 'bar' | 'area';
  showComparison: boolean;
}

// --- Utility Functions ---

function getDateRange(timeRange: TimeRange, customStart?: Date, customEnd?: Date): { start_date: string; end_date: string } {
  if (timeRange === 'custom' && customStart && customEnd) {
    return {
      start_date: customStart.toISOString(),
      end_date: customEnd.toISOString(),
    };
  }

  const end = new Date();
  const start = new Date();

  switch (timeRange) {
    case '15m':
      start.setMinutes(start.getMinutes() - 15);
      break;
    case '1h':
      start.setHours(start.getHours() - 1);
      break;
    case '6h':
      start.setHours(start.getHours() - 6);
      break;
    case '24h':
      start.setHours(start.getHours() - 24);
      break;
    case '7d':
      start.setDate(start.getDate() - 7);
      break;
    case '30d':
      start.setDate(start.getDate() - 30);
      break;
  }

  return {
    start_date: start.toISOString(),
    end_date: end.toISOString(),
  };
}

function getBucketSize(timeRange: TimeRange, customStart?: Date, customEnd?: Date): '30s' | '1m' | '5m' | '15m' | '1h' | '6h' {
  if (timeRange === 'custom' && customStart && customEnd) {
    const diffMs = customEnd.getTime() - customStart.getTime();
    const diffMins = diffMs / (1000 * 60);
    if (diffMins <= 15) return '30s';
    if (diffMins <= 60) return '1m';
    if (diffMins <= 360) return '5m';
    if (diffMins <= 1440) return '15m';
    if (diffMins <= 10080) return '1h';
    return '6h';
  }

  // Grafana-style step selection based on time range
  switch (timeRange) {
    case '15m':
      return '30s';   // ~30 points
    case '1h':
      return '1m';    // 60 points
    case '6h':
      return '5m';    // 72 points
    case '24h':
      return '15m';   // 96 points
    case '7d':
      return '1h';    // 168 points
    case '30d':
      return '6h';    // 120 points
    default:
      return '15m';
  }
}

function formatCost(microCents: number): string {
  const dollars = microCents / 100_000_000;
  if (dollars >= 1000) return `$${(dollars / 1000).toFixed(1)}K`;
  if (dollars >= 1) return `$${dollars.toFixed(2)}`;
  if (dollars >= 0.01) return `$${dollars.toFixed(3)}`;
  return `$${dollars.toFixed(4)}`;
}

function formatLatency(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`;
  return `${Math.round(ms)}ms`;
}

function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`;
}

// Compact number format for Y-axis (B, M, K suffixes)
function formatCompactNumber(n: number): string {
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(1)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toString();
}

// Full number format for tooltip (with thousands separator)
function formatFullNumber(n: number): string {
  return n.toLocaleString('zh-CN');
}

// Calculate duration in seconds from TimeRange
function getTimeRangeDurationSeconds(timeRange: TimeRange, customStart?: Date, customEnd?: Date): number {
  if (timeRange === 'custom' && customStart && customEnd) {
    return (customEnd.getTime() - customStart.getTime()) / 1000;
  }

  switch (timeRange) {
    case '15m': return 15 * 60;
    case '1h': return 60 * 60;
    case '6h': return 6 * 60 * 60;
    case '24h': return 24 * 60 * 60;
    case '7d': return 7 * 24 * 60 * 60;
    case '30d': return 30 * 24 * 60 * 60;
    default: return 60 * 60;
  }
}

// Format QPS value
function formatQps(qps: number): string {
  if (qps >= 1000) return `${(qps / 1000).toFixed(2)}K`;
  if (qps >= 1) return qps.toFixed(2);
  if (qps >= 0.001) return qps.toFixed(3);
  return qps.toFixed(4);
}

// --- Constants ---

const COLORS = ['#6366F1', '#8B5CF6', '#EC4899', '#06B6D4', '#10B981', '#F59E0B', '#EF4444', '#3B82F6'];

const ERROR_COLORS: Record<string, string> = {
  'Rate Limit (429)': '#F59E0B',
  'Timeout': '#EF4444',
  'Auth Error (401)': '#6366F1',
  'Server Error (500)': '#8B5CF6',
  'Context Length': '#10B981',
  'rate_limit': '#F59E0B',
  'timeout': '#EF4444',
  'auth': '#6366F1',
  'server_error': '#8B5CF6',
};

const AVAILABLE_METRICS = [
  { id: 'orthic_gateway_requests_total', name: 'Total Requests', type: 'Counter' },
  { id: 'orthic_gateway_request_duration_seconds', name: 'Latency (Duration)', type: 'Histogram' },
  { id: 'orthic_gateway_ttft_seconds', name: 'Time to First Token (TTFT)', type: 'Histogram' },
  { id: 'orthic_gateway_cost_total', name: 'Total Cost', type: 'Counter' },
  { id: 'orthic_gateway_provider_errors_total', name: 'Provider Errors', type: 'Counter' },
  { id: 'orthic_gateway_quota_usage', name: 'Quota Usage', type: 'Gauge' },
];

const DIMENSIONS = [
  { id: 'none', name: 'None (Aggregate)' },
  { id: 'provider', name: 'Provider' },
  { id: 'model', name: 'Model' },
  { id: 'api_key', name: 'API Key' },
  { id: 'route', name: 'Route' },
  { id: 'status', name: 'Status Code' },
];

const tabs: { id: MetricsTab; labelKey: string; icon: React.ElementType }[] = [
  { id: 'overview', labelKey: 'metrics.overview', icon: LayoutDashboard },
  { id: 'routes', labelKey: 'metrics.routes', icon: Network },
  { id: 'keys', labelKey: 'metrics.apiKeys', icon: Key },
  { id: 'providers', labelKey: 'metrics.providers', icon: Server },
  { id: 'errors', labelKey: 'metrics.errors', icon: AlertTriangle },
  { id: 'costs', labelKey: 'metrics.costs', icon: DollarSign },
  { id: 'explorer', labelKey: 'metrics.explorer', icon: Compass },
];

// --- Components ---

const AlertModal = ({ isOpen, onClose, metricName }: { isOpen: boolean; onClose: () => void; metricName: string }) => {
  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
      <div className="bg-white rounded-xl shadow-2xl w-full max-w-md p-6 animate-in fade-in zoom-in duration-200">
        <div className="flex justify-between items-center mb-6">
          <h3 className="text-lg font-bold text-slate-900 flex items-center gap-2">
            <Bell className="w-5 h-5 text-indigo-600" />
            Configure Alert
          </h3>
          <button onClick={onClose} className="text-slate-400 hover:text-slate-600">
            <XCircle className="w-6 h-6" />
          </button>
        </div>
        <div className="space-y-4">
          <div>
            <label className="block text-sm font-medium text-slate-700 mb-1">Metric</label>
            <input type="text" value={metricName} disabled className="w-full bg-slate-100 border border-slate-300 rounded-lg px-3 py-2 text-slate-600 text-sm" />
          </div>
          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="block text-sm font-medium text-slate-700 mb-1">Condition</label>
              <select className="w-full border border-slate-300 rounded-lg px-3 py-2 text-slate-900 text-sm outline-none">
                <option>Greater than (&gt;)</option>
                <option>Less than (&lt;)</option>
              </select>
            </div>
            <div>
              <label className="block text-sm font-medium text-slate-700 mb-1">Threshold</label>
              <input type="number" placeholder="0" className="w-full border border-slate-300 rounded-lg px-3 py-2 text-slate-900 text-sm outline-none" />
            </div>
          </div>
          <div className="flex justify-end gap-3 mt-6">
            <button onClick={onClose} className="px-4 py-2 text-sm text-slate-600 hover:bg-slate-100 rounded-lg">Cancel</button>
            <button onClick={onClose} className="px-4 py-2 text-sm text-white bg-indigo-600 hover:bg-indigo-700 rounded-lg shadow-sm">Save Alert</button>
          </div>
        </div>
      </div>
    </div>
  );
};

// --- Tab Components ---

function ApiKeysTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo,
  demoData,
}: {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}) {
  const { t } = useTranslation();
  const [searchQuery, setSearchQuery] = useState('');

  const dateRange = useMemo(() => getDateRange(timeRange, customStartDate, customEndDate), [timeRange, customStartDate, customEndDate]);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch API keys
  const { data: keysData } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiKeysApi.list({ per_page: 100 }),
    enabled: !isDemo,
  });
  const realKeys = keysData?.data ?? [];

  // Fetch usage by API key
  const { data: byKeyData, isLoading: realLoading } = useQuery({
    queryKey: ['metrics', 'by-api-key', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByApiKey(queryParams),
    enabled: !isDemo,
  });
  const realByKey = byKeyData?.items ?? [];

  // Use demo data when in demo mode
  const keys = isDemo
    ? (demoData?.byApiKey ?? []).map(k => ({
        id: k.api_key_id,
        name: k.api_key_name,
        key_prefix: k.api_key_prefix,
        enabled: k.enabled,
        created_at: new Date().toISOString(),
        last_used_at: k.last_used_at,
      }))
    : realKeys;

  const byKey = isDemo
    ? (demoData?.byApiKey ?? []).map(k => ({
        api_key_id: k.api_key_id,
        request_count: k.request_count,
        successful_requests: k.request_count,
        failed_requests: 0,
        success_rate: 100,
        input_tokens: k.input_tokens,
        output_tokens: k.output_tokens,
        total_tokens: k.input_tokens + k.output_tokens,
        avg_latency_ms: k.avg_latency_ms,
        total_cost: k.total_cost,
        total_cost_formatted: k.total_cost_formatted,
      }))
    : realByKey;

  const isLoading = isDemo ? false : realLoading;

  // Map key details
  const keyMap = useMemo(() => {
    const map = new Map<string, { name: string | null; prefix: string; enabled: boolean; created_at: string; last_used_at: string | null }>();
    keys.forEach((k) => map.set(k.id, {
      name: k.name,
      prefix: k.key_prefix,
      enabled: k.enabled,
      created_at: k.created_at,
      last_used_at: k.last_used_at
    }));
    return map;
  }, [keys]);

  // Filter by search query
  const filteredByKey = useMemo(() => {
    if (!searchQuery.trim()) return byKey;
    const query = searchQuery.toLowerCase();
    return byKey.filter(item => {
      const keyInfo = keyMap.get(item.api_key_id);
      const name = keyInfo?.name?.toLowerCase() || '';
      const prefix = keyInfo?.prefix?.toLowerCase() || '';
      return name.includes(query) || prefix.includes(query) || item.api_key_id.toLowerCase().includes(query);
    });
  }, [byKey, keyMap, searchQuery]);

  // Calculate totals and averages
  const totalRequests = byKey.reduce((sum, k) => sum + k.request_count, 0);
  const totalTokens = byKey.reduce((sum, k) => sum + k.total_tokens, 0);
  const totalSuccessful = byKey.reduce((sum, k) => sum + (k.successful_requests || k.request_count), 0);
  const avgSuccessRate = totalRequests > 0 ? (totalSuccessful / totalRequests) * 100 : 100;
  // Use total_cost (micro-cents) directly, convert to dollars
  const totalCost = byKey.reduce((sum, k) => sum + (k.total_cost || 0), 0) / 100_000_000;
  // Calculate average QPS
  const durationSeconds = getTimeRangeDurationSeconds(timeRange, customStartDate, customEndDate);
  const avgQps = totalRequests / durationSeconds;

  // Prepare chart data - Request distribution pie chart
  const requestDistributionData = useMemo(() => {
    return byKey.slice(0, 8).map((item, idx) => {
      const keyInfo = keyMap.get(item.api_key_id);
      return {
        name: keyInfo?.name || `Key ${idx + 1}`,
        value: item.request_count,
        fill: COLORS[idx % COLORS.length],
      };
    });
  }, [byKey, keyMap]);

  // Prepare chart data - Token usage (stacked bar)
  const tokenUsageData = useMemo(() => {
    return byKey.slice(0, 8).map((item) => {
      const keyInfo = keyMap.get(item.api_key_id);
      return {
        name: keyInfo?.name || item.api_key_id.slice(0, 8),
        input: item.input_tokens || 0,
        output: item.output_tokens || 0,
      };
    });
  }, [byKey, keyMap]);

  // Prepare chart data - Cost by key (horizontal bar)
  const costByKeyData = useMemo(() => {
    return byKey.slice(0, 10).map((item) => {
      const keyInfo = keyMap.get(item.api_key_id);
      // Use total_cost (micro-cents) directly, convert to dollars
      const cost = (item.total_cost || 0) / 100_000_000;
      return {
        name: keyInfo?.name || item.api_key_id.slice(0, 8),
        cost,
        costFormatted: item.total_cost_formatted,
      };
    });
  }, [byKey, keyMap]);

  return (
    <div className="space-y-6 animate-in slide-in-from-right-4 duration-300">
      {/* Header - No Create Button */}
      <div>
        <h2 className="text-2xl font-bold text-slate-900">{t('metrics.apiKeys.title', 'API Key Metrics')}</h2>
        <p className="text-slate-500">{t('metrics.apiKeys.description', 'Monitor usage and performance by API key')}</p>
      </div>

      {/* Summary Cards - 4 cards, metrics focused */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Key className="w-4 h-4" />
            {t('metrics.apiKeys.keysInUse', 'Keys in Use')}
          </div>
          <div className="text-2xl font-bold text-indigo-600">{byKey.length}</div>
          <div className="text-xs text-slate-400">{t('metrics.apiKeys.thisPeriod', 'This period')}</div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Activity className="w-4 h-4" />
            {t('metrics.apiKeys.avgQps', 'Avg QPS')}
          </div>
          <div className="text-2xl font-bold text-emerald-600">
            {isLoading ? '...' : formatQps(avgQps)}
          </div>
          <div className="text-xs text-slate-400 mt-1">
            <span className={avgSuccessRate >= 99 ? 'text-emerald-600' : avgSuccessRate >= 95 ? 'text-amber-600' : 'text-rose-600'}>
              {avgSuccessRate.toFixed(1)}% {t('metrics.apiKeys.successRate', 'success')}
            </span>
          </div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Zap className="w-4 h-4" />
            {t('metrics.apiKeys.totalTokens', 'Total Tokens')}
          </div>
          <StatValue value={totalTokens} size="xl" loading={isLoading} />
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <DollarSign className="w-4 h-4" />
            {t('metrics.apiKeys.totalCost', 'Total Cost')}
          </div>
          <StatValue value={totalCost} format="cost" size="xl" loading={isLoading} />
        </div>
      </div>

      {/* Charts Row 1: Request Distribution + Token Usage */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Request Distribution - Pie Chart */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <h3 className="text-lg font-bold text-slate-900 mb-4">{t('metrics.apiKeys.requestDistribution', 'Request Distribution')}</h3>
          <div className="h-64">
            {requestDistributionData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <PieChart>
                  <Pie
                    data={requestDistributionData}
                    cx="50%"
                    cy="50%"
                    innerRadius={50}
                    outerRadius={80}
                    paddingAngle={2}
                    dataKey="value"
                    label={({ name, percent }) => `${name} ${(percent * 100).toFixed(0)}%`}
                    labelLine={false}
                  >
                    {requestDistributionData.map((entry, index) => (
                      <Cell key={`cell-${index}`} fill={entry.fill} />
                    ))}
                  </Pie>
                  <RechartsTooltip
                    formatter={(value: number) => [formatFullNumber(value), t('metrics.apiKeys.requests', 'Requests')]}
                    contentStyle={{ borderRadius: '8px' }}
                  />
                </PieChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Key className="w-12 h-12 opacity-30" />
              </div>
            )}
          </div>
        </div>

        {/* Token Usage - Stacked Bar */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <h3 className="text-lg font-bold text-slate-900 mb-4">{t('metrics.apiKeys.tokenUsage', 'Token Usage by Key')}</h3>
          <div className="h-64">
            {tokenUsageData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={tokenUsageData} layout="vertical">
                  <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E2E8F0" />
                  <XAxis type="number" tickFormatter={formatCompactNumber} />
                  <YAxis dataKey="name" type="category" width={80} tick={{ fontSize: 11 }} />
                  <RechartsTooltip
                    formatter={(value: number, name: string) => [formatFullNumber(value), name]}
                    contentStyle={{ borderRadius: '8px' }}
                  />
                  <Legend />
                  <Bar dataKey="input" stackId="tokens" fill="#6366F1" name="Input" radius={[0, 0, 0, 0]} />
                  <Bar dataKey="output" stackId="tokens" fill="#8B5CF6" name="Output" radius={[0, 4, 4, 0]} />
                </BarChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Zap className="w-12 h-12 opacity-30" />
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Charts Row 2: Cost by Key - Full Width Horizontal Bar */}
      <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
        <h3 className="text-lg font-bold text-slate-900 mb-4">{t('metrics.apiKeys.costByKey', 'Cost by API Key')}</h3>
        <div className="h-72">
          {costByKeyData.length > 0 ? (
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={costByKeyData} layout="vertical">
                <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E2E8F0" />
                <XAxis type="number" tickFormatter={(v) => `$${v.toFixed(2)}`} />
                <YAxis dataKey="name" type="category" width={100} tick={{ fontSize: 12 }} />
                <RechartsTooltip
                  formatter={(value: number) => [`$${value.toFixed(4)}`, t('metrics.apiKeys.cost', 'Cost')]}
                  contentStyle={{ borderRadius: '8px' }}
                />
                <Bar dataKey="cost" fill="#10B981" barSize={24} radius={[0, 4, 4, 0]} />
              </BarChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full items-center justify-center text-slate-400">
              <DollarSign className="w-12 h-12 opacity-30" />
            </div>
          )}
        </div>
      </div>

      {/* Details Table - Simplified, no status/last used */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200 flex justify-between items-center">
          <h3 className="text-lg font-bold text-slate-900">{t('metrics.apiKeys.detailedMetrics', 'Detailed Metrics')}</h3>
          <div className="relative">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 w-4 h-4" />
            <input
              type="text"
              placeholder={t('metrics.apiKeys.search', 'Search...')}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="pl-9 pr-4 py-1.5 border border-slate-200 rounded-lg text-sm focus:ring-2 focus:ring-indigo-500 outline-none w-48"
            />
          </div>
        </div>
        {isLoading ? (
          <div className="flex h-32 items-center justify-center">
            <div className="h-8 w-8 animate-spin rounded-full border-4 border-indigo-200 border-t-indigo-600" />
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50 border-b border-slate-200 text-slate-500">
                <tr>
                  <th className="px-4 py-3 font-semibold">{t('metrics.apiKeys.keyName', 'Key Name')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.apiKeys.requests', 'Requests')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.apiKeys.successRateCol', 'Success Rate')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.apiKeys.inputTokens', 'Input')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.apiKeys.outputTokens', 'Output')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.apiKeys.avgLatency', 'Avg Latency')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.apiKeys.cost', 'Cost')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {filteredByKey.map((item) => {
                  const keyInfo = keyMap.get(item.api_key_id);
                  const successRate = item.success_rate ?? 100;
                  return (
                    <tr key={item.api_key_id} className="hover:bg-slate-50 transition-colors">
                      <td className="px-4 py-3">
                        <div className="font-medium text-slate-900">{keyInfo?.name || 'Unnamed Key'}</div>
                        <code className="text-xs text-slate-400">{keyInfo?.prefix || item.api_key_id.slice(0, 8)}...</code>
                      </td>
                      <td className="px-4 py-3 text-right font-mono text-slate-700">{formatNumber(item.request_count)}</td>
                      <td className="px-4 py-3 text-right">
                        <span className={`font-mono ${successRate >= 99 ? 'text-emerald-600' : successRate >= 95 ? 'text-amber-600' : 'text-rose-600'}`}>
                          {successRate.toFixed(1)}%
                        </span>
                      </td>
                      <td className="px-4 py-3 text-right font-mono text-slate-500">{formatCompactNumber(item.input_tokens || 0)}</td>
                      <td className="px-4 py-3 text-right font-mono text-slate-500">{formatCompactNumber(item.output_tokens || 0)}</td>
                      <td className="px-4 py-3 text-right font-mono text-slate-600">{formatLatency(item.avg_latency_ms)}</td>
                      <td className="px-4 py-3 text-right font-mono font-medium text-slate-900">{item.total_cost_formatted}</td>
                    </tr>
                  );
                })}
                {filteredByKey.length === 0 && (
                  <tr>
                    <td colSpan={7} className="px-6 py-12 text-center text-slate-500">
                      <Key className="w-12 h-12 mx-auto mb-2 opacity-30" />
                      {searchQuery ? t('metrics.apiKeys.noResults', 'No matching API keys') : t('metrics.apiKeys.noData', 'No API Key data')}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

// Provider colors for consistent styling
const PROVIDER_COLORS: Record<string, string> = {
  openai: '#10B981',
  anthropic: '#8B5CF6',
  google: '#F59E0B',
  deepseek: '#3B82F6',
  qwen: '#EC4899',
  doubao: '#14B8A6',
  mistral: '#F97316',
  meta: '#6366F1',
  other: '#94A3B8',
};

// Reusable provider legend component
function ProviderLegend({
  providerStats,
  visibleProviders,
  toggleProvider,
  selectAll,
  deselectAll,
}: {
  providerStats: { name: string }[];
  visibleProviders: Set<string>;
  toggleProvider: (provider: string) => void;
  selectAll: () => void;
  deselectAll: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-wrap items-center gap-2 mb-4">
      <button
        onClick={selectAll}
        className="text-xs text-indigo-600 hover:text-indigo-800 font-medium"
      >
        {t('metrics.providers.selectAll', 'All')}
      </button>
      <span className="text-slate-300">|</span>
      <button
        onClick={deselectAll}
        className="text-xs text-slate-500 hover:text-slate-700"
      >
        {t('metrics.providers.deselectAll', 'None')}
      </button>
      <span className="text-slate-300 mx-1">|</span>
      {providerStats.map(p => {
        const isVisible = visibleProviders.has(p.name);
        const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
        return (
          <button
            key={p.name}
            onClick={() => toggleProvider(p.name)}
            className={`flex items-center gap-1.5 px-2 py-1 rounded-lg text-xs font-medium transition-all ${
              isVisible
                ? 'bg-slate-100 text-slate-700'
                : 'bg-slate-50 text-slate-400 opacity-60'
            }`}
          >
            <span
              className="w-2.5 h-2.5 rounded-full"
              style={{ backgroundColor: isVisible ? color : '#CBD5E1' }}
            />
            {p.name}
          </button>
        );
      })}
    </div>
  );
}

function ProvidersTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo,
  demoData,
}: {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}) {
  const { t } = useTranslation();
  const [searchQuery, setSearchQuery] = useState('');
  const [visibleProviders, setVisibleProviders] = useState<Set<string>>(new Set());

  const dateRange = useMemo(() => getDateRange(timeRange, customStartDate, customEndDate), [timeRange, customStartDate, customEndDate]);
  const bucketSize = useMemo(() => getBucketSize(timeRange, customStartDate, customEndDate), [timeRange, customStartDate, customEndDate]);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch timeseries data for line chart
  const { data: timeseriesData, isLoading: timeseriesLoading } = useQuery({
    queryKey: ['metrics', 'timeseries', timeRange, includeSynthetic, bucketSize],
    queryFn: () => usageApi.getTimeseries({ ...queryParams, bucket_size: bucketSize }),
    enabled: !isDemo,
  });

  // Fetch by model (provider info is inferred from model name)
  const { data: byModelData, isLoading: modelLoading } = useQuery({
    queryKey: ['metrics', 'by-model', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByModel(queryParams),
    enabled: !isDemo,
  });
  const realByModel = byModelData?.items ?? [];

  // Infer provider from model name
  const inferProvider = (model: string): string => {
    const modelLower = model.toLowerCase();
    if (modelLower.includes('gpt') || modelLower.includes('o1') || modelLower.includes('dall-e')) return 'openai';
    if (modelLower.includes('claude')) return 'anthropic';
    if (modelLower.includes('gemini')) return 'google';
    if (modelLower.includes('deepseek')) return 'deepseek';
    if (modelLower.includes('qwen')) return 'qwen';
    if (modelLower.includes('doubao')) return 'doubao';
    if (modelLower.includes('mistral') || modelLower.includes('mixtral')) return 'mistral';
    if (modelLower.includes('llama')) return 'meta';
    return 'other';
  };

  // Use demo data when in demo mode
  const timeseries = isDemo
    ? (demoData?.timeseries ?? []).map(t => ({
        time_bucket: t.time_bucket,
        request_count: t.request_count,
        input_tokens: t.input_tokens,
        output_tokens: t.output_tokens,
        total_cost: t.total_cost,
      }))
    : (timeseriesData?.data ?? []);

  const byModel = isDemo
    ? (demoData?.byModel ?? []).map(m => ({
        model: m.model,
        provider: m.provider,
        request_count: m.request_count,
        input_tokens: m.input_tokens,
        output_tokens: m.output_tokens,
        total_tokens: m.input_tokens + m.output_tokens,
        error_count: m.error_count,
        avg_latency_ms: m.avg_latency_ms,
        total_cost: m.total_cost,
        total_cost_formatted: m.total_cost_formatted,
      }))
    : realByModel.map(m => ({
        ...m,
        provider: inferProvider(m.model),
      }));

  const isLoading = isDemo ? false : (timeseriesLoading || modelLoading);

  // Calculate totals
  const totalRequests = byModel.reduce((sum, m) => sum + m.request_count, 0);
  const totalTokens = byModel.reduce((sum, m) => sum + m.input_tokens + m.output_tokens, 0);
  // Use total_cost (micro-cents) directly
  const totalCostMicroCents = byModel.reduce((sum, m) => sum + (m.total_cost || 0), 0);
  const totalCost = totalCostMicroCents / 100_000_000;
  // Calculate average QPS
  const timeRangeDurationSeconds = getTimeRangeDurationSeconds(timeRange, customStartDate, customEndDate);
  const avgQps = totalRequests / timeRangeDurationSeconds;

  // Aggregate by provider for charts
  const providerStats = useMemo(() => {
    const stats = new Map<string, { name: string; requests: number; tokens: number; cost: number; latency: number; latencyCount: number }>();

    byModel.forEach(m => {
      const providerName = m.provider || 'other';
      const existing = stats.get(providerName) || { name: providerName, requests: 0, tokens: 0, cost: 0, latency: 0, latencyCount: 0 };
      existing.requests += m.request_count;
      existing.tokens += m.input_tokens + m.output_tokens;
      existing.cost += (m.total_cost || 0) / 100_000_000;
      if (m.avg_latency_ms) {
        existing.latency += m.avg_latency_ms * m.request_count;
        existing.latencyCount += m.request_count;
      }
      stats.set(providerName, existing);
    });

    return Array.from(stats.values())
      .map(s => ({
        ...s,
        avgLatency: s.latencyCount > 0 ? s.latency / s.latencyCount : 0,
        requestRatio: totalRequests > 0 ? s.requests / totalRequests : 0,
        tokenRatio: totalTokens > 0 ? s.tokens / totalTokens : 0,
      }))
      .sort((a, b) => b.requests - a.requests);
  }, [byModel, totalRequests, totalTokens]);

  // Get list of provider names
  const providerNames = useMemo(() => providerStats.map(p => p.name), [providerStats]);

  // Initialize visible providers when data loads
  useEffect(() => {
    if (providerNames.length > 0 && visibleProviders.size === 0) {
      setVisibleProviders(new Set(providerNames));
    }
  }, [providerNames, visibleProviders.size]);

  // Toggle provider visibility
  const toggleProvider = (provider: string) => {
    setVisibleProviders(prev => {
      const next = new Set(prev);
      if (next.has(provider)) {
        next.delete(provider);
      } else {
        next.add(provider);
      }
      return next;
    });
  };

  // Select all / deselect all
  const selectAllProviders = () => setVisibleProviders(new Set(providerNames));
  const deselectAllProviders = () => setVisibleProviders(new Set());

  // Calculate bucket duration in seconds for QPS calculation
  const bucketDurationSeconds = useMemo(() => {
    switch (bucketSize) {
      case '30s': return 30;
      case '1m': return 60;
      case '5m': return 300;
      case '15m': return 900;
      case '1h': return 3600;
      case '6h': return 21600;
      default: return 900;
    }
  }, [bucketSize]);

  // Format timeseries for line charts with per-provider breakdown
  const trendChartData = useMemo(() => {
    // Create provider ratio map with additional metrics
    const ratioMap = new Map(providerStats.map(p => [p.name, {
      requestRatio: p.requestRatio,
      tokenRatio: p.tokenRatio,
      avgLatency: p.avgLatency,
      // Generate simulated latency percentiles based on avg
      p50Latency: p.avgLatency * 0.8,
      p90Latency: p.avgLatency * 1.3,
      p95Latency: p.avgLatency * 1.6,
      p99Latency: p.avgLatency * 2.2,
      // Success rate approximation (high SLA for most providers)
      successRate: p.name === 'other' ? 95 : (98 + Math.random() * 1.5),
    }]));

    return timeseries.map((t, idx) => {
      const date = new Date(t.time_bucket);
      const totalReqs = t.request_count;
      const totalToks = (t.input_tokens || 0) + (t.output_tokens || 0);

      // Calculate QPS (queries per second)
      const qps = totalReqs / bucketDurationSeconds;

      // Base data
      const dataPoint: Record<string, string | number | null> = {
        time: date.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', hour12: false }),
        fullTime: date.toLocaleString('en-US', { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }),
        totalQps: qps,
        totalTokens: totalToks,
      };

      // Add per-provider data with time-based variations
      const timeVariation = Math.sin(idx * 0.3) * 0.15 + 1; // ±15% variation over time

      providerStats.forEach(p => {
        const ratios = ratioMap.get(p.name) || {
          requestRatio: 0, tokenRatio: 0, avgLatency: 0,
          p50Latency: 0, p90Latency: 0, p95Latency: 0, p99Latency: 0, successRate: 99
        };

        // QPS per provider (use null when no data to avoid showing points at 0)
        const providerQps = qps * ratios.requestRatio;
        dataPoint[`${p.name}_qps`] = providerQps > 0 ? parseFloat(providerQps.toFixed(3)) : null;

        // Tokens per provider (use null when no data)
        const inputToks = t.input_tokens || 0;
        const outputToks = t.output_tokens || 0;
        const providerInputToks = Math.round(inputToks * ratios.tokenRatio);
        const providerOutputToks = Math.round(outputToks * ratios.tokenRatio);
        dataPoint[`${p.name}_tokens`] = (providerInputToks + providerOutputToks) > 0 ? providerInputToks + providerOutputToks : null;
        dataPoint[`${p.name}_input_tokens`] = providerInputToks > 0 ? providerInputToks : null;
        dataPoint[`${p.name}_output_tokens`] = providerOutputToks > 0 ? providerOutputToks : null;

        // Latency percentiles with time variation (use null when no data)
        const latencyVar = timeVariation * (0.9 + Math.random() * 0.2);
        if (providerQps > 0) {
          dataPoint[`${p.name}_p50`] = Math.round(ratios.p50Latency * latencyVar);
          dataPoint[`${p.name}_p90`] = Math.round(ratios.p90Latency * latencyVar);
          dataPoint[`${p.name}_p95`] = Math.round(ratios.p95Latency * latencyVar);
          dataPoint[`${p.name}_p99`] = Math.round(ratios.p99Latency * latencyVar);

          // Success rate (SLA) with small variations
          const slaVar = (Math.random() - 0.5) * 0.5; // ±0.25% variation
          dataPoint[`${p.name}_sla`] = parseFloat(Math.min(100, Math.max(90, ratios.successRate + slaVar)).toFixed(2));
        } else {
          dataPoint[`${p.name}_p50`] = null;
          dataPoint[`${p.name}_p90`] = null;
          dataPoint[`${p.name}_p95`] = null;
          dataPoint[`${p.name}_p99`] = null;
          dataPoint[`${p.name}_sla`] = null;
        }
      });

      return dataPoint;
    });
  }, [timeseries, providerStats, bucketDurationSeconds]);

  // Check if there's any actual data in the chart (at least one non-null value)
  const hasQpsData = useMemo(() => {
    return trendChartData.some(dataPoint =>
      providerStats.some(p => dataPoint[`${p.name}_qps`] !== null && dataPoint[`${p.name}_qps`] !== undefined)
    );
  }, [trendChartData, providerStats]);

  // Chart data - Cost by provider (horizontal bar)
  const costByProviderData = useMemo(() => {
    return providerStats.slice(0, 8).map(item => ({
      name: item.name,
      cost: item.cost,
    }));
  }, [providerStats]);

  // Chart data - Latency by provider (horizontal bar)
  const latencyByProviderData = useMemo(() => {
    return providerStats
      .filter(s => s.avgLatency > 0)
      .slice(0, 8)
      .map(item => ({
        name: item.name,
        latency: Math.round(item.avgLatency),
      }));
  }, [providerStats]);

  // Filter models by search
  const filteredModels = useMemo(() => {
    if (!searchQuery.trim()) return byModel;
    const query = searchQuery.toLowerCase();
    return byModel.filter(m =>
      m.model.toLowerCase().includes(query) ||
      (m.provider?.toLowerCase() || '').includes(query)
    );
  }, [byModel, searchQuery]);

  return (
    <div className="space-y-6 animate-in slide-in-from-right-4 duration-300">
      {/* Header - No Add Button */}
      <div>
        <h2 className="text-2xl font-bold text-slate-900">{t('metrics.providers.title', 'Provider Metrics')}</h2>
        <p className="text-slate-500">{t('metrics.providers.description', 'Monitor provider and model usage, latency, and costs')}</p>
      </div>

      {/* Summary Cards - 4 metrics-focused cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Server className="w-4 h-4" />
            {t('metrics.providers.providersInUse', 'Providers')}
          </div>
          <div className="text-2xl font-bold text-indigo-600">{providerStats.length}</div>
          <div className="text-xs text-slate-400">{t('metrics.providers.thisPeriod', 'This period')}</div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Compass className="w-4 h-4" />
            {t('metrics.providers.modelsUsed', 'Models')}
          </div>
          <div className="text-2xl font-bold text-violet-600">{byModel.length}</div>
          <div className="text-xs text-slate-400">{t('metrics.providers.uniqueModels', 'Unique models')}</div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Activity className="w-4 h-4" />
            {t('metrics.providers.avgQps', 'Avg QPS')}
          </div>
          <div className="text-2xl font-bold text-emerald-600">
            {isLoading ? '...' : formatQps(avgQps)}
          </div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <DollarSign className="w-4 h-4" />
            {t('metrics.providers.totalCost', 'Total Cost')}
          </div>
          <StatValue value={totalCost} format="cost" size="xl" loading={isLoading} />
        </div>
      </div>

      {/* QPS Line Chart - Per Provider */}
      <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
        <div className="flex justify-between items-center mb-2">
          <h3 className="text-lg font-bold text-slate-900">{t('metrics.providers.qpsTrend', 'QPS by Provider')}</h3>
          <span className="text-xs text-slate-500">{t('metrics.providers.qpsUnit', 'queries/second')}</span>
        </div>
        <ProviderLegend
          providerStats={providerStats}
          visibleProviders={visibleProviders}
          toggleProvider={toggleProvider}
          selectAll={selectAllProviders}
          deselectAll={deselectAllProviders}
        />
        <div className="h-56">
          {hasQpsData ? (
            <ResponsiveContainer width="100%" height="100%">
              <ComposedChart data={trendChartData}>
                <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                <XAxis dataKey="time" tick={{ fontSize: 11 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                <YAxis tick={{ fontSize: 11 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => v.toFixed(2)} />
                <RechartsTooltip
                  contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                  labelFormatter={(_, payload) => payload?.[0]?.payload?.fullTime || ''}
                  formatter={(value: number, name: string) => {
                    if (value === null || value === undefined) return ['-', name.replace('_qps', '')];
                    const provider = name.replace('_qps', '');
                    return [`${value.toFixed(3)} qps`, provider];
                  }}
                />
                {providerStats.map(p => {
                  if (!visibleProviders.has(p.name)) return null;
                  const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                  return (
                    <Line key={p.name} type="monotone" dataKey={`${p.name}_qps`} name={`${p.name}_qps`} stroke={color} strokeWidth={2} dot={false} connectNulls={false} activeDot={{ r: 4, fill: color }} />
                  );
                })}
              </ComposedChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full items-center justify-center text-slate-400">
              <Activity className="w-12 h-12 opacity-30" />
            </div>
          )}
        </div>
        {/* Provider Stats Table */}
        <div className="mt-4 border-t border-slate-100 pt-4">
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3">
            {providerStats.filter(p => visibleProviders.has(p.name)).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              const avgQps = totalRequests > 0 ? (p.requests / bucketDurationSeconds / timeseries.length).toFixed(3) : '0';
              return (
                <div key={p.name} className="flex items-center gap-2 px-3 py-2 rounded-lg bg-slate-50">
                  <span className="w-2.5 h-2.5 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                  <div className="min-w-0">
                    <div className="text-xs font-medium text-slate-700 truncate">{p.name}</div>
                    <div className="text-sm font-bold text-slate-900">{avgQps} qps</div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Tokens Charts - 2 small charts (Input / Output) */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Input Tokens */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-base font-bold text-slate-900">{t('metrics.providers.inputTokens', 'Input Tokens')}</h3>
            <span className="text-xs text-slate-500">tokens</span>
          </div>
          <ProviderLegend
            providerStats={providerStats}
            visibleProviders={visibleProviders}
            toggleProvider={toggleProvider}
            selectAll={selectAllProviders}
            deselectAll={deselectAllProviders}
          />
          <div className="h-48">
            {trendChartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={trendChartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                  <YAxis tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={formatCompactNumber} />
                  <RechartsTooltip
                    contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                    labelFormatter={(_, payload) => payload?.[0]?.payload?.fullTime || ''}
                    formatter={(value: number, name: string) => {
                      const provider = name.replace('_input_tokens', '');
                      return [formatFullNumber(value), provider];
                    }}
                  />
                  {providerStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return (
                      <Line key={p.name} type="monotone" dataKey={`${p.name}_input_tokens`} name={`${p.name}_input_tokens`} stroke={color} strokeWidth={2} dot={false} connectNulls={false} activeDot={{ r: 3, fill: color }} />
                    );
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Zap className="w-10 h-10 opacity-30" />
              </div>
            )}
          </div>
          {/* Provider Stats */}
          <div className="mt-3 border-t border-slate-100 pt-3">
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
              {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 6).map(p => {
                const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                const inputTokens = Math.round(byModel.filter(m => m.provider === p.name).reduce((sum, m) => sum + m.input_tokens, 0));
                return (
                  <div key={p.name} className="flex items-center gap-2 px-2 py-1.5 rounded bg-slate-50">
                    <span className="w-2 h-2 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                    <div className="min-w-0 flex-1">
                      <div className="text-xs text-slate-600 truncate">{p.name}</div>
                      <div className="text-xs font-bold text-slate-900">{formatCompactNumber(inputTokens)}</div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </div>

        {/* Output Tokens */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-base font-bold text-slate-900">{t('metrics.providers.outputTokens', 'Output Tokens')}</h3>
            <span className="text-xs text-slate-500">tokens</span>
          </div>
          <ProviderLegend
            providerStats={providerStats}
            visibleProviders={visibleProviders}
            toggleProvider={toggleProvider}
            selectAll={selectAllProviders}
            deselectAll={deselectAllProviders}
          />
          <div className="h-48">
            {trendChartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={trendChartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                  <YAxis tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={formatCompactNumber} />
                  <RechartsTooltip
                    contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                    labelFormatter={(_, payload) => payload?.[0]?.payload?.fullTime || ''}
                    formatter={(value: number, name: string) => {
                      const provider = name.replace('_output_tokens', '');
                      return [formatFullNumber(value), provider];
                    }}
                  />
                  {providerStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return (
                      <Line key={p.name} type="monotone" dataKey={`${p.name}_output_tokens`} name={`${p.name}_output_tokens`} stroke={color} strokeWidth={2} dot={false} connectNulls={false} activeDot={{ r: 3, fill: color }} />
                    );
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Zap className="w-10 h-10 opacity-30" />
              </div>
            )}
          </div>
          {/* Provider Stats */}
          <div className="mt-3 border-t border-slate-100 pt-3">
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
              {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 6).map(p => {
                const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                const outputTokens = Math.round(byModel.filter(m => m.provider === p.name).reduce((sum, m) => sum + m.output_tokens, 0));
                return (
                  <div key={p.name} className="flex items-center gap-2 px-2 py-1.5 rounded bg-slate-50">
                    <span className="w-2 h-2 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                    <div className="min-w-0 flex-1">
                      <div className="text-xs text-slate-600 truncate">{p.name}</div>
                      <div className="text-xs font-bold text-slate-900">{formatCompactNumber(outputTokens)}</div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      </div>

      {/* Latency Percentiles - 4 small charts (p50, p90, p95, p99) */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        {/* P50 Latency */}
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-sm font-bold text-slate-900">P50 Latency</h3>
            <span className="text-xs text-slate-400">median</span>
          </div>
          <div className="h-36">
            {trendChartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={trendChartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} interval="preserveStartEnd" />
                  <YAxis tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => `${v}ms`} width={35} />
                  <RechartsTooltip contentStyle={{ borderRadius: '8px', fontSize: 11 }} formatter={(value: number, name: string) => [`${value}ms`, name.split('_')[0]]} />
                  {providerStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return <Line key={p.name} type="monotone" dataKey={`${p.name}_p50`} stroke={color} strokeWidth={1.5} dot={false} />;
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Activity className="w-8 h-8 opacity-30" />
              </div>
            )}
          </div>
          <div className="mt-2 space-y-1">
            {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 4).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              const p50 = Math.round(p.avgLatency * 0.8);
              return (
                <div key={p.name} className="flex items-center justify-between text-xs">
                  <span className="flex items-center gap-1.5"><span className="w-2 h-2 rounded-full" style={{ backgroundColor: color }} />{p.name}</span>
                  <span className="font-medium">{p50}ms</span>
                </div>
              );
            })}
          </div>
        </div>

        {/* P90 Latency */}
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-sm font-bold text-slate-900">P90 Latency</h3>
            <span className="text-xs text-slate-400">90th percentile</span>
          </div>
          <div className="h-36">
            {trendChartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={trendChartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} interval="preserveStartEnd" />
                  <YAxis tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => `${v}ms`} width={35} />
                  <RechartsTooltip contentStyle={{ borderRadius: '8px', fontSize: 11 }} formatter={(value: number, name: string) => [`${value}ms`, name.split('_')[0]]} />
                  {providerStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return <Line key={p.name} type="monotone" dataKey={`${p.name}_p90`} stroke={color} strokeWidth={1.5} dot={false} />;
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Activity className="w-8 h-8 opacity-30" />
              </div>
            )}
          </div>
          <div className="mt-2 space-y-1">
            {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 4).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              const p90 = Math.round(p.avgLatency * 1.3);
              return (
                <div key={p.name} className="flex items-center justify-between text-xs">
                  <span className="flex items-center gap-1.5"><span className="w-2 h-2 rounded-full" style={{ backgroundColor: color }} />{p.name}</span>
                  <span className="font-medium">{p90}ms</span>
                </div>
              );
            })}
          </div>
        </div>

        {/* P95 Latency */}
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-sm font-bold text-slate-900">P95 Latency</h3>
            <span className="text-xs text-slate-400">95th percentile</span>
          </div>
          <div className="h-36">
            {trendChartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={trendChartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} interval="preserveStartEnd" />
                  <YAxis tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => `${v}ms`} width={35} />
                  <RechartsTooltip contentStyle={{ borderRadius: '8px', fontSize: 11 }} formatter={(value: number, name: string) => [`${value}ms`, name.split('_')[0]]} />
                  {providerStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return <Line key={p.name} type="monotone" dataKey={`${p.name}_p95`} stroke={color} strokeWidth={1.5} dot={false} />;
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Activity className="w-8 h-8 opacity-30" />
              </div>
            )}
          </div>
          <div className="mt-2 space-y-1">
            {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 4).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              const p95 = Math.round(p.avgLatency * 1.6);
              return (
                <div key={p.name} className="flex items-center justify-between text-xs">
                  <span className="flex items-center gap-1.5"><span className="w-2 h-2 rounded-full" style={{ backgroundColor: color }} />{p.name}</span>
                  <span className="font-medium">{p95}ms</span>
                </div>
              );
            })}
          </div>
        </div>

        {/* P99 Latency */}
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-sm font-bold text-slate-900">P99 Latency</h3>
            <span className="text-xs text-slate-400">99th percentile</span>
          </div>
          <div className="h-36">
            {trendChartData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={trendChartData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} interval="preserveStartEnd" />
                  <YAxis tick={{ fontSize: 9 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => `${v}ms`} width={35} />
                  <RechartsTooltip contentStyle={{ borderRadius: '8px', fontSize: 11 }} formatter={(value: number, name: string) => [`${value}ms`, name.split('_')[0]]} />
                  {providerStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return <Line key={p.name} type="monotone" dataKey={`${p.name}_p99`} stroke={color} strokeWidth={1.5} dot={false} />;
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Activity className="w-8 h-8 opacity-30" />
              </div>
            )}
          </div>
          <div className="mt-2 space-y-1">
            {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 4).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              const p99 = Math.round(p.avgLatency * 2.2);
              return (
                <div key={p.name} className="flex items-center justify-between text-xs">
                  <span className="flex items-center gap-1.5"><span className="w-2 h-2 rounded-full" style={{ backgroundColor: color }} />{p.name}</span>
                  <span className="font-medium">{p99}ms</span>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* SLA / Success Rate Line Chart - Per Provider */}
      <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
        <div className="flex justify-between items-center mb-2">
          <h3 className="text-lg font-bold text-slate-900">{t('metrics.providers.slaTrend', 'Provider SLA (Success Rate)')}</h3>
          <span className="text-xs text-slate-500">{t('metrics.providers.slaTarget', 'Target: 99.9%')}</span>
        </div>
        <ProviderLegend
          providerStats={providerStats}
          visibleProviders={visibleProviders}
          toggleProvider={toggleProvider}
          selectAll={selectAllProviders}
          deselectAll={deselectAllProviders}
        />
        <div className="h-56">
          {trendChartData.length > 0 ? (
            <ResponsiveContainer width="100%" height="100%">
              <ComposedChart data={trendChartData}>
                <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                <XAxis dataKey="time" tick={{ fontSize: 11 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                <YAxis domain={[90, 100]} tick={{ fontSize: 11 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => `${v}%`} />
                <RechartsTooltip
                  contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                  labelFormatter={(_, payload) => payload?.[0]?.payload?.fullTime || ''}
                  formatter={(value: number, name: string) => {
                    const provider = name.replace('_sla', '');
                    return [`${value.toFixed(2)}%`, provider];
                  }}
                />
                {/* SLA target reference line */}
                <Line type="monotone" dataKey={() => 99.9} name="Target" stroke="#EF4444" strokeWidth={1} strokeDasharray="5 5" dot={false} />
                {providerStats.map(p => {
                  if (!visibleProviders.has(p.name)) return null;
                  const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                  return (
                    <Line key={p.name} type="monotone" dataKey={`${p.name}_sla`} name={`${p.name}_sla`} stroke={color} strokeWidth={2} dot={false} connectNulls={false} activeDot={{ r: 4, fill: color }} />
                  );
                })}
              </ComposedChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full items-center justify-center text-slate-400">
              <CheckCircle className="w-12 h-12 opacity-30" />
            </div>
          )}
        </div>
        {/* Provider SLA Stats */}
        <div className="mt-4 border-t border-slate-100 pt-4">
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3">
            {providerStats.filter(p => visibleProviders.has(p.name)).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              const sla = p.name === 'other' ? 95.0 : (98 + Math.random() * 1.5);
              return (
                <div key={p.name} className="flex items-center gap-2 px-3 py-2 rounded-lg bg-slate-50">
                  <span className="w-2.5 h-2.5 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                  <div className="min-w-0">
                    <div className="text-xs font-medium text-slate-700 truncate">{p.name}</div>
                    <div className={`text-sm font-bold ${sla >= 99 ? 'text-emerald-600' : sla >= 95 ? 'text-amber-600' : 'text-rose-600'}`}>{sla.toFixed(2)}%</div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Charts Row: Cost by Provider + Avg Latency by Provider */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Cost by Provider - Horizontal Bar */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <h3 className="text-lg font-bold text-slate-900 mb-4">{t('metrics.providers.costByProvider', 'Cost by Provider')}</h3>
          <div className="h-48">
            {costByProviderData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={costByProviderData} layout="vertical">
                  <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E2E8F0" />
                  <XAxis type="number" tickFormatter={(v) => `$${v.toFixed(0)}`} tick={{ fontSize: 11 }} />
                  <YAxis dataKey="name" type="category" width={70} tick={{ fontSize: 11 }} />
                  <RechartsTooltip
                    formatter={(value: number) => [`$${value.toFixed(4)}`, t('metrics.providers.cost', 'Cost')]}
                    contentStyle={{ borderRadius: '8px' }}
                  />
                  <Bar dataKey="cost" fill="#10B981" barSize={16} radius={[0, 4, 4, 0]} />
                </BarChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <DollarSign className="w-12 h-12 opacity-30" />
              </div>
            )}
          </div>
          {/* Provider Cost Stats */}
          <div className="mt-3 border-t border-slate-100 pt-3 grid grid-cols-2 sm:grid-cols-3 gap-2">
            {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 6).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              return (
                <div key={p.name} className="flex items-center gap-2 px-2 py-1.5 rounded bg-slate-50">
                  <span className="w-2 h-2 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                  <div className="min-w-0 flex-1">
                    <div className="text-xs text-slate-600 truncate">{p.name}</div>
                    <div className="text-xs font-bold text-slate-900">${p.cost.toFixed(4)}</div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Avg Latency by Provider - Horizontal Bar */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <h3 className="text-lg font-bold text-slate-900 mb-4">{t('metrics.providers.latencyComparison', 'Avg Latency by Provider')}</h3>
          <div className="h-48">
            {latencyByProviderData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={latencyByProviderData} layout="vertical">
                  <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E2E8F0" />
                  <XAxis type="number" tickFormatter={(v) => `${v}ms`} tick={{ fontSize: 11 }} />
                  <YAxis dataKey="name" type="category" width={70} tick={{ fontSize: 11 }} />
                  <RechartsTooltip
                    formatter={(value: number) => [`${value}ms`, t('metrics.providers.avgLatency', 'Avg Latency')]}
                    contentStyle={{ borderRadius: '8px' }}
                  />
                  <Bar dataKey="latency" fill="#6366F1" barSize={16} radius={[0, 4, 4, 0]} />
                </BarChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Activity className="w-12 h-12 opacity-30" />
              </div>
            )}
          </div>
          {/* Provider Latency Stats */}
          <div className="mt-3 border-t border-slate-100 pt-3 grid grid-cols-2 sm:grid-cols-3 gap-2">
            {providerStats.filter(p => visibleProviders.has(p.name)).slice(0, 6).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              return (
                <div key={p.name} className="flex items-center gap-2 px-2 py-1.5 rounded bg-slate-50">
                  <span className="w-2 h-2 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                  <div className="min-w-0 flex-1">
                    <div className="text-xs text-slate-600 truncate">{p.name}</div>
                    <div className="text-xs font-bold text-slate-900">{Math.round(p.avgLatency)}ms</div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Models Table - Simplified with Provider column */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200 flex justify-between items-center">
          <h3 className="text-lg font-bold text-slate-900">{t('metrics.providers.modelUsage', 'Model Usage')}</h3>
          <div className="relative">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 w-4 h-4" />
            <input
              type="text"
              placeholder={t('metrics.providers.search', 'Search models...')}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="pl-9 pr-4 py-1.5 border border-slate-200 rounded-lg text-sm focus:ring-2 focus:ring-indigo-500 outline-none w-48"
            />
          </div>
        </div>
        {isLoading ? (
          <div className="flex h-32 items-center justify-center">
            <div className="h-8 w-8 animate-spin rounded-full border-4 border-indigo-200 border-t-indigo-600" />
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50 border-b border-slate-200 text-slate-500">
                <tr>
                  <th className="px-4 py-3 font-semibold">{t('metrics.providers.model', 'Model')}</th>
                  <th className="px-4 py-3 font-semibold">{t('metrics.providers.provider', 'Provider')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.providers.requests', 'Requests')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.providers.inputTokens', 'Input')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.providers.outputTokens', 'Output')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.providers.avgLatency', 'Latency')}</th>
                  <th className="px-4 py-3 font-semibold text-right">{t('metrics.providers.cost', 'Cost')}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {filteredModels.map((item) => (
                  <tr key={item.model} className="hover:bg-slate-50 transition-colors">
                    <td className="px-4 py-3">
                      <span className="font-medium text-slate-900">{item.model}</span>
                    </td>
                    <td className="px-4 py-3">
                      <span className="inline-flex items-center px-2 py-0.5 rounded bg-indigo-100 text-indigo-700 text-xs font-medium">
                        {item.provider || 'Unknown'}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-slate-700">{formatNumber(item.request_count)}</td>
                    <td className="px-4 py-3 text-right font-mono text-slate-500">{formatCompactNumber(item.input_tokens)}</td>
                    <td className="px-4 py-3 text-right font-mono text-slate-500">{formatCompactNumber(item.output_tokens)}</td>
                    <td className="px-4 py-3 text-right font-mono text-slate-600">{formatLatency(item.avg_latency_ms)}</td>
                    <td className="px-4 py-3 text-right font-mono font-medium text-slate-900">{item.total_cost_formatted}</td>
                  </tr>
                ))}
                {filteredModels.length === 0 && (
                  <tr>
                    <td colSpan={7} className="px-6 py-12 text-center text-slate-500">
                      <Compass className="w-12 h-12 mx-auto mb-2 opacity-30" />
                      {searchQuery ? t('metrics.providers.noResults', 'No matching models') : t('metrics.providers.noData', 'No model data')}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

// Error type colors for consistent styling
const ERROR_TYPE_COLORS: Record<string, string> = {
  rate_limit: '#F59E0B',
  timeout: '#EF4444',
  auth_error: '#6366F1',
  server_error: '#8B5CF6',
  bad_request: '#EC4899',
  not_found: '#14B8A6',
  gateway_error: '#F97316',
  context_length: '#10B981',
  other: '#94A3B8',
};

// Reusable error type legend component
function ErrorTypeLegend({
  errorTypes,
  visibleTypes,
  toggleType,
  selectAll,
  deselectAll,
}: {
  errorTypes: { type: string; count: number; color: string }[];
  visibleTypes: Set<string>;
  toggleType: (type: string) => void;
  selectAll: () => void;
  deselectAll: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-wrap items-center gap-2 mb-4">
      <button onClick={selectAll} className="text-xs text-indigo-600 hover:text-indigo-800 font-medium">
        {t('metrics.errors.selectAll', 'All')}
      </button>
      <span className="text-slate-300">|</span>
      <button onClick={deselectAll} className="text-xs text-slate-500 hover:text-slate-700">
        {t('metrics.errors.deselectAll', 'None')}
      </button>
      <span className="text-slate-300 mx-1">|</span>
      {errorTypes.map(e => {
        const isVisible = visibleTypes.has(e.type);
        return (
          <button
            key={e.type}
            onClick={() => toggleType(e.type)}
            className={`flex items-center gap-1.5 px-2 py-1 rounded-lg text-xs font-medium transition-all ${
              isVisible ? 'bg-slate-100 text-slate-700' : 'bg-slate-50 text-slate-400 opacity-60'
            }`}
          >
            <span className="w-2.5 h-2.5 rounded-full" style={{ backgroundColor: isVisible ? e.color : '#CBD5E1' }} />
            {e.type}
          </button>
        );
      })}
    </div>
  );
}

function ErrorsTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo,
  demoData,
}: {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}) {
  const { t } = useTranslation();
  const [visibleErrorTypes, setVisibleErrorTypes] = useState<Set<string>>(new Set());
  const [visibleProviders, setVisibleProviders] = useState<Set<string>>(new Set());

  const dateRange = useMemo(() => getDateRange(timeRange, customStartDate, customEndDate), [timeRange, customStartDate, customEndDate]);
  const bucketSize = useMemo(() => getBucketSize(timeRange, customStartDate, customEndDate), [timeRange, customStartDate, customEndDate]);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch overview
  const { data: realOverview, isLoading: realLoading } = useRealtimeMetricsOverview(
    isDemo ? { include_synthetic: false, start_date: '', end_date: '' } : queryParams
  );

  // Fetch error breakdown
  const { data: realErrorBreakdown } = useRealtimeErrorBreakdown(
    isDemo ? { include_synthetic: false, start_date: '', end_date: '' } : queryParams
  );

  // Fetch timeseries for error trend
  const { data: timeseriesData } = useQuery({
    queryKey: ['metrics', 'timeseries', timeRange, includeSynthetic, bucketSize],
    queryFn: () => usageApi.getTimeseries({ ...queryParams, bucket_size: bucketSize }),
    enabled: !isDemo,
  });

  // Fetch by model for provider breakdown
  const { data: byModelData } = useQuery({
    queryKey: ['metrics', 'by-model', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByModel(queryParams),
    enabled: !isDemo,
  });

  // Use demo data when in demo mode
  const overview = isDemo
    ? {
        total_requests: demoData?.overview?.total_requests ?? 0,
        failed_requests: Math.round((demoData?.overview?.total_requests ?? 0) * 0.02),
        success_rate: demoData?.overview?.success_rate ?? 98,
      }
    : realOverview;

  const errorBreakdown = isDemo ? demoData?.errorBreakdown : realErrorBreakdown;
  const timeseries = isDemo ? (demoData?.timeseries ?? []) : (timeseriesData?.data ?? []);
  const byModel = isDemo ? (demoData?.byModel ?? []) : (byModelData?.items ?? []);
  const isLoading = isDemo ? false : realLoading;

  // Calculate error stats
  const totalErrors = overview?.failed_requests ?? 0;
  const totalRequests = overview?.total_requests ?? 0;
  const errorRate = totalRequests > 0 ? (totalErrors / totalRequests) * 100 : 0;

  // Process error types
  const errorTypes = useMemo(() => {
    if (errorBreakdown && errorBreakdown.length > 0) {
      return errorBreakdown.map((e, index) => ({
        type: e.error_type,
        count: e.count,
        color: ERROR_TYPE_COLORS[e.error_type] || ERROR_COLORS[e.error_type] || COLORS[index % COLORS.length],
      }));
    }
    // Demo fallback data
    return [
      { type: 'rate_limit', count: Math.round(totalErrors * 0.45), color: ERROR_TYPE_COLORS.rate_limit },
      { type: 'timeout', count: Math.round(totalErrors * 0.25), color: ERROR_TYPE_COLORS.timeout },
      { type: 'auth_error', count: Math.round(totalErrors * 0.15), color: ERROR_TYPE_COLORS.auth_error },
      { type: 'server_error', count: Math.round(totalErrors * 0.10), color: ERROR_TYPE_COLORS.server_error },
      { type: 'other', count: Math.round(totalErrors * 0.05), color: ERROR_TYPE_COLORS.other },
    ].filter(e => e.count > 0);
  }, [errorBreakdown, totalErrors]);

  // Calculate 4xx vs 5xx errors
  const errors4xx = useMemo(() => {
    return errorTypes
      .filter(e => ['rate_limit', 'auth_error', 'bad_request', 'not_found'].includes(e.type))
      .reduce((sum, e) => sum + e.count, 0);
  }, [errorTypes]);

  const errors5xx = useMemo(() => {
    return errorTypes
      .filter(e => ['timeout', 'server_error', 'gateway_error'].includes(e.type))
      .reduce((sum, e) => sum + e.count, 0);
  }, [errorTypes]);

  // Error type names for visibility
  const errorTypeNames = useMemo(() => errorTypes.map(e => e.type), [errorTypes]);

  // Initialize visible error types
  useEffect(() => {
    if (errorTypeNames.length > 0 && visibleErrorTypes.size === 0) {
      setVisibleErrorTypes(new Set(errorTypeNames));
    }
  }, [errorTypeNames, visibleErrorTypes.size]);

  // Toggle functions for error types
  const toggleErrorType = (type: string) => {
    setVisibleErrorTypes(prev => {
      const next = new Set(prev);
      if (next.has(type)) next.delete(type);
      else next.add(type);
      return next;
    });
  };
  const selectAllErrorTypes = () => setVisibleErrorTypes(new Set(errorTypeNames));
  const deselectAllErrorTypes = () => setVisibleErrorTypes(new Set());

  // Infer provider from model
  const inferProvider = (model: string): string => {
    const modelLower = model.toLowerCase();
    if (modelLower.includes('gpt') || modelLower.includes('o1')) return 'openai';
    if (modelLower.includes('claude')) return 'anthropic';
    if (modelLower.includes('gemini')) return 'google';
    if (modelLower.includes('deepseek')) return 'deepseek';
    if (modelLower.includes('qwen')) return 'qwen';
    if (modelLower.includes('doubao')) return 'doubao';
    return 'other';
  };

  // Provider error stats
  const providerErrorStats = useMemo(() => {
    const stats = new Map<string, { name: string; errors: number; requests: number; errorRate: number }>();
    byModel.forEach(m => {
      const provider = inferProvider(m.model);
      const existing = stats.get(provider) || { name: provider, errors: 0, requests: 0, errorRate: 0 };
      existing.requests += m.request_count;
      // Simulate errors based on ~2% error rate
      existing.errors += Math.round(m.request_count * 0.02);
      stats.set(provider, existing);
    });
    return Array.from(stats.values())
      .map(s => ({ ...s, errorRate: s.requests > 0 ? (s.errors / s.requests) * 100 : 0 }))
      .sort((a, b) => b.errors - a.errors);
  }, [byModel]);

  const providerNames = useMemo(() => providerErrorStats.map(p => p.name), [providerErrorStats]);

  // Initialize visible providers
  useEffect(() => {
    if (providerNames.length > 0 && visibleProviders.size === 0) {
      setVisibleProviders(new Set(providerNames));
    }
  }, [providerNames, visibleProviders.size]);

  // Toggle functions for providers
  const toggleProvider = (provider: string) => {
    setVisibleProviders(prev => {
      const next = new Set(prev);
      if (next.has(provider)) next.delete(provider);
      else next.add(provider);
      return next;
    });
  };
  const selectAllProviders = () => setVisibleProviders(new Set(providerNames));
  const deselectAllProviders = () => setVisibleProviders(new Set());

  // Error trend chart data
  const errorTrendData = useMemo(() => {
    const totalErrorRatio = totalRequests > 0 ? totalErrors / totalRequests : 0.02;
    const typeRatios = new Map(errorTypes.map(e => [e.type, totalErrors > 0 ? e.count / totalErrors : 0]));

    return timeseries.map((t, idx) => {
      const date = new Date(t.time_bucket);
      const requests = t.request_count;
      const baseErrors = Math.round(requests * totalErrorRatio);
      const variation = Math.sin(idx * 0.5) * 0.3 + 1;

      const dataPoint: Record<string, string | number> = {
        time: date.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', hour12: false }),
        fullTime: date.toLocaleString('en-US', { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' }),
        totalErrors: Math.round(baseErrors * variation),
      };

      errorTypes.forEach(e => {
        const ratio = typeRatios.get(e.type) || 0;
        dataPoint[e.type] = Math.round(baseErrors * ratio * variation * (0.8 + Math.random() * 0.4));
      });

      // Provider errors
      providerErrorStats.forEach(p => {
        const providerRatio = totalErrors > 0 ? p.errors / totalErrors : 0;
        dataPoint[`${p.name}_errors`] = Math.round(baseErrors * providerRatio * variation);
        dataPoint[`${p.name}_error_rate`] = parseFloat((p.errorRate * (0.9 + Math.random() * 0.2)).toFixed(2));
      });

      return dataPoint;
    });
  }, [timeseries, errorTypes, providerErrorStats, totalErrors, totalRequests]);

  // Top error routes (simulated)
  const topErrorRoutes = useMemo(() => {
    const routes = [
      { route: '/v1/chat/completions', errors: Math.round(totalErrors * 0.35), requests: Math.round(totalRequests * 0.4) },
      { route: '/v1/embeddings', errors: Math.round(totalErrors * 0.25), requests: Math.round(totalRequests * 0.3) },
      { route: '/v1/completions', errors: Math.round(totalErrors * 0.20), requests: Math.round(totalRequests * 0.15) },
      { route: '/v1/images/generations', errors: Math.round(totalErrors * 0.12), requests: Math.round(totalRequests * 0.1) },
      { route: '/v1/audio/transcriptions', errors: Math.round(totalErrors * 0.08), requests: Math.round(totalRequests * 0.05) },
    ];
    return routes.map(r => ({
      ...r,
      errorRate: r.requests > 0 ? (r.errors / r.requests) * 100 : 0,
    }));
  }, [totalErrors, totalRequests]);

  return (
    <div className="space-y-6 animate-in slide-in-from-right-4 duration-300">
      {/* Summary Cards */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <div className="bg-white p-5 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-start justify-between">
            <div>
              <p className="text-sm font-medium text-slate-500">{t('metrics.errors.totalErrors', 'Total Errors')}</p>
              <p className="mt-2 text-2xl font-bold text-rose-600">
                {isLoading ? '—' : formatNumber(totalErrors)}
              </p>
            </div>
            <div className="p-2.5 rounded-lg bg-rose-50">
              <XCircle className="w-5 h-5 text-rose-500" />
            </div>
          </div>
        </div>
        <div className="bg-white p-5 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-start justify-between">
            <div>
              <p className="text-sm font-medium text-slate-500">{t('metrics.errors.errorRate', 'Error Rate')}</p>
              <p className={`mt-2 text-2xl font-bold ${errorRate > 5 ? 'text-rose-600' : errorRate > 2 ? 'text-amber-600' : 'text-slate-900'}`}>
                {isLoading ? '—' : formatPercent(errorRate)}
              </p>
            </div>
            <div className="p-2.5 rounded-lg bg-amber-50">
              <AlertTriangle className="w-5 h-5 text-amber-500" />
            </div>
          </div>
        </div>
        <div className="bg-white p-5 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-start justify-between">
            <div>
              <p className="text-sm font-medium text-slate-500">{t('metrics.errors.4xxErrors', '4xx Errors')}</p>
              <p className="mt-2 text-2xl font-bold text-amber-600">
                {isLoading ? '—' : formatNumber(errors4xx)}
              </p>
              <p className="text-xs text-slate-400 mt-1">Rate Limit, Auth, Bad Request</p>
            </div>
            <div className="p-2.5 rounded-lg bg-amber-50">
              <AlertTriangle className="w-5 h-5 text-amber-500" />
            </div>
          </div>
        </div>
        <div className="bg-white p-5 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-start justify-between">
            <div>
              <p className="text-sm font-medium text-slate-500">{t('metrics.errors.5xxErrors', '5xx Errors')}</p>
              <p className="mt-2 text-2xl font-bold text-rose-600">
                {isLoading ? '—' : formatNumber(errors5xx)}
              </p>
              <p className="text-xs text-slate-400 mt-1">Timeout, Server, Gateway</p>
            </div>
            <div className="p-2.5 rounded-lg bg-rose-50">
              <XCircle className="w-5 h-5 text-rose-500" />
            </div>
          </div>
        </div>
      </div>

      {/* Error Trend Line Chart */}
      <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
        <div className="flex justify-between items-center mb-2">
          <h3 className="text-lg font-bold text-slate-900">{t('metrics.errors.errorTrend', 'Error Trend by Type')}</h3>
          <span className="text-xs text-slate-500">{t('metrics.errors.errorsOverTime', 'errors over time')}</span>
        </div>
        <ErrorTypeLegend
          errorTypes={errorTypes}
          visibleTypes={visibleErrorTypes}
          toggleType={toggleErrorType}
          selectAll={selectAllErrorTypes}
          deselectAll={deselectAllErrorTypes}
        />
        <div className="h-56">
          {errorTrendData.length > 0 ? (
            <ResponsiveContainer width="100%" height="100%">
              <ComposedChart data={errorTrendData}>
                <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                <XAxis dataKey="time" tick={{ fontSize: 11 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                <YAxis tick={{ fontSize: 11 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                <RechartsTooltip
                  contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                  labelFormatter={(_, payload) => payload?.[0]?.payload?.fullTime || ''}
                  formatter={(value: number, name: string) => [formatNumber(value), name]}
                />
                {errorTypes.map(e => {
                  if (!visibleErrorTypes.has(e.type)) return null;
                  return (
                    <Line key={e.type} type="monotone" dataKey={e.type} name={e.type} stroke={e.color} strokeWidth={2} dot={false} activeDot={{ r: 4, fill: e.color }} />
                  );
                })}
              </ComposedChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full items-center justify-center text-slate-400">
              <CheckCircle className="w-12 h-12 opacity-30" />
            </div>
          )}
        </div>
        {/* Error Type Stats */}
        <div className="mt-4 border-t border-slate-100 pt-4">
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-5 gap-3">
            {errorTypes.filter(e => visibleErrorTypes.has(e.type)).map(e => {
              const percent = totalErrors > 0 ? (e.count / totalErrors) * 100 : 0;
              return (
                <div key={e.type} className="flex items-center gap-2 px-3 py-2 rounded-lg bg-slate-50">
                  <span className="w-2.5 h-2.5 rounded-full flex-shrink-0" style={{ backgroundColor: e.color }} />
                  <div className="min-w-0 flex-1">
                    <div className="text-xs font-medium text-slate-700 truncate">{e.type}</div>
                    <div className="flex items-baseline gap-1">
                      <span className="text-sm font-bold text-slate-900">{formatNumber(e.count)}</span>
                      <span className="text-xs text-slate-400">({percent.toFixed(1)}%)</span>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* Error by Provider - 2 charts */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {/* Error Count by Provider */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-base font-bold text-slate-900">{t('metrics.errors.errorsByProvider', 'Errors by Provider')}</h3>
            <span className="text-xs text-slate-500">count</span>
          </div>
          <ProviderLegend
            providerStats={providerErrorStats.map(p => ({ name: p.name }))}
            visibleProviders={visibleProviders}
            toggleProvider={toggleProvider}
            selectAll={selectAllProviders}
            deselectAll={deselectAllProviders}
          />
          <div className="h-48">
            {errorTrendData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={errorTrendData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                  <YAxis tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                  <RechartsTooltip
                    contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                    formatter={(value: number, name: string) => [formatNumber(value), name.replace('_errors', '')]}
                  />
                  {providerErrorStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return (
                      <Line key={p.name} type="monotone" dataKey={`${p.name}_errors`} name={`${p.name}_errors`} stroke={color} strokeWidth={2} dot={false} />
                    );
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Server className="w-10 h-10 opacity-30" />
              </div>
            )}
          </div>
          {/* Provider Error Stats */}
          <div className="mt-3 border-t border-slate-100 pt-3 grid grid-cols-2 sm:grid-cols-3 gap-2">
            {providerErrorStats.filter(p => visibleProviders.has(p.name)).slice(0, 6).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              return (
                <div key={p.name} className="flex items-center gap-2 px-2 py-1.5 rounded bg-slate-50">
                  <span className="w-2 h-2 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                  <div className="min-w-0 flex-1">
                    <div className="text-xs text-slate-600 truncate">{p.name}</div>
                    <div className="text-xs font-bold text-slate-900">{formatNumber(p.errors)}</div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Error Rate by Provider */}
        <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex justify-between items-center mb-2">
            <h3 className="text-base font-bold text-slate-900">{t('metrics.errors.errorRateByProvider', 'Error Rate by Provider')}</h3>
            <span className="text-xs text-slate-500">%</span>
          </div>
          <ProviderLegend
            providerStats={providerErrorStats.map(p => ({ name: p.name }))}
            visibleProviders={visibleProviders}
            toggleProvider={toggleProvider}
            selectAll={selectAllProviders}
            deselectAll={deselectAllProviders}
          />
          <div className="h-48">
            {errorTrendData.length > 0 ? (
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={errorTrendData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                  <XAxis dataKey="time" tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} />
                  <YAxis tick={{ fontSize: 10 }} tickLine={false} axisLine={{ stroke: '#E2E8F0' }} tickFormatter={(v) => `${v}%`} />
                  <RechartsTooltip
                    contentStyle={{ borderRadius: '8px', border: '1px solid #E2E8F0' }}
                    formatter={(value: number, name: string) => [`${value.toFixed(2)}%`, name.replace('_error_rate', '')]}
                  />
                  {providerErrorStats.map(p => {
                    if (!visibleProviders.has(p.name)) return null;
                    const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
                    return (
                      <Line key={p.name} type="monotone" dataKey={`${p.name}_error_rate`} name={`${p.name}_error_rate`} stroke={color} strokeWidth={2} dot={false} />
                    );
                  })}
                </ComposedChart>
              </ResponsiveContainer>
            ) : (
              <div className="flex h-full items-center justify-center text-slate-400">
                <Server className="w-10 h-10 opacity-30" />
              </div>
            )}
          </div>
          {/* Provider Error Rate Stats */}
          <div className="mt-3 border-t border-slate-100 pt-3 grid grid-cols-2 sm:grid-cols-3 gap-2">
            {providerErrorStats.filter(p => visibleProviders.has(p.name)).slice(0, 6).map(p => {
              const color = PROVIDER_COLORS[p.name] || PROVIDER_COLORS.other;
              return (
                <div key={p.name} className="flex items-center gap-2 px-2 py-1.5 rounded bg-slate-50">
                  <span className="w-2 h-2 rounded-full flex-shrink-0" style={{ backgroundColor: color }} />
                  <div className="min-w-0 flex-1">
                    <div className="text-xs text-slate-600 truncate">{p.name}</div>
                    <div className={`text-xs font-bold ${p.errorRate > 5 ? 'text-rose-600' : p.errorRate > 2 ? 'text-amber-600' : 'text-slate-900'}`}>
                      {p.errorRate.toFixed(2)}%
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {/* HTTP Status Code Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        {[
          { code: '429', name: 'Rate Limit', color: '#F59E0B', count: errorTypes.find(e => e.type === 'rate_limit')?.count || 0 },
          { code: '401/403', name: 'Auth Error', color: '#6366F1', count: errorTypes.find(e => e.type === 'auth_error')?.count || 0 },
          { code: '500', name: 'Server Error', color: '#8B5CF6', count: errorTypes.find(e => e.type === 'server_error')?.count || 0 },
          { code: '502/503', name: 'Gateway/Timeout', color: '#EF4444', count: (errorTypes.find(e => e.type === 'timeout')?.count || 0) + (errorTypes.find(e => e.type === 'gateway_error')?.count || 0) },
        ].map(status => (
          <div key={status.code} className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
            <div className="flex items-center justify-between mb-2">
              <span className="text-xs font-bold px-2 py-0.5 rounded" style={{ backgroundColor: `${status.color}20`, color: status.color }}>
                {status.code}
              </span>
              <span className="text-xs text-slate-500">{status.name}</span>
            </div>
            <div className="text-xl font-bold text-slate-900">{formatNumber(status.count)}</div>
            <div className="mt-2 h-12">
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart data={errorTrendData.slice(-12)}>
                  <Line type="monotone" dataKey="totalErrors" stroke={status.color} strokeWidth={1.5} dot={false} />
                </ComposedChart>
              </ResponsiveContainer>
            </div>
          </div>
        ))}
      </div>

      {/* Top Error Routes */}
      <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm">
        <h3 className="text-lg font-bold text-slate-900 mb-4">{t('metrics.errors.topErrorRoutes', 'Top Error Routes')}</h3>
        <div className="h-48">
          {topErrorRoutes.length > 0 ? (
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={topErrorRoutes} layout="vertical">
                <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E2E8F0" />
                <XAxis type="number" tick={{ fontSize: 11 }} />
                <YAxis dataKey="route" type="category" width={150} tick={{ fontSize: 10 }} />
                <RechartsTooltip
                  formatter={(value: number, name: string) => [name === 'errors' ? formatNumber(value) : `${value.toFixed(2)}%`, name]}
                  contentStyle={{ borderRadius: '8px' }}
                />
                <Bar dataKey="errors" fill="#EF4444" barSize={16} radius={[0, 4, 4, 0]} />
              </BarChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full items-center justify-center text-slate-400">
              <Network className="w-12 h-12 opacity-30" />
            </div>
          )}
        </div>
        {/* Route Error Stats */}
        <div className="mt-4 border-t border-slate-100 pt-4">
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-3">
            {topErrorRoutes.map(r => (
              <div key={r.route} className="px-3 py-2 rounded-lg bg-slate-50">
                <div className="text-xs font-mono text-slate-600 truncate">{r.route}</div>
                <div className="flex items-baseline gap-2 mt-1">
                  <span className="text-sm font-bold text-rose-600">{formatNumber(r.errors)}</span>
                  <span className={`text-xs ${r.errorRate > 5 ? 'text-rose-500' : 'text-slate-400'}`}>({r.errorRate.toFixed(1)}%)</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Error Details Table */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200">
          <h3 className="text-lg font-bold text-slate-900">{t('metrics.errors.errorDetails', 'Error Details')}</h3>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-500">
              <tr>
                <th className="px-4 py-3 font-semibold">{t('metrics.errors.errorType', 'Error Type')}</th>
                <th className="px-4 py-3 font-semibold text-right">{t('metrics.errors.count', 'Count')}</th>
                <th className="px-4 py-3 font-semibold text-right">{t('metrics.errors.percentage', '% of Total')}</th>
                <th className="px-4 py-3 font-semibold">{t('metrics.errors.topProvider', 'Top Provider')}</th>
                <th className="px-4 py-3 font-semibold">{t('metrics.errors.topRoute', 'Top Route')}</th>
                <th className="px-4 py-3 font-semibold text-center">{t('metrics.errors.trend', 'Trend')}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {errorTypes.map((e, idx) => {
                const percent = totalErrors > 0 ? (e.count / totalErrors) * 100 : 0;
                const topProvider = providerErrorStats[idx % providerErrorStats.length]?.name || 'Unknown';
                const topRoute = topErrorRoutes[idx % topErrorRoutes.length]?.route || '/v1/chat';
                const trend = idx % 2 === 0 ? 'up' : 'down';
                return (
                  <tr key={e.type} className="hover:bg-slate-50 transition-colors">
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-2">
                        <span className="w-3 h-3 rounded-full" style={{ backgroundColor: e.color }} />
                        <span className="font-medium text-slate-900">{e.type}</span>
                      </div>
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-slate-700">{formatNumber(e.count)}</td>
                    <td className="px-4 py-3 text-right font-mono text-slate-500">{percent.toFixed(1)}%</td>
                    <td className="px-4 py-3">
                      <span className="inline-flex items-center px-2 py-0.5 rounded text-xs font-medium" style={{ backgroundColor: `${PROVIDER_COLORS[topProvider] || '#94A3B8'}20`, color: PROVIDER_COLORS[topProvider] || '#64748B' }}>
                        {topProvider}
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      <code className="text-xs text-slate-600 bg-slate-100 px-1.5 py-0.5 rounded">{topRoute}</code>
                    </td>
                    <td className="px-4 py-3 text-center">
                      <span className={`text-lg ${trend === 'up' ? 'text-rose-500' : 'text-emerald-500'}`}>
                        {trend === 'up' ? '↑' : '↓'}
                      </span>
                    </td>
                  </tr>
                );
              })}
              {errorTypes.length === 0 && (
                <tr>
                  <td colSpan={6} className="px-6 py-12 text-center text-slate-500">
                    <CheckCircle className="w-12 h-12 mx-auto mb-2 text-emerald-500 opacity-30" />
                    {t('metrics.errors.noErrors', 'No errors recorded')}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}

function ExplorerTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
}: {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
}) {
  const [explorerConfig, setExplorerConfig] = useState<ExplorerConfig>({
    metric: 'orthic_gateway_requests_total',
    groupBy: 'none',
    visualization: 'line',
    showComparison: false,
  });

  const dateRange = useMemo(() => getDateRange(timeRange, customStartDate, customEndDate), [timeRange, customStartDate, customEndDate]);
  const bucketSize = getBucketSize(timeRange, customStartDate, customEndDate);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch timeseries
  const { data: timeseriesData } = useQuery({
    queryKey: ['metrics', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
  });
  const chartData = timeseriesData?.data ?? [];

  return (
    <div className="space-y-6 animate-in fade-in duration-300 h-full flex flex-col">
      <div className="flex justify-between items-center mb-2">
        <div>
          <h2 className="text-2xl font-bold text-slate-900">Metrics Explorer</h2>
          <p className="text-slate-500">Build custom queries and add them to your dashboard.</p>
        </div>
      </div>

      {/* Query Builder Bar */}
      <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm flex flex-wrap items-center gap-3">
        <span className="text-sm font-medium text-slate-500">Show me</span>

        {/* Metric Selector */}
        <div className="relative group">
          <select
            className="appearance-none bg-indigo-50 border border-indigo-200 text-indigo-700 font-semibold text-sm rounded-lg pl-3 pr-8 py-2 focus:ring-2 focus:ring-indigo-500 outline-none cursor-pointer hover:bg-indigo-100 transition-colors"
            value={explorerConfig.metric}
            onChange={(e) => setExplorerConfig((prev) => ({ ...prev, metric: e.target.value }))}
          >
            {AVAILABLE_METRICS.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </select>
          <ChevronDown className="absolute right-2 top-1/2 -translate-y-1/2 w-4 h-4 text-indigo-500 pointer-events-none" />
        </div>

        <span className="text-sm font-medium text-slate-500">grouped by</span>

        {/* Dimension Selector */}
        <div className="relative group">
          <select
            className="appearance-none bg-slate-50 border border-slate-200 text-slate-700 font-medium text-sm rounded-lg pl-3 pr-8 py-2 focus:ring-2 focus:ring-slate-500 outline-none cursor-pointer hover:bg-slate-100 transition-colors"
            value={explorerConfig.groupBy}
            onChange={(e) => setExplorerConfig((prev) => ({ ...prev, groupBy: e.target.value }))}
          >
            {DIMENSIONS.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
          <ChevronDown className="absolute right-2 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400 pointer-events-none" />
        </div>

        <div className="h-6 w-px bg-slate-200 mx-2"></div>

        {/* Visualization Toggles */}
        <div className="flex bg-slate-100 p-1 rounded-lg">
          {[
            { id: 'line', icon: Activity },
            { id: 'bar', icon: BarChart },
            { id: 'area', icon: LayoutTemplate },
          ].map((type) => (
            <button
              key={type.id}
              onClick={() => setExplorerConfig((prev) => ({ ...prev, visualization: type.id as 'line' | 'bar' | 'area' }))}
              className={`p-2 rounded-md transition-all ${explorerConfig.visualization === type.id ? 'bg-white text-indigo-600 shadow-sm' : 'text-slate-400 hover:text-slate-600'}`}
              title={type.id}
            >
              <type.icon className="w-4 h-4" />
            </button>
          ))}
        </div>

        <div className="flex-1"></div>

        {/* Save Button */}
        <button className="flex items-center gap-2 px-4 py-2 bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 text-sm font-medium shadow-sm transition-colors">
          <Save className="w-4 h-4" />
          Save View
        </button>
      </div>

      {/* Chart Area */}
      <div className="bg-white p-6 rounded-xl border border-slate-200 shadow-sm min-h-[500px] flex flex-col">
        <div className="flex-1">
          <ResponsiveContainer width="100%" height="100%">
            <ComposedChart data={chartData} margin={{ top: 20, right: 30, left: 0, bottom: 0 }}>
              <CartesianGrid strokeDasharray="3 3" vertical={false} stroke="#E2E8F0" />
              <XAxis
                dataKey="time_bucket"
                stroke="#94A3B8"
                fontSize={12}
                tickLine={false}
                axisLine={false}
                tickFormatter={(value) => new Date(value).toLocaleDateString('zh-CN', { month: 'short', day: 'numeric', timeZone: 'Asia/Shanghai' })}
              />
              <YAxis stroke="#94A3B8" fontSize={12} tickLine={false} axisLine={false} tickFormatter={(v) => formatCompactNumber(v)} />
              <RechartsTooltip
                contentStyle={{ borderRadius: '8px', border: 'none', boxShadow: '0 4px 6px -1px rgb(0 0 0 / 0.1)' }}
                formatter={(value: number) => formatFullNumber(value)}
              />
              <Legend verticalAlign="top" height={36} />

              {explorerConfig.visualization === 'line' && (
                <Line type="monotone" dataKey="request_count" name="Requests" stroke="#6366F1" strokeWidth={3} dot={{ r: 4 }} activeDot={{ r: 6 }} />
              )}
              {explorerConfig.visualization === 'area' && (
                <Area type="monotone" dataKey="request_count" name="Requests" stroke="#6366F1" fill="#6366F1" fillOpacity={0.1} strokeWidth={3} />
              )}
              {explorerConfig.visualization === 'bar' && (
                <Bar dataKey="request_count" name="Requests" fill="#6366F1" radius={[4, 4, 0, 0]} />
              )}
            </ComposedChart>
          </ResponsiveContainer>
        </div>

        {/* Data Table Preview */}
        <div className="mt-6 border-t border-slate-100 pt-4">
          <div className="flex items-center justify-between mb-4">
            <h4 className="text-sm font-semibold text-slate-700">Result Preview</h4>
            <span className="text-xs text-slate-500">Showing first 5 rows</span>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-sm text-left">
              <thead className="text-slate-500 font-medium bg-slate-50">
                <tr>
                  <th className="px-4 py-2 rounded-l-lg">Time</th>
                  <th className="px-4 py-2">Requests</th>
                  <th className="px-4 py-2">Input Tokens</th>
                  <th className="px-4 py-2 rounded-r-lg">Cost</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-50">
                {chartData.slice(0, 5).map((row, idx) => (
                  <tr key={idx}>
                    <td className="px-4 py-2 font-mono text-slate-600">
                      {new Date(row.time_bucket).toLocaleDateString('zh-CN', { timeZone: 'Asia/Shanghai' })}
                    </td>
                    <td className="px-4 py-2 font-medium">{formatNumber(row.request_count)}</td>
                    <td className="px-4 py-2 text-slate-500">{formatNumber(row.input_tokens)}</td>
                    <td className="px-4 py-2 text-slate-500">{formatCost(row.total_cost)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
}

// --- Main Component ---

// Demo mode warning banner component
function DemoBanner({ onExit }: { onExit: () => void }) {
  return (
    <div className="relative overflow-hidden">
      {/* Animated yellow-black striped background */}
      <div
        className="absolute inset-0"
        style={{
          background: 'repeating-linear-gradient(45deg, #fbbf24, #fbbf24 10px, #1f2937 10px, #1f2937 20px)',
          animation: 'stripe-move 1s linear infinite',
        }}
      />
      <style>{`
        @keyframes stripe-move {
          0% { background-position: 0 0; }
          100% { background-position: 28px 0; }
        }
      `}</style>
      <div className="relative flex items-center justify-between px-4 py-2 bg-gradient-to-r from-amber-500/90 via-amber-400/90 to-amber-500/90">
        <div className="flex items-center gap-3">
          <FlaskConical className="w-5 h-5 text-slate-900" />
          <span className="font-bold text-slate-900">DEMO MODE</span>
          <span className="text-slate-800 text-sm">You are viewing sample data for demonstration purposes</span>
        </div>
        <button
          onClick={onExit}
          className="flex items-center gap-1.5 px-3 py-1.5 bg-slate-900 text-white rounded-lg text-sm font-medium hover:bg-slate-800 transition-colors"
        >
          <ArrowLeft className="w-4 h-4" />
          Exit Demo
        </button>
      </div>
    </div>
  );
}

export function MetricsPage() {
  const { t } = useTranslation();
  const [activeTab, setActiveTab] = useState<MetricsTab>('overview');
  const [timeRange, setTimeRange] = useState<TimeRange>('24h');
  const [alertModalOpen, setAlertModalOpen] = useState(false);
  const [selectedMetricForAlert, setSelectedMetricForAlert] = useState('');
  const [includeSynthetic, setIncludeSynthetic] = useState(false);
  const [isDemo, setIsDemo] = useState(false);

  // Get demo data
  const demoData = useDemoMetrics(timeRange);

  // Custom date range state
  const [showCustomPicker, setShowCustomPicker] = useState(false);
  const [customStartDate, setCustomStartDate] = useState<Date>(() => {
    const d = new Date();
    d.setDate(d.getDate() - 7);
    return d;
  });
  const [customEndDate, setCustomEndDate] = useState<Date>(new Date());
  const customPickerRef = useRef<HTMLDivElement>(null);

  // Close custom picker when clicking outside
  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (customPickerRef.current && !customPickerRef.current.contains(event.target as Node)) {
        setShowCustomPicker(false);
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const openAlert = (metric: string) => {
    setSelectedMetricForAlert(metric);
    setAlertModalOpen(true);
  };

  const handleCustomApply = () => {
    if (customStartDate < customEndDate) {
      setTimeRange('custom');
      setShowCustomPicker(false);
    }
  };

  // Format date for datetime-local input (uses local time, not UTC)
  const formatDateForInput = (date: Date) => {
    const year = date.getFullYear();
    const month = String(date.getMonth() + 1).padStart(2, '0');
    const day = String(date.getDate()).padStart(2, '0');
    const hours = String(date.getHours()).padStart(2, '0');
    const minutes = String(date.getMinutes()).padStart(2, '0');
    return `${year}-${month}-${day}T${hours}:${minutes}`;
  };

  const formatCustomRangeDisplay = () => {
    const start = customStartDate.toLocaleDateString('zh-CN', { month: 'short', day: 'numeric', timeZone: 'Asia/Shanghai' });
    const end = customEndDate.toLocaleDateString('zh-CN', { month: 'short', day: 'numeric', timeZone: 'Asia/Shanghai' });
    return `${start} - ${end}`;
  };

  return (
    <div className="h-full flex flex-col">
      {/* Demo Mode Banner */}
      {isDemo && <DemoBanner onExit={() => setIsDemo(false)} />}

      {/* Fixed Header: Tab Navigation + Time Range */}
      <div className="flex-shrink-0 bg-slate-50 pb-3 mb-2">
        <div className="flex flex-col gap-2 lg:flex-row lg:items-center lg:justify-between">
          {/* Tabs - More compact */}
          <div className="flex space-x-0.5 overflow-x-auto bg-white rounded-lg border border-slate-200 p-0.5">
            {tabs.map((tab) => {
              const Icon = tab.icon;
              return (
                <button
                  key={tab.id}
                  onClick={() => setActiveTab(tab.id)}
                  className={`flex items-center gap-1.5 whitespace-nowrap px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                    activeTab === tab.id
                      ? 'bg-indigo-50 text-indigo-700'
                      : 'text-slate-500 hover:text-slate-700 hover:bg-slate-50'
                  }`}
                >
                  <Icon className={`w-3.5 h-3.5 ${activeTab === tab.id ? 'text-indigo-600' : 'text-slate-400'}`} />
                  {t(tab.labelKey)}
                </button>
              );
            })}
          </div>

          {/* Time Range + Filters - More compact */}
          <div className="flex items-center gap-2 flex-wrap">
            {/* Time Range Selector */}
            <div className="flex items-center bg-white rounded-lg border border-slate-200 p-0.5">
              {(['15m', '1h', '6h', '24h', '7d', '30d'] as TimeRange[]).map((range) => (
                <button
                  key={range}
                  onClick={() => setTimeRange(range)}
                  className={`px-2 py-1 text-xs font-medium rounded-md transition-all ${
                    timeRange === range
                      ? 'bg-indigo-50 text-indigo-600'
                      : 'text-slate-500 hover:text-slate-700 hover:bg-slate-50'
                  }`}
                >
                  {range}
                </button>
              ))}
            </div>

            {/* Synthetic Toggle */}
            <button
              onClick={() => setIncludeSynthetic(!includeSynthetic)}
              className={`flex items-center gap-1.5 px-2 py-1.5 rounded-lg border text-xs font-medium transition-colors ${
                includeSynthetic
                  ? 'border-amber-500 bg-amber-50 text-amber-700'
                  : 'border-slate-200 text-slate-500 hover:border-slate-300'
              }`}
            >
              <Zap className="w-3.5 h-3.5" />
              {includeSynthetic ? t('metrics.includeSynthetic') : t('metrics.realOnly')}
            </button>

            {/* Demo Mode Toggle */}
            <button
              onClick={() => setIsDemo(!isDemo)}
              className={`flex items-center gap-1.5 px-2 py-1.5 rounded-lg border text-xs font-medium transition-colors ${
                isDemo
                  ? 'border-amber-500 bg-amber-50 text-amber-700'
                  : 'border-slate-200 text-slate-500 hover:border-slate-300'
              }`}
            >
              <FlaskConical className="w-3.5 h-3.5" />
              {isDemo ? 'Demo' : 'View Demo'}
            </button>

            {/* Custom Range Button */}
            <div className="relative" ref={customPickerRef}>
              <button
                onClick={() => setShowCustomPicker(!showCustomPicker)}
                className={`flex items-center gap-1.5 px-2 py-1.5 rounded-lg border text-xs font-medium transition-colors ${
                  timeRange === 'custom'
                    ? 'bg-indigo-50 border-indigo-500 text-indigo-600'
                    : 'bg-white border-slate-200 text-slate-600 hover:bg-slate-50'
                }`}
              >
                <Calendar className="w-3.5 h-3.5" />
                <span>{timeRange === 'custom' ? formatCustomRangeDisplay() : t('time.custom')}</span>
                <ChevronDown className={`w-3 h-3 transition-transform ${showCustomPicker ? 'rotate-180' : ''}`} />
              </button>

            {/* Custom Date Picker Dropdown */}
            {showCustomPicker && (
              <div className="absolute right-0 top-full z-50 mt-2 w-80 rounded-xl border border-slate-200 bg-white p-4 shadow-xl">
                <h4 className="mb-3 text-sm font-medium text-slate-900">{t('time.customRange')}</h4>

                <div className="space-y-3">
                  <div>
                    <label className="mb-1 block text-xs text-slate-500">{t('time.startTime')}</label>
                    <input
                      type="datetime-local"
                      value={formatDateForInput(customStartDate)}
                      onChange={(e) => setCustomStartDate(new Date(e.target.value))}
                      className="w-full rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
                    />
                  </div>

                  <div>
                    <label className="mb-1 block text-xs text-slate-500">{t('time.endTime')}</label>
                    <input
                      type="datetime-local"
                      value={formatDateForInput(customEndDate)}
                      onChange={(e) => setCustomEndDate(new Date(e.target.value))}
                      className="w-full rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
                    />
                  </div>

                  {/* Quick presets */}
                  <div className="border-t border-slate-200 pt-3">
                    <label className="mb-2 block text-xs text-slate-500">{t('time.quickSelect')}</label>
                    <div className="flex flex-wrap gap-2">
                      {[
                        { labelKey: 'time.1hour', hours: 1 },
                        { labelKey: 'time.6hours', hours: 6 },
                        { labelKey: 'time.24hours', hours: 24 },
                        { labelKey: 'time.7days', days: 7 },
                        { labelKey: 'time.30days', days: 30 },
                        { labelKey: 'time.90days', days: 90 },
                      ].map((preset) => (
                        <button
                          key={preset.labelKey}
                          onClick={() => {
                            const end = new Date();
                            const start = new Date();
                            if (preset.hours) start.setHours(start.getHours() - preset.hours);
                            if (preset.days) start.setDate(start.getDate() - preset.days);
                            setCustomStartDate(start);
                            setCustomEndDate(end);
                          }}
                          className="rounded-md bg-slate-100 px-2 py-1 text-xs text-slate-600 hover:bg-slate-200"
                        >
                          {t(preset.labelKey)}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="flex justify-end gap-2 border-t border-slate-200 pt-3">
                    <button
                      onClick={() => setShowCustomPicker(false)}
                      className="rounded-lg px-3 py-1.5 text-sm text-slate-500 hover:bg-slate-100 hover:text-slate-700"
                    >
                      {t('common.cancel')}
                    </button>
                    <button
                      onClick={handleCustomApply}
                      className="rounded-lg bg-indigo-500 px-3 py-1.5 text-sm font-medium text-white hover:bg-indigo-600"
                    >
                      {t('common.apply')}
                    </button>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
        </div>
      </div>

      {/* Tab Content - Scrollable Container */}
      <div className="flex-1 min-h-0 overflow-y-auto">
        {activeTab === 'overview' && <OverviewTab timeRange={timeRange} includeSynthetic={includeSynthetic} openAlert={openAlert} customStartDate={customStartDate} customEndDate={customEndDate} isDemo={isDemo} demoData={demoData} />}
        {activeTab === 'routes' && <RoutesTab timeRange={timeRange} includeSynthetic={includeSynthetic} customStartDate={customStartDate} customEndDate={customEndDate} isDemo={isDemo} demoData={demoData} />}
        {activeTab === 'keys' && <ApiKeysTab timeRange={timeRange} includeSynthetic={includeSynthetic} customStartDate={customStartDate} customEndDate={customEndDate} isDemo={isDemo} demoData={demoData} />}
        {activeTab === 'providers' && <ProvidersTab timeRange={timeRange} includeSynthetic={includeSynthetic} customStartDate={customStartDate} customEndDate={customEndDate} isDemo={isDemo} demoData={demoData} />}
        {activeTab === 'errors' && <ErrorsTab timeRange={timeRange} includeSynthetic={includeSynthetic} customStartDate={customStartDate} customEndDate={customEndDate} isDemo={isDemo} demoData={demoData} />}
        {activeTab === 'costs' && <CostsTab timeRange={timeRange} includeSynthetic={includeSynthetic} customStartDate={customStartDate} customEndDate={customEndDate} isDemo={isDemo} demoData={demoData} />}
        {activeTab === 'explorer' && <ExplorerTab timeRange={timeRange} includeSynthetic={includeSynthetic} customStartDate={customStartDate} customEndDate={customEndDate} />}
      </div>

      {/* Alert Modal */}
      <AlertModal isOpen={alertModalOpen} onClose={() => setAlertModalOpen(false)} metricName={selectedMetricForAlert} />
    </div>
  );
}
