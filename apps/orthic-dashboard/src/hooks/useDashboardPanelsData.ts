/**
 * useDashboardPanelsData - Hook for fetching dashboard panel data
 *
 * Fetches metrics data using batch API and returns data in a format
 * compatible with UPlotChartWrapper component.
 *
 * Supports merging global filters (provider, model, status) with panel-specific filters.
 */

import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import {
  metricsApi,
  type MetricsQuery,
  type BatchMetricsQueryResponse,
  type Aggregation,
} from '@/api/metrics';
import type { YAxisUnit } from '@/types/metricsExplorer';
import {
  timeRangeValueToDateRange,
  getBucketSizeFromTimeRange,
  type TimeRangeValue,
} from '@/components/TimeRangePicker';
import type { Panel, PanelQuery } from '@/types/dashboard';
import type { Query, PanelConfig, BatchQueryResults } from '@/types/metricsExplorer';

/**
 * Result for a single panel with data in UPlotChartWrapper format
 */
export interface DashboardPanelData {
  /** Queries converted to metricsExplorer format */
  queries: Query[];
  /** Batch results compatible with UPlotChartWrapper */
  batchResults: BatchQueryResults | undefined;
  /** Panel config for chart rendering */
  config: PanelConfig;
  /** Loading state */
  isLoading: boolean;
  /** Error state */
  error: Error | null;
}

/**
 * Convert PanelQuery to metricsExplorer Query format
 */
function convertToExplorerQuery(panelQuery: PanelQuery, index: number): Query {
  const refId = String.fromCharCode(65 + index); // A, B, C, ...

  // Convert filters to FilterRow format
  const filters = panelQuery.filters
    ? Object.entries(panelQuery.filters).map(([label, value], idx) => ({
        id: `filter-${idx}`,
        label,
        operator: '=' as const,
        value: Array.isArray(value) ? value.join('|') : value,
      }))
    : [];

  return {
    id: panelQuery.id,
    refId,
    mode: 'builder' as const,
    metric: panelQuery.metric,
    groupBy: panelQuery.groupBy || [],
    filters,
    operations: [],
    promql: '',
    legendFormat: panelQuery.legend || '',
    visible: true,
    collapsed: false,
    minInterval: 'auto',
    queryType: 'range' as const,
  };
}

/**
 * Convert Panel to PanelConfig for chart rendering
 */
function convertToPanelConfig(panel: Panel): PanelConfig {
  // Map panel type to visualization type
  let visualization: PanelConfig['visualization'] = 'line';
  let legendVisible = true;
  let legendPosition: 'bottom' | 'right' = 'bottom';
  let legendMode: 'list' | 'table' = 'list';
  let legendValues = { min: false, max: false, avg: false, current: true, total: false };
  let fillOpacity = 10;
  let lineWidth = 2;
  let pointSize = 0;
  let yAxisLabel = '';
  let yAxisUnit: YAxisUnit = 'none';

  if (panel.type === 'timeseries') {
    const tsOptions = panel.options as { type: 'timeseries'; options: any };
    // Area chart is now 'line' with fill opacity - no separate 'area' type
    if (tsOptions.options?.style === 'bars') visualization = 'bar';
    else visualization = 'line';

    // Extract legend config from options
    if (tsOptions.options) {
      legendVisible = tsOptions.options.showLegend ?? true;
      legendPosition = tsOptions.options.legendPosition ?? 'bottom';
      legendMode = tsOptions.options.legendMode ?? 'list';
      if (tsOptions.options.legendValues) {
        legendValues = {
          min: tsOptions.options.legendValues.min ?? false,
          max: tsOptions.options.legendValues.max ?? false,
          avg: tsOptions.options.legendValues.avg ?? false,
          current: tsOptions.options.legendValues.current ?? false,
          total: tsOptions.options.legendValues.total ?? false,
        };
      }
      fillOpacity = Math.round((tsOptions.options.fill ?? 0.1) * 100);
      lineWidth = tsOptions.options.lineWidth ?? 2;
      pointSize = tsOptions.options.pointSize ?? 0;
      yAxisLabel = tsOptions.options.yAxisLabel ?? '';
      yAxisUnit = (tsOptions.options.yAxisUnit ?? 'none') as YAxisUnit;
    }
  } else if (panel.type === 'stat') {
    visualization = 'stat';
  } else if (panel.type === 'gauge') {
    visualization = 'gauge';
  } else if (panel.type === 'pie') {
    visualization = 'pie';
    const pieOptions = panel.options as { type: 'pie'; options: any };
    if (pieOptions.options) {
      legendVisible = pieOptions.options.showLegend ?? true;
      legendPosition = pieOptions.options.legendPosition ?? 'bottom';
      legendMode = pieOptions.options.legendMode ?? 'list';
      if (pieOptions.options.legendValues) {
        legendValues = {
          min: pieOptions.options.legendValues.min ?? false,
          max: pieOptions.options.legendValues.max ?? false,
          avg: pieOptions.options.legendValues.avg ?? false,
          current: pieOptions.options.legendValues.current ?? false,
          total: pieOptions.options.legendValues.total ?? false,
        };
      }
    }
  } else if (panel.type === 'table') {
    visualization = 'table';
    const tableOptions = panel.options as { type: 'table'; options: any };
    if (tableOptions.options) {
      legendVisible = tableOptions.options.showLegend ?? true;
      legendPosition = tableOptions.options.legendPosition ?? 'bottom';
      legendMode = tableOptions.options.legendMode ?? 'list';
      if (tableOptions.options.legendValues) {
        legendValues = {
          min: tableOptions.options.legendValues.min ?? false,
          max: tableOptions.options.legendValues.max ?? false,
          avg: tableOptions.options.legendValues.avg ?? false,
          current: tableOptions.options.legendValues.current ?? false,
          total: tableOptions.options.legendValues.total ?? false,
        };
      }
    }
  }

  return {
    title: panel.title,
    description: panel.description || '',
    queries: (panel.queries || []).map(convertToExplorerQuery),
    visualization,
    legendVisible,
    legendPosition,
    legendMode,
    legendValues,
    tooltipMode: 'all',
    fillOpacity,
    lineWidth,
    pointSize,
    gradientFill: true,
    axis: {
      showX: true,
      showY: true,
      yAxisLabel,
      yAxisUnit,
      yAxisMin: '',
      yAxisMax: '',
      yAxisDecimals: 'auto',
      yAxisScale: 'linear',
    },
  };
}

/**
 * Global filters type (subset of what DashboardFilterContext provides)
 */
export interface GlobalMetricsFilters {
  provider?: string | string[];
  model?: string | string[];
  status?: string;
  route_id?: string | string[];
  api_key_id?: string | string[];
}

/**
 * Merge panel-specific filters with global filters
 * Panel filters take precedence over global filters for the same label
 */
function mergeFilters(
  panelFilters?: Record<string, string | string[]>,
  globalFilters?: GlobalMetricsFilters
): Record<string, string | string[]> | undefined {
  const merged: Record<string, string | string[]> = {};

  // Add global filters first (lower precedence)
  if (globalFilters) {
    if (globalFilters.provider) merged.provider = globalFilters.provider;
    if (globalFilters.model) merged.model = globalFilters.model;
    if (globalFilters.status) merged.status = globalFilters.status;
    if (globalFilters.route_id) merged.route_id = globalFilters.route_id;
    if (globalFilters.api_key_id) merged.api_key_id = globalFilters.api_key_id;
  }

  // Add panel filters (higher precedence, overwrites global)
  if (panelFilters) {
    Object.entries(panelFilters).forEach(([key, value]) => {
      merged[key] = value;
    });
  }

  return Object.keys(merged).length > 0 ? merged : undefined;
}

/**
 * Hook for fetching data for multiple dashboard panels
 *
 * @param panels - Array of panels to fetch data for
 * @param timeRangeValue - Time range for queries
 * @param refreshInterval - Optional refresh interval in seconds
 * @param globalFilters - Optional global filters to apply to all queries
 */
export function useDashboardPanelsData(
  panels: Panel[],
  timeRangeValue: TimeRangeValue,
  refreshInterval?: number,
  globalFilters?: GlobalMetricsFilters
): Map<string, DashboardPanelData> {
  // Get time range and bucket size
  const timeRange = useMemo(() => timeRangeValueToDateRange(timeRangeValue), [timeRangeValue]);
  const step = useMemo(() => getBucketSizeFromTimeRange(timeRangeValue), [timeRangeValue]);

  // Build batch query request with merged filters
  const batchRequest = useMemo(() => {
    const queries: { id: string; query: MetricsQuery }[] = [];

    panels.forEach((panel) => {
      if (!panel.queries || panel.queries.length === 0) return;

      panel.queries.forEach((pq) => {
        // Merge global filters with panel-specific filters
        const mergedFilters = mergeFilters(pq.filters, globalFilters);

        queries.push({
          id: `${panel.id}__${pq.id}`,
          query: {
            metric: pq.metric,
            aggregation: pq.aggregation as Aggregation,
            group_by: pq.groupBy,
            filters: mergedFilters,
            time_range: {
              start: timeRange.start_date,
              end: timeRange.end_date,
            },
            step,
          },
        });
      });
    });

    return { queries };
  }, [panels, timeRange, step, globalFilters]);

  // Execute batch query
  const queryResult = useQuery({
    queryKey: ['dashboard-panels-data', panels.map((p) => p.id), timeRange, step, globalFilters],
    queryFn: async (): Promise<BatchMetricsQueryResponse> => {
      if (batchRequest.queries.length === 0) {
        return { results: [], meta: { total_queries: 0, successful: 0, failed: 0, total_duration_ms: 0 } };
      }
      return metricsApi.batchQuery(batchRequest);
    },
    enabled: batchRequest.queries.length > 0,
    refetchInterval: refreshInterval ? refreshInterval * 1000 : undefined,
    staleTime: 30_000,
  });

  // Convert batch response to per-panel data
  return useMemo(() => {
    const dataMap = new Map<string, DashboardPanelData>();

    for (const panel of panels) {
      const queries = (panel.queries || []).map(convertToExplorerQuery);
      const config = convertToPanelConfig(panel);

      // Extract results for this panel's queries
      const panelResults = queryResult.data?.results.filter((r) =>
        r.id.startsWith(`${panel.id}__`)
      ) || [];

      // Convert to BatchQueryResults format expected by UPlotChartWrapper
      const batchResults: BatchQueryResults | undefined = queryResult.data
        ? {
            results: panelResults.map((r) => ({
              id: r.id.replace(`${panel.id}__`, ''), // Remove panel prefix
              response: r.response
                ? {
                    series: r.response.series ?? undefined,
                    result: r.response.result ?? undefined,
                  }
                : undefined,
              error: r.error ?? undefined,
            })),
          }
        : undefined;

      dataMap.set(panel.id, {
        queries,
        batchResults,
        config,
        isLoading: queryResult.isLoading,
        error: queryResult.error,
      });
    }

    return dataMap;
  }, [panels, queryResult.data, queryResult.isLoading, queryResult.error]);
}
