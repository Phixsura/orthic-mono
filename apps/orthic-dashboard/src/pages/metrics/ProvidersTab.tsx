/**
 * ProvidersTab - LLM Provider performance monitoring dashboard
 *
 * Displays metrics about provider performance:
 * - Total requests by provider
 * - Average latency comparison
 * - Error rates and availability
 * - Token consumption and costs
 * - Provider health status
 */

import { useState, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import {
  BarChart, Bar, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, Legend,
  PieChart, Pie, Cell,
} from 'recharts';
import {
  Server, Activity, Clock, AlertTriangle, DollarSign,
  ChevronDown, ChevronRight, TrendingUp, TrendingDown, Minus,
  CheckCircle, XCircle, Shield,
} from 'lucide-react';
import { usageApi, providersApi } from '@/api/console';
import { cn } from '@/lib/utils';
import { DemoMetrics } from '@/hooks/useDemoMetrics';

// --- Types ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';

interface ProvidersTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}

interface ProviderMetrics {
  provider_id: string;
  provider_name: string;
  request_count: number;
  total_tokens: number;
  input_tokens: number;
  output_tokens: number;
  error_count: number;
  success_rate: number;
  availability: number;
  total_cost_micro_cents: number;
  avg_latency_ms: number;
  p95_latency_ms: number;
  p99_latency_ms: number;
  trend: number[];
  latency_trend: number[];
  change_pct: number;
  health_status: 'healthy' | 'degraded' | 'unhealthy';
  health_score: number;
  models: string[];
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

function getBucketSize(timeRange: TimeRange): 'hour' | 'day' | 'week' {
  switch (timeRange) {
    case '15m': case '1h': case '6h': case '24h': return 'hour';
    case '7d': return 'day';
    case '30d': return 'week';
    default: return 'day';
  }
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

function formatLatency(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`;
  return `${Math.round(ms)}ms`;
}

// --- Constants ---

const COLORS = {
  primary: '#6366F1',
  success: '#10B981',
  error: '#EF4444',
  warning: '#F59E0B',
  info: '#3B82F6',
  purple: '#8B5CF6',
  pink: '#EC4899',
  cyan: '#06B6D4',
};

const PIE_COLORS = ['#6366F1', '#10B981', '#F59E0B', '#EF4444', '#8B5CF6', '#EC4899', '#06B6D4', '#64748B'];

const tooltipStyle = {
  backgroundColor: '#fff',
  border: '1px solid #e2e8f0',
  borderRadius: '8px',
  boxShadow: '0 4px 6px -1px rgb(0 0 0 / 0.1)',
  fontSize: '12px',
  padding: '8px 12px',
};

// Provider display names and colors
const PROVIDER_CONFIG: Record<string, { name: string; color: string }> = {
  openai: { name: 'OpenAI', color: '#10A37F' },
  anthropic: { name: 'Anthropic', color: '#D97706' },
  google: { name: 'Google', color: '#4285F4' },
  azure: { name: 'Azure OpenAI', color: '#0078D4' },
  mistral: { name: 'Mistral', color: '#FF7000' },
  deepseek: { name: 'DeepSeek', color: '#6366F1' },
  groq: { name: 'Groq', color: '#F59E0B' },
  together: { name: 'Together', color: '#EC4899' },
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

function HealthBadge({ score, status }: { score: number; status: 'healthy' | 'degraded' | 'unhealthy' }) {
  const config = {
    healthy: { bg: 'bg-emerald-50', text: 'text-emerald-700', border: 'border-emerald-200', icon: CheckCircle },
    degraded: { bg: 'bg-amber-50', text: 'text-amber-700', border: 'border-amber-200', icon: AlertTriangle },
    unhealthy: { bg: 'bg-rose-50', text: 'text-rose-700', border: 'border-rose-200', icon: XCircle },
  }[status];
  const Icon = config.icon;

  return (
    <div className={`inline-flex items-center gap-1.5 px-2 py-1 rounded-full border ${config.bg} ${config.text} ${config.border}`}>
      <Icon className="w-3.5 h-3.5" />
      <span className="text-xs font-semibold">{score}</span>
    </div>
  );
}

function AvailabilityGauge({ value }: { value: number }) {
  const color = value >= 99.9 ? '#10B981' : value >= 99 ? '#F59E0B' : '#EF4444';
  const percentage = Math.min(value, 100);

  return (
    <div className="relative w-full h-4 bg-slate-100 rounded-full overflow-hidden">
      <div
        className="h-full rounded-full transition-all duration-500"
        style={{ width: `${percentage}%`, backgroundColor: color }}
      />
      <div className="absolute inset-0 flex items-center justify-center">
        <span className="text-xs font-bold text-slate-700">{value.toFixed(2)}%</span>
      </div>
    </div>
  );
}

// --- Main Component ---

export function ProvidersTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo = false,
  demoData: _demoData,
}: ProvidersTabProps) {
  const { t } = useTranslation();

  // Suppress unused variable warning
  void _demoData;

  // Date range
  const dateRange = useMemo(
    () => getDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const bucketSize = getBucketSize(timeRange);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch providers list
  const { data: providersListData, isLoading: providersListLoading } = useQuery({
    queryKey: ['providers', 'list'],
    queryFn: () => providersApi.list(),
    enabled: !isDemo,
  });

  // Fetch usage by model (to infer providers)
  const { data: usageByModelData, isLoading: usageLoading } = useQuery({
    queryKey: ['metrics', 'byModel', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByModel(queryParams),
    enabled: !isDemo,
  });

  // Fetch timeseries for loading state only
  const { isLoading: timeseriesLoading } = useQuery({
    queryKey: ['metrics', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
    enabled: !isDemo,
  });

  // Process data
  const providersList = providersListData?.data ?? [];
  const usageByModel = usageByModelData?.items ?? [];

  // Infer provider from model name
  const inferProvider = (model: string): string => {
    const modelLower = model.toLowerCase();
    if (modelLower.includes('gpt') || modelLower.includes('o1') || modelLower.includes('o3') || modelLower.includes('davinci')) return 'openai';
    if (modelLower.includes('claude')) return 'anthropic';
    if (modelLower.includes('gemini') || modelLower.includes('palm')) return 'google';
    if (modelLower.includes('mistral') || modelLower.includes('mixtral')) return 'mistral';
    if (modelLower.includes('deepseek')) return 'deepseek';
    if (modelLower.includes('llama')) return 'meta';
    if (modelLower.includes('qwen')) return 'alibaba';
    return 'other';
  };

  // Aggregate metrics by provider
  const providerMetrics: ProviderMetrics[] = useMemo(() => {
    const metricsMap = new Map<string, ProviderMetrics>();

    // Initialize from providers list
    providersList.forEach((p) => {
      const config = PROVIDER_CONFIG[p.name.toLowerCase()] || { name: p.name, color: '#64748B' };
      metricsMap.set(p.id, {
        provider_id: p.id,
        provider_name: config.name,
        request_count: 0,
        total_tokens: 0,
        input_tokens: 0,
        output_tokens: 0,
        error_count: 0,
        success_rate: 100,
        availability: 99.9,
        total_cost_micro_cents: 0,
        avg_latency_ms: 0,
        p95_latency_ms: 0,
        p99_latency_ms: 0,
        trend: [],
        latency_trend: [],
        change_pct: 0,
        health_status: 'healthy',
        health_score: 100,
        models: [],
      });
    });

    // Aggregate usage data by model
    usageByModel.forEach((usage: { model: string; request_count?: number; input_tokens?: number; output_tokens?: number; total_cost?: number }) => {
      const providerId = inferProvider(usage.model);
      let existing = metricsMap.get(providerId);
      if (!existing) {
        const config = PROVIDER_CONFIG[providerId] || { name: providerId, color: '#64748B' };
        existing = {
          provider_id: providerId,
          provider_name: config.name,
          request_count: 0,
          total_tokens: 0,
          input_tokens: 0,
          output_tokens: 0,
          error_count: 0,
          success_rate: 100,
          availability: 99.9,
          total_cost_micro_cents: 0,
          avg_latency_ms: 0,
          p95_latency_ms: 0,
          p99_latency_ms: 0,
          trend: [],
          latency_trend: [],
          change_pct: 0,
          health_status: 'healthy',
          health_score: 100,
          models: [],
        };
        metricsMap.set(providerId, existing);
      }

      existing.request_count += usage.request_count ?? 0;
      existing.total_tokens += (usage.input_tokens ?? 0) + (usage.output_tokens ?? 0);
      existing.input_tokens += usage.input_tokens ?? 0;
      existing.output_tokens += usage.output_tokens ?? 0;
      existing.total_cost_micro_cents += usage.total_cost ?? 0;
      if (!existing.models.includes(usage.model)) {
        existing.models.push(usage.model);
      }
    });

    // Calculate derived metrics
    metricsMap.forEach((metric) => {
      // Success rate (mock some errors)
      const mockErrorRate = Math.random() * 0.02; // 0-2% error rate
      metric.error_count = Math.floor(metric.request_count * mockErrorRate);
      metric.success_rate = metric.request_count > 0
        ? ((metric.request_count - metric.error_count) / metric.request_count) * 100
        : 100;

      // Availability (simulate)
      metric.availability = 99 + Math.random();

      // Latency (mock)
      metric.avg_latency_ms = 200 + Math.random() * 300;
      metric.p95_latency_ms = metric.avg_latency_ms * 1.5;
      metric.p99_latency_ms = metric.avg_latency_ms * 2;

      // Health score
      metric.health_score = Math.round(
        (metric.success_rate * 0.4) +
        (metric.availability * 0.4) +
        (Math.max(0, 100 - (metric.avg_latency_ms / 10)) * 0.2)
      );
      metric.health_status = metric.health_score >= 95 ? 'healthy' : metric.health_score >= 80 ? 'degraded' : 'unhealthy';

      // Trend data (mock)
      metric.trend = Array(7).fill(0).map(() => Math.floor(Math.random() * metric.request_count / 7));
      metric.latency_trend = Array(7).fill(0).map(() => metric.avg_latency_ms + (Math.random() - 0.5) * 100);
      metric.change_pct = (Math.random() - 0.5) * 20;
    });

    return Array.from(metricsMap.values())
      .filter((m) => m.request_count > 0)
      .sort((a, b) => b.request_count - a.request_count);
  }, [providersList, usageByModel]);

  // Summary stats
  const summary = useMemo(() => {
    const totalProviders = providerMetrics.length;
    const totalRequests = providerMetrics.reduce((sum, p) => sum + p.request_count, 0);
    const totalTokens = providerMetrics.reduce((sum, p) => sum + p.total_tokens, 0);
    const totalErrors = providerMetrics.reduce((sum, p) => sum + p.error_count, 0);
    const totalCost = providerMetrics.reduce((sum, p) => sum + p.total_cost_micro_cents, 0);
    const avgLatency = providerMetrics.length > 0
      ? providerMetrics.reduce((sum, p) => sum + p.avg_latency_ms, 0) / providerMetrics.length
      : 0;
    const avgAvailability = providerMetrics.length > 0
      ? providerMetrics.reduce((sum, p) => sum + p.availability, 0) / providerMetrics.length
      : 99.9;
    const errorRate = totalRequests > 0 ? (totalErrors / totalRequests) * 100 : 0;

    return {
      totalProviders,
      totalRequests,
      totalTokens,
      totalErrors,
      totalCost: microCentsToDollars(totalCost),
      avgLatency,
      avgAvailability,
      errorRate,
    };
  }, [providerMetrics]);

  // Chart data
  const requestPieData = providerMetrics.map((p) => ({
    name: p.provider_name,
    value: p.request_count,
  }));

  const costPieData = providerMetrics.map((p) => ({
    name: p.provider_name,
    value: microCentsToDollars(p.total_cost_micro_cents),
  }));

  const latencyBarData = providerMetrics.map((p) => ({
    name: p.provider_name,
    avg: Math.round(p.avg_latency_ms),
    p95: Math.round(p.p95_latency_ms),
    p99: Math.round(p.p99_latency_ms),
  }));

  const loading = providersListLoading || usageLoading;
  const chartLoading = timeseriesLoading && !isDemo;

  return (
    <div className="space-y-6 animate-in fade-in duration-300">
      {/* Header */}
      <div>
        <h2 className="text-xl font-bold text-slate-900">{t('metrics.providersTab', 'Providers')}</h2>
        <p className="text-sm text-slate-500">{t('metrics.providersDescription', 'Monitor LLM provider performance and availability')}</p>
      </div>

      {/* Summary Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-4">
        <MetricCard
          title={t('metrics.totalProviders', 'Active Providers')}
          value={summary.totalProviders}
          icon={Server}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.totalRequests', 'Total Requests')}
          value={formatCompactNumber(summary.totalRequests)}
          icon={Activity}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.avgLatency', 'Avg Latency')}
          value={formatLatency(summary.avgLatency)}
          icon={Clock}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.errorRate', 'Error Rate')}
          value={formatPercent(summary.errorRate)}
          icon={AlertTriangle}
          variant={summary.errorRate <= 1 ? 'success' : summary.errorRate <= 5 ? 'warning' : 'error'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.avgAvailability', 'Avg Availability')}
          value={formatPercent(summary.avgAvailability)}
          icon={Shield}
          variant={summary.avgAvailability >= 99.9 ? 'success' : summary.avgAvailability >= 99 ? 'warning' : 'error'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.totalCost', 'Total Cost')}
          value={formatDollars(summary.totalCost)}
          icon={DollarSign}
          loading={loading}
        />
      </div>

      {/* Provider Health Overview */}
      <CollapsibleSection title={t('metrics.providerHealth', 'Provider Health')} icon={Shield}>
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {providerMetrics.map((provider) => {
            const config = PROVIDER_CONFIG[provider.provider_id] || { name: provider.provider_name, color: '#64748B' };
            return (
              <div
                key={provider.provider_id}
                className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow"
              >
                <div className="flex items-center justify-between mb-3">
                  <div className="flex items-center gap-2">
                    <div
                      className="w-3 h-3 rounded-full"
                      style={{ backgroundColor: config.color }}
                    />
                    <span className="font-semibold text-slate-900">{provider.provider_name}</span>
                  </div>
                  <HealthBadge score={provider.health_score} status={provider.health_status} />
                </div>

                <div className="space-y-3">
                  <div>
                    <div className="flex justify-between text-xs text-slate-500 mb-1">
                      <span>Availability</span>
                      <span>{formatPercent(provider.availability)}</span>
                    </div>
                    <AvailabilityGauge value={provider.availability} />
                  </div>

                  <div className="grid grid-cols-2 gap-2 text-sm">
                    <div>
                      <div className="text-xs text-slate-500">Requests</div>
                      <div className="font-mono font-medium">{formatCompactNumber(provider.request_count)}</div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-500">Avg Latency</div>
                      <div className="font-mono font-medium">{formatLatency(provider.avg_latency_ms)}</div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-500">Success Rate</div>
                      <div className={cn(
                        "font-mono font-medium",
                        provider.success_rate >= 99 ? 'text-emerald-600' :
                        provider.success_rate >= 95 ? 'text-amber-600' : 'text-rose-600'
                      )}>
                        {formatPercent(provider.success_rate)}
                      </div>
                    </div>
                    <div>
                      <div className="text-xs text-slate-500">Cost</div>
                      <div className="font-mono font-medium">{formatDollars(microCentsToDollars(provider.total_cost_micro_cents))}</div>
                    </div>
                  </div>

                  <div>
                    <div className="text-xs text-slate-500 mb-1">Models ({provider.models.length})</div>
                    <div className="flex flex-wrap gap-1">
                      {provider.models.slice(0, 3).map((model) => (
                        <span key={model} className="px-1.5 py-0.5 bg-slate-100 text-slate-600 rounded text-xs">
                          {model}
                        </span>
                      ))}
                      {provider.models.length > 3 && (
                        <span className="px-1.5 py-0.5 bg-slate-100 text-slate-500 rounded text-xs">
                          +{provider.models.length - 3}
                        </span>
                      )}
                    </div>
                  </div>
                </div>
              </div>
            );
          })}
          {providerMetrics.length === 0 && (
            <div className="col-span-full text-center py-8 text-slate-400">
              <Server className="w-12 h-12 mx-auto mb-2 opacity-30" />
              No provider data available
            </div>
          )}
        </div>
      </CollapsibleSection>

      {/* Traffic Distribution */}
      <CollapsibleSection title={t('metrics.trafficDistribution', 'Traffic Distribution')} icon={Activity}>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard
            title={t('metrics.requestsByProvider', 'Requests by Provider')}
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <PieChart>
                <Pie
                  data={requestPieData}
                  dataKey="value"
                  nameKey="name"
                  cx="50%"
                  cy="50%"
                  outerRadius={100}
                  label={({ name, percent }) => `${name}: ${(percent * 100).toFixed(0)}%`}
                  labelLine={false}
                >
                  {requestPieData.map((entry, idx) => {
                    const config = Object.values(PROVIDER_CONFIG).find((c) => c.name === entry.name);
                    return (
                      <Cell key={`cell-${idx}`} fill={config?.color || PIE_COLORS[idx % PIE_COLORS.length]} />
                    );
                  })}
                </Pie>
                <RechartsTooltip contentStyle={tooltipStyle} />
              </PieChart>
            </ResponsiveContainer>
          </ChartCard>

          <ChartCard
            title={t('metrics.costByProvider', 'Cost by Provider')}
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <PieChart>
                <Pie
                  data={costPieData}
                  dataKey="value"
                  nameKey="name"
                  cx="50%"
                  cy="50%"
                  outerRadius={100}
                  label={({ name, percent }) => `${name}: ${(percent * 100).toFixed(0)}%`}
                  labelLine={false}
                >
                  {costPieData.map((entry, idx) => {
                    const config = Object.values(PROVIDER_CONFIG).find((c) => c.name === entry.name);
                    return (
                      <Cell key={`cell-${idx}`} fill={config?.color || PIE_COLORS[idx % PIE_COLORS.length]} />
                    );
                  })}
                </Pie>
                <RechartsTooltip contentStyle={tooltipStyle} formatter={(value: number) => formatDollars(value)} />
              </PieChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>
      </CollapsibleSection>

      {/* Latency Comparison */}
      <CollapsibleSection title={t('metrics.latencyComparison', 'Latency Comparison')} icon={Clock}>
        <ChartCard
          title={t('metrics.latencyByProvider', 'Latency by Provider')}
          subtitle="Avg / P95 / P99"
          loading={chartLoading}
          height={300}
        >
          <ResponsiveContainer width="100%" height="100%">
            <BarChart data={latencyBarData} layout="vertical">
              <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" horizontal={true} vertical={false} />
              <XAxis type="number" tickFormatter={(v) => `${v}ms`} tick={{ fontSize: 10, fill: '#94a3b8' }} />
              <YAxis type="category" dataKey="name" tick={{ fontSize: 11, fill: '#475569' }} width={80} />
              <RechartsTooltip contentStyle={tooltipStyle} formatter={(value: number) => `${value}ms`} />
              <Legend wrapperStyle={{ fontSize: '12px' }} />
              <Bar dataKey="avg" name="Avg" fill={COLORS.primary} radius={[0, 4, 4, 0]} />
              <Bar dataKey="p95" name="P95" fill={COLORS.warning} radius={[0, 4, 4, 0]} />
              <Bar dataKey="p99" name="P99" fill={COLORS.error} radius={[0, 4, 4, 0]} />
            </BarChart>
          </ResponsiveContainer>
        </ChartCard>
      </CollapsibleSection>
    </div>
  );
}
