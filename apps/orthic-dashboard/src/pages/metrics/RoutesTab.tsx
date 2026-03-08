import { useState, useMemo, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import {
  LineChart, Line, AreaChart, Area,
  XAxis, YAxis, CartesianGrid, Tooltip as RechartsTooltip,
  ResponsiveContainer, Legend,
} from 'recharts';
import {
  Network, Search, ChevronDown, ChevronUp, ChevronRight,
  Activity, Clock, CheckCircle, AlertTriangle, XCircle,
  TrendingUp, TrendingDown, Minus, Key, Cpu,
  BarChart3, ArrowUpDown, X, Filter, Heart, Zap,
  GitCompare, Eye, Tag,
} from 'lucide-react';
import { DemoMetrics } from '@/hooks/useDemoMetrics';
import { formatNumber } from '@/lib/utils';

// --- Types ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';
type ChartType = 'requests' | 'success_rate' | 'latency' | 'cost';
type SortField = 'name' | 'requests' | 'success_rate' | 'latency' | 'cost' | 'health';
type SortOrder = 'asc' | 'desc';

interface RouteData {
  route_id: string;
  route_name: string;
  strategy: string;
  tags: string[];
  request_count: number;
  input_tokens: number;
  output_tokens: number;
  total_tokens: number;
  error_count: number;
  success_rate: number;
  avg_latency_ms: number;
  p95_latency_ms: number;
  p99_latency_ms: number;
  total_cost_formatted: string;
  total_cost_micro_cents: number;
  change_pct: number;
  trend: number[];
  prev_trend: number[];
  is_anomaly: boolean;
  model_breakdown: { model: string; share: number; cost: number; requests: number }[];
  api_key_breakdown: { api_key_id: string; api_key_name: string; share: number; cost: number; requests: number }[];
  request_trend: number[];
  success_rate_trend: number[];
  latency_trend: number[];
  health_score: number;
  health_status: 'healthy' | 'degraded' | 'unhealthy';
  anomaly_details: string[];
}

// --- Constants ---

const CHART_COLORS = {
  primary: '#6366F1',
  secondary: '#10B981',
  tertiary: '#F59E0B',
  danger: '#EF4444',
  muted: '#94A3B8',
};

// --- Utility Functions ---

function formatLatency(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`;
  return `${Math.round(ms)}ms`;
}

function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`;
}

function microCentsToDollars(microCents: number): number {
  return microCents / 100_000_000;
}

function formatDollars(dollars: number): string {
  if (dollars >= 10000) return `$${(dollars / 1000).toFixed(1)}K`;
  if (dollars >= 1000) return `$${(dollars / 1000).toFixed(2)}K`;
  if (dollars >= 1) return `$${dollars.toFixed(2)}`;
  if (dollars >= 0.01) return `$${dollars.toFixed(3)}`;
  return `$${dollars.toFixed(4)}`;
}

// --- Sub-Components ---

// Health Score Badge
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

// Trend Indicator
function TrendIndicator({ value, suffix = '%' }: { value: number; suffix?: string }) {
  if (Math.abs(value) < 0.5) {
    return <span className="text-slate-400 text-xs flex items-center gap-0.5"><Minus className="w-3 h-3" /> 0{suffix}</span>;
  }
  const isPositive = value > 0;
  const Icon = isPositive ? TrendingUp : TrendingDown;
  const color = isPositive ? 'text-emerald-600' : 'text-rose-600';
  return (
    <span className={`${color} text-xs flex items-center gap-0.5`}>
      <Icon className="w-3 h-3" />
      {isPositive ? '+' : ''}{value.toFixed(1)}{suffix}
    </span>
  );
}

// Mini Sparkline
function Sparkline({
  data,
  color = CHART_COLORS.primary,
  height = 24,
  showPrevTrend = false,
  prevData,
  onClick,
}: {
  data: number[];
  color?: string;
  height?: number;
  showPrevTrend?: boolean;
  prevData?: number[];
  onClick?: () => void;
}) {
  if (!data || data.length === 0) return <div className="w-20 h-6 bg-slate-100 rounded" />;

  const max = Math.max(...data, ...(prevData || []));
  const min = Math.min(...data, ...(prevData || []));
  const range = max - min || 1;

  const points = data.map((v, i) => {
    const x = (i / (data.length - 1)) * 100;
    const y = 100 - ((v - min) / range) * 100;
    return `${x},${y}`;
  }).join(' ');

  const prevPoints = prevData?.map((v, i) => {
    const x = (i / (prevData.length - 1)) * 100;
    const y = 100 - ((v - min) / range) * 100;
    return `${x},${y}`;
  }).join(' ');

  return (
    <svg
      viewBox="0 0 100 100"
      preserveAspectRatio="none"
      className={`w-20 ${onClick ? 'cursor-pointer hover:opacity-80' : ''}`}
      style={{ height }}
      onClick={onClick}
    >
      {showPrevTrend && prevPoints && (
        <polyline
          points={prevPoints}
          fill="none"
          stroke={CHART_COLORS.muted}
          strokeWidth="2"
          strokeDasharray="4 2"
          vectorEffect="non-scaling-stroke"
        />
      )}
      <polyline
        points={points}
        fill="none"
        stroke={color}
        strokeWidth="2"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}

// Quick Filter Panel - simplified tag and health status filtering
function QuickFilterPanel({
  routes,
  selectedTags,
  onToggleTag,
  selectedHealthStatus,
  onToggleHealthStatus,
  onClearAll,
}: {
  routes: RouteData[];
  selectedTags: Set<string>;
  onToggleTag: (tag: string) => void;
  selectedHealthStatus: Set<string>;
  onToggleHealthStatus: (status: string) => void;
  onClearAll: () => void;
}) {
  const { t } = useTranslation();

  // Collect all unique tags
  const allTags = useMemo(() => {
    const tags = new Set<string>();
    routes.forEach(r => r.tags.forEach(tag => tags.add(tag)));
    return Array.from(tags);
  }, [routes]);

  const hasFilters = selectedTags.size > 0 || selectedHealthStatus.size > 0;

  const healthStatusConfig = [
    { id: 'healthy', label: t('routes.healthy'), icon: CheckCircle, color: 'emerald' },
    { id: 'warning', label: t('routes.warning'), icon: AlertTriangle, color: 'amber' },
    { id: 'critical', label: t('routes.critical'), icon: XCircle, color: 'rose' },
  ];

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 shadow-sm">
      <div className="flex items-center justify-between mb-3">
        <div className="flex items-center gap-2">
          <Filter className="w-4 h-4 text-slate-500" />
          <span className="text-sm font-medium text-slate-700">{t('routes.quickFilter')}</span>
        </div>
        {hasFilters && (
          <button onClick={onClearAll} className="text-xs text-slate-500 hover:text-slate-700">
            {t('common.clearAll')}
          </button>
        )}
      </div>

      <div className="space-y-3">
        {/* Health Status Filter */}
        <div className="flex items-center gap-2">
          <span className="text-xs text-slate-500 w-16">{t('routes.healthStatus')}</span>
          <div className="flex flex-wrap gap-2">
            {healthStatusConfig.map(({ id, label, icon: Icon, color }) => {
              const isSelected = selectedHealthStatus.has(id);
              return (
                <button
                  key={id}
                  onClick={() => onToggleHealthStatus(id)}
                  className={`flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium transition-colors ${
                    isSelected
                      ? `bg-${color}-100 text-${color}-700 border border-${color}-300`
                      : 'bg-slate-50 text-slate-600 border border-slate-200 hover:bg-slate-100'
                  }`}
                  style={isSelected ? {
                    backgroundColor: color === 'emerald' ? '#D1FAE5' : color === 'amber' ? '#FEF3C7' : '#FFE4E6',
                    color: color === 'emerald' ? '#047857' : color === 'amber' ? '#B45309' : '#BE123C',
                    borderColor: color === 'emerald' ? '#6EE7B7' : color === 'amber' ? '#FCD34D' : '#FDA4AF',
                  } : {}}
                >
                  <Icon className="w-3 h-3" />
                  {label}
                </button>
              );
            })}
          </div>
        </div>

        {/* Tags Filter */}
        {allTags.length > 0 && (
          <div className="flex items-center gap-2">
            <span className="text-xs text-slate-500 w-16">{t('routes.tags')}</span>
            <div className="flex flex-wrap gap-2">
              {allTags.map((tag) => {
                const isSelected = selectedTags.has(tag);
                return (
                  <button
                    key={tag}
                    onClick={() => onToggleTag(tag)}
                    className={`flex items-center gap-1 px-2.5 py-1 rounded-full text-xs font-medium transition-colors ${
                      isSelected
                        ? 'bg-indigo-100 text-indigo-700 border border-indigo-300'
                        : 'bg-slate-50 text-slate-600 border border-slate-200 hover:bg-slate-100'
                    }`}
                  >
                    <Tag className="w-3 h-3" />
                    {tag}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

// Trend Chart Route Selector
function TrendRouteSelector({
  routes,
  selectedRouteIds,
  onToggleRoute,
  maxSelection = 5,
}: {
  routes: RouteData[];
  selectedRouteIds: Set<string>;
  onToggleRoute: (routeId: string) => void;
  maxSelection?: number;
}) {
  const { t } = useTranslation();
  const [isOpen, setIsOpen] = useState(false);
  const [searchTerm, setSearchTerm] = useState('');

  const filteredRoutes = useMemo(() => {
    if (!searchTerm) return routes;
    const query = searchTerm.toLowerCase();
    return routes.filter(r =>
      r.route_name.toLowerCase().includes(query) ||
      r.route_id.toLowerCase().includes(query)
    );
  }, [routes, searchTerm]);

  const selectedRoutes = routes.filter(r => selectedRouteIds.has(r.route_id));

  return (
    <div className="relative">
      <button
        onClick={() => setIsOpen(!isOpen)}
        className="flex items-center gap-2 px-3 py-1.5 bg-white border border-slate-200 rounded-lg text-sm hover:bg-slate-50 transition-colors"
      >
        <Network className="w-4 h-4 text-slate-500" />
        <span className="text-slate-700">
          {selectedRouteIds.size === 0 ? t('routes.addCompareRoute') : t('routes.compareNRoutes', { count: selectedRouteIds.size })}
        </span>
        <ChevronDown className={`w-4 h-4 text-slate-400 transition-transform ${isOpen ? 'rotate-180' : ''}`} />
      </button>

      {/* Selected route chips */}
      {selectedRoutes.length > 0 && (
        <div className="flex flex-wrap gap-1.5 mt-2">
          {selectedRoutes.map((r, idx) => (
            <span
              key={r.route_id}
              className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-xs font-medium"
              style={{
                backgroundColor: [
                  '#EEF2FF', '#ECFDF5', '#FEF3C7', '#FCE7F3', '#E0F2FE'
                ][idx % 5],
                color: [
                  '#4F46E5', '#059669', '#D97706', '#DB2777', '#0284C7'
                ][idx % 5],
              }}
            >
              {r.route_name}
              <button onClick={() => onToggleRoute(r.route_id)} className="hover:opacity-70">
                <X className="w-3 h-3" />
              </button>
            </span>
          ))}
        </div>
      )}

      {isOpen && (
        <div className="absolute top-full left-0 mt-1 w-80 bg-white border border-slate-200 rounded-lg shadow-xl z-50">
          <div className="p-2 border-b border-slate-100">
            <div className="relative">
              <Search className="absolute left-2.5 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400" />
              <input
                type="text"
                placeholder={t('routes.searchRoutes')}
                value={searchTerm}
                onChange={(e) => setSearchTerm(e.target.value)}
                className="w-full pl-8 pr-3 py-1.5 text-sm border border-slate-200 rounded-md focus:outline-none focus:ring-2 focus:ring-indigo-500"
                autoFocus
              />
            </div>
          </div>
          <div className="max-h-64 overflow-y-auto p-1">
            {filteredRoutes.map((route) => {
              const isSelected = selectedRouteIds.has(route.route_id);
              const disabled = !isSelected && selectedRouteIds.size >= maxSelection;
              return (
                <button
                  key={route.route_id}
                  onClick={() => {
                    if (!disabled || isSelected) {
                      onToggleRoute(route.route_id);
                    }
                  }}
                  disabled={disabled}
                  className={`w-full flex items-center justify-between px-3 py-2 rounded-md text-sm text-left transition-colors ${
                    isSelected
                      ? 'bg-indigo-50 text-indigo-700'
                      : disabled
                        ? 'text-slate-300 cursor-not-allowed'
                        : 'text-slate-700 hover:bg-slate-50'
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <HealthBadge score={route.health_score} status={route.health_status} />
                    <span className="truncate">{route.route_name}</span>
                  </div>
                  {isSelected && <CheckCircle className="w-4 h-4 text-indigo-600 flex-shrink-0" />}
                </button>
              );
            })}
            {filteredRoutes.length === 0 && (
              <div className="px-3 py-4 text-center text-sm text-slate-400">{t('routes.noMatchingResults')}</div>
            )}
          </div>
          <div className="p-2 border-t border-slate-100 text-xs text-slate-400 text-center">
            {t('routes.maxSelection', { count: maxSelection })}
          </div>
        </div>
      )}
    </div>
  );
}

// Route Row Component (for the table)
function RouteRow({
  route,
  isExpanded,
  onToggleExpand,
  onViewDetails,
  isSelected,
  onToggleSelect,
  showComparison,
}: {
  route: RouteData;
  isExpanded: boolean;
  onToggleExpand: () => void;
  onViewDetails: () => void;
  isSelected: boolean;
  onToggleSelect: () => void;
  showComparison: boolean;
}) {
  const { t } = useTranslation();

  return (
    <>
      <tr className={`group hover:bg-indigo-50/30 transition-colors ${isSelected ? 'bg-indigo-50/50' : ''}`}>
        {/* Checkbox for comparison */}
        <td className="px-2 py-3">
          <input
            type="checkbox"
            checked={isSelected}
            onChange={onToggleSelect}
            className="w-4 h-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
          />
        </td>
        {/* Expand toggle */}
        <td className="px-2 py-3">
          <button onClick={onToggleExpand} className="p-1 hover:bg-slate-100 rounded" title={isExpanded ? t('common.collapse') : t('common.expand')}>
            {isExpanded ? <ChevronDown className="w-4 h-4 text-slate-500" /> : <ChevronRight className="w-4 h-4 text-slate-500" />}
          </button>
        </td>
        {/* Route Name */}
        <td className="px-3 py-3">
          <div className="flex items-center gap-2">
            <HealthBadge score={route.health_score} status={route.health_status} />
            <div>
              <div className="font-medium text-slate-900 flex items-center gap-1.5">
                {route.route_name}
                {route.is_anomaly && (
                  <span title={t('routes.anomalyDetection')}>
                    <AlertTriangle className="w-3.5 h-3.5 text-amber-500" />
                  </span>
                )}
              </div>
              <div className="text-xs text-slate-400 font-mono flex items-center gap-2">
                <span>{route.route_id.slice(0, 10)}...</span>
                <span className="px-1.5 py-0.5 bg-slate-100 rounded text-slate-500">{route.strategy}</span>
              </div>
            </div>
          </div>
        </td>
        {/* Tags */}
        <td className="px-3 py-3">
          <div className="flex flex-wrap gap-1">
            {route.tags.slice(0, 2).map((tag) => (
              <span key={tag} className="px-1.5 py-0.5 bg-slate-100 text-slate-600 rounded text-xs">
                {tag}
              </span>
            ))}
          </div>
        </td>
        {/* Requests */}
        <td className="px-3 py-3 text-right">
          <div className="font-mono text-slate-700">{formatNumber(route.request_count)}</div>
          <TrendIndicator value={route.change_pct} />
        </td>
        {/* Sparkline */}
        <td className="px-3 py-3">
          <Sparkline
            data={route.request_trend}
            color={CHART_COLORS.primary}
            showPrevTrend={showComparison}
            prevData={showComparison ? route.request_trend.map(v => v * 0.85) : undefined}
          />
        </td>
        {/* Success Rate */}
        <td className="px-3 py-3 text-right">
          <span className={`font-mono ${
            route.success_rate >= 99 ? 'text-emerald-600' :
            route.success_rate >= 95 ? 'text-amber-600' :
            'text-rose-600'
          }`}>
            {formatPercent(route.success_rate)}
          </span>
        </td>
        {/* Latency */}
        <td className="px-3 py-3 text-right">
          <div className="font-mono text-slate-700">{formatLatency(route.avg_latency_ms)}</div>
          <div className="text-xs text-slate-400">P99: {formatLatency(route.p99_latency_ms)}</div>
        </td>
        {/* Cost */}
        <td className="px-3 py-3 text-right font-mono font-medium text-slate-900">
          {route.total_cost_formatted}
        </td>
        {/* Actions */}
        <td className="px-3 py-3 text-right">
          <button
            onClick={onViewDetails}
            className="text-indigo-600 hover:text-indigo-800 font-medium text-xs flex items-center gap-1"
          >
            <Eye className="w-3.5 h-3.5" />
            {t('common.details')}
          </button>
        </td>
      </tr>

      {/* Expanded Row - Model & API Key breakdown */}
      {isExpanded && (
        <tr className="bg-slate-50/50">
          <td colSpan={10} className="px-6 py-4">
            <div className="grid grid-cols-2 gap-6">
              {/* Model Breakdown */}
              <div>
                <h4 className="text-sm font-semibold text-slate-700 mb-3 flex items-center gap-2">
                  <Cpu className="w-4 h-4 text-violet-500" />
                  {t('routes.modelDistribution')}
                </h4>
                <div className="space-y-2">
                  {route.model_breakdown.map((m) => (
                    <div key={m.model} className="flex items-center gap-3">
                      <div className="flex-1">
                        <div className="flex justify-between text-sm mb-1">
                          <span className="text-slate-700">{m.model}</span>
                          <span className="text-slate-500">{m.share}%</span>
                        </div>
                        <div className="h-1.5 bg-slate-200 rounded-full overflow-hidden">
                          <div
                            className="h-full bg-violet-500 rounded-full"
                            style={{ width: `${m.share}%` }}
                          />
                        </div>
                      </div>
                      <span className="text-xs text-slate-500 font-mono w-16 text-right">
                        {formatNumber(m.requests)} {t('routes.times')}
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              {/* API Key Breakdown */}
              <div>
                <h4 className="text-sm font-semibold text-slate-700 mb-3 flex items-center gap-2">
                  <Key className="w-4 h-4 text-amber-500" />
                  {t('routes.apiKeyDistribution')}
                </h4>
                <div className="space-y-2">
                  {route.api_key_breakdown.map((k) => (
                    <div key={k.api_key_id} className="flex items-center gap-3">
                      <div className="flex-1">
                        <div className="flex justify-between text-sm mb-1">
                          <span className="text-slate-700">{k.api_key_name}</span>
                          <span className="text-slate-500">{k.share}%</span>
                        </div>
                        <div className="h-1.5 bg-slate-200 rounded-full overflow-hidden">
                          <div
                            className="h-full bg-amber-500 rounded-full"
                            style={{ width: `${k.share}%` }}
                          />
                        </div>
                      </div>
                      <span className="text-xs text-slate-500 font-mono w-16 text-right">
                        {formatNumber(k.requests)} {t('routes.times')}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            {/* Anomaly Details */}
            {route.anomaly_details.length > 0 && (
              <div className="mt-4 p-3 bg-amber-50 border border-amber-200 rounded-lg">
                <div className="flex items-center gap-2 text-amber-700 text-sm font-medium mb-1">
                  <AlertTriangle className="w-4 h-4" />
                  {t('routes.detectedIssues')}
                </div>
                <div className="flex flex-wrap gap-2">
                  {route.anomaly_details.map((detail, idx) => (
                    <span key={idx} className="px-2 py-0.5 bg-amber-100 text-amber-700 rounded text-xs">
                      {detail}
                    </span>
                  ))}
                </div>
              </div>
            )}
          </td>
        </tr>
      )}
    </>
  );
}

// Route Detail Sidebar
function RouteDetailSidebar({
  route,
  onClose,
}: {
  route: RouteData;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [activeTab, setActiveTab] = useState<'overview' | 'models' | 'keys'>('overview');

  return (
    <div className="fixed inset-y-0 right-0 w-[480px] bg-white border-l border-slate-200 shadow-xl z-50 flex flex-col animate-in slide-in-from-right duration-300">
      {/* Header */}
      <div className="flex-shrink-0 px-6 py-4 border-b border-slate-200 bg-slate-50">
        <div className="flex items-center justify-between mb-3">
          <h2 className="text-lg font-bold text-slate-900 flex items-center gap-2">
            <Network className="w-5 h-5 text-indigo-600" />
            {t('routes.routeDetails')}
          </h2>
          <button
            onClick={onClose}
            className="p-2 hover:bg-slate-100 rounded-lg transition-colors"
            title={t('common.close')}
          >
            <X className="w-5 h-5 text-slate-500" />
          </button>
        </div>
        <div className="flex items-center gap-3">
          <HealthBadge score={route.health_score} status={route.health_status} />
          <div>
            <div className="font-semibold text-slate-900">{route.route_name}</div>
            <div className="text-xs text-slate-500 font-mono">{route.route_id}</div>
          </div>
        </div>
      </div>

      {/* Tabs */}
      <div className="flex-shrink-0 px-6 border-b border-slate-200">
        <div role="tablist" className="flex gap-4">
          {[
            { id: 'overview', label: t('routes.overview'), icon: BarChart3 },
            { id: 'models', label: t('routes.models'), icon: Cpu },
            { id: 'keys', label: 'API Keys', icon: Key },
          ].map((tab) => {
            const Icon = tab.icon;
            return (
              <button
                key={tab.id}
                role="tab"
                aria-selected={activeTab === tab.id}
                onClick={() => setActiveTab(tab.id as typeof activeTab)}
                className={`flex items-center gap-1.5 px-1 py-3 text-sm font-medium border-b-2 transition-colors ${
                  activeTab === tab.id
                    ? 'border-indigo-600 text-indigo-600'
                    : 'border-transparent text-slate-500 hover:text-slate-700'
                }`}
              >
                <Icon className="w-4 h-4" />
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Content */}
      <div role="tabpanel" className="flex-1 overflow-y-auto p-6">
        {activeTab === 'overview' && (
          <div className="space-y-6">
            {/* Key Metrics */}
            <div className="grid grid-cols-2 gap-4">
              <div className="bg-slate-50 p-4 rounded-xl">
                <div className="text-xs text-slate-500 mb-1">{t('routes.requestCount')}</div>
                <div className="text-xl font-bold text-slate-900">{formatNumber(route.request_count)}</div>
                <TrendIndicator value={route.change_pct} />
              </div>
              <div className="bg-slate-50 p-4 rounded-xl">
                <div className="text-xs text-slate-500 mb-1">{t('routes.successRate')}</div>
                <div className={`text-xl font-bold ${route.success_rate >= 99 ? 'text-emerald-600' : route.success_rate >= 95 ? 'text-amber-600' : 'text-rose-600'}`}>
                  {formatPercent(route.success_rate)}
                </div>
              </div>
              <div className="bg-slate-50 p-4 rounded-xl">
                <div className="text-xs text-slate-500 mb-1">{t('routes.avgLatency')}</div>
                <div className="text-xl font-bold text-slate-900">{formatLatency(route.avg_latency_ms)}</div>
                <div className="text-xs text-slate-400">P99: {formatLatency(route.p99_latency_ms)}</div>
              </div>
              <div className="bg-slate-50 p-4 rounded-xl">
                <div className="text-xs text-slate-500 mb-1">{t('routes.cost')}</div>
                <div className="text-xl font-bold text-slate-900">{route.total_cost_formatted}</div>
              </div>
            </div>

            {/* Request Trend Chart */}
            <div>
              <h3 className="text-sm font-semibold text-slate-700 mb-3">{t('routes.requestTrend')}</h3>
              <div className="h-40 bg-slate-50 rounded-xl p-4">
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={route.request_trend.map((v, i) => ({ day: i + 1, requests: v }))}>
                    <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
                    <XAxis dataKey="day" tick={{ fontSize: 10 }} stroke="#94A3B8" />
                    <YAxis tick={{ fontSize: 10 }} stroke="#94A3B8" />
                    <RechartsTooltip />
                    <Area type="monotone" dataKey="requests" stroke={CHART_COLORS.primary} fill={`${CHART_COLORS.primary}20`} />
                  </AreaChart>
                </ResponsiveContainer>
              </div>
            </div>

            {/* Tags */}
            <div>
              <h3 className="text-sm font-semibold text-slate-700 mb-3 flex items-center gap-2">
                <Tag className="w-4 h-4" />
                {t('routes.tags')}
              </h3>
              <div className="flex flex-wrap gap-2">
                {route.tags.map((tag) => (
                  <span key={tag} className="px-2.5 py-1 bg-slate-100 text-slate-700 rounded-lg text-sm">
                    {tag}
                  </span>
                ))}
              </div>
            </div>

            {/* Strategy */}
            <div>
              <h3 className="text-sm font-semibold text-slate-700 mb-2">{t('routes.routeStrategy')}</h3>
              <div className="px-3 py-2 bg-indigo-50 text-indigo-700 rounded-lg text-sm font-medium inline-flex items-center gap-2">
                <Zap className="w-4 h-4" />
                {route.strategy}
              </div>
            </div>
          </div>
        )}

        {activeTab === 'models' && (
          <div className="space-y-4">
            {route.model_breakdown.map((m) => (
              <div key={m.model} className="p-4 bg-slate-50 rounded-xl">
                <div className="flex items-center justify-between mb-2">
                  <span className="font-medium text-slate-900">{m.model}</span>
                  <span className="text-sm text-slate-500">{m.share}%</span>
                </div>
                <div className="h-2 bg-slate-200 rounded-full overflow-hidden mb-3">
                  <div
                    className="h-full bg-violet-500 rounded-full"
                    style={{ width: `${m.share}%` }}
                  />
                </div>
                <div className="flex justify-between text-xs text-slate-500">
                  <span>{formatNumber(m.requests)} {t('routes.requests')}</span>
                  <span>{formatDollars(m.cost)}</span>
                </div>
              </div>
            ))}
          </div>
        )}

        {activeTab === 'keys' && (
          <div className="space-y-4">
            {route.api_key_breakdown.map((k) => (
              <div key={k.api_key_id} className="p-4 bg-slate-50 rounded-xl">
                <div className="flex items-center justify-between mb-2">
                  <span className="font-medium text-slate-900">{k.api_key_name}</span>
                  <span className="text-sm text-slate-500">{k.share}%</span>
                </div>
                <div className="h-2 bg-slate-200 rounded-full overflow-hidden mb-3">
                  <div
                    className="h-full bg-amber-500 rounded-full"
                    style={{ width: `${k.share}%` }}
                  />
                </div>
                <div className="flex justify-between text-xs text-slate-500">
                  <span>{formatNumber(k.requests)} {t('routes.requests')}</span>
                  <span>{formatDollars(k.cost)}</span>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

// Route Comparison Panel
function RouteComparisonPanel({
  routes,
  onClose,
  onRemoveRoute,
}: {
  routes: RouteData[];
  onClose: () => void;
  onRemoveRoute: (routeId: string) => void;
}) {
  const { t } = useTranslation();

  if (routes.length < 2) return null;

  const metrics = [
    { key: 'request_count', label: t('routes.requestCount'), format: formatNumber },
    { key: 'success_rate', label: t('routes.successRate'), format: formatPercent },
    { key: 'avg_latency_ms', label: t('routes.avgLatency'), format: formatLatency },
    { key: 'total_cost_formatted', label: t('routes.cost'), format: (v: string) => v },
    { key: 'health_score', label: t('routes.healthScore'), format: (v: number) => v.toString() },
  ];

  return (
    <div className="bg-white rounded-xl border border-slate-200 shadow-sm p-6 mb-6">
      <div className="flex items-center justify-between mb-4">
        <h3 className="text-lg font-bold text-slate-900 flex items-center gap-2">
          <GitCompare className="w-5 h-5 text-indigo-600" />
          {t('routes.routeComparison')} ({routes.length})
        </h3>
        <button onClick={onClose} className="text-slate-400 hover:text-slate-600" title={t('common.close')}>
          <X className="w-5 h-5" />
        </button>
      </div>

      <div className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-slate-200">
              <th className="text-left py-2 px-3 font-semibold text-slate-700">{t('routes.metric')}</th>
              {routes.map((r) => (
                <th key={r.route_id} className="text-center py-2 px-3">
                  <div className="flex items-center justify-center gap-2">
                    <span className="font-semibold text-slate-700">{r.route_name}</span>
                    <button
                      onClick={() => onRemoveRoute(r.route_id)}
                      className="text-slate-400 hover:text-slate-600"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {metrics.map((metric) => (
              <tr key={metric.key} className="border-b border-slate-100">
                <td className="py-3 px-3 text-slate-600">{metric.label}</td>
                {routes.map((r) => {
                  const value = r[metric.key as keyof RouteData];
                  return (
                    <td key={r.route_id} className="py-3 px-3 text-center font-mono text-slate-900">
                      {metric.format(value as never)}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {/* Sparkline Comparison */}
      <div className="mt-4 pt-4 border-t border-slate-200">
        <h4 className="text-sm font-semibold text-slate-700 mb-3">{t('routes.requestTrendComparison')}</h4>
        <div className="h-32">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart>
              <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
              <XAxis dataKey="day" tick={{ fontSize: 10 }} stroke="#94A3B8" />
              <YAxis tick={{ fontSize: 10 }} stroke="#94A3B8" />
              <RechartsTooltip />
              <Legend />
              {routes.map((r, idx) => (
                <Line
                  key={r.route_id}
                  data={r.request_trend.map((v, i) => ({ day: i + 1, [r.route_name]: v }))}
                  dataKey={r.route_name}
                  stroke={[CHART_COLORS.primary, CHART_COLORS.secondary, CHART_COLORS.tertiary][idx % 3]}
                  strokeWidth={2}
                  dot={false}
                />
              ))}
            </LineChart>
          </ResponsiveContainer>
        </div>
      </div>
    </div>
  );
}

// --- Main Component ---

export function RoutesTab({
  timeRange: _timeRange,
  includeSynthetic: _includeSynthetic,
  customStartDate: _customStartDate,
  customEndDate: _customEndDate,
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
  // These props are kept for future API integration
  void _timeRange; void _includeSynthetic; void _customStartDate; void _customEndDate;

  const { t } = useTranslation();

  // State
  const [searchQuery, setSearchQuery] = useState('');
  const [sortField, setSortField] = useState<SortField>('requests');
  const [sortOrder, setSortOrder] = useState<SortOrder>('desc');
  const [expandedRows, setExpandedRows] = useState<Set<string>>(new Set());
  const [selectedTags, setSelectedTags] = useState<Set<string>>(new Set());
  const [selectedHealthStatus, setSelectedHealthStatus] = useState<Set<string>>(new Set());
  const [selectedRoutes, setSelectedRoutes] = useState<Set<string>>(new Set());
  const [chartRoutes, setChartRoutes] = useState<Set<string>>(new Set());
  const [detailRoute, setDetailRoute] = useState<RouteData | null>(null);
  const [chartType, setChartType] = useState<ChartType>('requests');
  const [showComparison, setShowComparison] = useState(false);

  // Data
  const routes: RouteData[] = useMemo(() => {
    if (isDemo && demoData?.byRoute) {
      return demoData.byRoute as RouteData[];
    }
    return [];
  }, [isDemo, demoData]);

  // Filtered routes
  const filteredRoutes = useMemo(() => {
    let result = routes;

    // Apply search filter
    if (searchQuery) {
      const query = searchQuery.toLowerCase();
      result = result.filter(
        (r) =>
          r.route_name.toLowerCase().includes(query) ||
          r.route_id.toLowerCase().includes(query) ||
          r.tags.some((t) => t.toLowerCase().includes(query))
      );
    }

    // Apply tag filters
    if (selectedTags.size > 0) {
      result = result.filter((r) =>
        r.tags.some((t) => selectedTags.has(t))
      );
    }

    // Apply health status filters
    if (selectedHealthStatus.size > 0) {
      result = result.filter((r) => selectedHealthStatus.has(r.health_status));
    }

    // Apply sorting
    result = [...result].sort((a, b) => {
      let comparison = 0;
      switch (sortField) {
        case 'name':
          comparison = a.route_name.localeCompare(b.route_name);
          break;
        case 'requests':
          comparison = a.request_count - b.request_count;
          break;
        case 'success_rate':
          comparison = a.success_rate - b.success_rate;
          break;
        case 'latency':
          comparison = a.avg_latency_ms - b.avg_latency_ms;
          break;
        case 'cost':
          comparison = a.total_cost_micro_cents - b.total_cost_micro_cents;
          break;
        case 'health':
          comparison = a.health_score - b.health_score;
          break;
      }
      return sortOrder === 'asc' ? comparison : -comparison;
    });

    return result;
  }, [routes, searchQuery, selectedTags, selectedHealthStatus, sortField, sortOrder]);

  // Summary stats
  const summaryStats = useMemo(() => {
    const totalRequests = filteredRoutes.reduce((sum, r) => sum + r.request_count, 0);
    const totalErrors = filteredRoutes.reduce((sum, r) => sum + r.error_count, 0);
    const avgSuccessRate = filteredRoutes.length > 0
      ? filteredRoutes.reduce((sum, r) => sum + r.success_rate, 0) / filteredRoutes.length
      : 0;
    const avgLatency = filteredRoutes.length > 0
      ? filteredRoutes.reduce((sum, r) => sum + r.avg_latency_ms, 0) / filteredRoutes.length
      : 0;
    const totalCost = filteredRoutes.reduce((sum, r) => sum + microCentsToDollars(r.total_cost_micro_cents), 0);
    const avgHealthScore = filteredRoutes.length > 0
      ? Math.round(filteredRoutes.reduce((sum, r) => sum + r.health_score, 0) / filteredRoutes.length)
      : 0;
    const healthyCount = filteredRoutes.filter((r) => r.health_status === 'healthy').length;
    const degradedCount = filteredRoutes.filter((r) => r.health_status === 'degraded').length;
    const unhealthyCount = filteredRoutes.filter((r) => r.health_status === 'unhealthy').length;

    return {
      totalRoutes: filteredRoutes.length,
      totalRequests,
      totalErrors,
      avgSuccessRate,
      avgLatency,
      totalCost,
      avgHealthScore,
      healthyCount,
      degradedCount,
      unhealthyCount,
    };
  }, [filteredRoutes]);

  // Selected routes for individual comparison
  const chartSelectedRoutes = useMemo(() => {
    return routes.filter((r) => chartRoutes.has(r.route_id));
  }, [routes, chartRoutes]);

  // Calculate aggregate data for all routes
  const aggregateData = useMemo(() => {
    const days = 7;
    const aggregate = {
      request_trend: Array(days).fill(0),
      success_rate_trend: Array(days).fill(0),
      latency_trend: Array(days).fill(0),
      cost_trend: Array(days).fill(0),
    };

    if (filteredRoutes.length === 0) return aggregate;

    for (let i = 0; i < days; i++) {
      let totalRequests = 0;
      let totalLatency = 0;
      let totalCost = 0;
      let weightedSuccessRate = 0;

      filteredRoutes.forEach((r) => {
        const requests = r.request_trend[i] || 0;
        totalRequests += requests;
        totalLatency += (r.latency_trend[i] || 0) * requests;
        totalCost += r.trend[i] || 0;
        weightedSuccessRate += (r.success_rate_trend[i] || 0) * requests;
      });

      aggregate.request_trend[i] = totalRequests;
      aggregate.latency_trend[i] = totalRequests > 0 ? totalLatency / totalRequests : 0;
      aggregate.cost_trend[i] = totalCost;
      aggregate.success_rate_trend[i] = totalRequests > 0 ? weightedSuccessRate / totalRequests : 0;
    }

    return aggregate;
  }, [filteredRoutes]);

  // Chart data with aggregate line + selected routes
  const chartData = useMemo(() => {
    const days = ['Day 1', 'Day 2', 'Day 3', 'Day 4', 'Day 5', 'Day 6', 'Day 7'];
    return days.map((day, idx) => {
      const data: Record<string, string | number> = { day };

      // Add aggregate data (always shown)
      switch (chartType) {
        case 'requests':
          data[t('routes.allRoutes')] = aggregateData.request_trend[idx];
          break;
        case 'success_rate':
          data[t('routes.allRoutes')] = aggregateData.success_rate_trend[idx];
          break;
        case 'latency':
          data[t('routes.allRoutes')] = aggregateData.latency_trend[idx];
          break;
        case 'cost':
          data[t('routes.allRoutes')] = aggregateData.cost_trend[idx];
          break;
      }

      // Add selected individual routes
      chartSelectedRoutes.forEach((r) => {
        switch (chartType) {
          case 'requests':
            data[r.route_name] = r.request_trend[idx] || 0;
            break;
          case 'success_rate':
            data[r.route_name] = r.success_rate_trend[idx] || 0;
            break;
          case 'latency':
            data[r.route_name] = r.latency_trend[idx] || 0;
            break;
          case 'cost':
            data[r.route_name] = r.trend[idx] || 0;
            break;
        }
      });

      return data;
    });
  }, [aggregateData, chartSelectedRoutes, chartType]);

  // Handlers
  const handleSort = (field: SortField) => {
    if (sortField === field) {
      setSortOrder((prev) => (prev === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortField(field);
      setSortOrder('desc');
    }
  };

  const toggleRowExpand = (routeId: string) => {
    setExpandedRows((prev) => {
      const next = new Set(prev);
      if (next.has(routeId)) {
        next.delete(routeId);
      } else {
        next.add(routeId);
      }
      return next;
    });
  };

  const toggleRouteSelect = (routeId: string) => {
    setSelectedRoutes((prev) => {
      const next = new Set(prev);
      if (next.has(routeId)) {
        next.delete(routeId);
      } else if (next.size < 3) {
        next.add(routeId);
      }
      return next;
    });
  };

  const toggleTag = useCallback((tag: string) => {
    setSelectedTags((prev) => {
      const next = new Set(prev);
      if (next.has(tag)) {
        next.delete(tag);
      } else {
        next.add(tag);
      }
      return next;
    });
  }, []);

  const toggleHealthStatus = useCallback((status: string) => {
    setSelectedHealthStatus((prev) => {
      const next = new Set(prev);
      if (next.has(status)) {
        next.delete(status);
      } else {
        next.add(status);
      }
      return next;
    });
  }, []);

  const clearAllFilters = useCallback(() => {
    setSelectedTags(new Set());
    setSelectedHealthStatus(new Set());
  }, []);

  const toggleChartRoute = useCallback((routeId: string) => {
    setChartRoutes((prev) => {
      const next = new Set(prev);
      if (next.has(routeId)) {
        next.delete(routeId);
      } else if (next.size < 5) {
        next.add(routeId);
      }
      return next;
    });
  }, []);

  // Comparison routes
  const comparisonRoutes = useMemo(() => {
    return routes.filter((r) => selectedRoutes.has(r.route_id));
  }, [routes, selectedRoutes]);

  const SortHeader = ({ field, label }: { field: SortField; label: string }) => (
    <th
      className="px-3 py-3 font-semibold text-right whitespace-nowrap cursor-pointer hover:bg-slate-100 transition-colors"
      onClick={() => handleSort(field)}
    >
      <div className="flex items-center justify-end gap-1">
        {label}
        {sortField === field && (
          sortOrder === 'asc' ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />
        )}
        {sortField !== field && <ArrowUpDown className="w-3.5 h-3.5 text-slate-300" />}
      </div>
    </th>
  );

  return (
    <div className="space-y-6 animate-in slide-in-from-right-4 duration-300">
      {/* Header */}
      <div className="flex justify-between items-end">
        <div>
          <h2 className="text-2xl font-bold text-slate-900">{t('routes.performanceAnalysis')}</h2>
          <p className="text-slate-500">{t('routes.performanceAnalysisDesc')}</p>
        </div>
        <div className="flex items-center gap-3">
          {/* Comparison Toggle */}
          {selectedRoutes.size >= 2 && (
            <button
              onClick={() => setShowComparison(!showComparison)}
              className={`flex items-center gap-2 px-4 py-2 rounded-lg text-sm font-medium transition-colors ${
                showComparison
                  ? 'bg-indigo-600 text-white'
                  : 'bg-indigo-50 text-indigo-700 hover:bg-indigo-100'
              }`}
            >
              <GitCompare className="w-4 h-4" />
              {t('routes.compare')} ({selectedRoutes.size})
            </button>
          )}
          {/* Search */}
          <div className="relative">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 w-4 h-4" />
            <input
              type="text"
              placeholder={t('routes.searchRoutes')}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="pl-9 pr-4 py-2 border border-slate-300 rounded-lg text-sm focus:ring-2 focus:ring-indigo-500 outline-none w-64"
            />
          </div>
        </div>
      </div>

      {/* Summary Cards */}
      <div className="grid grid-cols-2 md:grid-cols-4 lg:grid-cols-6 gap-4">
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Network className="w-4 h-4" />
            {t('routes.totalRoutes')}
          </div>
          <div className="text-2xl font-bold text-slate-900">{summaryStats.totalRoutes}</div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Activity className="w-4 h-4" />
            {t('routes.totalRequests')}
          </div>
          <div className="text-2xl font-bold text-indigo-600">{formatNumber(summaryStats.totalRequests)}</div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <CheckCircle className="w-4 h-4" />
            {t('routes.avgSuccessRate')}
          </div>
          <div className={`text-2xl font-bold ${summaryStats.avgSuccessRate >= 99 ? 'text-emerald-600' : summaryStats.avgSuccessRate >= 95 ? 'text-amber-600' : 'text-rose-600'}`}>
            {formatPercent(summaryStats.avgSuccessRate)}
          </div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Clock className="w-4 h-4" />
            {t('routes.avgLatency')}
          </div>
          <div className="text-2xl font-bold text-slate-900">{formatLatency(summaryStats.avgLatency)}</div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <Heart className="w-4 h-4" />
            {t('routes.healthScore')}
          </div>
          <div className="text-2xl font-bold text-slate-900">{summaryStats.avgHealthScore}</div>
          <div className="flex gap-2 mt-1 text-xs">
            <span className="text-emerald-600">{summaryStats.healthyCount} {t('routes.healthy')}</span>
            <span className="text-amber-600">{summaryStats.degradedCount} {t('routes.warning')}</span>
            <span className="text-rose-600">{summaryStats.unhealthyCount} {t('routes.critical')}</span>
          </div>
        </div>
        <div className="bg-white p-4 rounded-xl border border-slate-200 shadow-sm">
          <div className="flex items-center gap-2 text-sm text-slate-500 mb-1">
            <span className="text-lg">$</span>
            {t('routes.totalCost')}
          </div>
          <div className="text-2xl font-bold text-slate-900">{formatDollars(summaryStats.totalCost)}</div>
        </div>
      </div>

      {/* Quick Filter */}
      <QuickFilterPanel
        routes={routes}
        selectedTags={selectedTags}
        onToggleTag={toggleTag}
        selectedHealthStatus={selectedHealthStatus}
        onToggleHealthStatus={toggleHealthStatus}
        onClearAll={clearAllFilters}
      />

      {/* Comparison Panel */}
      {showComparison && comparisonRoutes.length >= 2 && (
        <RouteComparisonPanel
          routes={comparisonRoutes}
          onClose={() => setShowComparison(false)}
          onRemoveRoute={(routeId) => {
            setSelectedRoutes((prev) => {
              const next = new Set(prev);
              next.delete(routeId);
              return next;
            });
          }}
        />
      )}

      {/* Trend Chart */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm p-6">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-4">
            <h3 className="text-lg font-bold text-slate-900">{t('routes.trendAnalysis')}</h3>
            <TrendRouteSelector
              routes={routes}
              selectedRouteIds={chartRoutes}
              onToggleRoute={toggleChartRoute}
              maxSelection={5}
            />
          </div>
          <div className="flex items-center gap-2">
            {[
              { id: 'requests', label: t('routes.requestCount'), icon: Activity },
              { id: 'success_rate', label: t('routes.successRate'), icon: CheckCircle },
              { id: 'latency', label: t('routes.latency'), icon: Clock },
              { id: 'cost', label: t('routes.cost'), icon: BarChart3 },
            ].map((type) => {
              const Icon = type.icon;
              return (
                <button
                  key={type.id}
                  onClick={() => setChartType(type.id as ChartType)}
                  className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-sm font-medium transition-colors ${
                    chartType === type.id
                      ? 'bg-indigo-50 text-indigo-700'
                      : 'text-slate-500 hover:bg-slate-50'
                  }`}
                >
                  <Icon className="w-4 h-4" />
                  {type.label}
                </button>
              );
            })}
          </div>
        </div>
        <div className="h-64">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={chartData}>
              <CartesianGrid strokeDasharray="3 3" stroke="#E2E8F0" />
              <XAxis dataKey="day" tick={{ fontSize: 11 }} stroke="#94A3B8" />
              <YAxis tick={{ fontSize: 11 }} stroke="#94A3B8" />
              <RechartsTooltip />
              <Legend />
              {/* Aggregate line - always shown, bold */}
              <Line
                type="monotone"
                dataKey={t('routes.allRoutes')}
                stroke="#1E293B"
                strokeWidth={3}
                dot={{ r: 3, fill: '#1E293B' }}
              />
              {/* Individual route lines - user selected */}
              {chartSelectedRoutes.map((r, idx) => (
                <Line
                  key={r.route_id}
                  type="monotone"
                  dataKey={r.route_name}
                  stroke={[CHART_COLORS.primary, CHART_COLORS.secondary, CHART_COLORS.tertiary, '#EC4899', '#06B6D4'][idx % 5]}
                  strokeWidth={2}
                  strokeDasharray="5 3"
                  dot={false}
                />
              ))}
            </LineChart>
          </ResponsiveContainer>
        </div>
        {chartSelectedRoutes.length === 0 && (
          <p className="text-center text-xs text-slate-400 mt-2">
            {t('routes.trendHint')}
          </p>
        )}
      </div>

      {/* Routes Table */}
      <div className="bg-white rounded-xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-500">
              <tr>
                <th className="px-2 py-3 w-10"></th>
                <th className="px-2 py-3 w-10"></th>
                <th className="px-3 py-3 font-semibold whitespace-nowrap cursor-pointer hover:bg-slate-100" onClick={() => handleSort('name')}>
                  <div className="flex items-center gap-1">
                    {t('routes.routeName')}
                    {sortField === 'name' && (sortOrder === 'asc' ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />)}
                  </div>
                </th>
                <th className="px-3 py-3 font-semibold whitespace-nowrap">{t('routes.tags')}</th>
                <SortHeader field="requests" label={t('routes.requestCount')} />
                <th className="px-3 py-3 font-semibold whitespace-nowrap">{t('routes.trend')}</th>
                <SortHeader field="success_rate" label={t('routes.successRate')} />
                <SortHeader field="latency" label={t('routes.latency')} />
                <SortHeader field="cost" label={t('routes.cost')} />
                <th className="px-3 py-3 font-semibold"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {filteredRoutes.map((route) => (
                <RouteRow
                  key={route.route_id}
                  route={route}
                  isExpanded={expandedRows.has(route.route_id)}
                  onToggleExpand={() => toggleRowExpand(route.route_id)}
                  onViewDetails={() => setDetailRoute(route)}
                  isSelected={selectedRoutes.has(route.route_id)}
                  onToggleSelect={() => toggleRouteSelect(route.route_id)}
                  showComparison={showComparison}
                />
              ))}
              {filteredRoutes.length === 0 && (
                <tr>
                  <td colSpan={10} className="px-6 py-12 text-center text-slate-500">
                    <Network className="w-12 h-12 mx-auto mb-2 opacity-30" />
                    {searchQuery || selectedTags.size > 0 || selectedHealthStatus.size > 0 ? t('routes.noMatchingRoutes') : t('routes.noRouteData')}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* Route Detail Sidebar */}
      {detailRoute && (
        <>
          <div
            className="fixed inset-0 bg-black/30 z-40"
            onClick={() => setDetailRoute(null)}
          />
          <RouteDetailSidebar route={detailRoute} onClose={() => setDetailRoute(null)} />
        </>
      )}
    </div>
  );
}
