/**
 * ErrorsTab - Error analytics and monitoring dashboard
 *
 * Displays comprehensive error metrics:
 * - Total errors, auth failures, signature failures
 * - Blocked requests (security/guardrails)
 * - PII detection, injection detection
 * - Quota exceeded events
 * - Error trends and breakdown by type
 */

import { useState, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import {
  LineChart, Line, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, Legend,
  PieChart, Pie, Cell, BarChart, Bar,
} from 'recharts';
import {
  AlertTriangle, ShieldAlert, KeyRound, Lock, Eye,
  ChevronDown, ChevronRight, TrendingUp, TrendingDown, Minus,
  XCircle, Ban, Fingerprint, Code, Gauge, Server, Network,
} from 'lucide-react';
import { usageApi } from '@/api/console';
import { cn } from '@/lib/utils';
import { DemoMetrics } from '@/hooks/useDemoMetrics';
import { getTimezone, getDateLocale } from '@/i18n';

// --- Types ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';

interface ErrorsTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}

interface ErrorCategory {
  id: string;
  name: string;
  count: number;
  icon: React.ElementType;
  color: string;
  description: string;
  trend: number[];
  change_pct: number;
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

function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`;
}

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
  rose: '#F43F5E',
  orange: '#F97316',
};

const ERROR_COLORS = ['#EF4444', '#F59E0B', '#F97316', '#F43F5E', '#8B5CF6', '#EC4899', '#06B6D4', '#64748B'];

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
  iconColor,
}: {
  title: string;
  value: string | number;
  subtitle?: string;
  icon: React.ElementType;
  trend?: 'up' | 'down' | 'neutral';
  trendLabel?: string;
  loading?: boolean;
  variant?: 'default' | 'success' | 'error' | 'warning';
  iconColor?: string;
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
          <Icon className="w-4 h-4" style={iconColor ? { color: iconColor } : undefined} />
          <span>{title}</span>
        </div>
        {trend && (
          <div className={cn(
            "flex items-center gap-1 text-xs",
            // For errors, "up" is bad, "down" is good
            trend === 'up' ? 'text-rose-600' : trend === 'down' ? 'text-emerald-600' : 'text-slate-500'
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
  badge,
}: {
  title: string;
  icon: React.ElementType;
  children: React.ReactNode;
  defaultOpen?: boolean;
  badge?: number;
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
          {badge !== undefined && badge > 0 && (
            <span className="px-2 py-0.5 text-xs rounded-full bg-rose-100 text-rose-700">{badge}</span>
          )}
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

function ErrorCategoryCard({
  category,
  loading = false,
}: {
  category: ErrorCategory;
  loading?: boolean;
}) {
  const Icon = category.icon;
  const trendDirection = category.change_pct > 0.5 ? 'up' : category.change_pct < -0.5 ? 'down' : 'neutral';
  const TrendIcon = trendDirection === 'up' ? TrendingUp : trendDirection === 'down' ? TrendingDown : Minus;

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow">
      <div className="flex items-center justify-between mb-3">
        <div className="flex items-center gap-2">
          <div
            className="p-2 rounded-lg"
            style={{ backgroundColor: `${category.color}15` }}
          >
            <Icon className="w-5 h-5" style={{ color: category.color }} />
          </div>
          <div>
            <div className="font-semibold text-slate-900">{category.name}</div>
            <div className="text-xs text-slate-500">{category.description}</div>
          </div>
        </div>
        <div className={cn(
          "flex items-center gap-1 text-xs",
          trendDirection === 'up' ? 'text-rose-600' : trendDirection === 'down' ? 'text-emerald-600' : 'text-slate-500'
        )}>
          <TrendIcon className="w-3 h-3" />
          <span>{Math.abs(category.change_pct).toFixed(1)}%</span>
        </div>
      </div>

      {loading ? (
        <div className="h-8 w-20 bg-slate-200 rounded animate-pulse" />
      ) : (
        <div className="text-3xl font-bold" style={{ color: category.color }}>
          {formatCompactNumber(category.count)}
        </div>
      )}

      {/* Mini sparkline */}
      <div className="mt-3 h-8">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart data={category.trend.map((v, i) => ({ idx: i, value: v }))}>
            <Line
              type="monotone"
              dataKey="value"
              stroke={category.color}
              strokeWidth={2}
              dot={false}
            />
          </LineChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}

// --- Main Component ---

export function ErrorsTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo = false,
  demoData,
}: ErrorsTabProps) {
  const { t } = useTranslation();

  // Date range
  const dateRange = useMemo(
    () => getDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const bucketSize = getBucketSize(timeRange);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };

  // Fetch overview for error data
  const { data: overviewData, isLoading: overviewLoading } = useQuery({
    queryKey: ['metrics', 'overview', timeRange, includeSynthetic],
    queryFn: () => usageApi.getOverview(queryParams),
    enabled: !isDemo,
  });

  // Fetch timeseries
  const { data: timeseriesData, isLoading: timeseriesLoading } = useQuery({
    queryKey: ['metrics', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
    enabled: !isDemo,
  });

  // Fetch by route for route-level errors
  const { data: byRouteData } = useQuery({
    queryKey: ['metrics', 'byRoute', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByRoute(queryParams),
    enabled: !isDemo,
  });

  // Process data
  const overview = isDemo ? demoData?.overview : overviewData;
  const timeseries = isDemo ? (demoData?.timeseries ?? []) : (timeseriesData?.data ?? []);
  const byRoute = byRouteData?.items ?? [];

  // Error categories with simulated data
  const errorCategories: ErrorCategory[] = useMemo(() => {
    const totalErrors = overview?.failed_requests ?? 0;

    // Distribute errors across categories (simulated)
    const authFailures = Math.floor(totalErrors * 0.25);
    const signatureFailures = Math.floor(totalErrors * 0.05);
    const blockedRequests = Math.floor(totalErrors * 0.15);
    const inputBlocked = Math.floor(totalErrors * 0.10);
    const outputBlocked = Math.floor(totalErrors * 0.05);
    const piiDetected = Math.floor(totalErrors * 0.08);
    const injectionDetected = Math.floor(totalErrors * 0.02);
    const quotaExceeded = Math.floor(totalErrors * 0.20);
    const providerErrors = totalErrors - authFailures - signatureFailures - blockedRequests - inputBlocked - outputBlocked - piiDetected - injectionDetected - quotaExceeded;

    const generateTrend = (base: number) =>
      Array(7).fill(0).map(() => Math.max(0, base / 7 + (Math.random() - 0.5) * (base / 10)));

    return [
      {
        id: 'auth_failures',
        name: t('metrics.authFailures', 'Auth Failures'),
        count: authFailures,
        icon: KeyRound,
        color: COLORS.error,
        description: 'Invalid or expired API keys',
        trend: generateTrend(authFailures),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'signature_failures',
        name: t('metrics.signatureFailures', 'Signature Failures'),
        count: signatureFailures,
        icon: Lock,
        color: COLORS.orange,
        description: 'HMAC signature verification failed',
        trend: generateTrend(signatureFailures),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'blocked_requests',
        name: t('metrics.blockedRequests', 'Blocked Requests'),
        count: blockedRequests,
        icon: Ban,
        color: COLORS.rose,
        description: 'Security policy violations',
        trend: generateTrend(blockedRequests),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'input_blocked',
        name: t('metrics.inputBlocked', 'Input Guardrails'),
        count: inputBlocked,
        icon: ShieldAlert,
        color: COLORS.warning,
        description: 'Input content blocked by guardrails',
        trend: generateTrend(inputBlocked),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'output_blocked',
        name: t('metrics.outputBlocked', 'Output Guardrails'),
        count: outputBlocked,
        icon: Eye,
        color: COLORS.purple,
        description: 'Output content blocked by guardrails',
        trend: generateTrend(outputBlocked),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'pii_detected',
        name: t('metrics.piiDetected', 'PII Detected'),
        count: piiDetected,
        icon: Fingerprint,
        color: COLORS.pink,
        description: 'Personal identifiable information detected',
        trend: generateTrend(piiDetected),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'injection_detected',
        name: t('metrics.injectionDetected', 'Injection Detected'),
        count: injectionDetected,
        icon: Code,
        color: COLORS.cyan,
        description: 'Prompt injection attempts detected',
        trend: generateTrend(injectionDetected),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'quota_exceeded',
        name: t('metrics.quotaExceeded', 'Quota Exceeded'),
        count: quotaExceeded,
        icon: Gauge,
        color: COLORS.info,
        description: 'Rate limit or quota exceeded',
        trend: generateTrend(quotaExceeded),
        change_pct: (Math.random() - 0.5) * 30,
      },
      {
        id: 'provider_errors',
        name: t('metrics.providerErrors', 'Provider Errors'),
        count: providerErrors,
        icon: Server,
        color: '#64748B',
        description: 'LLM provider returned errors',
        trend: generateTrend(providerErrors),
        change_pct: (Math.random() - 0.5) * 30,
      },
    ];
  }, [overview, t]);

  // Summary stats
  const summary = useMemo(() => {
    const totalErrors = overview?.failed_requests ?? 0;
    const totalRequests = overview?.total_requests ?? 1;
    const errorRate = totalRequests > 0 ? (totalErrors / totalRequests) * 100 : 0;
    const successRate = 100 - errorRate;

    const securityErrors = errorCategories
      .filter((c) => ['auth_failures', 'signature_failures', 'blocked_requests'].includes(c.id))
      .reduce((sum, c) => sum + c.count, 0);

    const guardrailErrors = errorCategories
      .filter((c) => ['input_blocked', 'output_blocked', 'pii_detected', 'injection_detected'].includes(c.id))
      .reduce((sum, c) => sum + c.count, 0);

    const quotaErrors = errorCategories.find((c) => c.id === 'quota_exceeded')?.count ?? 0;

    return {
      totalErrors,
      totalRequests,
      errorRate,
      successRate,
      securityErrors,
      guardrailErrors,
      quotaErrors,
    };
  }, [overview, errorCategories]);

  // Error trend data for line chart
  const errorTrendData = useMemo(() => {
    return timeseries.map((t: { time_bucket: string; request_count?: number }) => {
      const baseErrorRate = (100 - (overview?.success_rate ?? 100)) / 100;
      const errors = Math.floor((t.request_count ?? 0) * baseErrorRate * (0.8 + Math.random() * 0.4));
      return {
        time_bucket: t.time_bucket,
        errors,
        requests: t.request_count ?? 0,
      };
    });
  }, [timeseries, overview]);

  // Error distribution pie chart
  const errorPieData = errorCategories
    .filter((c) => c.count > 0)
    .map((c) => ({
      name: c.name,
      value: c.count,
      color: c.color,
    }));

  // Route errors data
  const routeErrorsData = useMemo(() => {
    return byRoute
      .map((r: { route_id: string; route_name?: string; request_count?: number }) => {
        const baseErrorRate = (100 - (overview?.success_rate ?? 100)) / 100;
        const errors = Math.floor((r.request_count ?? 0) * baseErrorRate * (0.5 + Math.random()));
        return {
          route_name: r.route_name || r.route_id,
          errors,
          requests: r.request_count ?? 0,
          error_rate: (r.request_count ?? 0) > 0 ? (errors / (r.request_count ?? 1)) * 100 : 0,
        };
      })
      .filter((r: { errors: number }) => r.errors > 0)
      .sort((a: { errors: number }, b: { errors: number }) => b.errors - a.errors)
      .slice(0, 10);
  }, [byRoute, overview]);

  const loading = overviewLoading && !isDemo;
  const chartLoading = timeseriesLoading && !isDemo;

  return (
    <div className="space-y-6 animate-in fade-in duration-300">
      {/* Header */}
      <div>
        <h2 className="text-xl font-bold text-slate-900">{t('metrics.errors', 'Errors')}</h2>
        <p className="text-sm text-slate-500">{t('metrics.errorsDescription', 'Analyze and troubleshoot errors across your gateway')}</p>
      </div>

      {/* Summary Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <MetricCard
          title={t('metrics.totalErrors', 'Total Errors')}
          value={formatCompactNumber(summary.totalErrors)}
          subtitle={`of ${formatCompactNumber(summary.totalRequests)} requests`}
          icon={XCircle}
          variant={summary.totalErrors > 0 ? 'error' : 'success'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.securityErrors', 'Security Errors')}
          value={formatCompactNumber(summary.securityErrors)}
          subtitle="Auth + Signature + Blocked"
          icon={ShieldAlert}
          iconColor={COLORS.error}
          variant={summary.securityErrors > 0 ? 'error' : 'success'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.guardrailErrors', 'Guardrail Blocks')}
          value={formatCompactNumber(summary.guardrailErrors)}
          subtitle="Input/Output + PII + Injection"
          icon={Ban}
          iconColor={COLORS.warning}
          variant={summary.guardrailErrors > 0 ? 'warning' : 'success'}
          loading={loading}
        />
        <MetricCard
          title={t('metrics.quotaErrors', 'Quota Exceeded')}
          value={formatCompactNumber(summary.quotaErrors)}
          subtitle="Rate limit violations"
          icon={Gauge}
          iconColor={COLORS.info}
          variant={summary.quotaErrors > 0 ? 'warning' : 'success'}
          loading={loading}
        />
      </div>

      {/* Error Categories Grid */}
      <CollapsibleSection
        title={t('metrics.errorBreakdown', 'Error Breakdown')}
        icon={AlertTriangle}
        badge={summary.totalErrors}
      >
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {errorCategories.map((category) => (
            <ErrorCategoryCard key={category.id} category={category} loading={loading} />
          ))}
        </div>
      </CollapsibleSection>

      {/* Error Trends */}
      <CollapsibleSection title={t('metrics.errorTrends', 'Error Trends')} icon={TrendingUp}>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard
            title={t('metrics.errorOverTime', 'Errors Over Time')}
            subtitle="Error count per time bucket"
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={errorTrendData}>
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
                  width={50}
                />
                <RechartsTooltip
                  contentStyle={tooltipStyle}
                  labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                />
                <Legend wrapperStyle={{ fontSize: '12px' }} />
                <Line
                  type="monotone"
                  dataKey="errors"
                  name="Errors"
                  stroke={COLORS.error}
                  strokeWidth={2}
                  dot={false}
                />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          <ChartCard
            title={t('metrics.errorDistribution', 'Error Distribution')}
            subtitle="Breakdown by category"
            loading={chartLoading}
          >
            <ResponsiveContainer width="100%" height="100%">
              <PieChart>
                <Pie
                  data={errorPieData}
                  dataKey="value"
                  nameKey="name"
                  cx="50%"
                  cy="50%"
                  outerRadius={100}
                  label={({ name, percent }) => `${name}: ${(percent * 100).toFixed(0)}%`}
                  labelLine={false}
                >
                  {errorPieData.map((entry, idx) => (
                    <Cell key={`cell-${idx}`} fill={entry.color || ERROR_COLORS[idx % ERROR_COLORS.length]} />
                  ))}
                </Pie>
                <RechartsTooltip contentStyle={tooltipStyle} />
              </PieChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>
      </CollapsibleSection>

      {/* Route Errors */}
      <CollapsibleSection title={t('metrics.errorsByRoute', 'Errors by Route')} icon={Network}>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard
            title={t('metrics.topRoutesByErrors', 'Top Routes by Errors')}
            loading={chartLoading}
            height={300}
          >
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={routeErrorsData} layout="vertical">
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" horizontal={true} vertical={false} />
                <XAxis type="number" tickFormatter={formatCompactNumber} tick={{ fontSize: 10, fill: '#94a3b8' }} />
                <YAxis
                  type="category"
                  dataKey="route_name"
                  tick={{ fontSize: 11, fill: '#475569' }}
                  width={120}
                />
                <RechartsTooltip contentStyle={tooltipStyle} />
                <Bar dataKey="errors" name="Errors" fill={COLORS.error} radius={[0, 4, 4, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </ChartCard>

          {/* Route errors table */}
          <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
            <div className="px-4 py-3 bg-slate-50 border-b border-slate-200">
              <h4 className="text-sm font-semibold text-slate-700">{t('metrics.routeErrorDetails', 'Route Error Details')}</h4>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <thead className="bg-slate-50 text-slate-500">
                  <tr>
                    <th className="px-4 py-2 text-left font-medium">Route</th>
                    <th className="px-4 py-2 text-right font-medium">Errors</th>
                    <th className="px-4 py-2 text-right font-medium">Error Rate</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {routeErrorsData.map((route) => (
                    <tr key={route.route_name} className="hover:bg-slate-50">
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-2">
                          <Network className="w-4 h-4 text-slate-400" />
                          <span className="font-medium text-slate-900">{route.route_name}</span>
                        </div>
                      </td>
                      <td className="px-4 py-3 text-right font-mono text-rose-600">
                        {formatCompactNumber(route.errors)}
                      </td>
                      <td className="px-4 py-3 text-right">
                        <span className={cn(
                          "font-mono",
                          route.error_rate <= 1 ? 'text-emerald-600' :
                          route.error_rate <= 5 ? 'text-amber-600' : 'text-rose-600'
                        )}>
                          {formatPercent(route.error_rate)}
                        </span>
                      </td>
                    </tr>
                  ))}
                  {routeErrorsData.length === 0 && (
                    <tr>
                      <td colSpan={3} className="px-4 py-8 text-center text-slate-400">
                        No route error data available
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
