/**
 * usePanelData - Hook for fetching panel data
 *
 * Fetches metrics data for dashboard panels based on their queries.
 */

import { useQuery } from '@tanstack/react-query';
import { metricsApi, lastNTimeRange } from '@/api/metrics';
import type { Panel, PanelQuery, TimeRangePreset } from '@/types/dashboard';

/**
 * Time series data point (timestamp, value pair)
 */
export interface TimeSeriesDataPoint {
  timestamp: number;
  value: number;
}

export interface PanelDataResult {
  data: TimeSeriesDataPoint[][];
  isLoading: boolean;
  isError: boolean;
  error: Error | null;
  refetch: () => void;
}

/**
 * Convert time range preset to start/end dates
 */
function presetToTimeRange(preset: TimeRangePreset): { start: string; end: string } {
  switch (preset) {
    case '15m':
      return lastNTimeRange(15, 'm');
    case '30m':
      return lastNTimeRange(30, 'm');
    case '1h':
      return lastNTimeRange(1, 'h');
    case '3h':
      return lastNTimeRange(3, 'h');
    case '6h':
      return lastNTimeRange(6, 'h');
    case '12h':
      return lastNTimeRange(12, 'h');
    case '24h':
      return lastNTimeRange(24, 'h');
    case '2d':
      return lastNTimeRange(2, 'd');
    case '7d':
      return lastNTimeRange(7, 'd');
    case '30d':
      return lastNTimeRange(30, 'd');
    default:
      return lastNTimeRange(1, 'h');
  }
}

/**
 * Calculate step based on time range for reasonable data density
 */
function calculateStep(preset: TimeRangePreset): string {
  switch (preset) {
    case '15m':
    case '30m':
      return '1m';
    case '1h':
    case '3h':
      return '1m';
    case '6h':
    case '12h':
      return '5m';
    case '24h':
    case '2d':
      return '15m';
    case '7d':
      return '1h';
    case '30d':
      return '6h';
    default:
      return '5m';
  }
}

/**
 * Hook for fetching data for a single panel
 */
export function usePanelData(
  panel: Panel | null,
  timePreset: TimeRangePreset = '1h',
  refreshInterval?: number
): PanelDataResult {
  const timeRange = presetToTimeRange(timePreset);
  const step = calculateStep(timePreset);

  const queryResult = useQuery({
    queryKey: ['panel-data', panel?.id, panel?.queries, timeRange, step],
    queryFn: async () => {
      if (!panel || !panel.queries || panel.queries.length === 0) {
        return [];
      }

      // Fetch data for each query
      const results = await Promise.all(
        panel.queries.map(async (query: PanelQuery) => {
          try {
            const response = await metricsApi.queryRange({
              metric: query.metric,
              aggregation: query.aggregation,
              filters: query.filters,
              group_by: query.groupBy,
              time_range: timeRange,
              step,
            });

            // Convert response to TimeSeriesDataPoint array
            if (response.series && response.series.length > 0) {
              return response.series[0].values.map(([timestamp, value]) => ({
                timestamp,
                value,
              }));
            }

            return [];
          } catch (error) {
            console.warn(`Failed to fetch data for query ${query.id}:`, error);
            return [];
          }
        })
      );

      return results;
    },
    enabled: !!panel && !!panel.queries && panel.queries.length > 0,
    refetchInterval: refreshInterval ? refreshInterval * 1000 : undefined,
    staleTime: 30_000,
  });

  return {
    data: queryResult.data || [],
    isLoading: queryResult.isLoading,
    isError: queryResult.isError,
    error: queryResult.error,
    refetch: queryResult.refetch,
  };
}

/**
 * Hook for fetching data for multiple panels (batch)
 */
export function usePanelsData(
  panels: Panel[],
  timePreset: TimeRangePreset = '1h',
  refreshInterval?: number
): Map<string, PanelDataResult> {
  const timeRange = presetToTimeRange(timePreset);
  const step = calculateStep(timePreset);

  // Create a batch query for all panels
  const queryResult = useQuery({
    queryKey: ['panels-data', panels.map((p) => p.id), timeRange, step],
    queryFn: async () => {
      const results = new Map<string, TimeSeriesDataPoint[][]>();

      // Process panels in parallel
      await Promise.all(
        panels.map(async (panel) => {
          if (!panel.queries || panel.queries.length === 0) {
            results.set(panel.id, []);
            return;
          }

          const queryResults = await Promise.all(
            panel.queries.map(async (query: PanelQuery) => {
              try {
                const response = await metricsApi.queryRange({
                  metric: query.metric,
                  aggregation: query.aggregation,
                  filters: query.filters,
                  group_by: query.groupBy,
                  time_range: timeRange,
                  step,
                });

                if (response.series && response.series.length > 0) {
                  return response.series[0].values.map(([timestamp, value]) => ({
                    timestamp,
                    value,
                  }));
                }

                return [];
              } catch (error) {
                console.warn(`Failed to fetch data for panel ${panel.id}, query ${query.id}:`, error);
                return [];
              }
            })
          );

          results.set(panel.id, queryResults);
        })
      );

      return results;
    },
    enabled: panels.length > 0,
    refetchInterval: refreshInterval ? refreshInterval * 1000 : undefined,
    staleTime: 30_000,
  });

  // Convert to Map of PanelDataResult
  const dataMap = new Map<string, PanelDataResult>();

  for (const panel of panels) {
    const panelData = queryResult.data?.get(panel.id) || [];
    dataMap.set(panel.id, {
      data: panelData,
      isLoading: queryResult.isLoading,
      isError: queryResult.isError,
      error: queryResult.error,
      refetch: queryResult.refetch,
    });
  }

  return dataMap;
}
