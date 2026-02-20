/**
 * Visualization Constants for Metrics Explorer
 */

import { Activity, BarChart3, TrendingUp, Gauge, Table, PieChart } from 'lucide-react';
import type { VisualizationType } from '@/types/metricsExplorer';
import type { TimeRangeValue } from '@/components/TimeRangePicker';

// Visualization type options for dropdown
// Note: Area chart removed - use Time series with fill opacity > 0 for area effect
export const VISUALIZATION_OPTIONS: {
  value: VisualizationType;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}[] = [
  { value: 'line', label: 'Time series', icon: Activity },
  { value: 'bar', label: 'Bar chart', icon: BarChart3 },
  { value: 'stat', label: 'Stat', icon: TrendingUp },
  { value: 'gauge', label: 'Gauge', icon: Gauge },
  { value: 'table', label: 'Table', icon: Table },
  { value: 'pie', label: 'Pie chart', icon: PieChart },
];

// Default time range value
export const DEFAULT_TIME_RANGE: TimeRangeValue = {
  type: 'relative',
  from: 'now-6h',
  to: 'now',
  label: 'Last 6 hours',
};

// Grafana-style colors for multi-series
export const SERIES_COLORS = [
  '#6366F1', // indigo
  '#22C55E', // green
  '#F59E0B', // amber
  '#EF4444', // red
  '#8B5CF6', // violet
  '#06B6D4', // cyan
  '#EC4899', // pink
  '#84CC16', // lime
];

// Grafana-style query colors (A, B, C, ...)
export const REF_ID_COLORS: Record<string, string> = {
  A: '#7eb26d',
  B: '#eab839',
  C: '#6ed0e0',
  D: '#ef843c',
  E: '#e24d42',
  F: '#1f78c1',
  G: '#ba43a9',
  H: '#705da0',
};
