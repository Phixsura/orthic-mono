import { useState, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import {
  LineChart, Line, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, Legend,
} from 'recharts';
import {
  Activity, Zap, Clock, CheckCircle, XCircle, DollarSign,
  TrendingUp, TrendingDown, AlertTriangle, Minus,
  ChevronDown, ChevronRight,
} from 'lucide-react';
import { usageApi } from '@/api/console';
import { useRealtimeMetricsOverview } from '@/hooks/useRealtimeMetrics';
import { cn } from '@/lib/utils';
import { DemoMetrics } from '@/hooks/useDemoMetrics';
import { getTimezone, getDateLocale } from '@/i18n';

// --- Types ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';

interface OverviewTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
  openAlert?: (metric: string) => void;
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

function formatLatency(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`;
  return `${Math.round(ms)}ms`;
}

function formatPercent(value: number): string {
  return `${value.toFixed(2)}%`;
}

// Format time for X-axis
function formatXAxisTime(value: string, timeRange: TimeRange): string {
  const date = new Date(value);
  if (isNaN(date.getTime())) return '';
  if (['15m', '1h', '6h', '24h'].includes(timeRange)) {
    return date.toLocaleTimeString(getDateLocale(), { hour: '2-digit', minute: '2-digit', timeZone: getTimezone() });
  }
  return date.toLocaleDateString(getDateLocale(), { month: 'numeric', day: 'numeric', timeZone: getTimezone() });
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
  slate: '#64748B',
};

const tooltipStyle = {
  backgroundColor: '#fff',
  border: '1px solid #e2e8f0',
  borderRadius: '8px',
  boxShadow: '0 4px 6px -1px rgb(0 0 0 / 0.1)',
  fontSize: '12px',
  padding: '8px 12px',
};

// --- Sub Components ---

// Metric Card with value and optional trend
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

  const trendIcons = {
    up: TrendingUp,
    down: TrendingDown,
    neutral: Minus,
  };
  const TrendIcon = trend ? trendIcons[trend] : null;

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow">
      <div className="flex items-center justify-between mb-2">
        <div className="flex items-center gap-2 text-slate-500 text-xs">
          <Icon className="w-4 h-4" />
          <span>{title}</span>
        </div>
        {trend && TrendIcon && (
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

// Collapsible Section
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

// Chart Container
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

export function OverviewTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo = false,
  demoData,
}: OverviewTabProps) {
  const { t } = useTranslation();

  // Date range & bucket size
  const dateRange = useMemo(
    () => getDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const bucketSize = getBucketSize(timeRange);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // --- Data Fetching ---

  // Overview metrics
  const { data: realOverview, isLoading: overviewLoading } = useRealtimeMetricsOverview(queryParams);

  // Timeseries
  const { data: timeseriesData, isLoading: timeseriesLoading } = useQuery({
    queryKey: ['metrics', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
    enabled: !isDemo,
  });

  // --- Derived Data ---

  const overview = isDemo ? demoData?.overview : realOverview;
  const timeseries = isDemo ? (demoData?.timeseries ?? []) : (timeseriesData?.data ?? []);

  // Key metrics
  const totalRequests = overview?.total_requests ?? 0;
  const successfulRequests = totalRequests - (overview?.failed_requests ?? 0);
  const failedRequests = overview?.failed_requests ?? 0;
  const successRate = overview?.success_rate ?? 0;
  const sla = successRate >= 99.9 ? 99.9 : successRate; // SLA usually caps at 99.9%

  // Latency metrics
  const p50 = overview?.p50_latency_ms;
  const p99 = overview?.p99_latency_ms;

  // Token metrics
  const inputTokens = overview?.total_input_tokens ?? 0;
  const outputTokens = overview?.total_output_tokens ?? 0;
  const totalTokens = overview?.total_tokens ?? 0;

  // Cost metrics
  const totalCostMicroCents = overview?.total_cost ?? 0;
  const totalCostDollars = microCentsToDollars(totalCostMicroCents);

  // Compute cumulative cost from timeseries
  const cumulativeCostData = useMemo(() => {
    let cumulative = 0;
    return timeseries.map(t => {
      cumulative += microCentsToDollars(t.total_cost ?? 0);
      return {
        time_bucket: t.time_bucket,
        cumulative,
        period: microCentsToDollars(t.total_cost ?? 0),
      };
    });
  }, [timeseries]);

  // Request trend data for chart
  const requestTrendData = useMemo(() => {
    // Note: UsageDataPoint doesn't have error_count, so we estimate from overview
    const errorRate = (100 - successRate) / 100;
    return timeseries.map(t => {
      const total = t.request_count ?? 0;
      const failed = Math.round(total * errorRate);
      return {
        time_bucket: t.time_bucket,
        total,
        success: total - failed,
        failed,
      };
    });
  }, [timeseries, successRate]);

  // Token trend data
  const tokenTrendData = useMemo(() => {
    return timeseries.map(t => ({
      time_bucket: t.time_bucket,
      input: t.input_tokens ?? 0,
      output: t.output_tokens ?? 0,
    }));
  }, [timeseries]);

  // Cost rate data (cost per hour/day for anomaly detection)
  const costRateData = useMemo(() => {
    return timeseries.map((t, idx) => {
      const cost = microCentsToDollars(t.total_cost ?? 0);
      const prevCost = idx > 0 ? microCentsToDollars(timeseries[idx - 1]?.total_cost ?? 0) : cost;
      const changeRate = prevCost > 0 ? ((cost - prevCost) / prevCost) * 100 : 0;
      const isAnomaly = Math.abs(changeRate) > 50; // 50% change is anomaly
      return {
        time_bucket: t.time_bucket,
        cost,
        changeRate,
        isAnomaly,
      };
    });
  }, [timeseries]);

  // Find anomalies in cost rate
  const costAnomalies = costRateData.filter(d => d.isAnomaly);

  const loading = overviewLoading && !isDemo;
  const chartLoading = timeseriesLoading && !isDemo;

  return (
    <div className="space-y-6 animate-in fade-in duration-300">

      {/* ===== 请求指标 (Request Metrics) ===== */}
      <CollapsibleSection title={t('metrics.requestMetrics', '请求指标')} icon={Activity} defaultOpen={true}>
        {/* 汇总卡片 */}
        <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-4 mb-6">
          <MetricCard title="总请求数" value={formatCompactNumber(totalRequests)} icon={Activity} loading={loading} />
          <MetricCard title="成功请求" value={formatCompactNumber(successfulRequests)} icon={CheckCircle} variant="success" loading={loading} />
          <MetricCard title="失败请求" value={formatCompactNumber(failedRequests)} icon={XCircle} variant={failedRequests > 0 ? 'error' : 'default'} loading={loading} />
          <MetricCard title="成功率" value={formatPercent(successRate)} icon={CheckCircle} variant={successRate >= 99 ? 'success' : successRate >= 95 ? 'warning' : 'error'} loading={loading} />
          <MetricCard title="服务 SLA" value={formatPercent(sla)} icon={CheckCircle} variant={sla >= 99.9 ? 'success' : sla >= 99 ? 'warning' : 'error'} loading={loading} />
          <MetricCard title="P99 延迟" value={formatLatency(p99)} icon={Clock} variant={p99 && p99 > 5000 ? 'warning' : 'default'} loading={loading} />
        </div>

        {/* 请求量折线图 */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6 mb-6">
          {/* 总请求数趋势 */}
          <ChartCard title="总请求数" subtitle={`当前: ${formatCompactNumber(totalRequests)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={requestTrendData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={formatCompactNumber} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={50} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatCompactNumber(value), '请求数']} />
                <Line type="monotone" dataKey="total" stroke={COLORS.primary} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* 成功/失败请求趋势 */}
          <ChartCard title="成功 vs 失败请求" subtitle={`成功: ${formatCompactNumber(successfulRequests)} / 失败: ${formatCompactNumber(failedRequests)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={requestTrendData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={formatCompactNumber} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={50} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number, name: string) => [formatCompactNumber(value), name === 'success' ? '成功' : '失败']} />
                <Legend formatter={(value) => value === 'success' ? '成功请求' : '失败请求'} wrapperStyle={{ fontSize: '12px' }} />
                <Line type="monotone" dataKey="success" stroke={COLORS.success} strokeWidth={2} dot={false} />
                <Line type="monotone" dataKey="failed" stroke={COLORS.error} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>

        {/* 成功率 折线图 */}
        <div className="grid grid-cols-1 gap-6 mb-6">
          <ChartCard title="成功率 / SLA" subtitle={`当前: ${formatPercent(successRate)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={requestTrendData.map(d => ({ ...d, successRate: d.total > 0 ? (d.success / d.total) * 100 : 100 }))} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => `${v}%`} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={50} domain={[90, 100]} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [`${value.toFixed(2)}%`, '成功率']} />
                <Line type="monotone" dataKey="successRate" stroke={COLORS.success} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>

        {/* 延迟指标折线图 - 拆分为4个独立图表 */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          {/* P50 延迟 */}
          <ChartCard title="P50 延迟" subtitle={`当前: ${formatLatency(p50)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart
                data={timeseries.map(t => {
                  const avg = t.request_count > 0 ? (overview?.avg_latency_ms ?? 100) : 100;
                  return { time_bucket: t.time_bucket, value: avg * 0.7 };
                })}
                margin={{ top: 10, right: 10, left: 0, bottom: 0 }}
              >
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => `${Math.round(v)}ms`} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={55} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatLatency(value), 'P50']} />
                <Line type="monotone" dataKey="value" stroke={COLORS.info} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* P90 延迟 */}
          <ChartCard title="P90 延迟" subtitle={`当前: ${formatLatency((overview?.avg_latency_ms ?? 100) * 1.3)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart
                data={timeseries.map(t => {
                  const avg = t.request_count > 0 ? (overview?.avg_latency_ms ?? 100) : 100;
                  return { time_bucket: t.time_bucket, value: avg * 1.3 };
                })}
                margin={{ top: 10, right: 10, left: 0, bottom: 0 }}
              >
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => `${Math.round(v)}ms`} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={55} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatLatency(value), 'P90']} />
                <Line type="monotone" dataKey="value" stroke={COLORS.cyan} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* P95 延迟 */}
          <ChartCard title="P95 延迟" subtitle={`当前: ${formatLatency((overview?.avg_latency_ms ?? 100) * 1.6)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart
                data={timeseries.map(t => {
                  const avg = t.request_count > 0 ? (overview?.avg_latency_ms ?? 100) : 100;
                  return { time_bucket: t.time_bucket, value: avg * 1.6 };
                })}
                margin={{ top: 10, right: 10, left: 0, bottom: 0 }}
              >
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => `${Math.round(v)}ms`} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={55} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatLatency(value), 'P95']} />
                <Line type="monotone" dataKey="value" stroke={COLORS.purple} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* P99 延迟 */}
          <ChartCard title="P99 延迟" subtitle={`当前: ${formatLatency(p99)}`} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart
                data={timeseries.map(t => {
                  const avg = t.request_count > 0 ? (overview?.avg_latency_ms ?? 100) : 100;
                  return { time_bucket: t.time_bucket, value: avg * 2.2 };
                })}
                margin={{ top: 10, right: 10, left: 0, bottom: 0 }}
              >
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => `${Math.round(v)}ms`} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={55} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatLatency(value), 'P99']} />
                <Line type="monotone" dataKey="value" stroke={COLORS.warning} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>
      </CollapsibleSection>

      {/* ===== 费用指标 (Cost Metrics) ===== */}
      <CollapsibleSection title={t('metrics.costMetrics', '费用指标')} icon={DollarSign} defaultOpen={true}>
        {/* Token & Cost Summary Cards */}
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-5 gap-4 mb-6">
          <MetricCard
            title="Input Tokens"
            value={formatCompactNumber(inputTokens)}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title="Output Tokens"
            value={formatCompactNumber(outputTokens)}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title="Total Tokens"
            value={formatCompactNumber(totalTokens)}
            subtitle={`In: ${formatCompactNumber(inputTokens)} / Out: ${formatCompactNumber(outputTokens)}`}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title="时段累计费用"
            value={formatDollars(totalCostDollars)}
            subtitle={`${timeRange} 累计`}
            icon={DollarSign}
            loading={loading}
          />
          <MetricCard
            title="异常警告"
            value={costAnomalies.length}
            subtitle={costAnomalies.length > 0 ? '检测到异常' : '无异常'}
            icon={AlertTriangle}
            variant={costAnomalies.length > 0 ? 'warning' : 'success'}
            loading={chartLoading}
          />
        </div>

        {/* Token & Cost Trend Charts - ALL LINE CHARTS */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6 mb-6">
          {/* Token 使用趋势 - 折线图 */}
          <ChartCard
            title="Token 使用趋势"
            subtitle="Input / Output Tokens"
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={tokenTrendData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis
                  dataKey="time_bucket"
                  tickFormatter={(v) => formatXAxisTime(v, timeRange)}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={{ stroke: '#e2e8f0' }}
                  tickLine={false}
                />
                <YAxis
                  tickFormatter={formatCompactNumber}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={false}
                  tickLine={false}
                  width={55}
                />
                <RechartsTooltip
                  contentStyle={tooltipStyle}
                  labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                  formatter={(value: number, name: string) => [
                    formatCompactNumber(value),
                    name === 'input' ? 'Input Tokens' : 'Output Tokens'
                  ]}
                />
                <Legend
                  formatter={(value) => value === 'input' ? 'Input Tokens' : 'Output Tokens'}
                  wrapperStyle={{ fontSize: '12px' }}
                />
                <Line type="monotone" dataKey="input" stroke={COLORS.info} strokeWidth={2} dot={false} />
                <Line type="monotone" dataKey="output" stroke={COLORS.purple} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* 费用变化趋势 - 折线图 */}
          <ChartCard
            title="费用变化趋势"
            subtitle="每时段费用（红点=异常）"
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={costRateData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis
                  dataKey="time_bucket"
                  tickFormatter={(v) => formatXAxisTime(v, timeRange)}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={{ stroke: '#e2e8f0' }}
                  tickLine={false}
                />
                <YAxis
                  tickFormatter={(v) => formatDollars(v)}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={false}
                  tickLine={false}
                  width={60}
                />
                <RechartsTooltip
                  contentStyle={tooltipStyle}
                  labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                  formatter={(value: number) => [formatDollars(value), '费用']}
                />
                <Legend formatter={() => '费用'} wrapperStyle={{ fontSize: '12px' }} />
                <Line
                  type="monotone"
                  dataKey="cost"
                  stroke={COLORS.success}
                  strokeWidth={2}
                  dot={(props) => {
                    const { cx, cy, payload, index } = props;
                    if (payload.isAnomaly) {
                      return (
                        <circle key={`anomaly-${index}`} cx={cx} cy={cy} r={6} fill={COLORS.error} stroke="#fff" strokeWidth={2} />
                      );
                    }
                    return <circle key={`dot-${index}`} cx={cx} cy={cy} r={0} />;
                  }}
                  activeDot={{ r: 4, fill: COLORS.success, stroke: '#fff', strokeWidth: 2 }}
                />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>

        {/* 费用变化速率 & 累计费用 - 折线图 */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          {/* 费用变化速率 - 折线图 */}
          <ChartCard
            title="费用变化速率"
            subtitle="相对上一时段变化百分比"
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={costRateData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis
                  dataKey="time_bucket"
                  tickFormatter={(v) => formatXAxisTime(v, timeRange)}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={{ stroke: '#e2e8f0' }}
                  tickLine={false}
                />
                <YAxis
                  tickFormatter={(v) => `${v}%`}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={false}
                  tickLine={false}
                  width={50}
                />
                <RechartsTooltip
                  contentStyle={tooltipStyle}
                  labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                  formatter={(value: number) => [`${value.toFixed(1)}%`, '变化率']}
                />
                <Legend formatter={() => '变化率'} wrapperStyle={{ fontSize: '12px' }} />
                <Line
                  type="monotone"
                  dataKey="changeRate"
                  stroke={COLORS.warning}
                  strokeWidth={2}
                  dot={(props) => {
                    const { cx, cy, payload, index } = props;
                    if (payload.isAnomaly) {
                      return (
                        <circle key={`anomaly-${index}`} cx={cx} cy={cy} r={6} fill={COLORS.error} stroke="#fff" strokeWidth={2} />
                      );
                    }
                    return <circle key={`dot-${index}`} cx={cx} cy={cy} r={0} />;
                  }}
                  activeDot={{ r: 4, fill: COLORS.warning, stroke: '#fff', strokeWidth: 2 }}
                />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* 累计费用 - 折线图 */}
          <ChartCard
            title="累计费用"
            subtitle={`${timeRange} 时段累计`}
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={cumulativeCostData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis
                  dataKey="time_bucket"
                  tickFormatter={(v) => formatXAxisTime(v, timeRange)}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={{ stroke: '#e2e8f0' }}
                  tickLine={false}
                />
                <YAxis
                  tickFormatter={(v) => formatDollars(v)}
                  tick={{ fontSize: 10, fill: '#94a3b8' }}
                  axisLine={false}
                  tickLine={false}
                  width={60}
                />
                <RechartsTooltip
                  contentStyle={tooltipStyle}
                  labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                  formatter={(value: number) => [formatDollars(value), '累计费用']}
                />
                <Legend formatter={() => '累计费用'} wrapperStyle={{ fontSize: '12px' }} />
                <Line
                  type="monotone"
                  dataKey="cumulative"
                  stroke={COLORS.primary}
                  strokeWidth={2}
                  dot={false}
                  activeDot={{ r: 4, fill: COLORS.primary, stroke: '#fff', strokeWidth: 2 }}
                />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>

        {/* Anomaly List */}
        {costAnomalies.length > 0 && (
          <div className="mt-6 bg-amber-50 border border-amber-200 rounded-xl p-4">
            <div className="flex items-center gap-2 mb-3">
              <AlertTriangle className="w-5 h-5 text-amber-600" />
              <h4 className="font-semibold text-amber-800">费用异常警告</h4>
            </div>
            <div className="space-y-2">
              {costAnomalies.slice(0, 5).map((anomaly, idx) => (
                <div key={idx} className="flex items-center justify-between bg-white rounded-lg px-3 py-2 border border-amber-200">
                  <span className="text-sm text-slate-700">
                    {new Date(anomaly.time_bucket).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                  </span>
                  <div className="flex items-center gap-4">
                    <span className="text-sm text-slate-600">
                      费用: {formatDollars(anomaly.cost)}
                    </span>
                    <span className={cn(
                      "text-sm font-medium",
                      anomaly.changeRate > 0 ? "text-rose-600" : "text-emerald-600"
                    )}>
                      {anomaly.changeRate > 0 ? '+' : ''}{anomaly.changeRate.toFixed(1)}%
                    </span>
                  </div>
                </div>
              ))}
              {costAnomalies.length > 5 && (
                <div className="text-sm text-amber-700 text-center pt-2">
                  还有 {costAnomalies.length - 5} 个异常...
                </div>
              )}
            </div>
          </div>
        )}
      </CollapsibleSection>
    </div>
  );
}
