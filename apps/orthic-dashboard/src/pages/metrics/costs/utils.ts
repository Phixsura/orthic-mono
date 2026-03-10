import type { ElementType } from 'react';
import { Network, Server, Key, Cpu } from 'lucide-react';
import { getTimezone, getDateLocale } from '@/i18n';

// --- Types ---

export type TimeRange = '15m' | '1h' | '6h' | '24h' | '7d' | '30d' | 'custom';

export interface CostsTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: import('@/hooks/useDemoMetrics').DemoMetrics;
}

export type FilterDimension = 'route' | 'provider' | 'api_key' | 'model';

export interface FilterItem {
  dimension: FilterDimension;
  id: string;
  name: string;
}

export interface RelatedBreakdown {
  dimension: FilterDimension;
  items: { id: string; name: string; cost: number; requests: number; share: number }[];
}

export interface TrendModalData {
  name: string;
  trend: number[];
  prevTrend?: number[];
  color: string;
  changePct?: number;
  timeRange: TimeRange;
}

export const DIMENSION_CONFIG: Record<FilterDimension, { labelKey: string; icon: ElementType; color: string }> = {
  route: { labelKey: 'metrics.route', icon: Network, color: '#10B981' },
  provider: { labelKey: 'metrics.provider', icon: Server, color: '#6366F1' },
  api_key: { labelKey: 'metrics.apiKey', icon: Key, color: '#F59E0B' },
  model: { labelKey: 'metrics.model', icon: Cpu, color: '#8B5CF6' },
};

export const MAX_FILTER_SELECTIONS = 3;

// --- Utility Functions ---

export function getDateRange(timeRange: TimeRange, customStart?: Date, customEnd?: Date): { start_date: string; end_date: string } {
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

export function getPreviousDateRange(timeRange: TimeRange, customStart?: Date, customEnd?: Date): { start_date: string; end_date: string } {
  const current = getDateRange(timeRange, customStart, customEnd);
  const currentStart = new Date(current.start_date);
  const currentEnd = new Date(current.end_date);
  const duration = currentEnd.getTime() - currentStart.getTime();

  const prevEnd = new Date(currentStart.getTime());
  const prevStart = new Date(currentStart.getTime() - duration);

  return { start_date: prevStart.toISOString(), end_date: prevEnd.toISOString() };
}

export function getBucketSize(timeRange: TimeRange): 'hour' | 'day' | 'week' {
  switch (timeRange) {
    case '15m': case '1h': case '6h': case '24h': return 'hour';
    case '7d': return 'day';
    case '30d': return 'week';
    default: return 'day';
  }
}

export function microCentsToDollars(microCents: number): number {
  return microCents / 100_000_000;
}

export function formatDollars(dollars: number): string {
  if (dollars >= 1000) return `$${(dollars / 1000).toFixed(2)}K`;
  if (dollars >= 1) return `$${dollars.toFixed(2)}`;
  if (dollars >= 0.01) return `$${dollars.toFixed(4)}`;
  return `$${dollars.toFixed(6)}`;
}

export function formatCompactNumber(n: number): string {
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(1)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toFixed(0);
}

export function formatLatency(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`;
  return `${Math.round(ms)}ms`;
}

export function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`;
}

export function formatXAxisTime(value: string, timeRange: TimeRange): string {
  const date = new Date(value);
  if (isNaN(date.getTime())) return '';
  if (['15m', '1h', '6h', '24h'].includes(timeRange)) {
    return date.toLocaleTimeString(getDateLocale(), { hour: '2-digit', minute: '2-digit', timeZone: getTimezone() });
  }
  return date.toLocaleDateString(getDateLocale(), { month: 'numeric', day: 'numeric', timeZone: getTimezone() });
}

export function inferProviderFromModel(model: string): string {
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

export const COLORS = {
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

export const PIE_COLORS = ['#6366F1', '#10B981', '#F59E0B', '#EF4444', '#8B5CF6', '#EC4899', '#06B6D4', '#64748B'];

export const tooltipStyle = {
  backgroundColor: '#fff',
  border: '1px solid #e2e8f0',
  borderRadius: '8px',
  boxShadow: '0 4px 6px -1px rgb(0 0 0 / 0.1)',
  fontSize: '12px',
  padding: '8px 12px',
};

// Time range label keys for i18n
export const TIME_RANGE_LABEL_KEYS: Record<TimeRange, string> = {
  '15m': 'costs.timeRange.15min',
  '1h': 'costs.timeRange.1h',
  '6h': 'costs.timeRange.6h',
  '24h': 'costs.timeRange.24h',
  '7d': 'costs.timeRange.7d',
  '30d': 'costs.timeRange.30d',
  'custom': 'costs.timeRange.custom',
};

// Get axis label format based on time range
export function getAxisLabel(timeRange: TimeRange, index: number): string {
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
