/**
 * UPlot Chart Wrapper Component
 *
 * Converts batch API data to uPlot format and renders various visualization types.
 */

import React, { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import type { Query, PanelConfig, BatchQueryResults } from '@/types/metricsExplorer';
import type { TimeRangeValue } from '@/components/TimeRangePicker';
import { UPlotChart } from '@/components/charts/UPlotChart';
import { SERIES_COLORS, REF_ID_COLORS } from '../constants';
import {
  applyLegendFormat,
  getSeriesDisplayName,
} from '../utils/queryUtils';
import { parseBucketSizeToSeconds, generateFullTimeRange } from '../utils/timeUtils';
import { formatNumber } from '../utils/formatters';
import { getBucketSizeFromTimeRange } from '@/components/TimeRangePicker';

interface UPlotChartWrapperProps {
  queries: Query[];
  batchResults: BatchQueryResults | undefined;
  getMetricDisplayName: (metricName: string) => string | undefined;
  config: PanelConfig;
  timeRangeValue: TimeRangeValue;
  onZoom?: (start: number, end: number) => void;
}

export function UPlotChartWrapper({
  queries,
  batchResults,
  getMetricDisplayName,
  config,
  timeRangeValue,
  onZoom,
}: UPlotChartWrapperProps) {
  const { t } = useTranslation();
  // Convert batch results to chart format
  const { timestamps, series } = useMemo(() => {
    if (!batchResults?.results || batchResults.results.length === 0) {
      return { timestamps: [] as number[], series: [] as { name: string; values: (number | null)[]; color?: string }[] };
    }

    const bucketSize = getBucketSizeFromTimeRange(timeRangeValue);
    const bucketSizeSeconds = parseBucketSizeToSeconds(bucketSize);

    // Generate full time range with bucket size
    const fullTimestamps = generateFullTimeRange(timeRangeValue);

    const chartSeries: { name: string; values: (number | null)[]; color?: string }[] = [];
    let seriesIndex = 0;

    // Create refId to color mapping
    const refIdColors: Record<string, string> = {};
    queries.forEach((q) => {
      refIdColors[q.refId] = REF_ID_COLORS[q.refId] || SERIES_COLORS[seriesIndex++ % SERIES_COLORS.length];
    });
    seriesIndex = 0;

    // Process each query's results
    batchResults.results.forEach((result) => {
      const query = queries.find((q) => q.id === result.id);
      if (!query || result.error || !result.response) return;

      const metricDisplayName = getMetricDisplayName(query.metric);
      const queryColor = refIdColors[query.refId] || SERIES_COLORS[seriesIndex % SERIES_COLORS.length];

      // Handle Range query (series data)
      if (result.response.series && result.response.series.length > 0) {
        result.response.series.forEach((apiSeries, idx) => {
          // Create a map of data by aligned timestamp
          const dataMap = new Map<number, number>();
          apiSeries.values.forEach(([ts, value]) => {
            // ts is in milliseconds from API
            const tsSeconds = Math.floor(ts / 1000);
            const alignedTs = Math.floor(tsSeconds / bucketSizeSeconds) * bucketSizeSeconds;
            // Sum values if multiple points fall in same bucket
            dataMap.set(alignedTs, (dataMap.get(alignedTs) || 0) + value);
          });

          // Map full timestamps to values
          const values = fullTimestamps.map((ts) => {
            const alignedTs = Math.floor(ts / bucketSizeSeconds) * bucketSizeSeconds;
            return dataMap.get(alignedTs) ?? null;
          });

          // Build display name using legendFormat if provided, otherwise auto-generate
          let displayName: string;
          if (query.legendFormat) {
            displayName = applyLegendFormat(query.legendFormat, apiSeries.labels);
          } else {
            displayName = getSeriesDisplayName(apiSeries.labels, query.groupBy, query.metric, metricDisplayName);
          }
          if (queries.length > 1 && !query.legendFormat) {
            displayName = `${query.refId}: ${displayName}`;
          }

          const seriesColor = idx === 0 ? queryColor : SERIES_COLORS[(seriesIndex + idx) % SERIES_COLORS.length];

          chartSeries.push({
            name: displayName,
            values,
            color: seriesColor,
          });
        });
      }
      // Handle Instant query (result data) - display as horizontal line across time range
      else if (result.response.result && result.response.result.length > 0) {
        result.response.result.forEach((apiResult, idx) => {
          // For instant query, fill all timestamps with the same value (horizontal line)
          const values = fullTimestamps.map(() => apiResult.value);

          let displayName: string;
          if (query.legendFormat) {
            displayName = applyLegendFormat(query.legendFormat, apiResult.labels);
          } else {
            displayName = getSeriesDisplayName(apiResult.labels, query.groupBy, query.metric, metricDisplayName);
          }
          if (queries.length > 1 && !query.legendFormat) {
            displayName = `${query.refId}: ${displayName} (instant)`;
          } else {
            displayName = `${displayName} (instant)`;
          }

          const seriesColor = idx === 0 ? queryColor : SERIES_COLORS[(seriesIndex + idx) % SERIES_COLORS.length];

          chartSeries.push({
            name: displayName,
            values,
            color: seriesColor,
          });
        });
      }

      seriesIndex++;
    });

    return { timestamps: fullTimestamps, series: chartSeries };
  }, [queries, batchResults, getMetricDisplayName, timeRangeValue]);

  // For gauge and stat, show empty state instead of "No data" text
  // This provides better UX by showing the chart structure even without data
  const hasNoData = timestamps.length === 0;

  // Map visualization type to chart type
  // Note: 'area' effect is controlled by fillOpacity > 0 on line charts
  const chartType: 'line' | 'area' | 'bar' =
    config.visualization === 'bar'
      ? 'bar'
      : config.visualization === 'line' && config.fillOpacity > 0
        ? 'area'
        : 'line';

  // Get the first query's metric info for display name fallback
  const firstQuery = queries[0];
  const fallbackMetricName = firstQuery?.metric || 'Metric';
  const fallbackDisplayName = firstQuery ? getMetricDisplayName(firstQuery.metric) : undefined;

  // For non-chart visualizations, show specialized renderers
  if (config.visualization === 'stat') {
    // ========== Modern Stat Card Design ==========
    // Based on UI/UX Pro Max: KPI card with trend indicator, spark line, color coding
    const validValues = series[0]?.values.filter((v): v is number => v !== null && v !== undefined) || [];
    const latestValue = validValues.length > 0 ? validValues[validValues.length - 1] : 0;
    const showEmptyState = hasNoData || validValues.length === 0;

    // Calculate trend (compare with previous value)
    const previousValue = validValues.length > 1 ? validValues[validValues.length - 2] : latestValue;
    const trend = latestValue - previousValue;
    const trendPercent = previousValue !== 0 ? ((trend / previousValue) * 100) : 0;
    const trendUp = trend > 0;
    const trendDown = trend < 0;

    // Color coding (green=growth, red=decline, gray=flat)
    const trendColor = trendUp ? '#22C55E' : trendDown ? '#EF4444' : '#6B7280';
    const trendBg = trendUp ? 'rgba(34, 197, 94, 0.1)' : trendDown ? 'rgba(239, 68, 68, 0.1)' : 'rgba(107, 114, 128, 0.1)';

    // Generate mini sparkline data - evenly sample the full time range, up to 50 points
    const maxSparkPoints = 50;
    let sparklineData: number[] = [];
    if (validValues.length <= maxSparkPoints) {
      sparklineData = validValues;
    } else {
      // Evenly sample
      const step = (validValues.length - 1) / (maxSparkPoints - 1);
      for (let i = 0; i < maxSparkPoints; i++) {
        const idx = Math.round(i * step);
        sparklineData.push(validValues[idx]);
      }
    }
    const sparkMin = sparklineData.length > 0 ? Math.min(...sparklineData) : 0;
    const sparkMax = sparklineData.length > 0 ? Math.max(...sparklineData) : 1;
    const sparkRange = sparkMax - sparkMin || 1;

    return (
      <div className="h-full w-full flex flex-col items-center justify-center p-4 relative overflow-hidden">
        {/* Background Sparkline (faded trend display) */}
        {!showEmptyState && sparklineData.length >= 2 && (
          <svg
            className="absolute inset-0 w-full h-full opacity-20"
            viewBox="0 0 100 40"
            preserveAspectRatio="none"
          >
            <defs>
              <linearGradient id="stat-spark-gradient" x1="0%" y1="0%" x2="0%" y2="100%">
                <stop offset="0%" stopColor={trendColor} stopOpacity="0.4" />
                <stop offset="100%" stopColor={trendColor} stopOpacity="0" />
              </linearGradient>
            </defs>
            {/* Fill area */}
            <path
              d={`M 0 40 ${sparklineData.map((v, i) => {
                const x = (i / (sparklineData.length - 1)) * 100;
                const y = 40 - ((v - sparkMin) / sparkRange) * 35;
                return `L ${x} ${y}`;
              }).join(' ')} L 100 40 Z`}
              fill="url(#stat-spark-gradient)"
            />
            {/* Line */}
            <path
              d={`M ${sparklineData.map((v, i) => {
                const x = (i / (sparklineData.length - 1)) * 100;
                const y = 40 - ((v - sparkMin) / sparkRange) * 35;
                return `${i === 0 ? '' : 'L '}${x} ${y}`;
              }).join(' ')}`}
              fill="none"
              stroke={trendColor}
              strokeWidth="1.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        )}

        {/* Main value - large and prominent */}
        <div
          className={`text-3xl sm:text-4xl md:text-5xl font-bold mb-2 truncate max-w-full z-10 ${showEmptyState ? 'opacity-40' : ''}`}
          style={{
            color: showEmptyState ? '#94A3B8' : (series[0]?.color || '#1E293B'),
            fontFamily: 'ui-monospace, SFMono-Regular, "SF Mono", Menlo, monospace',
            textShadow: showEmptyState ? 'none' : '0 2px 4px rgba(0,0,0,0.1)',
          }}
        >
          {showEmptyState ? '—' : formatNumber(latestValue)}
        </div>

        {/* Label */}
        <div className="text-xs sm:text-sm text-slate-500 dark:text-slate-400 truncate max-w-full px-1 mb-2 z-10">
          {series[0]?.name || fallbackDisplayName || fallbackMetricName}
        </div>

        {/* Trend indicator - show gray placeholder when no data */}
        {showEmptyState ? (
          <div className="flex items-center gap-1 px-2 py-0.5 rounded-full text-xs font-medium z-10 bg-slate-100 dark:bg-slate-800 text-slate-400 dark:text-slate-500">
            <span>{t('common.noData')}</span>
          </div>
        ) : validValues.length > 1 && Math.abs(trendPercent) >= 0.01 ? (
          <div
            className="flex items-center gap-1 px-2 py-0.5 rounded-full text-xs font-medium z-10"
            style={{ backgroundColor: trendBg, color: trendColor }}
          >
            {/* Trend arrow */}
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none">
              {trendUp ? (
                <path d="M6 2L10 6H7V10H5V6H2L6 2Z" fill={trendColor} />
              ) : trendDown ? (
                <path d="M6 10L2 6H5V2H7V6H10L6 10Z" fill={trendColor} />
              ) : (
                <path d="M2 6H10" stroke={trendColor} strokeWidth="2" />
              )}
            </svg>
            <span>{trendUp ? '+' : ''}{trendPercent.toFixed(1)}%</span>
          </div>
        ) : null}
      </div>
    );
  }

  if (config.visualization === 'gauge') {
    // ========== Grafana-style Gauge Implementation ==========
    // Reference: /tmp/grafana-ref/packages/grafana-ui/src/components/Gauge/Gauge.tsx
    //
    // Core design (follows Grafana conventions):
    // 1. Default min=0, max=100 (GAUGE_DEFAULT_MINIMUM, GAUGE_DEFAULT_MAXIMUM)
    // 2. showThresholdMarkers: true (show threshold markers by default)
    // 3. showThresholdLabels: false (hide threshold labels by default)
    // 4. Thresholds displayed as colored bands on the outer arc
    // 5. Value arc inside the threshold markers

    // Detect empty data state
    const gaugeHasNoData = hasNoData || series.length === 0;

    // Extract the latest value from each series (Grafana defaults to "last" / reduceOptions)
    // When no data, create a default empty gauge
    const seriesValues = gaugeHasNoData
      ? [{ name: fallbackDisplayName || fallbackMetricName, value: 0, color: undefined, isEmpty: true }]
      : series.map((s) => {
          const validValues = s.values?.filter((v): v is number => v !== null && v !== undefined) || [];
          return {
            name: s.name,
            value: validValues.length > 0 ? validValues[validValues.length - 1] : 0,
            color: s.color,
            isEmpty: validValues.length === 0,
          };
        });

    // Calculate min/max across all data points in the full time range (to determine Gauge range)
    let allTimeMin = Infinity;
    let allTimeMax = -Infinity;
    series.forEach((s) => {
      const validValues = s.values?.filter((v): v is number => v !== null && v !== undefined) || [];
      validValues.forEach((v) => {
        if (v < allTimeMin) allTimeMin = v;
        if (v > allTimeMax) allTimeMax = v;
      });
    });
    // If no data, use default values
    if (allTimeMin === Infinity) allTimeMin = 0;
    if (allTimeMax === -Infinity) allTimeMax = 100;

    // Read user config; if not configured, dynamically calculate from data
    const configuredMin = config.axis?.yAxisMin ? parseFloat(config.axis.yAxisMin) : NaN;
    const configuredMax = config.axis?.yAxisMax ? parseFloat(config.axis.yAxisMax) : NaN;

    // min: user config > 0 (if all data is positive) > data minimum
    const minValue = !isNaN(configuredMin) ? configuredMin : (allTimeMin >= 0 ? 0 : allTimeMin);
    // max: user config > full time range maximum
    const maxValue = !isNaN(configuredMax) ? configuredMax : allTimeMax;
    const range = maxValue - minValue;

    // Modern gradient threshold config (green->yellow->red)
    // Based on UI/UX Pro Max: Performance vs Target uses Red->Yellow->Green gradient
    const thresholds = [
      { value: 0, color: '#22C55E' },    // Green (excellent)
      { value: 60, color: '#F59E0B' },   // Yellow/Amber (warning)
      { value: 85, color: '#EF4444' },   // Red (critical)
    ];

    // Get threshold color based on value (with gradient interpolation)
    const getThresholdColor = (pct: number) => {
      // Simple threshold color
      for (let i = thresholds.length - 1; i >= 0; i--) {
        if (pct >= thresholds[i].value) {
          return thresholds[i].color;
        }
      }
      return thresholds[0].color;
    };

    // Get gradient ID (for SVG defs)
    const gradientId = `gauge-gradient-${Math.random().toString(36).substr(2, 9)}`;

    // Grid layout calculation (Grafana's calculateGridDimensions)
    const calculateGrid = (count: number) => {
      if (count === 1) return { cols: 1, rows: 1 };
      if (count === 2) return { cols: 2, rows: 1 };
      if (count <= 4) return { cols: 2, rows: 2 };
      if (count <= 6) return { cols: 3, rows: 2 };
      if (count <= 9) return { cols: 3, rows: 3 };
      return { cols: 4, rows: Math.ceil(count / 4) };
    };

    // Single Gauge rendering (modern design style)
    // Based on UI/UX Pro Max: gradient arc, glow effects, modern needle
    const renderGauge = (
      value: number,
      label: string,
      _color: string | undefined,
      _width: number,
      _height: number,
      index: number,
      isEmpty: boolean = false
    ) => {
      // Calculate percentage
      const normalizedValue = range > 0 ? ((value - minValue) / range) * 100 : 0;
      const percentage = isEmpty ? 0 : Math.min(100, Math.max(0, normalizedValue));
      const displayValue = isEmpty ? '—' : formatNumber(value);
      const valueColor = isEmpty ? '#94A3B8' : getThresholdColor(percentage);

      // Gauge size parameters
      const cx = 50;
      const cy = 52;
      const gaugeRadius = 38;                         // Main arc radius
      const gaugeWidth = 6;                           // Arc width (thinner, more modern)
      const trackWidth = 4;                           // Background track width
      const tickRadius = gaugeRadius + 8;             // Tick mark position

      // Unique ID for gradients and filters
      const uid = `gauge-${index}-${gradientId}`;

      // SVG arc helper function
      const percentToCoord = (pct: number, r: number) => {
        // 180-degree arc from left to right
        const angleDeg = 180 - (pct / 100) * 180;
        const angleRad = (angleDeg * Math.PI) / 180;
        return {
          x: cx + r * Math.cos(angleRad),
          y: cy - r * Math.sin(angleRad),
        };
      };

      const createArc = (fromPct: number, toPct: number, r: number) => {
        if (Math.abs(toPct - fromPct) < 0.1) return '';
        const start = percentToCoord(fromPct, r);
        const end = percentToCoord(toPct, r);
        return `M ${start.x} ${start.y} A ${r} ${r} 0 0 1 ${end.x} ${end.y}`;
      };

      // Tick marks (0, 25, 50, 75, 100)
      const tickMarks = [0, 25, 50, 75, 100];

      return (
        <svg viewBox="0 0 100 68" className="w-full h-full" preserveAspectRatio="xMidYMid meet">
          {/* SVG Definitions: gradients and filters */}
          <defs>
            {/* Arc gradient (green -> yellow -> red) */}
            <linearGradient id={`${uid}-arc-gradient`} x1="0%" y1="50%" x2="100%" y2="50%">
              <stop offset="0%" stopColor="#22C55E" />
              <stop offset="50%" stopColor="#F59E0B" />
              <stop offset="100%" stopColor="#EF4444" />
            </linearGradient>

            {/* Glow filter */}
            <filter id={`${uid}-glow`} x="-50%" y="-50%" width="200%" height="200%">
              <feGaussianBlur stdDeviation="2" result="coloredBlur" />
              <feMerge>
                <feMergeNode in="coloredBlur" />
                <feMergeNode in="SourceGraphic" />
              </feMerge>
            </filter>

            {/* Needle shadow */}
            <filter id={`${uid}-needle-shadow`} x="-50%" y="-50%" width="200%" height="200%">
              <feDropShadow dx="0" dy="1" stdDeviation="1" floodColor="#000" floodOpacity="0.3" />
            </filter>
          </defs>

          {/* Background track - dark base */}
          <path
            d={createArc(0, 100, gaugeRadius)}
            fill="none"
            stroke="currentColor"
            className="text-slate-700/30 dark:text-slate-600/40"
            strokeWidth={trackWidth}
            strokeLinecap="round"
          />

          {/* Gradient arc - full color reference band */}
          <path
            d={createArc(0, 100, gaugeRadius)}
            fill="none"
            stroke={`url(#${uid}-arc-gradient)`}
            strokeWidth={gaugeWidth}
            strokeLinecap="round"
            opacity={0.25}
          />

          {/* Tick marks */}
          {tickMarks.map((tick) => {
            const tickStart = percentToCoord(tick, gaugeRadius + 3);
            const tickEnd = percentToCoord(tick, tickRadius);
            const isMain = tick === 0 || tick === 50 || tick === 100;
            return (
              <line
                key={tick}
                x1={tickStart.x}
                y1={tickStart.y}
                x2={tickEnd.x}
                y2={tickEnd.y}
                stroke="currentColor"
                className="text-slate-500/50 dark:text-slate-500/60"
                strokeWidth={isMain ? 1.5 : 0.8}
                strokeLinecap="round"
              />
            );
          })}

          {/* Value arc - current value progress (with glow); hidden when empty */}
          {!isEmpty && percentage >= 0.1 && (
            <path
              d={createArc(0, percentage, gaugeRadius)}
              fill="none"
              stroke={valueColor}
              strokeWidth={gaugeWidth}
              strokeLinecap="round"
              filter={`url(#${uid}-glow)`}
            />
          )}

          {/* Modern needle - smooth animation via transform rotate; reduced opacity when empty */}
          {(() => {
            // Calculate needle rotation angle: from left (180 deg) to right (0 deg)
            const needleAngle = 180 - (percentage / 100) * 180;
            const needleLength = gaugeRadius - 5;

            return (
              <g
                filter={isEmpty ? undefined : `url(#${uid}-needle-shadow)`}
                style={{
                  transformOrigin: `${cx}px ${cy}px`,
                  transform: `rotate(${-needleAngle}deg)`,
                  transition: 'transform 0.3s ease-out',
                  opacity: isEmpty ? 0.3 : 1,
                }}
              >
                {/* Needle body - points right horizontally, rotated via transform */}
                <path
                  d={`M ${cx + needleLength} ${cy} L ${cx + 4} ${cy - 2.5} L ${cx + 4} ${cy + 2.5} Z`}
                  fill={valueColor}
                />
                {/* Center cap */}
                <circle cx={cx} cy={cy} r={5} fill={valueColor} />
                <circle cx={cx} cy={cy} r={3} fill="currentColor" className="text-slate-900 dark:text-slate-800" />
                <circle cx={cx} cy={cy} r={1.5} fill={valueColor} opacity={0.8} />
              </g>
            );
          })()}

          {/* Value display - larger and more prominent */}
          <text
            x={cx}
            y={cy - 12}
            textAnchor="middle"
            fill={valueColor}
            style={{
              fontSize: isEmpty ? '10px' : '12px',
              fontWeight: 700,
              fontFamily: 'ui-monospace, SFMono-Regular, "SF Mono", Menlo, monospace',
              filter: isEmpty ? 'none' : `drop-shadow(0 0 4px ${valueColor}40)`,
              opacity: isEmpty ? 0.5 : 1,
            }}
          >
            {displayValue}
          </text>

          {/* Label */}
          <text
            x={cx}
            y={cy + 12}
            textAnchor="middle"
            fill="currentColor"
            className="text-slate-400 dark:text-slate-500"
            style={{ fontSize: '5px', fontWeight: 500 }}
          >
            {isEmpty ? t('common.noData') : (label.length > 25 ? label.slice(0, 22) + '...' : label)}
          </text>

          {/* Min/Max labels - clearer positioning */}
          <text
            x={8}
            y={cy + 5}
            textAnchor="start"
            fill="currentColor"
            className="text-slate-500 dark:text-slate-600"
            style={{ fontSize: '4px', fontWeight: 500 }}
          >
            {formatNumber(minValue)}
          </text>
          <text
            x={92}
            y={cy + 5}
            textAnchor="end"
            fill="currentColor"
            className="text-slate-500 dark:text-slate-600"
            style={{ fontSize: '4px', fontWeight: 500 }}
          >
            {formatNumber(maxValue)}
          </text>
        </svg>
      );
    };

    const grid = calculateGrid(seriesValues.length);

    return (
      <div
        className="h-full w-full grid gap-1 p-1"
        style={{
          gridTemplateColumns: `repeat(${grid.cols}, 1fr)`,
          gridTemplateRows: `repeat(${grid.rows}, 1fr)`,
        }}
      >
        {seriesValues.slice(0, 12).map((sv, idx) => (
          <div key={sv.name} className="flex items-center justify-center min-h-0 min-w-0">
            {renderGauge(sv.value, sv.name, sv.color, 100, 80, idx, sv.isEmpty)}
          </div>
        ))}
        {seriesValues.length > 12 && (
          <div className="flex items-center justify-center text-xs text-slate-400 col-span-full">
            +{seriesValues.length - 12} more
          </div>
        )}
      </div>
    );
  }

  if (config.visualization === 'table') {
    // ========== Modern Table Design ==========
    // Based on UI/UX Pro Max: Zebra stripes, hover effects, color-coded values, sparkline
    const tableData = series.map((s, i) => {
      const validValues = s.values.filter((v): v is number => v !== null && v !== undefined);
      const lastValue = validValues.length > 0 ? validValues[validValues.length - 1] : 0;
      const prevValue = validValues.length > 1 ? validValues[validValues.length - 2] : lastValue;
      const trend = lastValue - prevValue;
      const trendPct = prevValue !== 0 ? (trend / prevValue) * 100 : 0;
      const min = validValues.length > 0 ? Math.min(...validValues) : 0;
      const max = validValues.length > 0 ? Math.max(...validValues) : 0;
      const avg = validValues.length > 0 ? validValues.reduce((a, b) => a + b, 0) / validValues.length : 0;
      return { series: s, index: i, lastValue, trend, trendPct, min, max, avg, sparkline: validValues.slice(-12) };
    });

    // Find max value for progress bar
    const maxValue = Math.max(...tableData.map(d => d.lastValue), 1);

    return (
      <div className="h-full overflow-auto scrollbar-thin scrollbar-thumb-slate-300 dark:scrollbar-thumb-slate-600">
        <table className="w-full text-sm border-collapse">
          <thead className="bg-slate-50/80 dark:bg-slate-800/80 backdrop-blur-sm sticky top-0 z-10">
            <tr>
              <th className="px-4 py-3 text-left text-xs font-semibold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
                Series
              </th>
              <th className="px-4 py-3 text-right text-xs font-semibold text-slate-500 dark:text-slate-400 uppercase tracking-wider w-24">
                Last
              </th>
              <th className="px-4 py-3 text-center text-xs font-semibold text-slate-500 dark:text-slate-400 uppercase tracking-wider w-20">
                Trend
              </th>
              <th className="px-4 py-3 text-right text-xs font-semibold text-slate-500 dark:text-slate-400 uppercase tracking-wider w-20">
                Min
              </th>
              <th className="px-4 py-3 text-right text-xs font-semibold text-slate-500 dark:text-slate-400 uppercase tracking-wider w-20">
                Max
              </th>
              <th className="px-4 py-3 text-center text-xs font-semibold text-slate-500 dark:text-slate-400 uppercase tracking-wider w-24">
                Spark
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100 dark:divide-slate-700/50">
            {tableData.map((row, i) => {
              const trendColor = row.trend > 0 ? '#22C55E' : row.trend < 0 ? '#EF4444' : '#6B7280';
              const progressWidth = (row.lastValue / maxValue) * 100;

              return (
                <tr
                  key={row.series.name}
                  className={`
                    transition-colors duration-150 cursor-pointer
                    ${i % 2 === 0 ? 'bg-white dark:bg-slate-900' : 'bg-slate-50/50 dark:bg-slate-800/30'}
                    hover:bg-blue-50/50 dark:hover:bg-blue-900/20
                  `}
                >
                  {/* Series Name with color indicator */}
                  <td className="px-4 py-3">
                    <div className="flex items-center gap-2">
                      <span
                        className="w-3 h-3 rounded-full flex-shrink-0"
                        style={{ backgroundColor: row.series.color || SERIES_COLORS[row.index % SERIES_COLORS.length] }}
                      />
                      <span className="text-slate-700 dark:text-slate-200 font-medium truncate">
                        {row.series.name}
                      </span>
                    </div>
                    {/* Progress bar */}
                    <div className="mt-1.5 h-1 bg-slate-200 dark:bg-slate-700 rounded-full overflow-hidden">
                      <div
                        className="h-full rounded-full transition-all duration-300"
                        style={{
                          width: `${progressWidth}%`,
                          backgroundColor: row.series.color || SERIES_COLORS[row.index % SERIES_COLORS.length],
                          opacity: 0.7,
                        }}
                      />
                    </div>
                  </td>

                  {/* Last Value */}
                  <td className="px-4 py-3 text-right">
                    <span
                      className="font-mono font-semibold text-slate-800 dark:text-slate-100"
                      style={{ color: row.series.color || undefined }}
                    >
                      {formatNumber(row.lastValue)}
                    </span>
                  </td>

                  {/* Trend */}
                  <td className="px-4 py-3 text-center">
                    {Math.abs(row.trendPct) >= 0.01 ? (
                      <span
                        className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded text-xs font-medium"
                        style={{
                          backgroundColor: row.trend > 0 ? 'rgba(34,197,94,0.1)' : row.trend < 0 ? 'rgba(239,68,68,0.1)' : 'transparent',
                          color: trendColor,
                        }}
                      >
                        {row.trend > 0 ? '↑' : row.trend < 0 ? '↓' : '—'}
                        {Math.abs(row.trendPct).toFixed(1)}%
                      </span>
                    ) : (
                      <span className="text-slate-400">—</span>
                    )}
                  </td>

                  {/* Min */}
                  <td className="px-4 py-3 text-right font-mono text-xs text-slate-500 dark:text-slate-400">
                    {formatNumber(row.min)}
                  </td>

                  {/* Max */}
                  <td className="px-4 py-3 text-right font-mono text-xs text-slate-500 dark:text-slate-400">
                    {formatNumber(row.max)}
                  </td>

                  {/* Sparkline */}
                  <td className="px-4 py-3">
                    {row.sparkline.length > 2 && (
                      <svg viewBox="0 0 48 16" className="w-12 h-4 mx-auto">
                        {(() => {
                          const min = Math.min(...row.sparkline);
                          const max = Math.max(...row.sparkline);
                          const range = max - min || 1;
                          const points = row.sparkline.map((v, idx) => {
                            const x = (idx / (row.sparkline.length - 1)) * 48;
                            const y = 14 - ((v - min) / range) * 12;
                            return `${x},${y}`;
                          }).join(' ');
                          return (
                            <polyline
                              points={points}
                              fill="none"
                              stroke={row.series.color || SERIES_COLORS[row.index % SERIES_COLORS.length]}
                              strokeWidth="1.5"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                            />
                          );
                        })()}
                      </svg>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    );
  }

  if (config.visualization === 'pie') {
    // ========== Premium Donut Chart Design ==========
    // Based on UI/UX Pro Max: Glassmorphism + Soft UI Evolution
    // - Full-size fill panel
    // - Gradient colors + glow effects
    // - Modern elegant visual hierarchy
    const seriesValues = series.map((s) => s.values.filter((v) => v !== null).pop() ?? 0);
    const total = seriesValues.reduce((sum, v) => sum + v, 0);

    // Handle empty data
    if (total === 0 || series.length === 0) {
      return (
        <div className="h-full flex items-center justify-center text-slate-500">
          {t('common.noData')}
        </div>
      );
    }

    // Filter and sort by value (largest first)
    const nonZeroSeries = series
      .map((s, i) => ({ series: s, value: seriesValues[i], index: i }))
      .filter((item) => item.value > 0)
      .sort((a, b) => b.value - a.value);

    // Premium color palette - more vibrant gradient colors
    const PREMIUM_COLORS = [
      { main: '#6366F1', glow: '#818CF8' }, // Indigo
      { main: '#22C55E', glow: '#4ADE80' }, // Green
      { main: '#F59E0B', glow: '#FBBF24' }, // Amber
      { main: '#EF4444', glow: '#F87171' }, // Red
      { main: '#8B5CF6', glow: '#A78BFA' }, // Violet
      { main: '#06B6D4', glow: '#22D3EE' }, // Cyan
      { main: '#EC4899', glow: '#F472B6' }, // Pink
      { main: '#84CC16', glow: '#A3E635' }, // Lime
    ];

    const getColor = (idx: number) => {
      const customColor = nonZeroSeries[idx]?.series.color;
      if (customColor) {
        return { main: customColor, glow: customColor };
      }
      return PREMIUM_COLORS[idx % PREMIUM_COLORS.length];
    };

    // Use full ring for single slice
    const isSingleSlice = nonZeroSeries.length === 1;

    // SVG parameters - larger viewBox to accommodate glow effects
    const cx = 60;
    const cy = 60;
    const outerRadius = 52;
    const innerRadius = 32;

    // Create donut slice path
    const createDonutSlice = (startAngle: number, endAngle: number, outerR: number, innerR: number) => {
      const startRad = ((startAngle - 90) * Math.PI) / 180;
      const endRad = ((endAngle - 90) * Math.PI) / 180;

      const x1 = cx + outerR * Math.cos(startRad);
      const y1 = cy + outerR * Math.sin(startRad);
      const x2 = cx + outerR * Math.cos(endRad);
      const y2 = cy + outerR * Math.sin(endRad);

      const x3 = cx + innerR * Math.cos(endRad);
      const y3 = cy + innerR * Math.sin(endRad);
      const x4 = cx + innerR * Math.cos(startRad);
      const y4 = cy + innerR * Math.sin(startRad);

      const largeArc = endAngle - startAngle > 180 ? 1 : 0;

      return `M ${x1} ${y1} A ${outerR} ${outerR} 0 ${largeArc} 1 ${x2} ${y2} L ${x3} ${y3} A ${innerR} ${innerR} 0 ${largeArc} 0 ${x4} ${y4} Z`;
    };

    // Gap angle
    const gapAngle = nonZeroSeries.length > 1 ? 2 : 0;

    return (
      <div className="h-full w-full flex items-center justify-center p-2 overflow-hidden">
        {/* CSS Grid for perfect centering and responsive layout - always show legend */}
        <div
          className="grid items-center justify-items-center gap-4 w-full h-full"
          style={{
            gridTemplateColumns: '1fr auto',
            maxWidth: '100%',
          }}
        >
          {/* Donut Chart - fills available space */}
          <div
            className="flex items-center justify-center w-full h-full"
            style={{ minWidth: 0, minHeight: 0 }}
          >
            <svg
              viewBox="0 0 120 120"
              className="w-full h-full"
              style={{ maxWidth: '280px', maxHeight: '280px' }}
              preserveAspectRatio="xMidYMid meet"
            >
              <defs>
                {/* Create gradient and glow for each slice */}
                {nonZeroSeries.map((_, idx) => {
                  const colors = getColor(idx);
                  return (
                    <React.Fragment key={`defs-${idx}`}>
                      {/* Linear gradient */}
                      <linearGradient id={`pie-gradient-${idx}`} x1="0%" y1="0%" x2="100%" y2="100%">
                        <stop offset="0%" stopColor={colors.glow} />
                        <stop offset="100%" stopColor={colors.main} />
                      </linearGradient>
                      {/* Glow filter */}
                      <filter id={`pie-glow-${idx}`} x="-50%" y="-50%" width="200%" height="200%">
                        <feGaussianBlur stdDeviation="2" result="blur" />
                        <feFlood floodColor={colors.glow} floodOpacity="0.4" />
                        <feComposite in2="blur" operator="in" />
                        <feMerge>
                          <feMergeNode />
                          <feMergeNode in="SourceGraphic" />
                        </feMerge>
                      </filter>
                    </React.Fragment>
                  );
                })}

                {/* Inner circle shadow */}
                <filter id="pie-inner-shadow" x="-50%" y="-50%" width="200%" height="200%">
                  <feDropShadow dx="0" dy="2" stdDeviation="4" floodColor="#000" floodOpacity="0.15" />
                </filter>

                {/* Background blur effect */}
                <filter id="pie-bg-blur" x="-50%" y="-50%" width="200%" height="200%">
                  <feGaussianBlur stdDeviation="1" />
                </filter>
              </defs>

              {/* Outer glow background ring */}
              <circle
                cx={cx}
                cy={cy}
                r={(outerRadius + innerRadius) / 2}
                fill="none"
                stroke="currentColor"
                className="text-slate-200/50 dark:text-slate-700/30"
                strokeWidth={outerRadius - innerRadius + 4}
                filter="url(#pie-bg-blur)"
              />

              {/* Donut slices */}
              {isSingleSlice ? (
                // Single slice: full ring
                <circle
                  cx={cx}
                  cy={cy}
                  r={(outerRadius + innerRadius) / 2}
                  fill="none"
                  stroke={`url(#pie-gradient-0)`}
                  strokeWidth={outerRadius - innerRadius}
                  className="cursor-pointer transition-all duration-300"
                  filter="url(#pie-glow-0)"
                  style={{
                    strokeLinecap: 'round',
                  }}
                />
              ) : (
                // Multiple slices
                (() => {
                  let startAngle = 0;
                  const totalGapAngle = gapAngle * nonZeroSeries.length;
                  const availableAngle = 360 - totalGapAngle;

                  return nonZeroSeries.map((item, idx) => {
                    const proportion = item.value / total;
                    const sliceAngle = proportion * availableAngle;

                    if (sliceAngle < 1) {
                      startAngle += sliceAngle + gapAngle;
                      return null;
                    }

                    const endAngle = startAngle + sliceAngle;
                    const path = createDonutSlice(startAngle, endAngle, outerRadius, innerRadius);

                    const result = (
                      <path
                        key={item.index}
                        d={path}
                        fill={`url(#pie-gradient-${idx})`}
                        className="cursor-pointer transition-all duration-300 hover:opacity-90"
                        filter={`url(#pie-glow-${idx})`}
                        style={{ transformOrigin: `${cx}px ${cy}px` }}
                      />
                    );
                    startAngle = endAngle + gapAngle;
                    return result;
                  });
                })()
              )}

              {/* Center circle - Glassmorphism effect */}
              <circle
                cx={cx}
                cy={cy}
                r={innerRadius - 2}
                className="fill-white/80 dark:fill-slate-900/80"
                filter="url(#pie-inner-shadow)"
              />

              {/* Center content */}
              <g>
                {/* Total value - large font */}
                <text
                  x={cx}
                  y={cy - 3}
                  textAnchor="middle"
                  dominantBaseline="middle"
                  fill="currentColor"
                  className="text-slate-800 dark:text-slate-100"
                  style={{
                    fontSize: '14px',
                    fontWeight: 700,
                    fontFamily: 'ui-monospace, SFMono-Regular, "SF Mono", Menlo, monospace',
                  }}
                >
                  {formatNumber(total)}
                </text>
                {/* TOTAL label */}
                <text
                  x={cx}
                  y={cy + 10}
                  textAnchor="middle"
                  dominantBaseline="middle"
                  fill="currentColor"
                  className="text-slate-400 dark:text-slate-500"
                  style={{ fontSize: '6px', fontWeight: 600, letterSpacing: '1px' }}
                >
                  TOTAL
                </text>
              </g>
            </svg>
          </div>

          {/* Legend - right side (always visible) */}
          <div
            className="flex flex-col gap-2 py-2 overflow-y-auto"
            style={{ maxHeight: '200px', minWidth: '120px', maxWidth: '180px' }}
          >
            {nonZeroSeries.slice(0, 8).map((item, idx) => {
              const pct = ((item.value / total) * 100).toFixed(1);
              const colors = getColor(idx);
              return (
                <div
                  key={item.index}
                  className="flex items-center gap-2.5 px-2 py-1.5 rounded-lg cursor-pointer transition-all duration-200 hover:bg-ink-100/80 dark:hover:bg-ink-800/50"
                >
                  {/* Color indicator - circle with glow */}
                  <span
                    className="w-3 h-3 rounded-full flex-shrink-0"
                    style={{
                      background: `linear-gradient(135deg, ${colors.glow}, ${colors.main})`,
                      boxShadow: `0 0 6px ${colors.glow}60`,
                    }}
                  />
                  {/* Content */}
                  <div className="flex-1 min-w-0">
                    <div
                      className="text-sm text-ink-700 dark:text-ink-200 truncate font-medium"
                      title={item.series.name}
                    >
                      {item.series.name}
                    </div>
                    <div className="text-xs text-ink-500 dark:text-ink-400 tabular-nums">
                      {formatNumber(item.value)} · {pct}%
                    </div>
                  </div>
                </div>
              );
            })}
            {nonZeroSeries.length > 8 && (
              <div className="text-xs text-ink-400 dark:text-ink-500 px-2 py-1">
                +{nonZeroSeries.length - 8} more
              </div>
            )}
          </div>
        </div>
      </div>
    );
  }

  // For timeseries/line/bar charts, show "No data" when empty
  if (hasNoData) {
    return (
      <div className="h-full flex items-center justify-center text-slate-400 dark:text-slate-500">
        <div className="text-center">
          <svg className="w-12 h-12 mx-auto mb-2 opacity-30" fill="none" viewBox="0 0 24 24" stroke="currentColor">
            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={1.5} d="M9 19v-6a2 2 0 00-2-2H5a2 2 0 00-2 2v6a2 2 0 002 2h2a2 2 0 002-2zm0 0V9a2 2 0 012-2h2a2 2 0 012 2v10m-6 0a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v14a2 2 0 01-2 2h-2a2 2 0 01-2-2z" />
          </svg>
          <span className="text-sm">{t('common.noData')}</span>
        </div>
      </div>
    );
  }

  return (
    <UPlotChart
      timestamps={timestamps}
      series={series}
      type={chartType}
      lineWidth={config.lineWidth}
      fillOpacity={config.fillOpacity}
      gradientFill={config.gradientFill}
      pointSize={config.pointSize}
      showLegend={config.legendVisible}
      legendPosition={config.legendPosition}
      legendMode={config.legendMode}
      legendValues={config.legendValues}
      showTooltip={config.tooltipMode !== 'hidden'}
      height="auto"
      className="h-full"
      onZoom={onZoom}
      axisConfig={config.axis}
    />
  );
}
