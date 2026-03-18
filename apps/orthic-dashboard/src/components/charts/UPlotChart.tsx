/**
 * uPlot Chart Component - Grafana-style time series visualization
 *
 * uPlot is the same library Grafana uses internally for time series charts.
 * This provides high-performance rendering with a similar look and feel.
 */

import { useRef, useEffect, useState, useMemo, useCallback } from 'react';
import uPlot from 'uplot';
import 'uplot/dist/uPlot.min.css';
import { cn } from '@/lib/utils';
import { useTranslation } from 'react-i18next';
import i18n from '@/i18n';

// Custom styles to override uPlot defaults for Grafana-like appearance
// The legend is positioned at the BOTTOM of the chart area, INSIDE the panel
const CUSTOM_STYLES = `
.uplot-container {
  display: flex !important;
  flex-direction: column !important;
  height: 100% !important;
}
.uplot-container .uplot {
  flex: 1 !important;
  min-height: 0 !important;
  display: flex !important;
  flex-direction: column !important;
}
.uplot-container .uplot .u-wrap {
  flex: 1 !important;
  min-height: 0 !important;
}
.uplot .u-legend {
  display: flex !important;
  flex-wrap: wrap !important;
  text-align: left !important;
  justify-content: center !important;
  padding: 4px 8px !important;
  font-size: 11px !important;
  color: #9CA3AF !important;
  gap: 2px 12px !important;
  flex-shrink: 0 !important;
  margin-top: auto !important;
  background: transparent !important;
}
.uplot .u-legend .u-series {
  display: inline-flex !important;
  align-items: center !important;
  gap: 6px !important;
  padding: 2px 0 !important;
}
/* Hide the first series (Time/X-axis) from legend */
.uplot .u-legend .u-series:first-child {
  display: none !important;
}
.uplot .u-legend .u-marker {
  width: 14px !important;
  height: 3px !important;
  border-radius: 1px !important;
  flex-shrink: 0 !important;
}
.uplot .u-legend .u-label {
  color: #D1D5DB !important;
}
/* Grafana-style: hide value in legend, only show color + name */
.uplot .u-legend .u-value {
  display: none !important;
}
`;

// --- Types ---

export interface SeriesData {
  name: string;
  values: (number | null)[];
  color?: string;
}

/** Legend display mode - which aggregation values to show */
export type LegendDisplayMode = 'list' | 'table';

/** Legend values to display */
export interface LegendValues {
  min?: boolean;
  max?: boolean;
  avg?: boolean;
  current?: boolean;
  total?: boolean;
}

/** Y-axis unit for value formatting - Grafana-style categories */
export type YAxisUnit =
  // Misc
  | 'none'
  | 'short'
  | 'percent'
  | 'percentunit'  // 0.0-1.0 => 0-100%
  // Data
  | 'bytes'
  | 'decbytes'     // SI bytes (1000-based)
  | 'bits'
  | 'decbits'
  // Data rate
  | 'bytesRate'    // bytes/sec (IEC)
  | 'Bps'          // bytes/sec (SI)
  | 'bps'          // bits/sec
  // Throughput
  | 'reqps'        // requests/sec
  | 'ops'          // ops/sec
  | 'rps'          // reads/sec
  | 'wps'          // writes/sec
  | 'iops'         // I/O ops/sec
  // Time
  | 'duration'     // auto (ms base)
  | 'durationS'    // seconds base
  | 'hertz'        // Hz
  // Currency
  | 'currencyUSD'
  | 'currencyEUR'
  | 'currencyCNY';

/** Axis configuration options */
export interface AxisConfig {
  showX?: boolean;
  showY?: boolean;
  yAxisLabel?: string;
  yAxisUnit?: YAxisUnit;
  yAxisMin?: string;  // '' = auto
  yAxisMax?: string;  // '' = auto
  yAxisDecimals?: 'auto' | '0' | '1' | '2' | '3';
  yAxisScale?: 'linear' | 'log2' | 'log10';
}

export interface UPlotChartProps {
  /** Unix timestamps (seconds) */
  timestamps: number[];
  /** Series data to plot */
  series: SeriesData[];
  /** Chart type */
  type?: 'line' | 'area' | 'bar';
  /** Line width in pixels */
  lineWidth?: number;
  /** Fill opacity (0-100) */
  fillOpacity?: number;
  /** Use gradient fill */
  gradientFill?: boolean;
  /** Point size (0 = no points) */
  pointSize?: number;
  /** Show legend */
  showLegend?: boolean;
  /** Legend position */
  legendPosition?: 'bottom' | 'right';
  /** Legend display mode: list (simple) or table (with stats) */
  legendMode?: LegendDisplayMode;
  /** Which values to show in legend (only for table mode) */
  legendValues?: LegendValues;
  /** Show tooltip */
  showTooltip?: boolean;
  /** Height in pixels or 'auto' */
  height?: number | 'auto';
  /** Custom Y-axis formatter */
  yAxisFormatter?: (val: number) => string;
  /** Custom X-axis formatter */
  xAxisFormatter?: (val: number) => string;
  /** Axis configuration (Grafana-style) */
  axisConfig?: AxisConfig;
  /** Time range hint for smart axis formatting: short (<1d), medium (1-7d), long (>7d) */
  timeRangeHint?: 'short' | 'medium' | 'long';
  /** Whether the time range spans multiple years (show year in X-axis) */
  showYear?: boolean;
  /** Loading state */
  loading?: boolean;
  /** Class name for container */
  className?: string;
  /** Callback when user zooms (drag select) - receives start/end timestamps in seconds */
  onZoom?: (start: number, end: number) => void;
}

// --- Grafana-style colors ---

const GRAFANA_COLORS = [
  '#7eb26d', // green
  '#eab839', // yellow
  '#6ed0e0', // light blue
  '#ef843c', // orange
  '#e24d42', // red
  '#1f78c1', // blue
  '#ba43a9', // purple
  '#705da0', // dark purple
  '#508642', // dark green
  '#cca300', // dark yellow
];

// --- Utility Functions ---

// Format SI number with proper suffix (avoid "0K" looking like "OK")
function formatSI(n: number, decimals?: number, suffix = ''): string {
  if (n == null || !isFinite(n)) return `0${suffix}`;
  const d = decimals ?? 1;
  const abs = Math.abs(n);

  // Don't use K suffix for small numbers (avoid 0.0K looking like OK)
  if (abs >= 1_000_000_000_000) return `${(n / 1_000_000_000_000).toFixed(d)}T${suffix}`;
  if (abs >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(d)}G${suffix}`;
  if (abs >= 1_000_000) return `${(n / 1_000_000).toFixed(d)}M${suffix}`;
  if (abs >= 10_000) return `${(n / 1_000).toFixed(d)}K${suffix}`;  // Only use K for >= 10K
  if (abs >= 1_000) return `${(n / 1_000).toFixed(d)}k${suffix}`;   // Use lowercase k for 1-10K
  if (abs < 1 && n !== 0) return `${n.toFixed(d + 1)}${suffix}`;
  if (Number.isInteger(n)) return `${n}${suffix}`;
  return `${n.toFixed(d)}${suffix}`;
}

function formatNumber(n: number, decimals?: number): string {
  return formatSI(n, decimals);
}

// Format percent (value is already in percent, e.g., 50 => "50%")
function formatPercent(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0%';
  const d = decimals ?? (n % 1 === 0 ? 0 : 1);
  return `${n.toFixed(d)}%`;
}

// Format percent unit (value is 0-1, e.g., 0.5 => "50%")
function formatPercentUnit(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0%';
  const d = decimals ?? 1;
  return `${(n * 100).toFixed(d)}%`;
}

// Format IEC bytes (1024-based)
function formatBytes(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 B';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 1_099_511_627_776) return `${(n / 1_099_511_627_776).toFixed(d)} TiB`;
  if (abs >= 1_073_741_824) return `${(n / 1_073_741_824).toFixed(d)} GiB`;
  if (abs >= 1_048_576) return `${(n / 1_048_576).toFixed(d)} MiB`;
  if (abs >= 1024) return `${(n / 1024).toFixed(d)} KiB`;
  return `${n.toFixed(0)} B`;
}

// Format SI bytes (1000-based)
function formatDecBytes(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 B';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 1_000_000_000_000) return `${(n / 1_000_000_000_000).toFixed(d)} TB`;
  if (abs >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(d)} GB`;
  if (abs >= 1_000_000) return `${(n / 1_000_000).toFixed(d)} MB`;
  if (abs >= 1_000) return `${(n / 1_000).toFixed(d)} KB`;
  return `${n.toFixed(0)} B`;
}

// Format IEC bits (1024-based)
function formatBits(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 b';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 1_099_511_627_776) return `${(n / 1_099_511_627_776).toFixed(d)} Tib`;
  if (abs >= 1_073_741_824) return `${(n / 1_073_741_824).toFixed(d)} Gib`;
  if (abs >= 1_048_576) return `${(n / 1_048_576).toFixed(d)} Mib`;
  if (abs >= 1024) return `${(n / 1024).toFixed(d)} Kib`;
  return `${n.toFixed(0)} b`;
}

// Format SI bits (1000-based)
function formatDecBits(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 b';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 1_000_000_000_000) return `${(n / 1_000_000_000_000).toFixed(d)} Tb`;
  if (abs >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(d)} Gb`;
  if (abs >= 1_000_000) return `${(n / 1_000_000).toFixed(d)} Mb`;
  if (abs >= 1_000) return `${(n / 1_000).toFixed(d)} Kb`;
  return `${n.toFixed(0)} b`;
}

function formatBytesRate(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 B/s';
  return formatBytes(n, decimals).replace(/ ([A-Za-z]+)$/, ' $1/s');
}

function formatDecBytesRate(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 B/s';
  return formatDecBytes(n, decimals).replace(/ ([A-Za-z]+)$/, ' $1/s');
}

function formatBitsRate(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 bps';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 1_000_000_000_000) return `${(n / 1_000_000_000_000).toFixed(d)} Tbps`;
  if (abs >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(d)} Gbps`;
  if (abs >= 1_000_000) return `${(n / 1_000_000).toFixed(d)} Mbps`;
  if (abs >= 1_000) return `${(n / 1_000).toFixed(d)} Kbps`;
  return `${n.toFixed(0)} bps`;
}

// Format duration (milliseconds base)
function formatDuration(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0ms';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 86400000) return `${(n / 86400000).toFixed(d)}d`;
  if (abs >= 3600000) return `${(n / 3600000).toFixed(d)}h`;
  if (abs >= 60000) return `${(n / 60000).toFixed(d)}m`;
  if (abs >= 1000) return `${(n / 1000).toFixed(d)}s`;
  return `${n.toFixed(0)}ms`;
}

// Format duration (seconds base)
function formatDurationSeconds(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0s';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 86400) return `${(n / 86400).toFixed(d)}d`;
  if (abs >= 3600) return `${(n / 3600).toFixed(d)}h`;
  if (abs >= 60) return `${(n / 60).toFixed(d)}m`;
  if (abs < 1 && n !== 0) return `${(n * 1000).toFixed(0)}ms`;
  return `${n.toFixed(d)}s`;
}

// Format throughput with suffix
function formatThroughput(n: number, decimals?: number, suffix = '/s'): string {
  if (n == null || !isFinite(n)) return `0${suffix}`;
  return formatSI(n, decimals, suffix);
}

// Format Hertz
function formatHertz(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0 Hz';
  const d = decimals ?? 1;
  const abs = Math.abs(n);
  if (abs >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(d)} GHz`;
  if (abs >= 1_000_000) return `${(n / 1_000_000).toFixed(d)} MHz`;
  if (abs >= 1_000) return `${(n / 1_000).toFixed(d)} KHz`;
  return `${n.toFixed(d)} Hz`;
}

// Format currency
function formatCurrency(n: number, decimals?: number, symbol = '$'): string {
  if (n == null || !isFinite(n)) return `${symbol}0`;
  const d = decimals ?? 2;
  const abs = Math.abs(n);
  if (abs >= 1_000_000_000) return `${symbol}${(n / 1_000_000_000).toFixed(d)}B`;
  if (abs >= 1_000_000) return `${symbol}${(n / 1_000_000).toFixed(d)}M`;
  if (abs >= 1_000) return `${symbol}${(n / 1_000).toFixed(d)}K`;
  return `${symbol}${n.toFixed(d)}`;
}

function formatNone(n: number, decimals?: number): string {
  if (n == null || !isFinite(n)) return '0';
  if (decimals !== undefined) {
    return n.toFixed(parseInt(decimals.toString(), 10));
  }
  if (Number.isInteger(n)) return n.toString();
  return n.toFixed(2);
}

// Get Y-axis formatter based on unit type (Grafana-style)
function getYAxisFormatter(unit: YAxisUnit, decimals: 'auto' | '0' | '1' | '2' | '3'): (n: number) => string {
  const d = decimals === 'auto' ? undefined : parseInt(decimals, 10);
  switch (unit) {
    // Misc
    case 'percent':
      return (n) => formatPercent(n, d);
    case 'percentunit':
      return (n) => formatPercentUnit(n, d);
    // Data
    case 'bytes':
      return (n) => formatBytes(n, d);
    case 'decbytes':
      return (n) => formatDecBytes(n, d);
    case 'bits':
      return (n) => formatBits(n, d);
    case 'decbits':
      return (n) => formatDecBits(n, d);
    // Data rate
    case 'bytesRate':
      return (n) => formatBytesRate(n, d);
    case 'Bps':
      return (n) => formatDecBytesRate(n, d);
    case 'bps':
      return (n) => formatBitsRate(n, d);
    // Throughput
    case 'reqps':
      return (n) => formatThroughput(n, d, '/s');
    case 'ops':
      return (n) => formatThroughput(n, d, ' ops/s');
    case 'rps':
      return (n) => formatThroughput(n, d, ' rd/s');
    case 'wps':
      return (n) => formatThroughput(n, d, ' wr/s');
    case 'iops':
      return (n) => formatThroughput(n, d, ' iops');
    // Time
    case 'duration':
      return (n) => formatDuration(n, d);
    case 'durationS':
      return (n) => formatDurationSeconds(n, d);
    case 'hertz':
      return (n) => formatHertz(n, d);
    // Currency
    case 'currencyUSD':
      return (n) => formatCurrency(n, d, '$');
    case 'currencyEUR':
      return (n) => formatCurrency(n, d, '€');
    case 'currencyCNY':
      return (n) => formatCurrency(n, d, '¥');
    case 'none':
      return (n) => formatNone(n, d);
    case 'short':
    default:
      return (n) => formatNumber(n, d);
  }
}

// ==================== Grafana-style X-axis Time Formatting ====================
// Based on Grafana's UPlotAxisBuilder.ts formatTime function
// Format selection is based on tick increment (foundIncr) and total range
//
// Grafana's systemDateFormats.interval:
// - millisecond: 'HH:mm:ss.SSS'
// - second: 'HH:mm:ss'
// - minute: 'HH:mm'
// - hour: 'MM/DD HH:mm'
// - day: 'MM/DD'
// - month: 'YYYY-MM'
// - year: 'YYYY'

// Time unit sizes in milliseconds (matching Grafana's timeUnitSize)
const TIME_UNIT = {
  millisecond: 1,
  second: 1000,
  minute: 60 * 1000,
  hour: 60 * 60 * 1000,
  day: 24 * 60 * 60 * 1000,
  month: 30 * 24 * 60 * 60 * 1000,
  year: 365 * 24 * 60 * 60 * 1000,
};

// Format: HH:mm (e.g., "14:30")
function formatMinute(ts: number): string {
  const date = new Date(ts * 1000);
  return `${date.getHours().toString().padStart(2, '0')}:${date.getMinutes().toString().padStart(2, '0')}`;
}

// Format: HH:mm:ss (e.g., "14:30:45")
function formatSecond(ts: number): string {
  const date = new Date(ts * 1000);
  return `${date.getHours().toString().padStart(2, '0')}:${date.getMinutes().toString().padStart(2, '0')}:${date.getSeconds().toString().padStart(2, '0')}`;
}

// Format: MM/DD HH:mm (e.g., "01/15 14:30")
function formatHour(ts: number): string {
  const date = new Date(ts * 1000);
  const month = (date.getMonth() + 1).toString().padStart(2, '0');
  const day = date.getDate().toString().padStart(2, '0');
  const hours = date.getHours().toString().padStart(2, '0');
  const minutes = date.getMinutes().toString().padStart(2, '0');
  return `${month}/${day} ${hours}:${minutes}`;
}

// Format: MM/DD (e.g., "01/15")
function formatDay(ts: number): string {
  const date = new Date(ts * 1000);
  return `${(date.getMonth() + 1).toString().padStart(2, '0')}/${date.getDate().toString().padStart(2, '0')}`;
}

// Format: YYYY-MM (e.g., "2025-01")
function formatMonth(ts: number): string {
  const date = new Date(ts * 1000);
  return `${date.getFullYear()}-${(date.getMonth() + 1).toString().padStart(2, '0')}`;
}

// Format: YYYY (e.g., "2025")
function formatYear(ts: number): string {
  const date = new Date(ts * 1000);
  return `${date.getFullYear()}`;
}

// Full datetime format for tooltip
function formatFullDateTime(ts: number): string {
  const date = new Date(ts * 1000);
  const year = date.getFullYear();
  const month = (date.getMonth() + 1).toString().padStart(2, '0');
  const day = date.getDate().toString().padStart(2, '0');
  const hours = date.getHours().toString().padStart(2, '0');
  const minutes = date.getMinutes().toString().padStart(2, '0');
  const seconds = date.getSeconds().toString().padStart(2, '0');
  const datePart = i18n.t('common.dateFormat', { year, month, day });
  return `${datePart} ${hours}:${minutes}:${seconds}`;
}

/**
 * Grafana-style X-axis formatter that dynamically selects format based on
 * tick increment and total time range.
 *
 * @param foundIncr - The increment between ticks in milliseconds
 * @param range - The total time range in milliseconds
 * @returns A formatter function that takes a timestamp in seconds
 */
function getGrafanaAxisFormatter(foundIncr: number, range: number): (ts: number) => string {
  // Convert from seconds to milliseconds for comparison
  const incrMs = foundIncr * 1000;
  const rangeMs = range * 1000;

  // Grafana-style logic based on both increment and range
  // Key insight: format should depend primarily on RANGE, not just increment
  //
  // Range-based formatting (Grafana's approach):
  // - < 1 day:  Show HH:mm (time of day matters)
  // - 1-7 days: Show MM/DD HH:mm (date + time)
  // - > 7 days: Show MM/DD (date only, time is noise)
  // - > 1 year: Show YYYY-MM or YYYY

  if (rangeMs <= TIME_UNIT.day) {
    // Range ≤ 1 day: show time (HH:mm or HH:mm:ss)
    if (incrMs < TIME_UNIT.minute) {
      return formatSecond;  // HH:mm:ss
    }
    return formatMinute;    // HH:mm
  } else if (rangeMs <= 7 * TIME_UNIT.day) {
    // Range 1-7 days: show date + time (MM/DD HH:mm)
    return formatHour;
  } else if (rangeMs < TIME_UNIT.year) {
    // Range 7 days to 1 year: show date only (MM/DD)
    return formatDay;
  } else {
    // Range ≥ 1 year: show month or year
    if (incrMs >= TIME_UNIT.year) {
      return formatYear;    // YYYY
    }
    return formatMonth;     // YYYY-MM
  }
}

// Export for potential external use
export { formatDay as formatDate };

// Calculate statistics for a series
function calculateSeriesStats(values: (number | null)[]) {
  const validValues = values.filter((v): v is number => v !== null && Number.isFinite(v));
  if (validValues.length === 0) {
    return { min: null, max: null, avg: null, current: null, total: null };
  }
  const min = Math.min(...validValues);
  const max = Math.max(...validValues);
  const total = validValues.reduce((a, b) => a + b, 0);
  const avg = total / validValues.length;
  const current = validValues[validValues.length - 1];
  return { min, max, avg, current, total };
}

// Create gradient fill - returns null if plotHeight is invalid
function createGradient(ctx: CanvasRenderingContext2D, color: string, plotHeight: number): CanvasGradient | null {
  // Guard against non-finite values that crash createLinearGradient
  if (!Number.isFinite(plotHeight) || plotHeight <= 0) {
    return null;
  }
  // ========== Modern Area Chart Gradient Design ==========
  // Based on UI/UX Pro Max: Smooth gradient with multiple stops for depth
  // Reference: Line Chart fill = 20% opacity, smooth fade to transparent
  const gradient = ctx.createLinearGradient(0, 0, 0, plotHeight);
  gradient.addColorStop(0, color + '50');    // 31% opacity at top (line)
  gradient.addColorStop(0.15, color + '40'); // 25% opacity
  gradient.addColorStop(0.4, color + '25');  // 15% opacity
  gradient.addColorStop(0.7, color + '10');  // 6% opacity
  gradient.addColorStop(1, color + '00');    // 0% opacity at bottom (smooth fade)
  return gradient;
}

// --- Tooltip Plugin ---

function tooltipPlugin(): uPlot.Plugin {
  let tooltipEl: HTMLDivElement | null = null;
  let seriesEl: HTMLDivElement | null = null;

  function init(u: uPlot) {
    const over = u.over;

    tooltipEl = document.createElement('div');
    tooltipEl.className = 'uplot-tooltip';
    tooltipEl.style.cssText = `
      position: absolute;
      display: none;
      background: #1F2937;
      border: 1px solid #374151;
      border-radius: 6px;
      padding: 8px 12px;
      font-size: 12px;
      color: #E5E7EB;
      pointer-events: none;
      z-index: 100;
      box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.3);
      min-width: 120px;
    `;

    seriesEl = document.createElement('div');
    tooltipEl.appendChild(seriesEl);

    over.appendChild(tooltipEl);
  }

  function setTooltip(u: uPlot) {
    if (!tooltipEl || !seriesEl) return;

    const { left, top, idx } = u.cursor;

    if (left == null || top == null || idx == null) {
      tooltipEl.style.display = 'none';
      return;
    }

    const timestamp = u.data[0][idx];
    if (timestamp == null) {
      tooltipEl.style.display = 'none';
      return;
    }

    // Build tooltip content - show full datetime
    let html = `<div style="color: #9CA3AF; margin-bottom: 6px; font-weight: 500;">${formatFullDateTime(timestamp)}</div>`;

    for (let i = 1; i < u.series.length; i++) {
      const s = u.series[i];
      if (!s.show) continue;

      const value = u.data[i][idx];
      if (value == null) continue;

      const color = s.stroke?.toString() || GRAFANA_COLORS[(i - 1) % GRAFANA_COLORS.length];
      html += `
        <div style="display: flex; align-items: center; gap: 8px; margin-top: 4px;">
          <span style="width: 10px; height: 3px; background: ${color}; border-radius: 1px;"></span>
          <span style="flex: 1; color: #D1D5DB;">${s.label || `Series ${i}`}</span>
          <span style="font-weight: 600; font-family: monospace;">${formatNumber(value as number)}</span>
        </div>
      `;
    }

    seriesEl.innerHTML = html;
    tooltipEl.style.display = 'block';

    // Position tooltip
    const plotWidth = u.over.offsetWidth;
    const plotHeight = u.over.offsetHeight;
    const tooltipWidth = tooltipEl.offsetWidth;
    const tooltipHeight = tooltipEl.offsetHeight;

    let x = left + 15;
    let y = top + 15;

    // Flip if would overflow
    if (x + tooltipWidth > plotWidth) {
      x = left - tooltipWidth - 15;
    }
    if (y + tooltipHeight > plotHeight) {
      y = top - tooltipHeight - 15;
    }

    tooltipEl.style.left = `${Math.max(0, x)}px`;
    tooltipEl.style.top = `${Math.max(0, y)}px`;
  }

  return {
    hooks: {
      init,
      setCursor: setTooltip,
    },
  };
}

// --- Crosshair Plugin ---
// Note: We don't use a custom crosshair plugin because uPlot's built-in cursor
// handles crosshair drawing better. Custom drawing in setCursor causes visual artifacts
// because the canvas isn't properly cleared between cursor movements.
// Instead, we rely on uPlot's native cursor.x and cursor.y settings.

// --- Main Component ---

export function UPlotChart({
  timestamps,
  series,
  type = 'line',
  lineWidth = 1,
  fillOpacity = 25,
  gradientFill = true,
  pointSize = 0,
  showLegend = true,
  legendPosition = 'bottom',
  legendMode = 'list',
  legendValues = {},
  showTooltip = true,
  height = 300,
  yAxisFormatter: customYAxisFormatter,
  xAxisFormatter,
  axisConfig = {},
  // timeRangeHint and showYear are deprecated - Grafana-style dynamic formatting is now used
  // These props are kept in the interface for backward compatibility but ignored
  timeRangeHint: _timeRangeHint = 'short',
  showYear: _showYear = false,
  loading = false,
  className = '',
  onZoom,
}: UPlotChartProps) {
  const { t } = useTranslation();
  const containerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<uPlot | null>(null);
  const [containerSize, setContainerSize] = useState({ width: 0, height: 0 });
  // Track which series are hidden (by index)
  const [hiddenSeries, setHiddenSeries] = useState<Set<number>>(new Set());

  // Toggle series visibility
  const toggleSeries = useCallback((index: number) => {
    setHiddenSeries((prev) => {
      const next = new Set(prev);
      if (next.has(index)) {
        next.delete(index);
      } else {
        next.add(index);
      }
      return next;
    });
  }, []);

  // Inject custom styles once
  useEffect(() => {
    const styleId = 'uplot-custom-styles';
    if (!document.getElementById(styleId)) {
      const style = document.createElement('style');
      style.id = styleId;
      style.textContent = CUSTOM_STYLES;
      document.head.appendChild(style);
    }
  }, []);

  // Handle resize - account for legend height when showLegend is true
  useEffect(() => {
    if (!containerRef.current) return;

    const updateSize = (width: number, h: number) => {
      if (width > 0 && h > 0) {
        const chartHeight = height === 'auto' ? Math.max(h, 100) : (height as number);
        setContainerSize((prev) => {
          // Only update if size actually changed to avoid unnecessary re-renders
          if (prev.width === width && prev.height === chartHeight) return prev;
          return { width, height: chartHeight };
        });
      }
    };

    // Get initial size immediately (before ResizeObserver callback)
    const rect = containerRef.current.getBoundingClientRect();
    updateSize(rect.width, rect.height);

    // Retry with increasing delays in case the container wasn't laid out yet
    const timeoutIds: ReturnType<typeof setTimeout>[] = [];
    for (const delay of [50, 150, 400]) {
      timeoutIds.push(setTimeout(() => {
        if (containerRef.current) {
          const rect = containerRef.current.getBoundingClientRect();
          updateSize(rect.width, rect.height);
        }
      }, delay));
    }

    const observer = new ResizeObserver((entries) => {
      const { width, height: h } = entries[0].contentRect;
      updateSize(width, h);
    });

    observer.observe(containerRef.current);
    return () => {
      timeoutIds.forEach(clearTimeout);
      observer.disconnect();
    };
  }, [height]);

  // Build uPlot data format: [[timestamps], [series1], [series2], ...]
  const data = useMemo(() => {
    const result: uPlot.AlignedData = [timestamps];
    series.forEach((s) => {
      result.push(s.values);
    });
    return result;
  }, [timestamps, series]);

  // Determine Y-axis formatter based on axisConfig or custom formatter
  const yAxisFormatter = useMemo(() => {
    if (customYAxisFormatter) return customYAxisFormatter;
    const unit = axisConfig.yAxisUnit || 'short';
    const decimals = axisConfig.yAxisDecimals || 'auto';
    return getYAxisFormatter(unit, decimals);
  }, [customYAxisFormatter, axisConfig.yAxisUnit, axisConfig.yAxisDecimals]);

  // Build uPlot options
  const options = useMemo((): uPlot.Options => {
    const plugins: uPlot.Plugin[] = [];
    if (showTooltip) {
      plugins.push(tooltipPlugin());
    }

    // Zoom plugin - calls onZoom when user drags to select a time range
    // Like Grafana, we limit the minimum zoom range and validate timestamps
    if (onZoom) {
      plugins.push({
        hooks: {
          setScale: [(_u, key) => {
            // Only handle x-axis scale changes from user interaction
            if (key === 'x' && _u.scales.x.min != null && _u.scales.x.max != null) {
              const min = _u.scales.x.min;
              const max = _u.scales.x.max;
              const dataMin = _u.data[0][0];
              const dataMax = _u.data[0][_u.data[0].length - 1];

              // Validate: must be within reasonable bounds and have minimum duration
              const MIN_ZOOM_SECONDS = 60; // Minimum 1 minute range (like Grafana)
              const duration = max - min;

              // Only trigger if:
              // 1. Range is different from full data range (actual zoom, not initial render)
              // 2. Duration is at least MIN_ZOOM_SECONDS
              // 3. Timestamps are valid (within data bounds or reasonable future/past)
              if (
                dataMin != null &&
                dataMax != null &&
                (min > dataMin || max < dataMax) &&
                duration >= MIN_ZOOM_SECONDS &&
                min >= dataMin - 86400 && // Allow 1 day buffer
                max <= dataMax + 86400
              ) {
                onZoom(min, max);
              }
            }
          }],
        },
      });
    }

    const seriesOpts: uPlot.Series[] = [
      // X-axis (time) - hide from legend (Grafana style: users see time via crosshair)
      {
        label: '',  // Empty label hides from legend
        value: () => '',  // Don't show time value in legend
      },
    ];

    // Smart fill strategy based on series count:
    // - 1 series: gradient fill with full opacity (beautiful highlight)
    // - 2-3 series: gradient fill with reduced opacity (subtle layers)
    // - 4+ series: solid fill with very low opacity (maintain fill, avoid chaos)
    const seriesCount = series.length;
    const useFill = type === 'area' || (type === 'line' && fillOpacity > 0);

    // Calculate per-series opacity to prevent chaotic overlap
    const getSeriesOpacity = (baseOpacity: number, count: number): number => {
      if (count === 1) return baseOpacity;
      if (count === 2) return Math.min(baseOpacity, 15);
      if (count === 3) return Math.min(baseOpacity, 10);
      if (count <= 5) return Math.min(baseOpacity, 8);
      return Math.min(baseOpacity, 5); // 6+ series: very subtle
    };

    // For area charts, ensure minimum opacity for visible fill
    const effectiveOpacity = type === 'area' ? Math.max(fillOpacity, 25) : fillOpacity;
    const adjustedOpacity = getSeriesOpacity(effectiveOpacity, seriesCount);

    // Add series
    series.forEach((s, i) => {
      const color = s.color || GRAFANA_COLORS[i % GRAFANA_COLORS.length];
      const isHidden = hiddenSeries.has(i);

      const seriesOpt: uPlot.Series = {
        label: s.name,
        stroke: color,
        width: lineWidth,
        points: pointSize > 0 ? { size: pointSize } : { show: false },
        // Grafana-style legend: only show series name, no value
        value: () => '',
        // Hide series if it's in hiddenSeries set
        show: !isHidden,
      };

      if (useFill && adjustedOpacity > 0) {
        const opacityHex = Math.round(adjustedOpacity * 2.55).toString(16).padStart(2, '0');
        const solidFill = color + opacityHex;

        // Use gradient only for single series, solid fill for multiple
        seriesOpt.fill = (gradientFill && seriesCount === 1)
          ? (u) => {
              const ctx = u.ctx;
              const plotHeight = u.bbox.height / devicePixelRatio;
              return createGradient(ctx, color, plotHeight) || solidFill;
            }
          : solidFill;
      }

      if (type === 'bar') {
        seriesOpt.paths = uPlot.paths.bars!({ size: [0.6, 100], radius: 3 });
        seriesOpt.fill = color;
        seriesOpt.stroke = color;
      }

      seriesOpts.push(seriesOpt);
    });

    return {
      width: containerSize.width,
      height: containerSize.height,
      // Minimal padding: [top, right, bottom, left] - 0 bottom for X-axis flush with legend
      padding: [4, 4, 0, 0],
      plugins,
      cursor: {
        drag: { x: true, y: false },
        sync: { key: 'orthic-metrics' },
        focus: { prox: 16 },
        // Enable crosshair lines (Grafana-style)
        x: true,  // vertical line
        y: true,  // horizontal line
      },
      legend: {
        // Disable uPlot's built-in legend - we use custom React legend
        show: false,
      },
      scales: {
        x: { time: true },
        y: (() => {
          const isLog = axisConfig.yAxisScale === 'log2' || axisConfig.yAxisScale === 'log10';
          const hasMin = axisConfig.yAxisMin != null && axisConfig.yAxisMin !== '';
          const hasMax = axisConfig.yAxisMax != null && axisConfig.yAxisMax !== '';
          const minVal = hasMin ? parseFloat(axisConfig.yAxisMin!) : undefined;
          const maxVal = hasMax ? parseFloat(axisConfig.yAxisMax!) : undefined;

          // For log scale, we need to ensure values are positive
          if (isLog) {
            const logBase = axisConfig.yAxisScale === 'log2' ? 2 : 10;
            return {
              distr: 3,  // log distribution
              log: logBase,
              // Custom range function to handle zero/negative values in log scale
              range: (_u: uPlot, dataMin: number, dataMax: number): [number, number] => {
                // For log scale, ensure min is positive
                // If data contains zeros or negatives, use a small positive value
                let rangeMin = hasMin && minVal && minVal > 0 ? minVal : Math.max(dataMin, 0.001);
                let rangeMax = hasMax && maxVal ? maxVal : Math.max(dataMax, rangeMin * 10);
                // Ensure max > min
                if (rangeMax <= rangeMin) {
                  rangeMax = rangeMin * 10;
                }
                return [rangeMin, rangeMax];
              },
            };
          }

          // Linear scale - use range function for explicit min/max
          if (hasMin || hasMax) {
            return {
              range: (_u: uPlot, dataMin: number, dataMax: number): [number, number] => {
                const rangeMin = hasMin && minVal != null ? minVal : dataMin;
                const rangeMax = hasMax && maxVal != null ? maxVal : dataMax;
                // Add some padding if min equals max
                if (rangeMin === rangeMax) {
                  return [rangeMin - 1, rangeMax + 1];
                }
                return [rangeMin, rangeMax];
              },
            };
          }

          // Auto scale (default)
          return { auto: true };
        })(),
      },
      axes: [
        // X-axis - Grafana-style, compact size for minimal gap to legend
        {
          show: axisConfig.showX !== false,
          stroke: '#6B7280',
          size: 20,  // Fixed height: ~20px (tick + label + minimal gap)
          grid: { show: true, stroke: '#374151', width: 1 },
          ticks: { show: true, stroke: '#374151', width: 1, size: 3 },
          gap: 1,  // 1px gap between tick and label
          font: '10px ui-sans-serif, system-ui, sans-serif',
          space: 60,
          values: xAxisFormatter
            ? (_u, vals) => vals.map(xAxisFormatter)
            : (u, vals, _space, foundIncr) => {
                // Grafana-style: select format based on tick increment and range
                const scale = u.scales.x;
                const range = (scale?.max ?? 0) - (scale?.min ?? 0);
                const formatter = getGrafanaAxisFormatter(foundIncr, range);
                return vals.map((v) => (v == null ? '' : formatter(v)));
              },
        },
        // Y-axis
        {
          show: axisConfig.showY !== false,
          stroke: '#6B7280',
          grid: { show: true, stroke: '#374151', width: 1, dash: [4, 4] },
          ticks: { show: true, stroke: '#374151', width: 1, size: 5 },
          font: '11px ui-sans-serif, system-ui, sans-serif',
          label: axisConfig.yAxisLabel || undefined,
          values: (_u, vals) => vals.map(yAxisFormatter),
          // Dynamic size based on unit type to prevent label truncation
          size: (() => {
            const baseSize = axisConfig.yAxisLabel ? 80 : 60;
            // Units with longer suffixes need more space
            const unit = axisConfig.yAxisUnit || 'short';
            const longUnits = ['bytesRate', 'Bps', 'bps', 'ops', 'rps', 'wps', 'iops', 'hertz', 'currencyUSD', 'currencyEUR', 'currencyCNY'];
            if (longUnits.includes(unit)) return baseSize + 20;
            return baseSize;
          })(),
        },
      ],
      series: seriesOpts,
    };
  }, [containerSize, series, type, lineWidth, fillOpacity, gradientFill, pointSize, showTooltip, xAxisFormatter, yAxisFormatter, axisConfig, onZoom, hiddenSeries]);

  // Calculate series statistics for table legend mode
  const seriesStats = useMemo(() => {
    return series.map((s) => calculateSeriesStats(s.values));
  }, [series]);

  // Check if any legend values are enabled
  const hasLegendValues = legendMode === 'table' && Object.values(legendValues).some(Boolean);

  // Track the latest options and data to handle rapid changes
  const latestOptionsRef = useRef(options);
  const latestDataRef = useRef(data);
  latestOptionsRef.current = options;
  latestDataRef.current = data;

  // Create chart when options, size, or data changes
  useEffect(() => {
    // Early return if conditions not met
    if (!containerRef.current) return;
    if (containerSize.width === 0 || containerSize.height === 0) return;
    if (data.length === 0 || data[0].length === 0) return;

    // Verify data structure: data should have timestamps + N series
    // options.series should have 1 (x-axis placeholder) + N series
    const expectedSeriesCount = data.length;  // timestamps + series values
    const optionsSeriesCount = options.series?.length ?? 0;

    if (optionsSeriesCount !== expectedSeriesCount) {
      // Mismatch - wait for next render cycle when both are in sync
      return;
    }

    // Use a small delay to batch rapid changes
    const timeoutId = setTimeout(() => {
      if (!containerRef.current) return;

      // Use the latest options and data (in case they changed during the delay)
      const currentOptions = latestOptionsRef.current;
      const currentData = latestDataRef.current;

      // Verify again after delay
      if (currentData.length === 0 || currentData[0].length === 0) return;
      if ((currentOptions.series?.length ?? 0) !== currentData.length) return;

      // Destroy previous chart
      if (chartRef.current) {
        chartRef.current.destroy();
        chartRef.current = null;
      }

      // Create new chart
      try {
        chartRef.current = new uPlot(currentOptions, currentData, containerRef.current);
      } catch {
        chartRef.current = null;
      }
    }, 16); // ~1 frame delay to batch rapid changes

    return () => {
      clearTimeout(timeoutId);
    };
  }, [options, containerSize, data]);

  // Cleanup on unmount
  useEffect(() => {
    return () => {
      if (chartRef.current) {
        chartRef.current.destroy();
        chartRef.current = null;
      }
    };
  }, []);

  if (loading) {
    return (
      <div className={`flex items-center justify-center ${className}`} style={{ height: height === 'auto' ? '100%' : height }}>
        <div className="flex items-center gap-2 text-slate-400">
          <div className="w-5 h-5 border-2 border-slate-600 border-t-indigo-500 rounded-full animate-spin" />
          <span className="text-sm">{t('common.loading')}</span>
        </div>
      </div>
    );
  }

  if (timestamps.length === 0 || series.length === 0) {
    return (
      <div className={`flex items-center justify-center text-slate-500 ${className}`} style={{ height: height === 'auto' ? '100%' : height }}>
        {t('common.noData')}
      </div>
    );
  }

  // Render custom legend (Grafana-style)
  // Legend is rendered as a separate element that takes its own space (not overlapping chart)
  const renderLegend = () => {
    if (!showLegend || series.length === 0) return null;

    // Table mode with statistics
    if (legendMode === 'table') {
      // If no legend values are selected, show at least Current value
      const showMin = legendValues.min || false;
      const showMax = legendValues.max || false;
      const showAvg = legendValues.avg || false;
      const showCurrent = legendValues.current || !hasLegendValues; // Default to true if nothing selected
      const showTotal = legendValues.total || false;

      // Compact legend: max 3 rows visible, no top border (Grafana style)
      return (
        <div className="flex-shrink-0 overflow-auto max-h-[72px] px-1">
          <table className="text-[11px] w-full border-collapse">
            <thead>
              <tr className="text-slate-500 border-b border-slate-200">
                <th className="font-normal px-1 py-0.5 text-left whitespace-nowrap"></th>
                <th className="w-full"></th>
                {showMin && <th className="font-normal px-1 py-0.5 whitespace-nowrap text-right">{t('charts.min')}</th>}
                {showMax && <th className="font-normal px-1 py-0.5 whitespace-nowrap text-right">{t('charts.max')}</th>}
                {showAvg && <th className="font-normal px-1 py-0.5 whitespace-nowrap text-right">{t('charts.avg')}</th>}
                {showCurrent && <th className="font-normal px-1 py-0.5 whitespace-nowrap text-right">{t('charts.current')}</th>}
                {showTotal && <th className="font-normal px-1 py-0.5 whitespace-nowrap text-right">{t('charts.total')}</th>}
              </tr>
            </thead>
            <tbody>
              {series.map((s, i) => {
                const stats = seriesStats[i];
                const color = s.color || GRAFANA_COLORS[i % GRAFANA_COLORS.length];
                const isHidden = hiddenSeries.has(i);
                return (
                  <tr
                    key={s.name}
                    onClick={() => toggleSeries(i)}
                    className={cn(
                      'cursor-pointer hover:bg-slate-100 transition-colors border-b border-slate-200/50',
                      isHidden ? 'text-slate-400 opacity-50' : 'text-slate-600'
                    )}
                  >
                    <td className="px-1 py-px whitespace-nowrap">
                      <div className="flex items-center gap-1.5">
                        <span
                          className="w-2.5 h-0.5 rounded-sm flex-shrink-0"
                          style={{ background: isHidden ? '#6B7280' : color }}
                        />
                        <span className="truncate max-w-[120px]">{s.name}</span>
                      </div>
                    </td>
                    <td></td>
                    {showMin && (
                      <td className="px-1 py-px font-mono text-slate-500 whitespace-nowrap text-right">
                        {stats.min !== null ? formatNumber(stats.min) : '-'}
                      </td>
                    )}
                    {showMax && (
                      <td className="px-1 py-px font-mono text-slate-500 whitespace-nowrap text-right">
                        {stats.max !== null ? formatNumber(stats.max) : '-'}
                      </td>
                    )}
                    {showAvg && (
                      <td className="px-1 py-px font-mono text-slate-500 whitespace-nowrap text-right">
                        {stats.avg !== null ? formatNumber(stats.avg) : '-'}
                      </td>
                    )}
                    {showCurrent && (
                      <td className="px-1 py-px font-mono text-slate-500 whitespace-nowrap text-right">
                        {stats.current !== null ? formatNumber(stats.current) : '-'}
                      </td>
                    )}
                    {showTotal && (
                      <td className="px-1 py-px font-mono text-slate-500 whitespace-nowrap text-right">
                        {stats.total !== null ? formatNumber(stats.total) : '-'}
                      </td>
                    )}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      );
    }

    // Simple list mode (Grafana-style: color + name only, no border separator)
    if (legendPosition === 'right') {
      return (
        <div className="flex-shrink-0 w-32 px-1 overflow-y-auto max-h-full">
          <div className="space-y-px">
            {series.map((s, i) => {
              const color = s.color || GRAFANA_COLORS[i % GRAFANA_COLORS.length];
              const isHidden = hiddenSeries.has(i);
              return (
                <div
                  key={s.name}
                  onClick={() => toggleSeries(i)}
                  className={cn(
                    'flex items-center gap-1.5 text-[11px] cursor-pointer hover:bg-slate-100 px-1 py-px rounded transition-colors',
                    isHidden ? 'text-slate-400 opacity-50' : 'text-slate-600'
                  )}
                >
                  <span
                    className="w-2.5 h-0.5 rounded-sm flex-shrink-0"
                    style={{ background: isHidden ? '#6B7280' : color }}
                  />
                  <span className="truncate">{s.name}</span>
                </div>
              );
            })}
          </div>
        </div>
      );
    }

    // Bottom legend (Grafana-style: horizontal list, no top border, compact)
    // ~72px max height fits about 3 rows before scrolling
    return (
      <div className="flex-shrink-0 px-1 overflow-auto max-h-[72px]">
        <div className="flex flex-wrap justify-start gap-x-3 gap-y-px text-[11px]">
          {series.map((s, i) => {
            const color = s.color || GRAFANA_COLORS[i % GRAFANA_COLORS.length];
            const isHidden = hiddenSeries.has(i);
            return (
              <div
                key={s.name}
                onClick={() => toggleSeries(i)}
                className={cn(
                  'flex items-center gap-1.5 cursor-pointer hover:bg-slate-100 px-1.5 py-px rounded transition-colors',
                  isHidden ? 'text-slate-400 opacity-50' : 'text-slate-600'
                )}
              >
                <span
                  className="w-2.5 h-0.5 rounded-sm flex-shrink-0"
                  style={{ background: isHidden ? '#6B7280' : color }}
                />
                <span>{s.name}</span>
              </div>
            );
          })}
        </div>
      </div>
    );
  };

  // Determine flex direction based on legend position
  const isRightLegend = showLegend && legendPosition === 'right';

  return (
    <div
      className={`flex ${isRightLegend ? 'flex-row' : 'flex-col'} ${className}`}
      style={{ height: height === 'auto' ? '100%' : height }}
    >
      {/* Chart container - flex-1 to fill remaining space */}
      <div
        ref={containerRef}
        className="uplot-container flex-1 min-w-0 min-h-0"
      />
      {/* Custom legend - takes its own space */}
      {renderLegend()}
    </div>
  );
}

export default UPlotChart;
