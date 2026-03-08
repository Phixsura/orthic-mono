import React, { useState, useMemo, useCallback, useEffect, useRef } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  LineChart, Line, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, Area, AreaChart,
  ReferenceLine,
} from 'recharts';
import {
  DollarSign, Zap, TrendingUp, TrendingDown, Minus,
  ChevronDown, ChevronRight, Server, Key, Network, Cpu,
  AlertTriangle, Target, Lightbulb, PiggyBank, Calendar,
  ArrowUpRight, ArrowDownRight, Database, Clock, Sparkles,
  CheckCircle, Info, BarChart3, Search, X, Maximize2,
} from 'lucide-react';
import { usageApi, apiKeysApi, routesApi } from '@/api/console';
import { cn } from '@/lib/utils';
import { DemoMetrics } from '@/hooks/useDemoMetrics';
import { getTimezone, getDateLocale } from '@/i18n';
import { useTranslation } from 'react-i18next';

// --- Types ---

type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';

interface CostsTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}

// Cross-filter types
type FilterDimension = 'route' | 'provider' | 'api_key' | 'model';

interface FilterItem {
  dimension: FilterDimension;
  id: string;
  name: string;
}

const DIMENSION_CONFIG: Record<FilterDimension, { labelKey: string; icon: React.ElementType; color: string }> = {
  route: { labelKey: 'metrics.route', icon: Network, color: '#10B981' },
  provider: { labelKey: 'metrics.provider', icon: Server, color: '#6366F1' },
  api_key: { labelKey: 'metrics.apiKey', icon: Key, color: '#F59E0B' },
  model: { labelKey: 'metrics.model', icon: Cpu, color: '#8B5CF6' },
};

const MAX_FILTER_SELECTIONS = 3;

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

function getPreviousDateRange(timeRange: TimeRange, customStart?: Date, customEnd?: Date): { start_date: string; end_date: string } {
  const current = getDateRange(timeRange, customStart, customEnd);
  const currentStart = new Date(current.start_date);
  const currentEnd = new Date(current.end_date);
  const duration = currentEnd.getTime() - currentStart.getTime();

  const prevEnd = new Date(currentStart.getTime());
  const prevStart = new Date(currentStart.getTime() - duration);

  return { start_date: prevStart.toISOString(), end_date: prevEnd.toISOString() };
}

function getBucketSize(timeRange: TimeRange): 'hour' | 'day' | 'week' {
  switch (timeRange) {
    case '15m': case '1h': case '6h': case '24h': return 'hour';
    case '7d': return 'day';
    case '30d': return 'week';
    default: return 'day';
  }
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

// Infer provider from model name
function inferProviderFromModel(model: string): string {
  const modelLower = model.toLowerCase();
  if (modelLower.includes('gpt') || modelLower.includes('o1') || modelLower.includes('o3') || modelLower.includes('davinci') || modelLower.includes('text-embedding')) return 'OpenAI';
  if (modelLower.includes('claude')) return 'Anthropic';
  if (modelLower.includes('gemini') || modelLower.includes('palm')) return 'Google';
  if (modelLower.includes('mistral') || modelLower.includes('mixtral')) return 'Mistral';
  if (modelLower.includes('llama') || modelLower.includes('codellama')) return 'Meta';
  if (modelLower.includes('qwen')) return 'Alibaba';
  if (modelLower.includes('deepseek')) return 'DeepSeek';
  return 'Other';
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

// Collapsible Section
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
  badge?: string | number;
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
          {badge !== undefined && (
            <span className="px-2 py-0.5 text-xs rounded-full bg-indigo-100 text-indigo-700">{badge}</span>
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

// Metric Card
function MetricCard({
  title,
  value,
  subtitle,
  icon: Icon,
  trend,
  trendValue,
  loading = false,
  variant = 'default',
}: {
  title: string;
  value: string | number;
  subtitle?: string;
  icon: React.ElementType;
  trend?: 'up' | 'down' | 'neutral';
  trendValue?: string;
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
            {trendValue && <span>{trendValue}</span>}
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

// Chart Card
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

// Comparison Card
function ComparisonCard({
  title,
  current,
  previous,
  loading = false,
}: {
  title: string;
  current: number;
  previous: number;
  loading?: boolean;
}) {
  const { t } = useTranslation();
  const change = previous > 0 ? ((current - previous) / previous) * 100 : 0;
  const isUp = change > 0;
  const isDown = change < 0;

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4">
      <div className="text-xs text-slate-500 mb-2">{title}</div>
      {loading ? (
        <div className="h-8 w-24 bg-slate-200 rounded animate-pulse" />
      ) : (
        <>
          <div className="text-xl font-bold text-slate-900">{formatDollars(current)}</div>
          <div className="flex items-center gap-2 mt-2">
            <span className="text-xs text-slate-500">vs {t('costs.previousPeriod')} {formatDollars(previous)}</span>
            <span className={cn(
              "flex items-center text-xs font-medium",
              isUp ? 'text-rose-600' : isDown ? 'text-emerald-600' : 'text-slate-500'
            )}>
              {isUp ? <ArrowUpRight className="w-3 h-3" /> : isDown ? <ArrowDownRight className="w-3 h-3" /> : null}
              {Math.abs(change).toFixed(1)}%
            </span>
          </div>
        </>
      )}
    </div>
  );
}

// Mini Sparkline Component (clickable)
function Sparkline({
  data,
  color = '#6366F1',
  height = 20,
  onClick,
}: {
  data: number[];
  color?: string;
  height?: number;
  onClick?: () => void;
}) {
  const { t } = useTranslation();
  if (!data || data.length === 0) return null;

  const max = Math.max(...data);
  const min = Math.min(...data);
  const range = max - min || 1;
  const width = 60;
  const points = data.map((v, i) => {
    const x = (i / (data.length - 1)) * width;
    const y = height - ((v - min) / range) * (height - 4) - 2;
    return `${x},${y}`;
  }).join(' ');

  return (
    <svg
      width={width}
      height={height}
      className={cn("flex-shrink-0", onClick && "cursor-pointer hover:opacity-70 transition-opacity")}
      onClick={(e) => {
        if (onClick) {
          e.stopPropagation();
          onClick();
        }
      }}
    >
      <polyline
        points={points}
        fill="none"
        stroke={color}
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {onClick && (
        <title>{t('costs.clickToViewTrend')}</title>
      )}
    </svg>
  );
}

// Cross Filter Component
function CrossFilter({
  selectedFilters,
  onAddFilter,
  onRemoveFilter,
  onClearAll,
  availableOptions,
}: {
  selectedFilters: FilterItem[];
  onAddFilter: (filter: FilterItem) => void;
  onRemoveFilter: (filter: FilterItem) => void;
  onClearAll: () => void;
  availableOptions: {
    routes: { id: string; name: string }[];
    providers: { id: string; name: string }[];
    apiKeys: { id: string; name: string }[];
    models: { id: string; name: string }[];
  };
}) {
  const { t } = useTranslation();
  const [activeDropdown, setActiveDropdown] = useState<FilterDimension | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const dropdownRef = useRef<HTMLDivElement>(null);

  const remainingSlots = MAX_FILTER_SELECTIONS - selectedFilters.length;
  const isMaxReached = remainingSlots <= 0;

  // Close dropdown on outside click
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setActiveDropdown(null);
        setSearchTerm('');
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const getOptionsForDimension = (dimension: FilterDimension) => {
    const selectedIds = new Set(
      selectedFilters.filter(f => f.dimension === dimension).map(f => f.id)
    );
    let options: { id: string; name: string }[] = [];
    switch (dimension) {
      case 'route':
        options = availableOptions.routes;
        break;
      case 'provider':
        options = availableOptions.providers;
        break;
      case 'api_key':
        options = availableOptions.apiKeys;
        break;
      case 'model':
        options = availableOptions.models;
        break;
    }
    return options
      .filter(opt => !selectedIds.has(opt.id))
      .filter(opt =>
        searchTerm === '' ||
        opt.name.toLowerCase().includes(searchTerm.toLowerCase()) ||
        opt.id.toLowerCase().includes(searchTerm.toLowerCase())
      );
  };

  const dimensions: FilterDimension[] = ['route', 'provider', 'api_key', 'model'];

  return (
    <div className="bg-slate-50 rounded-xl border border-slate-200 p-4 mb-6">
      <div className="flex items-center justify-between mb-3">
        <div className="flex items-center gap-2">
          <Search className="w-4 h-4 text-slate-500" />
          <span className="text-sm font-medium text-slate-700">{t('costs.crossFilter')}</span>
          <span className="text-xs text-slate-400">
            ({t('costs.selected')} {selectedFilters.length}/{MAX_FILTER_SELECTIONS})
          </span>
        </div>
        {selectedFilters.length > 0 && (
          <button
            onClick={onClearAll}
            className="text-xs text-slate-500 hover:text-slate-700 flex items-center gap-1"
          >
            <X className="w-3 h-3" />
            {t('costs.clearFilter')}
          </button>
        )}
      </div>

      {/* Dimension buttons */}
      <div className="flex flex-wrap items-center gap-2" ref={dropdownRef}>
        {dimensions.map((dimension) => {
          const config = DIMENSION_CONFIG[dimension];
          const Icon = config.icon;
          const isActive = activeDropdown === dimension;
          const options = getOptionsForDimension(dimension);
          const hasOptions = options.length > 0;

          return (
            <div key={dimension} className="relative">
              <button
                onClick={() => {
                  if (isMaxReached && !isActive) return;
                  setActiveDropdown(isActive ? null : dimension);
                  setSearchTerm('');
                }}
                disabled={isMaxReached && !isActive}
                className={cn(
                  "flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium transition-all",
                  isActive
                    ? "bg-white shadow-md ring-2 ring-offset-1"
                    : isMaxReached
                    ? "bg-slate-100 text-slate-400 cursor-not-allowed"
                    : "bg-white border border-slate-200 hover:border-slate-300 hover:shadow-sm text-slate-600"
                )}
                style={{
                  borderColor: isActive ? config.color : undefined,
                  // @ts-expect-error CSS custom property for ring color
                  '--tw-ring-color': isActive ? config.color : undefined,
                }}
              >
                <Icon className="w-3.5 h-3.5" style={{ color: config.color }} />
                <span>{t(config.labelKey)}</span>
                <ChevronDown className={cn("w-3 h-3 transition-transform", isActive && "rotate-180")} />
              </button>

              {/* Dropdown */}
              {isActive && (
                <div className="absolute top-full left-0 mt-1 w-56 bg-white rounded-lg shadow-lg border border-slate-200 z-50 overflow-hidden">
                  {/* Search input */}
                  <div className="p-2 border-b border-slate-100">
                    <input
                      type="text"
                      placeholder={`${t('common.search')} ${t(config.labelKey)}...`}
                      value={searchTerm}
                      onChange={(e) => setSearchTerm(e.target.value)}
                      className="w-full px-2 py-1.5 text-xs border border-slate-200 rounded focus:outline-none focus:ring-1 focus:ring-indigo-500"
                      autoFocus
                    />
                  </div>
                  {/* Options list */}
                  <div className="max-h-48 overflow-y-auto">
                    {hasOptions ? (
                      options.slice(0, 20).map((opt) => (
                        <button
                          key={opt.id}
                          onClick={() => {
                            onAddFilter({ dimension, id: opt.id, name: opt.name });
                            setActiveDropdown(null);
                            setSearchTerm('');
                          }}
                          className="w-full text-left px-3 py-2 text-xs hover:bg-slate-50 flex items-center gap-2 transition-colors"
                        >
                          <div
                            className="w-2 h-2 rounded-full"
                            style={{ backgroundColor: config.color }}
                          />
                          <span className="truncate flex-1">{opt.name}</span>
                        </button>
                      ))
                    ) : (
                      <div className="px-3 py-4 text-xs text-slate-400 text-center">
                        {searchTerm ? t('costs.noMatch') : t('costs.noOptions')}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </div>
          );
        })}

        {/* Selected filter chips */}
        {selectedFilters.map((filter) => {
          const config = DIMENSION_CONFIG[filter.dimension];
          const Icon = config.icon;
          return (
            <div
              key={`${filter.dimension}-${filter.id}`}
              className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-full text-xs font-medium text-white"
              style={{ backgroundColor: config.color }}
            >
              <Icon className="w-3 h-3" />
              <span className="max-w-24 truncate">{filter.name}</span>
              <button
                onClick={() => onRemoveFilter(filter)}
                className="ml-0.5 hover:bg-white/20 rounded-full p-0.5"
              >
                <X className="w-3 h-3" />
              </button>
            </div>
          );
        })}
      </div>

      {/* Hint text */}
      {selectedFilters.length === 0 && (
        <p className="text-xs text-slate-400 mt-2">
          {t('costs.crossFilterHint', { max: MAX_FILTER_SELECTIONS })}
        </p>
      )}
    </div>
  );
}

// Cross Filter Results Panel - shows detailed analysis when filters are applied
interface RelatedBreakdown {
  dimension: FilterDimension;
  items: { id: string; name: string; cost: number; requests: number; share: number }[];
}

function CrossFilterResults({
  selectedFilters,
  filteredCost,
  totalCost,
  relatedBreakdowns,
  formatDollars,
}: {
  selectedFilters: FilterItem[];
  filteredCost: number;
  totalCost: number;
  relatedBreakdowns: RelatedBreakdown[];
  formatDollars: (n: number) => string;
}) {
  const { t } = useTranslation();
  if (selectedFilters.length === 0 || relatedBreakdowns.length === 0) return null;

  const percentage = totalCost > 0 ? (filteredCost / totalCost) * 100 : 0;

  return (
    <div className="bg-gradient-to-br from-slate-50 to-indigo-50/30 rounded-xl border border-indigo-100 p-4 mb-6">
      {/* Header with summary */}
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-2">
          <Lightbulb className="w-4 h-4 text-indigo-600" />
          <span className="text-sm font-semibold text-slate-700">{t('costs.correlatedDimensionAnalysis')}</span>
        </div>
        <div className="flex items-center gap-3 text-xs">
          <span className="text-slate-500">
            {t('costs.filterRatio')}: <span className="font-semibold text-indigo-600">{percentage.toFixed(1)}%</span>
          </span>
          <div className="w-20 bg-slate-200 rounded-full h-1.5">
            <div
              className="h-1.5 rounded-full bg-indigo-500 transition-all"
              style={{ width: `${Math.min(percentage, 100)}%` }}
            />
          </div>
        </div>
      </div>

      {/* Related Breakdowns */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {relatedBreakdowns.map((breakdown) => {
          const config = DIMENSION_CONFIG[breakdown.dimension];
          const Icon = config.icon;
          return (
            <div key={breakdown.dimension} className="bg-white rounded-lg p-3 border border-slate-200">
              <div className="flex items-center gap-2 mb-3">
                <Icon className="w-3.5 h-3.5" style={{ color: config.color }} />
                <span className="text-xs font-medium text-slate-600">{t(config.labelKey)} {t('costs.distribution')}</span>
              </div>
              <div className="space-y-2">
                {breakdown.items.slice(0, 5).map((item, idx) => (
                  <div key={item.id} className="flex items-center gap-2">
                    <div
                      className="w-1.5 h-1.5 rounded-full flex-shrink-0"
                      style={{ backgroundColor: config.color, opacity: 1 - idx * 0.15 }}
                    />
                    <span className="text-xs text-slate-600 truncate flex-1" title={item.name}>
                      {item.name}
                    </span>
                    <span className="text-xs text-slate-500 w-10 text-right">{item.share.toFixed(0)}%</span>
                    <span className="text-xs font-medium text-slate-700 w-16 text-right">
                      {formatDollars(item.cost)}
                    </span>
                  </div>
                ))}
                {breakdown.items.length > 5 && (
                  <div className="text-xs text-slate-400 text-center pt-1">
                    +{breakdown.items.length - 5} {t('costs.more')}
                  </div>
                )}
                {breakdown.items.length === 0 && (
                  <div className="text-xs text-slate-400 text-center py-2">{t('costs.noData')}</div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

// Trend Detail Modal (Stock-like chart)
interface TrendModalData {
  name: string;
  trend: number[];
  prevTrend?: number[]; // 环比数据
  color: string;
  changePct?: number;
  timeRange: TimeRange;
}

// Time range label keys for i18n
const TIME_RANGE_LABEL_KEYS: Record<TimeRange, string> = {
  '15m': 'costs.timeRange.15min',
  '1h': 'costs.timeRange.1h',
  '6h': 'costs.timeRange.6h',
  '24h': 'costs.timeRange.24h',
  '7d': 'costs.timeRange.7d',
  '30d': 'costs.timeRange.30d',
  'custom': 'costs.timeRange.custom',
};

// Get axis label format based on time range
function getAxisLabel(timeRange: TimeRange, index: number): string {
  switch (timeRange) {
    case '15m':
      return `${index + 1}m`;
    case '1h':
      return `${(index + 1) * 5}m`;
    case '6h':
      return `${Math.round((index + 1) * 0.25)}h`;
    case '24h':
      return `${index + 1}h`;
    case '7d':
      return `D${index + 1}`;
    case '30d':
      return `D${index + 1}`;
    default:
      return `${index + 1}`;
  }
}

function TrendModal({
  data,
  onClose,
  onTimeRangeChange,
}: {
  data: TrendModalData | null;
  onClose: () => void;
  onTimeRangeChange?: (timeRange: TimeRange) => void;
}) {
  const { t } = useTranslation();
  const [showComparison, setShowComparison] = useState(true);
  const [localTimeRange, setLocalTimeRange] = useState<TimeRange>(data?.timeRange ?? '7d');

  // Update local time range when data changes
  useEffect(() => {
    if (data?.timeRange) {
      setLocalTimeRange(data.timeRange);
    }
  }, [data?.timeRange]);

  // ESC key to close
  useEffect(() => {
    if (!data) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [data, onClose]);

  if (!data) return null;

  const { name, trend, prevTrend, color, changePct } = data;

  // Calculate stats for current period
  const max = Math.max(...trend);
  const min = Math.min(...trend);
  const avg = trend.reduce((a, b) => a + b, 0) / trend.length;
  const current = trend[trend.length - 1];
  const first = trend[0];
  const change = first !== 0 ? ((current - first) / first) * 100 : 0;
  const isUp = current > first;

  // Calculate stats for previous period (if available) - for future use
  const _prevAvg = prevTrend ? prevTrend.reduce((a, b) => a + b, 0) / prevTrend.length : 0;
  const prevTotal = prevTrend ? prevTrend.reduce((a, b) => a + b, 0) : 0;
  const currentTotal = trend.reduce((a, b) => a + b, 0);
  const _periodChange = prevTotal !== 0 ? ((currentTotal - prevTotal) / prevTotal) * 100 : 0;
  void _prevAvg; void _periodChange; // Suppress unused warnings

  // Prepare chart data with dynamic labels (include prevTrend if showing comparison)
  const chartData = trend.map((value, idx) => ({
    label: getAxisLabel(localTimeRange, idx),
    value,
    prevValue: prevTrend && showComparison ? prevTrend[idx] : undefined,
    avg,
  }));

  // Gradient IDs
  const gradientId = `trend-gradient-${name.replace(/\s/g, '-')}`;
  const prevGradientId = `trend-gradient-prev-${name.replace(/\s/g, '-')}`;

  const handleTimeRangeSelect = (range: TimeRange) => {
    setLocalTimeRange(range);
    if (onTimeRangeChange) {
      onTimeRangeChange(range);
    }
  };

  const timeRangeOptions: TimeRange[] = ['15m', '1h', '6h', '24h', '7d', '30d'];

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="bg-white rounded-2xl shadow-2xl w-[90%] max-w-3xl max-h-[85vh] overflow-hidden"
        onClick={e => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-slate-200">
          <div className="flex items-center gap-3">
            <div
              className="w-3 h-3 rounded-full"
              style={{ backgroundColor: color }}
            />
            <h3 className="text-lg font-semibold text-slate-900">{name}</h3>
            <span className="text-sm text-slate-500">{t('costs.trend')}</span>
          </div>
          <button
            onClick={onClose}
            className="p-2 hover:bg-slate-100 rounded-lg transition-colors"
            title={t('common.close')}
          >
            <X className="w-5 h-5 text-slate-500" />
          </button>
        </div>

        {/* Controls Row - Time Range + Comparison Toggle */}
        <div className="flex items-center justify-between px-4 py-3 bg-slate-50 border-b border-slate-200">
          {/* Time Range Selector */}
          <div className="flex items-center gap-1">
            {timeRangeOptions.map((range) => (
              <button
                key={range}
                onClick={() => handleTimeRangeSelect(range)}
                className={cn(
                  "px-3 py-1.5 text-xs font-medium rounded-lg transition-colors",
                  localTimeRange === range
                    ? "bg-indigo-600 text-white"
                    : "bg-white text-slate-600 hover:bg-slate-100 border border-slate-200"
                )}
              >
                {t(TIME_RANGE_LABEL_KEYS[range])}
              </button>
            ))}
          </div>

          {/* Comparison Toggle */}
          <div className="flex items-center gap-2">
            <span className="text-xs text-slate-500">{t('costs.comparison')}</span>
            <button
              onClick={() => setShowComparison(!showComparison)}
              className={cn(
                "relative w-10 h-5 rounded-full transition-colors",
                showComparison ? "bg-indigo-600" : "bg-slate-300"
              )}
            >
              <div
                className={cn(
                  "absolute top-0.5 w-4 h-4 bg-white rounded-full shadow transition-transform",
                  showComparison ? "translate-x-5" : "translate-x-0.5"
                )}
              />
            </button>
          </div>
        </div>

        {/* Stats Row */}
        <div className="grid grid-cols-4 gap-4 p-4 border-b border-slate-100">
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.current')}</div>
            <div className="text-lg font-bold text-slate-900">{formatDollars(current)}</div>
          </div>
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.average')}</div>
            <div className="text-lg font-semibold text-slate-700">{formatDollars(avg)}</div>
          </div>
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.highest')}</div>
            <div className="text-lg font-semibold text-rose-600">{formatDollars(max)}</div>
          </div>
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.lowest')}</div>
            <div className="text-lg font-semibold text-emerald-600">{formatDollars(min)}</div>
          </div>
        </div>

        {/* Change indicator */}
        <div className="flex items-center justify-center gap-3 py-3 border-b border-slate-100">
          <span className="text-sm text-slate-500">{t(TIME_RANGE_LABEL_KEYS[localTimeRange])}{t('costs.change')}:</span>
          <div className={cn(
            "flex items-center gap-1 px-3 py-1 rounded-full text-sm font-medium",
            isUp ? "bg-rose-100 text-rose-700" : "bg-emerald-100 text-emerald-700"
          )}>
            {isUp ? (
              <TrendingUp className="w-4 h-4" />
            ) : (
              <TrendingDown className="w-4 h-4" />
            )}
            <span>{isUp ? '+' : ''}{change.toFixed(1)}%</span>
          </div>
          {showComparison && changePct !== undefined && (
            <>
              <span className="text-slate-300">|</span>
              <span className="text-sm text-slate-500">{t('costs.comparison')}:</span>
              <div className={cn(
                "flex items-center gap-1 px-3 py-1 rounded-full text-sm font-medium",
                changePct > 0 ? "bg-rose-100 text-rose-700" : "bg-emerald-100 text-emerald-700"
              )}>
                {changePct > 0 ? <TrendingUp className="w-3 h-3" /> : <TrendingDown className="w-3 h-3" />}
                {changePct > 0 ? '+' : ''}{changePct.toFixed(1)}%
              </div>
            </>
          )}
        </div>

        {/* Legend */}
        {showComparison && prevTrend && (
          <div className="flex items-center justify-center gap-6 py-2 border-b border-slate-100">
            <div className="flex items-center gap-2">
              <div className="w-3 h-0.5 rounded" style={{ backgroundColor: color }} />
              <span className="text-xs text-slate-600">{t('costs.currentPeriod')}</span>
            </div>
            <div className="flex items-center gap-2">
              <div className="w-3 h-0.5 rounded bg-slate-400" style={{ borderStyle: 'dashed' }} />
              <span className="text-xs text-slate-500">{t('costs.previousPeriod')} ({t('costs.comparison')})</span>
            </div>
          </div>
        )}

        {/* Chart */}
        <div className="p-4 h-[280px]">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={chartData} margin={{ top: 10, right: 30, left: 10, bottom: 10 }}>
              <defs>
                <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor={color} stopOpacity={0.3}/>
                  <stop offset="95%" stopColor={color} stopOpacity={0.05}/>
                </linearGradient>
                <linearGradient id={prevGradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="#94a3b8" stopOpacity={0.15}/>
                  <stop offset="95%" stopColor="#94a3b8" stopOpacity={0.02}/>
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
              <XAxis
                dataKey="label"
                tick={{ fontSize: 11, fill: '#64748b' }}
                axisLine={{ stroke: '#e2e8f0' }}
                tickLine={{ stroke: '#e2e8f0' }}
              />
              <YAxis
                tick={{ fontSize: 11, fill: '#64748b' }}
                axisLine={{ stroke: '#e2e8f0' }}
                tickLine={{ stroke: '#e2e8f0' }}
                tickFormatter={(v) => `$${v.toFixed(0)}`}
                domain={['dataMin - 5', 'dataMax + 5']}
              />
              <RechartsTooltip
                content={({ active, payload }) => {
                  if (!active || !payload?.[0]) return null;
                  const d = payload[0].payload;
                  const diff = d.prevValue !== undefined ? d.value - d.prevValue : null;
                  const diffPct = d.prevValue && d.prevValue !== 0 ? ((d.value - d.prevValue) / d.prevValue) * 100 : null;
                  return (
                    <div className="bg-slate-900 text-white px-3 py-2 rounded-lg shadow-lg text-sm min-w-[140px]">
                      <div className="font-medium text-slate-300 mb-1">{d.label}</div>
                      <div className="flex items-center justify-between gap-3">
                        <span className="text-slate-400">{t('costs.currentPeriod')}:</span>
                        <span className="font-bold" style={{ color }}>{formatDollars(d.value)}</span>
                      </div>
                      {d.prevValue !== undefined && (
                        <>
                          <div className="flex items-center justify-between gap-3">
                            <span className="text-slate-400">{t('costs.previousPeriod')}:</span>
                            <span className="text-slate-300">{formatDollars(d.prevValue)}</span>
                          </div>
                          {diff !== null && (
                            <div className="flex items-center justify-between gap-3 mt-1 pt-1 border-t border-slate-700">
                              <span className="text-slate-400">{t('costs.change')}:</span>
                              <span className={diff >= 0 ? 'text-rose-400' : 'text-emerald-400'}>
                                {diff >= 0 ? '+' : ''}{formatDollars(diff)} ({diffPct !== null ? (diffPct >= 0 ? '+' : '') + diffPct.toFixed(1) + '%' : ''})
                              </span>
                            </div>
                          )}
                        </>
                      )}
                    </div>
                  );
                }}
              />
              <ReferenceLine
                y={avg}
                stroke="#94a3b8"
                strokeDasharray="5 5"
                label={{ value: t('costs.average'), position: 'right', fill: '#94a3b8', fontSize: 10 }}
              />
              {/* Previous period line (环比) - render first so it's behind */}
              {showComparison && prevTrend && (
                <Area
                  type="monotone"
                  dataKey="prevValue"
                  stroke="#94a3b8"
                  strokeWidth={1.5}
                  strokeDasharray="4 4"
                  fill={`url(#${prevGradientId})`}
                  dot={false}
                  activeDot={{ r: 4, fill: '#94a3b8', strokeWidth: 2, stroke: '#fff' }}
                />
              )}
              {/* Current period line */}
              <Area
                type="monotone"
                dataKey="value"
                stroke={color}
                strokeWidth={2.5}
                fill={`url(#${gradientId})`}
                dot={{ r: 3, fill: color, strokeWidth: 2, stroke: '#fff' }}
                activeDot={{ r: 5, fill: color, strokeWidth: 2, stroke: '#fff' }}
              />
            </AreaChart>
          </ResponsiveContainer>
        </div>

        {/* Footer hint */}
        <div className="px-4 pb-3 text-center">
          <span className="text-xs text-slate-400">{t('costs.escOrClickToClose')}</span>
        </div>
      </div>
    </div>
  );
}

// Enhanced Top Item Row with change %, sparkline, anomaly indicator, and expandable
function EnhancedItemRow({
  rank,
  name,
  cost,
  percentage,
  color,
  changePct,
  trend,
  isAnomaly,
  isExpanded,
  onToggle,
  onTrendClick,
  children,
}: {
  rank: number;
  name: string;
  cost: number;
  percentage: number;
  color: string;
  changePct?: number;
  trend?: number[];
  isAnomaly?: boolean;
  isExpanded?: boolean;
  onToggle?: () => void;
  onTrendClick?: () => void;
  children?: React.ReactNode;
}) {
  const hasChildren = !!children;

  return (
    <div className={cn(
      "border-b border-slate-100 last:border-0",
      isAnomaly && "bg-rose-50/50"
    )}>
      <div
        className={cn(
          "flex items-center gap-2 py-2 px-1",
          hasChildren && "cursor-pointer hover:bg-slate-50 transition-colors"
        )}
        onClick={hasChildren ? onToggle : undefined}
      >
        {/* 展开箭头 */}
        {hasChildren && (
          <div className="w-4 flex-shrink-0">
            {isExpanded ? (
              <ChevronDown className="w-3 h-3 text-slate-400" />
            ) : (
              <ChevronRight className="w-3 h-3 text-slate-400" />
            )}
          </div>
        )}

        {/* 排名 */}
        <div
          className={cn(
            "w-5 h-5 rounded-full flex items-center justify-center text-xs font-bold text-white flex-shrink-0",
            isAnomaly && "ring-2 ring-rose-400 ring-offset-1"
          )}
          style={{ backgroundColor: color }}
        >
          {rank}
        </div>

        {/* 名称 + 进度条 */}
        <div className="flex-1 min-w-0">
          <div className="flex items-center gap-1.5">
            <span className="text-sm font-medium text-slate-700 truncate">{name}</span>
            {isAnomaly && (
              <AlertTriangle className="w-3 h-3 text-rose-500 flex-shrink-0" />
            )}
          </div>
          <div className="w-full bg-slate-100 rounded-full h-1 mt-1">
            <div
              className="h-1 rounded-full transition-all"
              style={{ width: `${Math.min(percentage, 100)}%`, backgroundColor: color }}
            />
          </div>
        </div>

        {/* Sparkline 趋势图 (可点击放大) */}
        {trend && trend.length > 0 && (
          <div className="flex-shrink-0 hidden sm:flex items-center gap-1">
            <Sparkline data={trend} color={color} onClick={onTrendClick} />
            {onTrendClick && (
              <Maximize2 className="w-3 h-3 text-slate-400 hover:text-slate-600 cursor-pointer" onClick={(e) => { e.stopPropagation(); onTrendClick(); }} />
            )}
          </div>
        )}

        {/* 环比变化 */}
        {changePct !== undefined && (
          <div className={cn(
            "flex items-center gap-0.5 text-xs font-medium w-14 justify-end flex-shrink-0",
            changePct > 0 ? 'text-rose-600' : changePct < 0 ? 'text-emerald-600' : 'text-slate-500'
          )}>
            {changePct > 0 ? (
              <ArrowUpRight className="w-3 h-3" />
            ) : changePct < 0 ? (
              <ArrowDownRight className="w-3 h-3" />
            ) : (
              <Minus className="w-3 h-3" />
            )}
            <span>{Math.abs(changePct).toFixed(0)}%</span>
          </div>
        )}

        {/* 费用 + 占比 */}
        <div className="text-right flex-shrink-0 w-20">
          <div className="text-sm font-semibold text-slate-900">{formatDollars(cost)}</div>
          <div className="text-xs text-slate-500">{percentage.toFixed(1)}%</div>
        </div>
      </div>

      {/* 展开内容 (交叉分析) */}
      {hasChildren && isExpanded && (
        <div className="pl-8 pr-2 pb-2 bg-slate-50/50">
          {children}
        </div>
      )}
    </div>
  );
}


// --- Main Component ---

export function CostsTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo = false,
  demoData,
}: CostsTabProps) {

  const { t } = useTranslation();

  // State for expanded items (cross-analysis)
  const [expandedRoutes, setExpandedRoutes] = useState<Set<string>>(new Set());
  const [expandedProviders, setExpandedProviders] = useState<Set<string>>(new Set());
  const [expandedApiKeys, setExpandedApiKeys] = useState<Set<string>>(new Set());

  // State for trend detail modal
  const [trendModalData, setTrendModalData] = useState<TrendModalData | null>(null);

  // State for cross-filtering
  const [selectedFilters, setSelectedFilters] = useState<FilterItem[]>([]);

  const addFilter = useCallback((filter: FilterItem) => {
    setSelectedFilters(prev => {
      if (prev.length >= MAX_FILTER_SELECTIONS) return prev;
      if (prev.some(f => f.dimension === filter.dimension && f.id === filter.id)) return prev;
      return [...prev, filter];
    });
  }, []);

  const removeFilter = useCallback((filter: FilterItem) => {
    setSelectedFilters(prev =>
      prev.filter(f => !(f.dimension === filter.dimension && f.id === filter.id))
    );
  }, []);

  const clearAllFilters = useCallback(() => {
    setSelectedFilters([]);
  }, []);

  const toggleRouteExpand = (routeId: string) => {
    setExpandedRoutes(prev => {
      const next = new Set(prev);
      if (next.has(routeId)) { next.delete(routeId); } else { next.add(routeId); }
      return next;
    });
  };

  const toggleProviderExpand = (providerId: string) => {
    setExpandedProviders(prev => {
      const next = new Set(prev);
      if (next.has(providerId)) { next.delete(providerId); } else { next.add(providerId); }
      return next;
    });
  };

  const toggleApiKeyExpand = (keyId: string) => {
    setExpandedApiKeys(prev => {
      const next = new Set(prev);
      if (next.has(keyId)) { next.delete(keyId); } else { next.add(keyId); }
      return next;
    });
  };

  const openTrendModal = useCallback((name: string, trend: number[], color: string, changePct?: number, prevTrend?: number[]) => {
    setTrendModalData({ name, trend, prevTrend, color, changePct, timeRange });
  }, [timeRange]);

  const closeTrendModal = useCallback(() => {
    setTrendModalData(null);
  }, []);

  // Date ranges
  const dateRange = useMemo(
    () => getDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const prevDateRange = useMemo(
    () => getPreviousDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const bucketSize = getBucketSize(timeRange);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };
  const prevQueryParams = { include_synthetic: includeSynthetic, ...prevDateRange };

  // --- Data Fetching ---

  // Current period overview
  const { data: realOverview, isLoading: realOverviewLoading } = useQuery({
    queryKey: ['costs', 'overview', timeRange, includeSynthetic],
    queryFn: () => usageApi.getOverview(queryParams),
    enabled: !isDemo,
  });

  // Previous period overview (for comparison)
  const { data: realPrevOverview, isLoading: realPrevOverviewLoading } = useQuery({
    queryKey: ['costs', 'overview', 'prev', timeRange, includeSynthetic],
    queryFn: () => usageApi.getOverview(prevQueryParams),
    enabled: !isDemo,
  });

  // Timeseries
  const { data: realTimeseriesData, isLoading: realTimeseriesLoading } = useQuery({
    queryKey: ['costs', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
    enabled: !isDemo,
  });

  // By Model
  const { data: realByModelData } = useQuery({
    queryKey: ['costs', 'by-model', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByModel(queryParams),
    enabled: !isDemo,
  });

  // By Route
  const { data: realByRouteData } = useQuery({
    queryKey: ['costs', 'by-route', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByRoute(queryParams),
    enabled: !isDemo,
  });

  // By API Key
  const { data: realByApiKeyData } = useQuery({
    queryKey: ['costs', 'by-api-key', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByApiKey(queryParams),
    enabled: !isDemo,
  });

  // Routes and API Keys for name lookup
  const { data: routesData } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
    enabled: !isDemo,
  });

  const { data: apiKeysData } = useQuery({
    queryKey: ['apiKeys'],
    queryFn: () => apiKeysApi.list(),
    enabled: !isDemo,
  });

  // --- Derived Data (Demo vs Real) ---

  // Use demo data when in demo mode
  const overview = isDemo ? demoData?.overview : realOverview;
  const prevOverview = isDemo
    ? { ...demoData?.overview, total_cost: (demoData?.overview?.total_cost ?? 0) * 0.85 } // Simulate previous period
    : realPrevOverview;
  const overviewLoading = isDemo ? false : realOverviewLoading;
  const prevOverviewLoading = isDemo ? false : realPrevOverviewLoading;
  const timeseriesLoading = isDemo ? false : realTimeseriesLoading;

  const timeseries = isDemo
    ? (demoData?.timeseries ?? []).map(ts => ({
        time_bucket: ts.time_bucket || ts.bucket,
        total_cost: ts.total_cost ?? ts.total_cost_micro_cents ?? 0,
        request_count: ts.request_count,
        input_tokens: ts.input_tokens,
        output_tokens: ts.output_tokens,
      }))
    : (realTimeseriesData?.data ?? []);

  const byModel = isDemo
    ? (demoData?.byModel ?? []).map(m => ({
        model: m.model,
        request_count: m.request_count,
        total_tokens: m.total_tokens ?? (m.input_tokens + m.output_tokens),
        total_cost: m.total_cost ?? 0,
        input_tokens: m.input_tokens,
        output_tokens: m.output_tokens,
        // Enhanced fields for dimension analysis
        change_pct: m.change_pct,
        trend: m.trend,
        prev_trend: m.prev_trend,
        is_anomaly: m.is_anomaly,
      }))
    : (realByModelData?.items ?? []).map(m => ({
        model: m.model,
        request_count: m.request_count,
        total_tokens: m.total_tokens,
        total_cost: m.total_cost ?? 0,
        input_tokens: m.input_tokens,
        output_tokens: m.output_tokens,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
      }));

  const byRoute = isDemo
    ? (demoData?.byRoute ?? []).map(r => ({
        route_id: r.route_id,
        route_name: r.route_name,
        request_count: r.request_count,
        total_tokens: r.total_tokens,
        total_cost_micro_cents: r.total_cost_micro_cents ?? 0,
        input_tokens: r.input_tokens,
        output_tokens: r.output_tokens,
        // Enhanced fields for dimension analysis
        change_pct: r.change_pct,
        trend: r.trend,
        prev_trend: r.prev_trend,
        is_anomaly: r.is_anomaly,
        model_breakdown: r.model_breakdown,
      }))
    : (realByRouteData?.items ?? []).map(r => ({
        route_id: r.route_id,
        route_name: '',
        request_count: r.request_count,
        total_tokens: r.total_tokens,
        total_cost_micro_cents: r.total_cost ?? 0,
        input_tokens: r.input_tokens,
        output_tokens: r.output_tokens,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
        model_breakdown: undefined as { model: string; share: number; cost: number; requests: number }[] | undefined,
      }));

  const byApiKey = isDemo
    ? (demoData?.byApiKey ?? []).map(k => ({
        api_key_id: k.api_key_id,
        api_key_name: k.api_key_name,
        request_count: k.request_count,
        total_tokens: (k.input_tokens ?? 0) + (k.output_tokens ?? 0),
        total_cost: k.total_cost ?? 0,
        input_tokens: k.input_tokens ?? 0,
        output_tokens: k.output_tokens ?? 0,
        // Enhanced fields for dimension analysis
        change_pct: k.change_pct,
        trend: k.trend,
        prev_trend: k.prev_trend,
        is_anomaly: k.is_anomaly,
        route_breakdown: k.route_breakdown,
      }))
    : (realByApiKeyData?.items ?? []).map(k => ({
        api_key_id: k.api_key_id,
        api_key_name: '',
        request_count: k.request_count,
        total_tokens: k.total_tokens,
        total_cost: k.total_cost ?? 0,
        input_tokens: k.input_tokens,
        output_tokens: k.output_tokens,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
        route_breakdown: undefined as { route_id: string; route_name: string; share: number; cost: number; requests: number }[] | undefined,
      }));

  const routes = routesData?.data ?? [];
  const apiKeys = apiKeysData?.data ?? [];

  // Lookup maps (enhanced for demo mode)
  const routeNameMap = useMemo(() => {
    const map: Record<string, string> = {};
    if (isDemo && demoData?.byRoute) {
      demoData.byRoute.forEach(r => { map[r.route_id] = r.route_name; });
    }
    routes.forEach(r => { map[r.id] = r.name; });
    return map;
  }, [routes, isDemo, demoData]);

  const apiKeyNameMap = useMemo(() => {
    const map: Record<string, string> = {};
    if (isDemo && demoData?.byApiKey) {
      demoData.byApiKey.forEach(k => { map[k.api_key_id] = k.api_key_name; });
    }
    apiKeys.forEach(k => { map[k.id] = k.name || k.key_prefix; });
    return map;
  }, [apiKeys, isDemo, demoData]);

  // Available filter options
  const filterOptions = useMemo(() => ({
    routes: byRoute.map(r => ({
      id: r.route_id,
      name: routeNameMap[r.route_id] || r.route_name || r.route_id,
    })),
    providers: (isDemo && demoData?.providers)
      ? demoData.providers.map(p => ({ id: p.id, name: p.name }))
      : [...new Set(byModel.map(m => inferProviderFromModel(m.model)))].map(p => ({ id: p, name: p })),
    apiKeys: byApiKey.map(k => ({
      id: k.api_key_id,
      name: apiKeyNameMap[k.api_key_id] || k.api_key_name || k.api_key_id.slice(0, 8) + '...',
    })),
    models: byModel.map(m => ({ id: m.model, name: m.model })),
  }), [byRoute, byModel, byApiKey, routeNameMap, apiKeyNameMap, isDemo, demoData]);

  // Cross-filtering logic - calculate filtered metrics
  const filteredMetrics = useMemo(() => {
    if (selectedFilters.length === 0) {
      // No filters applied, return original metrics
      return null;
    }

    // Get filter IDs by dimension
    const routeFilters = selectedFilters.filter(f => f.dimension === 'route').map(f => f.id);
    const providerFilters = selectedFilters.filter(f => f.dimension === 'provider').map(f => f.id);
    const apiKeyFilters = selectedFilters.filter(f => f.dimension === 'api_key').map(f => f.id);
    const modelFilters = selectedFilters.filter(f => f.dimension === 'model').map(f => f.id);

    // Filter by Route
    let filteredByRoute = byRoute;
    if (routeFilters.length > 0) {
      filteredByRoute = byRoute.filter(r => routeFilters.includes(r.route_id));
    }

    // Filter by Model
    let filteredByModel = byModel;
    if (modelFilters.length > 0) {
      filteredByModel = byModel.filter(m => modelFilters.includes(m.model));
    }

    // Filter by API Key
    let filteredByApiKey = byApiKey;
    if (apiKeyFilters.length > 0) {
      filteredByApiKey = byApiKey.filter(k => apiKeyFilters.includes(k.api_key_id));
    }

    // Filter by Provider (infer from model)
    if (providerFilters.length > 0) {
      filteredByModel = filteredByModel.filter(m => {
        const provider = inferProviderFromModel(m.model);
        return providerFilters.includes(provider) ||
               (isDemo && demoData?.providers?.some(p => providerFilters.includes(p.id) && p.model_breakdown?.some(mb => mb.model === m.model)));
      });
    }

    // Calculate aggregated metrics from filtered data
    // For cross-filtering, we need to calculate intersection metrics
    // Strategy: Use the most specific filter dimension to calculate costs

    let filteredCost = 0;
    let filteredRequests = 0;
    let filteredInputTokens = 0;
    let filteredOutputTokens = 0;

    // If route filters exist, use route data as base
    if (routeFilters.length > 0) {
      filteredByRoute.forEach(r => {
        // Apply additional model/provider filter on route's model breakdown
        if (modelFilters.length > 0 && r.model_breakdown) {
          const matchedModels = r.model_breakdown.filter(mb => modelFilters.includes(mb.model));
          matchedModels.forEach(mb => {
            filteredCost += mb.cost;
            filteredRequests += mb.requests;
          });
        } else if (providerFilters.length > 0 && r.model_breakdown) {
          const matchedModels = r.model_breakdown.filter(mb => {
            const provider = inferProviderFromModel(mb.model);
            return providerFilters.includes(provider);
          });
          matchedModels.forEach(mb => {
            filteredCost += mb.cost;
            filteredRequests += mb.requests;
          });
        } else {
          filteredCost += microCentsToDollars(r.total_cost_micro_cents);
          filteredRequests += r.request_count;
          filteredInputTokens += r.input_tokens;
          filteredOutputTokens += r.output_tokens;
        }
      });
    } else if (apiKeyFilters.length > 0) {
      // Use API key data
      filteredByApiKey.forEach(k => {
        if (routeFilters.length > 0 && k.route_breakdown) {
          const matchedRoutes = k.route_breakdown.filter(rb => routeFilters.includes(rb.route_id));
          matchedRoutes.forEach(rb => {
            filteredCost += rb.cost;
            filteredRequests += rb.requests;
          });
        } else {
          filteredCost += microCentsToDollars(k.total_cost);
          filteredRequests += k.request_count;
          filteredInputTokens += k.input_tokens;
          filteredOutputTokens += k.output_tokens;
        }
      });
    } else if (modelFilters.length > 0 || providerFilters.length > 0) {
      // Use model data
      filteredByModel.forEach(m => {
        filteredCost += microCentsToDollars(m.total_cost);
        filteredRequests += m.request_count;
        filteredInputTokens += m.input_tokens;
        filteredOutputTokens += m.output_tokens;
      });
    }

    const filteredTokens = filteredInputTokens + filteredOutputTokens;

    return {
      cost: filteredCost,
      requests: filteredRequests,
      inputTokens: filteredInputTokens,
      outputTokens: filteredOutputTokens,
      totalTokens: filteredTokens,
      costPerRequest: filteredRequests > 0 ? filteredCost / filteredRequests : 0,
      costPer1kTokens: filteredTokens > 0 ? (filteredCost / filteredTokens) * 1000 : 0,
      inputCostRatio: filteredTokens > 0 ? (filteredInputTokens / filteredTokens) * 100 : 0,
      outputCostRatio: filteredTokens > 0 ? (filteredOutputTokens / filteredTokens) * 100 : 0,
    };
  }, [selectedFilters, byRoute, byModel, byApiKey, isDemo, demoData]);

  // Use filtered or original metrics
  const displayCost = filteredMetrics?.cost ?? microCentsToDollars(
    overview?.total_cost ?? (overview as { total_cost_micro_cents?: number })?.total_cost_micro_cents ?? 0
  );
  const displayRequests = filteredMetrics?.requests ?? (overview?.total_requests ?? 0);
  const displayInputTokens = filteredMetrics?.inputTokens ?? (overview?.total_input_tokens ?? 0);
  const displayOutputTokens = filteredMetrics?.outputTokens ?? (overview?.total_output_tokens ?? 0);
  const displayTotalTokens = filteredMetrics?.totalTokens ?? (overview?.total_tokens ?? 0);
  const displayCostPerRequest = filteredMetrics?.costPerRequest ?? (displayRequests > 0 ? displayCost / displayRequests : 0);
  const displayCostPer1kTokens = filteredMetrics?.costPer1kTokens ?? (displayTotalTokens > 0 ? (displayCost / displayTotalTokens) * 1000 : 0);
  const displayInputCostRatio = filteredMetrics?.inputCostRatio ?? (displayTotalTokens > 0 ? (displayInputTokens / displayTotalTokens) * 100 : 0);
  const displayOutputCostRatio = filteredMetrics?.outputCostRatio ?? (displayTotalTokens > 0 ? (displayOutputTokens / displayTotalTokens) * 100 : 0);

  // Calculate related breakdowns for cross-filter results panel
  const relatedBreakdowns = useMemo((): RelatedBreakdown[] => {
    if (selectedFilters.length === 0 || !filteredMetrics) return [];

    const selectedDimensions = new Set(selectedFilters.map(f => f.dimension));
    const breakdowns: RelatedBreakdown[] = [];
    const filteredCost = filteredMetrics.cost;

    // Get filter IDs
    const routeFilters = selectedFilters.filter(f => f.dimension === 'route').map(f => f.id);
    const providerFilters = selectedFilters.filter(f => f.dimension === 'provider').map(f => f.id);
    const apiKeyFilters = selectedFilters.filter(f => f.dimension === 'api_key').map(f => f.id);
    const modelFilters = selectedFilters.filter(f => f.dimension === 'model').map(f => f.id);

    // If Route is selected, show Model breakdown from that Route
    if (routeFilters.length > 0 && !selectedDimensions.has('model')) {
      const modelMap: Record<string, { cost: number; requests: number }> = {};
      byRoute
        .filter(r => routeFilters.includes(r.route_id))
        .forEach(r => {
          if (r.model_breakdown) {
            r.model_breakdown.forEach(mb => {
              if (!modelMap[mb.model]) {
                modelMap[mb.model] = { cost: 0, requests: 0 };
              }
              modelMap[mb.model].cost += mb.cost;
              modelMap[mb.model].requests += mb.requests;
            });
          }
        });
      const items = Object.entries(modelMap)
        .map(([model, data]) => ({
          id: model,
          name: model,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'model', items });
      }
    }

    // If API Key is selected, show Route breakdown from that API Key
    if (apiKeyFilters.length > 0 && !selectedDimensions.has('route')) {
      const routeMap: Record<string, { name: string; cost: number; requests: number }> = {};
      byApiKey
        .filter(k => apiKeyFilters.includes(k.api_key_id))
        .forEach(k => {
          if (k.route_breakdown) {
            k.route_breakdown.forEach(rb => {
              if (!routeMap[rb.route_id]) {
                routeMap[rb.route_id] = { name: rb.route_name, cost: 0, requests: 0 };
              }
              routeMap[rb.route_id].cost += rb.cost;
              routeMap[rb.route_id].requests += rb.requests;
            });
          }
        });
      const items = Object.entries(routeMap)
        .map(([id, data]) => ({
          id,
          name: data.name || id,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'route', items });
      }
    }

    // If Model is selected, show Provider breakdown
    if (modelFilters.length > 0 && !selectedDimensions.has('provider')) {
      const providerMap: Record<string, { cost: number; requests: number }> = {};
      byModel
        .filter(m => modelFilters.includes(m.model))
        .forEach(m => {
          const provider = inferProviderFromModel(m.model);
          if (!providerMap[provider]) {
            providerMap[provider] = { cost: 0, requests: 0 };
          }
          providerMap[provider].cost += microCentsToDollars(m.total_cost);
          providerMap[provider].requests += m.request_count;
        });
      const items = Object.entries(providerMap)
        .map(([provider, data]) => ({
          id: provider,
          name: provider,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'provider', items });
      }
    }

    // If Provider is selected, show Model breakdown from that Provider
    if (providerFilters.length > 0 && !selectedDimensions.has('model')) {
      const modelMap: Record<string, { cost: number; requests: number }> = {};

      // Use demo provider data if available
      if (isDemo && demoData?.providers) {
        demoData.providers
          .filter(p => providerFilters.includes(p.id) || providerFilters.includes(p.name))
          .forEach(p => {
            if (p.model_breakdown) {
              p.model_breakdown.forEach(mb => {
                if (!modelMap[mb.model]) {
                  modelMap[mb.model] = { cost: 0, requests: 0 };
                }
                modelMap[mb.model].cost += mb.cost;
                modelMap[mb.model].requests += mb.requests;
              });
            }
          });
      } else {
        // Fallback: infer from model data
        byModel
          .filter(m => {
            const provider = inferProviderFromModel(m.model);
            return providerFilters.includes(provider);
          })
          .forEach(m => {
            if (!modelMap[m.model]) {
              modelMap[m.model] = { cost: 0, requests: 0 };
            }
            modelMap[m.model].cost += microCentsToDollars(m.total_cost);
            modelMap[m.model].requests += m.request_count;
          });
      }

      const items = Object.entries(modelMap)
        .map(([model, data]) => ({
          id: model,
          name: model,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'model', items });
      }
    }

    // Show API Key breakdown if we have route or model filters (and api_key not selected)
    if ((routeFilters.length > 0 || modelFilters.length > 0) && !selectedDimensions.has('api_key')) {
      // This would require more complex cross-referencing which we don't have
      // For now, we show all API keys proportionally
      const apiKeyItems = byApiKey.map(k => ({
        id: k.api_key_id,
        name: apiKeyNameMap[k.api_key_id] || k.api_key_name || k.api_key_id.slice(0, 8) + '...',
        cost: microCentsToDollars(k.total_cost),
        requests: k.request_count,
        share: 0, // Will be calculated below
      }));

      const apiKeyTotal = apiKeyItems.reduce((sum, k) => sum + k.cost, 0);
      apiKeyItems.forEach(k => {
        k.share = apiKeyTotal > 0 ? (k.cost / apiKeyTotal) * 100 : 0;
      });

      // Only add if we don't already have too many breakdowns
      if (breakdowns.length < 2 && apiKeyItems.length > 0) {
        breakdowns.push({
          dimension: 'api_key',
          items: apiKeyItems.sort((a, b) => b.cost - a.cost),
        });
      }
    }

    return breakdowns.slice(0, 2); // Maximum 2 related breakdowns
  }, [selectedFilters, filteredMetrics, byRoute, byModel, byApiKey, apiKeyNameMap, isDemo, demoData]);

  // Overview metrics (original - for comparison)
  const totalCost = microCentsToDollars(
    overview?.total_cost ?? (overview as { total_cost_micro_cents?: number })?.total_cost_micro_cents ?? 0
  );
  const prevTotalCost = microCentsToDollars(
    prevOverview?.total_cost ?? (prevOverview as { total_cost_micro_cents?: number })?.total_cost_micro_cents ?? 0
  );
  const totalTokens = overview?.total_tokens ?? 0;
  const inputTokens = overview?.total_input_tokens ?? 0;
  const outputTokens = overview?.total_output_tokens ?? 0;
  const totalRequests = overview?.total_requests ?? 0;

  // Unit economics (original values - used in dynamic suggestions)
  const costPerRequest = totalRequests > 0 ? totalCost / totalRequests : 0;
  const costPer1kTokens = totalTokens > 0 ? (totalCost / totalTokens) * 1000 : 0;
  const inputCostRatio = totalTokens > 0 ? (inputTokens / totalTokens) * 100 : 0;
  const outputCostRatio = totalTokens > 0 ? (outputTokens / totalTokens) * 100 : 0;
  void costPerRequest; void costPer1kTokens; void inputCostRatio; // Suppress warnings for conditionally used values

  // Group by Provider (use demo data if available, otherwise infer from model)
  const byProvider = useMemo(() => {
    if (isDemo && demoData?.providers) {
      // Use demo data with enhanced fields
      return demoData.providers.map(p => ({
        provider: p.name,
        provider_id: p.id,
        cost: microCentsToDollars(p.total_cost ?? 0),
        requests: p.request_count,
        tokens: 0, // Not tracked in providers
        change_pct: p.change_pct,
        trend: p.trend,
        prev_trend: p.prev_trend,
        is_anomaly: p.is_anomaly,
        model_breakdown: p.model_breakdown,
      })).sort((a, b) => b.cost - a.cost);
    }
    // Fallback: infer from model data
    const providerMap: Record<string, { cost: number; requests: number; tokens: number }> = {};
    byModel.forEach(m => {
      const provider = inferProviderFromModel(m.model);
      if (!providerMap[provider]) {
        providerMap[provider] = { cost: 0, requests: 0, tokens: 0 };
      }
      providerMap[provider].cost += microCentsToDollars(m.total_cost);
      providerMap[provider].requests += m.request_count;
      providerMap[provider].tokens += m.total_tokens;
    });
    return Object.entries(providerMap)
      .map(([provider, data]) => ({
        provider,
        provider_id: '',
        ...data,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
        model_breakdown: undefined as { model: string; share: number; cost: number; requests: number }[] | undefined,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byModel, isDemo, demoData]);

  // Calculate filter ratio for scaling charts
  const filterRatio = useMemo(() => {
    if (selectedFilters.length === 0 || !filteredMetrics) return 1;
    return totalCost > 0 ? filteredMetrics.cost / totalCost : 1;
  }, [selectedFilters.length, filteredMetrics, totalCost]);

  // Cost trend data - scaled by filter ratio when filters applied
  const costTrendData = useMemo(() => {
    return timeseries.map(ts => ({
      time_bucket: ts.time_bucket,
      cost: microCentsToDollars(ts.total_cost ?? 0) * filterRatio,
    }));
  }, [timeseries, filterRatio]);

  // Cumulative cost - scaled by filter ratio when filters applied
  const cumulativeCostData = useMemo(() => {
    let cumulative = 0;
    return timeseries.map(ts => {
      cumulative += microCentsToDollars(ts.total_cost ?? 0) * filterRatio;
      return { time_bucket: ts.time_bucket, cumulative };
    });
  }, [timeseries, filterRatio]);

  // Predict monthly cost (linear extrapolation)
  const predictedMonthlyCost = useMemo(() => {
    if (timeseries.length < 2) return 0;
    const daysInRange = (new Date(dateRange.end_date).getTime() - new Date(dateRange.start_date).getTime()) / (1000 * 60 * 60 * 24);
    if (daysInRange <= 0) return 0;
    const dailyAvg = totalCost / daysInRange;
    return dailyAvg * 30;
  }, [timeseries, totalCost, dateRange]);

  // Top models by cost
  const topModels = useMemo(() => {
    return byModel
      .map(m => ({
        name: m.model,
        cost: microCentsToDollars(m.total_cost),
        percentage: totalCost > 0 ? (microCentsToDollars(m.total_cost) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost)
      .slice(0, 5);
  }, [byModel, totalCost]);

  // All models for list
  const allModels = useMemo(() => {
    return byModel
      .map(m => ({
        name: m.model,
        cost: microCentsToDollars(m.total_cost),
        percentage: totalCost > 0 ? (microCentsToDollars(m.total_cost) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byModel, totalCost]);

  // All routes for list
  const allRoutes = useMemo(() => {
    return byRoute
      .map(r => ({
        id: r.route_id,
        name: routeNameMap[r.route_id] || r.route_id,
        cost: microCentsToDollars(r.total_cost_micro_cents),
        percentage: totalCost > 0 ? (microCentsToDollars(r.total_cost_micro_cents) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byRoute, totalCost, routeNameMap]);

  // All API keys for list
  const allApiKeys = useMemo(() => {
    return byApiKey
      .map(k => ({
        id: k.api_key_id,
        name: apiKeyNameMap[k.api_key_id] || k.api_key_id.slice(0, 8) + '...',
        cost: microCentsToDollars(k.total_cost),
        percentage: totalCost > 0 ? (microCentsToDollars(k.total_cost) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byApiKey, totalCost, apiKeyNameMap]);

  // --- 新增: 缓存、预算、热力图、归因数据 ---
  const cacheStats = isDemo ? demoData?.cacheStats : null;
  const budget = isDemo ? demoData?.budget : null;
  const hourlyHeatmap = isDemo ? demoData?.hourlyHeatmap : null;
  const costAnomalies = isDemo ? demoData?.costAnomalies : null;

  // 动态优化建议 (基于实际数据生成)
  const dynamicSuggestions = useMemo(() => {
    const suggestions: { priority: 'high' | 'medium' | 'low'; title: string; description: string; impact: string; color: string }[] = [];

    // 1. 检查是否有单模型费用占比过高
    if (topModels.length > 0 && topModels[0].percentage > 40) {
      suggestions.push({
        priority: 'high',
        title: t('costs.suggestions.highCostRatioTitle', { name: topModels[0].name }),
        description: t('costs.suggestions.highCostRatioDesc', { percentage: topModels[0].percentage.toFixed(1) }),
        impact: t('costs.suggestions.potentialSavings', { amount: formatDollars(topModels[0].cost * 0.3) }),
        color: 'rose',
      });
    }

    // 2. 检查 output tokens 是否过高 (可能需要优化 prompt)
    if (outputCostRatio > 35) {
      suggestions.push({
        priority: 'medium',
        title: t('costs.suggestions.highOutputTokenRatio'),
        description: t('costs.suggestions.highOutputTokenRatioDesc', { percentage: outputCostRatio.toFixed(1) }),
        impact: t('costs.suggestions.estimatedSavings10_20'),
        color: 'amber',
      });
    }

    // 3. 缓存建议 (如果命中率低于 20%)
    if (cacheStats && cacheStats.hit_rate < 20) {
      suggestions.push({
        priority: 'medium',
        title: t('costs.suggestions.lowCacheHitRate'),
        description: t('costs.suggestions.lowCacheHitRateDesc', { rate: cacheStats.hit_rate.toFixed(1) }),
        impact: t('costs.suggestions.estimatedMonthlySavings', { amount: formatDollars(totalCost * 0.15) }),
        color: 'blue',
      });
    } else if (!cacheStats || !cacheStats.enabled) {
      suggestions.push({
        priority: 'medium',
        title: t('costs.suggestions.enableSemanticCache'),
        description: t('costs.suggestions.enableSemanticCacheDesc'),
        impact: t('costs.suggestions.estimatedSavings15_25'),
        color: 'blue',
      });
    }

    // 4. 检查是否有低使用率的高价模型
    const expensiveModels = allModels.filter(m =>
      m.name.includes('gpt-4') && !m.name.includes('mini') && m.percentage < 10
    );
    if (expensiveModels.length > 0) {
      suggestions.push({
        priority: 'low',
        title: t('costs.suggestions.considerModelDowngrade'),
        description: t('costs.suggestions.considerModelDowngradeDesc', { name: expensiveModels[0].name }),
        impact: t('costs.suggestions.perRequestCostReduction90'),
        color: 'slate',
      });
    }

    // 5. 检查是否有 Route 费用集中
    if (allRoutes.length > 0 && allRoutes[0].percentage > 45) {
      suggestions.push({
        priority: 'low',
        title: t('costs.suggestions.costConcentratedInSingleRoute'),
        description: t('costs.suggestions.costConcentratedInSingleRouteDesc', { name: allRoutes[0].name, percentage: allRoutes[0].percentage.toFixed(1) }),
        impact: t('costs.suggestions.targetedOptimization'),
        color: 'indigo',
      });
    }

    return suggestions.sort((a, b) => {
      const priorityOrder = { high: 0, medium: 1, low: 2 };
      return priorityOrder[a.priority] - priorityOrder[b.priority];
    });
  }, [topModels, outputCostRatio, cacheStats, totalCost, allModels, allRoutes]);

  const loading = overviewLoading;
  const chartLoading = timeseriesLoading;

  return (
    <div className="space-y-6 animate-in fade-in duration-300">

      {/* ===== 概览 (Overview) ===== */}
      <CollapsibleSection title={t('costs.overview')} icon={DollarSign} defaultOpen={true}>
        {/* 交叉筛选器 */}
        <CrossFilter
          selectedFilters={selectedFilters}
          onAddFilter={addFilter}
          onRemoveFilter={removeFilter}
          onClearAll={clearAllFilters}
          availableOptions={filterOptions}
        />

        {/* 交叉筛选结果面板 - 关联分析 */}
        <CrossFilterResults
          selectedFilters={selectedFilters}
          filteredCost={displayCost}
          totalCost={totalCost}
          relatedBreakdowns={relatedBreakdowns}
          formatDollars={formatDollars}
        />

        {/* 汇总卡片 */}
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-4 mb-6">
          <MetricCard
            title={selectedFilters.length > 0 ? t('costs.filteredCost') : t('costs.totalCost')}
            value={formatDollars(displayCost)}
            subtitle={selectedFilters.length > 0 ? t('costs.nFiltersApplied', { count: selectedFilters.length }) : t('costs.timePeriod', { range: timeRange })}
            icon={DollarSign}
            trend={displayCost > prevTotalCost ? 'up' : displayCost < prevTotalCost ? 'down' : 'neutral'}
            trendValue={prevTotalCost > 0 && selectedFilters.length === 0 ? `${((displayCost - prevTotalCost) / prevTotalCost * 100).toFixed(1)}%` : undefined}
            loading={loading}
          />
          <MetricCard
            title={t('costs.costPerRequest')}
            value={formatDollars(displayCostPerRequest)}
            subtitle={t('costs.avgPerRequestCost')}
            icon={Target}
            loading={loading}
          />
          <MetricCard
            title={t('costs.costPerKToken')}
            value={formatDollars(displayCostPer1kTokens)}
            subtitle={t('costs.actualUnitPrice')}
            icon={TrendingUp}
            loading={loading}
          />
          <MetricCard
            title={t('metrics.inputTokens')}
            value={formatCompactNumber(displayInputTokens)}
            subtitle={`${t('costs.share')} ${formatPercent(displayInputCostRatio)}`}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title={t('metrics.outputTokens')}
            value={formatCompactNumber(displayOutputTokens)}
            subtitle={`${t('costs.share')} ${formatPercent(displayOutputCostRatio)}`}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title={t('costs.monthlyForecast')}
            value={formatDollars(selectedFilters.length > 0 ? displayCost * 30 / 7 : predictedMonthlyCost)}
            subtitle={t('costs.atCurrentRate')}
            icon={Calendar}
            variant={predictedMonthlyCost > totalCost * 10 ? 'warning' : 'default'}
            loading={chartLoading}
          />
        </div>

        {/* 费用趋势图 */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard title={t('costs.trend')} subtitle={t('costs.costPerPeriod')} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={costTrendData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => formatDollars(v)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={60} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatDollars(value), t('metrics.cost')]} />
                <Line type="monotone" dataKey="cost" stroke={COLORS.primary} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          <ChartCard title={t('costs.cumulativeCost')} subtitle={t('costs.periodCumulative', { range: timeRange })} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={cumulativeCostData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => formatDollars(v)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={60} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatDollars(value), t('costs.cumulativeCost')]} />
                <Line type="monotone" dataKey="cumulative" stroke={COLORS.success} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>
      </CollapsibleSection>

      {/* ===== 维度分析 (Dimension Analysis) ===== */}
      <CollapsibleSection title={t('costs.dimensionAnalysis')} icon={Server} defaultOpen={true} badge={t('costs.nDimensions', { count: 4 })}>
        {/* 图例说明 */}
        <div className="flex flex-wrap items-center gap-4 mb-4 text-xs text-slate-500">
          <div className="flex items-center gap-1">
            <div className="w-10 h-3 bg-slate-100 rounded overflow-hidden">
              <div className="w-3/4 h-full bg-indigo-500" />
            </div>
            <span>{t('costs.costShare')}</span>
          </div>
          <div className="flex items-center gap-1">
            <Sparkline data={[1, 2, 1.5, 3, 2.5, 4, 3.5]} color="#6366F1" height={12} />
            <span>{t('costs.sevenDayTrend')}</span>
          </div>
          <div className="flex items-center gap-1">
            <ArrowUpRight className="w-3 h-3 text-rose-500" />
            <span>{t('costs.periodUp')}</span>
          </div>
          <div className="flex items-center gap-1">
            <ArrowDownRight className="w-3 h-3 text-emerald-500" />
            <span>{t('costs.periodDown')}</span>
          </div>
          <div className="flex items-center gap-1">
            <AlertTriangle className="w-3 h-3 text-rose-500" />
            <span>{t('costs.anomaly')}</span>
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          {/* Provider 维度 - with cross analysis */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Server className="w-4 h-4 text-indigo-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byProvider')}</h4>
                <span className="text-xs text-slate-400">({t('costs.clickToExpandModelDist')})</span>
              </div>
              <span className="text-xs text-slate-500">{byProvider.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[400px] overflow-y-auto">
              {byProvider.map((p, idx) => {
                const hasModelBreakdown = isDemo && p.model_breakdown && p.model_breakdown.length > 0;
                return (
                  <EnhancedItemRow
                    key={p.provider}
                    rank={idx + 1}
                    name={p.provider}
                    cost={p.cost}
                    percentage={totalCost > 0 ? (p.cost / totalCost) * 100 : 0}
                    color={PIE_COLORS[idx % PIE_COLORS.length]}
                    changePct={p.change_pct}
                    trend={p.trend}
                    isAnomaly={p.is_anomaly}
                    isExpanded={expandedProviders.has(p.provider_id || p.provider)}
                    onToggle={hasModelBreakdown ? () => toggleProviderExpand(p.provider_id || p.provider) : undefined}
                    onTrendClick={p.trend ? () => openTrendModal(p.provider, p.trend!, PIE_COLORS[idx % PIE_COLORS.length], p.change_pct, p.prev_trend) : undefined}
                  >
                    {hasModelBreakdown && (
                      <div className="space-y-1 mt-2">
                        <div className="text-xs text-slate-500 mb-2">{t('costs.modelDistribution')}:</div>
                        {p.model_breakdown!.map((mb, mIdx) => (
                          <div key={mIdx} className="flex items-center gap-2 text-xs">
                            <div className="w-28 text-slate-600 truncate">{mb.model}</div>
                            <div className="flex-1 bg-slate-200 rounded-full h-1.5">
                              <div
                                className="h-1.5 rounded-full bg-indigo-400"
                                style={{ width: `${mb.share}%` }}
                              />
                            </div>
                            <div className="w-10 text-right text-slate-500">{mb.share}%</div>
                            <div className="w-16 text-right text-slate-700 font-medium">{formatDollars(mb.cost)}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </EnhancedItemRow>
                );
              })}
              {byProvider.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>

          {/* Model 维度 - with enhanced data */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Cpu className="w-4 h-4 text-purple-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byModel')}</h4>
              </div>
              <span className="text-xs text-slate-500">{byModel.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[350px] overflow-y-auto">
              {byModel.map((m, idx) => (
                <EnhancedItemRow
                  key={m.model}
                  rank={idx + 1}
                  name={m.model}
                  cost={microCentsToDollars(m.total_cost)}
                  percentage={totalCost > 0 ? (microCentsToDollars(m.total_cost) / totalCost) * 100 : 0}
                  color={PIE_COLORS[idx % PIE_COLORS.length]}
                  changePct={m.change_pct}
                  trend={m.trend}
                  isAnomaly={m.is_anomaly}
                  onTrendClick={m.trend ? () => openTrendModal(m.model, m.trend!, PIE_COLORS[idx % PIE_COLORS.length], m.change_pct, m.prev_trend) : undefined}
                />
              ))}
              {byModel.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>

          {/* Route 维度 - with cross analysis */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Network className="w-4 h-4 text-emerald-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byRoute')}</h4>
                <span className="text-xs text-slate-400">({t('costs.clickToExpandModelDist')})</span>
              </div>
              <span className="text-xs text-slate-500">{byRoute.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[400px] overflow-y-auto">
              {byRoute.map((r, idx) => {
                const cost = microCentsToDollars(r.total_cost_micro_cents);
                const percentage = totalCost > 0 ? (cost / totalCost) * 100 : 0;
                const hasModelBreakdown = isDemo && r.model_breakdown && r.model_breakdown.length > 0;

                const routeName = routeNameMap[r.route_id] || r.route_name || r.route_id;
                return (
                  <EnhancedItemRow
                    key={r.route_id}
                    rank={idx + 1}
                    name={routeName}
                    cost={cost}
                    percentage={percentage}
                    color={PIE_COLORS[idx % PIE_COLORS.length]}
                    changePct={r.change_pct}
                    trend={r.trend}
                    isAnomaly={r.is_anomaly}
                    isExpanded={expandedRoutes.has(r.route_id)}
                    onToggle={hasModelBreakdown ? () => toggleRouteExpand(r.route_id) : undefined}
                    onTrendClick={r.trend ? () => openTrendModal(routeName, r.trend!, PIE_COLORS[idx % PIE_COLORS.length], r.change_pct, r.prev_trend) : undefined}
                  >
                    {hasModelBreakdown && (
                      <div className="space-y-1 mt-2">
                        <div className="text-xs text-slate-500 mb-2">{t('costs.modelDistribution')}:</div>
                        {r.model_breakdown!.map((mb, mIdx) => (
                          <div key={mIdx} className="flex items-center gap-2 text-xs">
                            <div className="w-24 text-slate-600 truncate">{mb.model}</div>
                            <div className="flex-1 bg-slate-200 rounded-full h-1.5">
                              <div
                                className="h-1.5 rounded-full bg-purple-400"
                                style={{ width: `${mb.share}%` }}
                              />
                            </div>
                            <div className="w-10 text-right text-slate-500">{mb.share}%</div>
                            <div className="w-16 text-right text-slate-700 font-medium">{formatDollars(mb.cost)}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </EnhancedItemRow>
                );
              })}
              {byRoute.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>

          {/* API Key 维度 - with cross analysis */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Key className="w-4 h-4 text-amber-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byApiKey')}</h4>
                <span className="text-xs text-slate-400">({t('costs.clickToExpandRouteDist')})</span>
              </div>
              <span className="text-xs text-slate-500">{byApiKey.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[400px] overflow-y-auto">
              {byApiKey.map((k, idx) => {
                const cost = k.total_cost ? microCentsToDollars(k.total_cost) : allApiKeys[idx]?.cost ?? 0;
                const percentage = totalCost > 0 ? (cost / totalCost) * 100 : 0;
                const hasRouteBreakdown = isDemo && k.route_breakdown && k.route_breakdown.length > 0;
                const keyName = apiKeyNameMap[k.api_key_id] || k.api_key_name || k.api_key_id.slice(0, 8) + '...';

                return (
                  <EnhancedItemRow
                    key={k.api_key_id}
                    rank={idx + 1}
                    name={keyName}
                    cost={cost}
                    percentage={percentage}
                    color={PIE_COLORS[idx % PIE_COLORS.length]}
                    changePct={k.change_pct}
                    trend={k.trend}
                    isAnomaly={k.is_anomaly}
                    isExpanded={expandedApiKeys.has(k.api_key_id)}
                    onToggle={hasRouteBreakdown ? () => toggleApiKeyExpand(k.api_key_id) : undefined}
                    onTrendClick={k.trend ? () => openTrendModal(keyName, k.trend!, PIE_COLORS[idx % PIE_COLORS.length], k.change_pct, k.prev_trend) : undefined}
                  >
                    {hasRouteBreakdown && (
                      <div className="space-y-1 mt-2">
                        <div className="text-xs text-slate-500 mb-2">{t('costs.routeDistribution')}:</div>
                        {k.route_breakdown!.map((rb, rIdx) => (
                          <div key={rIdx} className="flex items-center gap-2 text-xs">
                            <div className="w-24 text-slate-600 truncate">{rb.route_name}</div>
                            <div className="flex-1 bg-slate-200 rounded-full h-1.5">
                              <div
                                className="h-1.5 rounded-full bg-amber-400"
                                style={{ width: `${rb.share}%` }}
                              />
                            </div>
                            <div className="w-10 text-right text-slate-500">{rb.share}%</div>
                            <div className="w-16 text-right text-slate-700 font-medium">{formatDollars(rb.cost)}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </EnhancedItemRow>
                );
              })}
              {byApiKey.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>
        </div>
      </CollapsibleSection>

      {/* ===== 缓存节省统计 (Cache Savings) ===== */}
      <CollapsibleSection title={t('costs.cacheSavings')} icon={Database} defaultOpen={true} badge={cacheStats ? `${cacheStats.hit_rate.toFixed(1)}%` : undefined}>
        {cacheStats ? (
          <div className="space-y-6">
            {/* 缓存概览卡片 */}
            <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
              <div className="bg-gradient-to-br from-emerald-500 to-teal-600 rounded-xl p-4 text-white">
                <div className="flex items-center gap-2 mb-2">
                  <Database className="w-4 h-4" />
                  <span className="text-xs text-emerald-100">{t('costs.cacheHitRate')}</span>
                </div>
                <div className="text-2xl font-bold">{cacheStats.hit_rate.toFixed(1)}%</div>
                <div className="text-xs text-emerald-100 mt-1">{formatCompactNumber(cacheStats.total_hits)} {t('costs.hits')}</div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="text-xs text-slate-500 mb-1">{t('costs.totalSavings')}</div>
                <div className="text-2xl font-bold text-emerald-600">{formatDollars(cacheStats.total_savings)}</div>
                <div className="text-xs text-slate-500 mt-1">{t('costs.ofOriginalCost', { percentage: cacheStats.savings_percentage.toFixed(1) })}</div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="text-xs text-slate-500 mb-1">{t('costs.semanticCacheHits')}</div>
                <div className="text-2xl font-bold text-indigo-600">{formatCompactNumber(cacheStats.semantic_hits)}</div>
                <div className="text-xs text-slate-500 mt-1">{t('costs.similarQueryReuse')}</div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="text-xs text-slate-500 mb-1">{t('costs.exactCacheHits')}</div>
                <div className="text-2xl font-bold text-blue-600">{formatCompactNumber(cacheStats.exact_hits)}</div>
                <div className="text-xs text-slate-500 mt-1">{t('costs.exactMatch')}</div>
              </div>
            </div>

            {/* 按模型的缓存效果 */}
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="flex items-center gap-2 mb-4">
                <Cpu className="w-4 h-4 text-slate-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.cacheEffectByModel')}</h4>
              </div>
              <div className="space-y-3">
                {cacheStats.by_model.map((m, idx) => (
                  <div key={idx} className="flex items-center gap-4">
                    <div className="w-32 text-sm text-slate-700 truncate">{m.model}</div>
                    <div className="flex-1">
                      <div className="flex items-center gap-2">
                        <div className="flex-1 bg-slate-100 rounded-full h-2">
                          <div
                            className="h-2 rounded-full bg-emerald-500"
                            style={{ width: `${Math.min(m.hit_rate, 100)}%` }}
                          />
                        </div>
                        <span className="text-xs text-slate-600 w-12">{m.hit_rate.toFixed(1)}%</span>
                      </div>
                    </div>
                    <div className="text-sm text-emerald-600 w-20 text-right">
                      +{formatDollars(m.savings)}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <Database className="w-16 h-16 mx-auto mb-3 opacity-30" />
            <p className="text-base font-medium">{t('costs.cacheNotEnabled')}</p>
            <p className="text-sm mt-1">{t('costs.enableCacheDescription')}</p>
            <button className="mt-4 px-4 py-2 bg-indigo-600 text-white rounded-lg text-sm hover:bg-indigo-700 transition-colors">
              {t('costs.enableCache')}
            </button>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== 时段分析 (Hourly Heatmap) ===== */}
      <CollapsibleSection title={t('costs.periodAnalysis')} icon={Clock} defaultOpen={false}>
        {hourlyHeatmap ? (
          <div className="space-y-6">
            {/* 热力图 */}
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="flex items-center justify-between mb-4">
                <div className="flex items-center gap-2">
                  <BarChart3 className="w-4 h-4 text-slate-500" />
                  <h4 className="text-sm font-semibold text-slate-700">{t('costs.heatMap')}</h4>
                </div>
                <div className="flex items-center gap-2 text-xs text-slate-500">
                  <span>{t('costs.low')}</span>
                  <div className="flex gap-0.5">
                    {['bg-emerald-100', 'bg-emerald-200', 'bg-amber-200', 'bg-orange-300', 'bg-rose-400'].map((c, i) => (
                      <div key={i} className={cn('w-4 h-3 rounded-sm', c)} />
                    ))}
                  </div>
                  <span>{t('costs.high')}</span>
                </div>
              </div>
              <div className="overflow-x-auto">
                <div className="min-w-[600px]">
                  {/* 小时标签 */}
                  <div className="flex mb-1">
                    <div className="w-12" />
                    {Array.from({ length: 24 }, (_, i) => (
                      <div key={i} className="flex-1 text-center text-xs text-slate-400">
                        {i % 3 === 0 ? `${i}:00` : ''}
                      </div>
                    ))}
                  </div>
                  {/* 热力图格子 */}
                  {[1, 2, 3, 4, 5, 6, 0].map(day => {
                    const dayData = hourlyHeatmap.data.filter(h => h.day === day);
                    const dayName = dayData[0]?.dayName ?? '';
                    return (
                      <div key={day} className="flex items-center mb-0.5">
                        <div className="w-12 text-xs text-slate-500">{dayName}</div>
                        <div className="flex-1 flex gap-0.5">
                          {dayData.map((h, i) => {
                            const intensity = (h.cost - hourlyHeatmap.min_cost) / (hourlyHeatmap.max_cost - hourlyHeatmap.min_cost);
                            const bgColor = intensity < 0.2 ? 'bg-emerald-100' :
                              intensity < 0.4 ? 'bg-emerald-200' :
                              intensity < 0.6 ? 'bg-amber-200' :
                              intensity < 0.8 ? 'bg-orange-300' : 'bg-rose-400';
                            return (
                              <div
                                key={i}
                                className={cn('flex-1 h-6 rounded-sm cursor-pointer hover:ring-2 hover:ring-indigo-400', bgColor)}
                                title={`${dayName} ${h.hour}:00 - ${formatDollars(h.cost)}`}
                              />
                            );
                          })}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>

            {/* 高峰/低谷时段 */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="flex items-center gap-2 mb-3">
                  <TrendingUp className="w-4 h-4 text-rose-500" />
                  <h4 className="text-sm font-semibold text-slate-700">{t('costs.peakHours')}</h4>
                </div>
                <div className="space-y-2">
                  {hourlyHeatmap.peak_hours.slice(0, 5).map((h, idx) => (
                    <div key={idx} className="flex items-center justify-between py-1 border-b border-slate-100 last:border-0">
                      <span className="text-sm text-slate-700">{h.dayName} {h.hour}:00-{h.hour + 1}:00</span>
                      <span className="text-sm font-medium text-rose-600">{formatDollars(h.cost)}</span>
                    </div>
                  ))}
                </div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="flex items-center gap-2 mb-3">
                  <TrendingDown className="w-4 h-4 text-emerald-500" />
                  <h4 className="text-sm font-semibold text-slate-700">{t('costs.offPeakHours')}</h4>
                </div>
                <div className="space-y-2">
                  {hourlyHeatmap.low_hours.slice(0, 5).map((h, idx) => (
                    <div key={idx} className="flex items-center justify-between py-1 border-b border-slate-100 last:border-0">
                      <span className="text-sm text-slate-700">{h.dayName} {h.hour}:00-{h.hour + 1}:00</span>
                      <span className="text-sm font-medium text-emerald-600">{formatDollars(h.cost)}</span>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            {/* 工作日 vs 周末 */}
            <div className="bg-slate-50 rounded-xl p-4">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-sm text-slate-600">{t('costs.weekdayAvg')}</span>
                  <span className="ml-2 text-lg font-semibold text-slate-900">{formatDollars(hourlyHeatmap.weekday_avg)}/{t('costs.perHour')}</span>
                </div>
                <div className="text-slate-300">vs</div>
                <div className="text-right">
                  <span className="text-sm text-slate-600">{t('costs.weekendAvg')}</span>
                  <span className="ml-2 text-lg font-semibold text-slate-900">{formatDollars(hourlyHeatmap.weekend_avg)}/{t('costs.perHour')}</span>
                </div>
              </div>
            </div>
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <Clock className="w-16 h-16 mx-auto mb-3 opacity-30" />
            <p className="text-base font-medium">{t('costs.noPeriodData')}</p>
            <p className="text-sm mt-1">{t('costs.needsLongerTimeRange')}</p>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== 趋势预测 (Trend & Prediction) ===== */}
      <CollapsibleSection title={t('costs.trendForecast')} icon={TrendingUp} defaultOpen={true}>
        {/* 对比卡片 */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4 mb-6">
          <ComparisonCard
            title={t('costs.currentVsPrevious')}
            current={totalCost}
            previous={prevTotalCost}
            loading={loading || prevOverviewLoading}
          />
          <ComparisonCard
            title={t('costs.inputTokenCostEstimate')}
            current={microCentsToDollars((overview?.total_input_tokens ?? 0) * 0.003 * 100000000 / 1000)} // ~$0.003/1k tokens
            previous={microCentsToDollars((prevOverview?.total_input_tokens ?? 0) * 0.003 * 100000000 / 1000)}
            loading={loading || prevOverviewLoading}
          />
          <ComparisonCard
            title={t('costs.outputTokenCostEstimate')}
            current={microCentsToDollars((overview?.total_output_tokens ?? 0) * 0.015 * 100000000 / 1000)} // ~$0.015/1k tokens
            previous={microCentsToDollars((prevOverview?.total_output_tokens ?? 0) * 0.015 * 100000000 / 1000)}
            loading={loading || prevOverviewLoading}
          />
          <div className="bg-gradient-to-br from-indigo-600 to-violet-700 rounded-xl p-4 text-white">
            <div className="text-xs text-indigo-200 mb-1">{t('costs.monthlyForecastCost')}</div>
            <div className="text-2xl font-bold">{formatDollars(predictedMonthlyCost)}</div>
            <div className="text-xs text-indigo-200 mt-2">{t('costs.basedOnCurrentTrend', { range: timeRange })}</div>
          </div>
        </div>

        {/* 预算进度 */}
        {budget ? (
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <PiggyBank className="w-4 h-4 text-slate-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.budgetProgress')}</h4>
              </div>
              <div className="flex items-center gap-2">
                {budget.is_critical && (
                  <span className="px-2 py-0.5 text-xs bg-rose-100 text-rose-700 rounded-full">{t('costs.overBudgetWarning')}</span>
                )}
                {budget.is_warning && !budget.is_critical && (
                  <span className="px-2 py-0.5 text-xs bg-amber-100 text-amber-700 rounded-full">{t('costs.nearBudget')}</span>
                )}
                <span className="text-xs text-slate-500">{t('costs.daysRemaining', { days: budget.days_remaining })}</span>
              </div>
            </div>

            {/* 主进度条 */}
            <div className="mb-6">
              <div className="flex items-center justify-between mb-2">
                <span className="text-sm text-slate-600">
                  {t('costs.used')} <span className="font-semibold text-slate-900">{formatDollars(budget.current_spent)}</span>
                </span>
                <span className="text-sm text-slate-600">
                  {t('costs.budget')} <span className="font-semibold text-slate-900">{formatDollars(budget.monthly_budget)}</span>
                </span>
              </div>
              <div className="h-4 bg-slate-100 rounded-full overflow-hidden relative">
                <div
                  className={cn(
                    "h-full rounded-full transition-all",
                    budget.is_critical ? 'bg-rose-500' :
                    budget.is_warning ? 'bg-amber-500' : 'bg-emerald-500'
                  )}
                  style={{ width: `${Math.min(budget.usage_percentage, 100)}%` }}
                />
                {/* 警告阈值线 */}
                <div
                  className="absolute top-0 bottom-0 w-0.5 bg-amber-400"
                  style={{ left: `${budget.warning_threshold}%` }}
                />
                <div
                  className="absolute top-0 bottom-0 w-0.5 bg-rose-400"
                  style={{ left: `${budget.critical_threshold}%` }}
                />
              </div>
              <div className="flex items-center justify-between mt-1">
                <span className="text-xs text-slate-500">{budget.usage_percentage.toFixed(1)}% {t('costs.used')}</span>
                <span className="text-xs text-slate-500">
                  {t('costs.dailyBudgetRemaining')}: {formatDollars(budget.daily_budget_remaining)}
                </span>
              </div>
            </div>

            {/* 预测 vs 预算 */}
            <div className="grid grid-cols-2 gap-4 mb-4">
              <div className={cn(
                "rounded-lg p-3",
                budget.projected_percentage > 100 ? 'bg-rose-50 border border-rose-200' : 'bg-slate-50'
              )}>
                <div className="text-xs text-slate-500 mb-1">{t('costs.monthEndProjectedCost')}</div>
                <div className={cn(
                  "text-xl font-bold",
                  budget.projected_percentage > 100 ? 'text-rose-600' : 'text-slate-900'
                )}>
                  {formatDollars(budget.projected_month_end)}
                </div>
                <div className="text-xs text-slate-500 mt-1">
                  {t('costs.ofBudget', { percentage: budget.projected_percentage.toFixed(0) })}
                </div>
              </div>
              <div className="bg-slate-50 rounded-lg p-3">
                <div className="text-xs text-slate-500 mb-1">{t('costs.remaining')}</div>
                <div className="text-xl font-bold text-slate-900">
                  {formatDollars(Math.max(0, budget.monthly_budget - budget.current_spent))}
                </div>
                <div className="text-xs text-slate-500 mt-1">
                  {t('costs.withinDays', { days: budget.days_remaining })}
                </div>
              </div>
            </div>

            {/* 团队预算分配 */}
            {budget.by_team && budget.by_team.length > 0 && (
              <div className="border-t border-slate-100 pt-4 mt-4">
                <div className="text-xs text-slate-500 mb-3">{t('costs.teamBudgetUsage')}</div>
                <div className="space-y-2">
                  {budget.by_team.map((team, idx) => {
                    const pct = team.budget > 0 ? (team.spent / team.budget) * 100 : 0;
                    return (
                      <div key={idx} className="flex items-center gap-3">
                        <div className="w-20 text-sm text-slate-700">{team.team}</div>
                        <div className="flex-1 bg-slate-100 rounded-full h-2">
                          <div
                            className={cn(
                              "h-2 rounded-full",
                              pct > 100 ? 'bg-rose-500' : pct > 80 ? 'bg-amber-500' : 'bg-indigo-500'
                            )}
                            style={{ width: `${Math.min(pct, 100)}%` }}
                          />
                        </div>
                        <div className="w-24 text-right text-xs text-slate-600">
                          {formatDollars(team.spent)} / {formatDollars(team.budget)}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        ) : (
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <PiggyBank className="w-4 h-4 text-slate-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.budgetProgress')}</h4>
              </div>
              <span className="text-xs text-slate-500">{t('costs.monthlyBudget')}</span>
            </div>
            <div className="text-center py-8 text-slate-500">
              <PiggyBank className="w-12 h-12 mx-auto mb-2 opacity-30" />
              <p className="text-sm">{t('costs.noBudgetSet')}</p>
              <p className="text-xs mt-1">{t('costs.configureBudgetInSettings')}</p>
            </div>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== 费用归因分析 (Cost Attribution) ===== */}
      <CollapsibleSection title={t('costs.costAttribution')} icon={Search} defaultOpen={false} badge={costAnomalies && costAnomalies.length > 0 ? `${costAnomalies.length} ${t('costs.anomalies')}` : undefined}>
        {costAnomalies && costAnomalies.length > 0 ? (
          <div className="space-y-4">
            <div className="text-sm text-slate-600 mb-4">
              {t('costs.costAttributionDescription')}
            </div>
            <div className="space-y-3">
              {costAnomalies.map((anomaly, idx) => (
                <div
                  key={idx}
                  className={cn(
                    "rounded-xl border p-4",
                    anomaly.cost_change_pct > 0 ? 'bg-rose-50 border-rose-200' : 'bg-emerald-50 border-emerald-200'
                  )}
                >
                  <div className="flex items-start justify-between mb-2">
                    <div className="flex items-center gap-2">
                      {anomaly.cost_change_pct > 0 ? (
                        <ArrowUpRight className="w-5 h-5 text-rose-600" />
                      ) : (
                        <ArrowDownRight className="w-5 h-5 text-emerald-600" />
                      )}
                      <span className={cn(
                        "text-lg font-bold",
                        anomaly.cost_change_pct > 0 ? 'text-rose-600' : 'text-emerald-600'
                      )}>
                        {anomaly.cost_change_pct > 0 ? '+' : ''}{anomaly.cost_change_pct.toFixed(1)}%
                      </span>
                    </div>
                    <span className="text-xs text-slate-500">
                      {new Date(anomaly.time).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 mb-2">
                    <span className={cn(
                      "px-2 py-0.5 text-xs rounded-full",
                      anomaly.cause_type === 'model' ? 'bg-purple-100 text-purple-700' :
                      anomaly.cause_type === 'route' ? 'bg-indigo-100 text-indigo-700' :
                      anomaly.cause_type === 'traffic' ? 'bg-blue-100 text-blue-700' :
                      'bg-slate-100 text-slate-700'
                    )}>
                      {anomaly.cause_type === 'model' ? t('costs.causeModel') :
                       anomaly.cause_type === 'route' ? t('costs.causeRoute') :
                       anomaly.cause_type === 'traffic' ? t('costs.causeTraffic') : t('costs.causeOther')}
                    </span>
                    <span className="text-sm font-medium text-slate-700">{anomaly.primary_cause}</span>
                  </div>
                  <p className="text-sm text-slate-600">{anomaly.details}</p>
                  <div className="mt-2 text-xs text-slate-500">
                    {t('costs.impactAmount')}: <span className="font-medium">{formatDollars(anomaly.impact)}</span>
                  </div>
                </div>
              ))}
            </div>
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <CheckCircle className="w-16 h-16 mx-auto mb-3 opacity-30 text-emerald-400" />
            <p className="text-base font-medium text-emerald-600">{t('costs.costFluctuationNormal')}</p>
            <p className="text-sm mt-1">{t('costs.noSignificantAnomalies')}</p>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== 优化建议 (Optimization) ===== */}
      <CollapsibleSection title={t('costs.smartOptimizationSuggestions')} icon={Sparkles} defaultOpen={true} badge={dynamicSuggestions.length > 0 ? `${dynamicSuggestions.length}` : undefined}>
        {dynamicSuggestions.length > 0 ? (
          <div className="space-y-4">
            {/* 高优先级建议 */}
            {dynamicSuggestions.filter(s => s.priority === 'high').length > 0 && (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-rose-700">
                  <AlertTriangle className="w-4 h-4" />
                  <span>{t('costs.needsAttention')}</span>
                </div>
                {dynamicSuggestions.filter(s => s.priority === 'high').map((s, idx) => (
                  <div key={idx} className="bg-rose-50 border border-rose-200 rounded-xl p-4">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h4 className="text-sm font-semibold text-rose-800">{s.title}</h4>
                        <p className="text-sm text-rose-700 mt-1">{s.description}</p>
                      </div>
                      <span className="px-2 py-1 text-xs bg-rose-100 text-rose-700 rounded-full whitespace-nowrap ml-4">
                        {s.impact}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* 中优先级建议 */}
            {dynamicSuggestions.filter(s => s.priority === 'medium').length > 0 && (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-amber-700">
                  <Lightbulb className="w-4 h-4" />
                  <span>{t('costs.optimizationSuggestions')}</span>
                </div>
                {dynamicSuggestions.filter(s => s.priority === 'medium').map((s, idx) => (
                  <div key={idx} className="bg-amber-50 border border-amber-200 rounded-xl p-4">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h4 className="text-sm font-semibold text-amber-800">{s.title}</h4>
                        <p className="text-sm text-amber-700 mt-1">{s.description}</p>
                      </div>
                      <span className="px-2 py-1 text-xs bg-amber-100 text-amber-700 rounded-full whitespace-nowrap ml-4">
                        {s.impact}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* 低优先级建议 */}
            {dynamicSuggestions.filter(s => s.priority === 'low').length > 0 && (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-slate-600">
                  <Info className="w-4 h-4" />
                  <span>{t('costs.otherSuggestions')}</span>
                </div>
                {dynamicSuggestions.filter(s => s.priority === 'low').map((s, idx) => (
                  <div key={idx} className="bg-slate-50 border border-slate-200 rounded-xl p-4">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h4 className="text-sm font-semibold text-slate-700">{s.title}</h4>
                        <p className="text-sm text-slate-600 mt-1">{s.description}</p>
                      </div>
                      <span className="px-2 py-1 text-xs bg-slate-100 text-slate-600 rounded-full whitespace-nowrap ml-4">
                        {s.impact}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <CheckCircle className="w-16 h-16 mx-auto mb-3 opacity-30 text-emerald-400" />
            <p className="text-base font-medium text-emerald-600">{t('costs.costOptimizationGood')}</p>
            <p className="text-sm mt-1">{t('costs.noOptimizationNeeded')}</p>
          </div>
        )}
      </CollapsibleSection>

      {/* Trend Detail Modal */}
      <TrendModal data={trendModalData} onClose={closeTrendModal} />
    </div>
  );
}
