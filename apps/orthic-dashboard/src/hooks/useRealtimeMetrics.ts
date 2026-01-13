/**
 * Realtime Metrics Hooks - VictoriaMetrics Integration
 *
 * These hooks query VictoriaMetrics via the orthic-console proxy API.
 * Falls back to empty data if VictoriaMetrics is not available.
 *
 * See: docs/design/metrics-dashboard-v2.md
 */

import { useQuery, UseQueryOptions } from '@tanstack/react-query';
import {
  metricsApi,
  MetricsOverview,
  MetricsQueryParams,
  METRICS,
  LABELS,
  lastNTimeRange,
} from '@/api/metrics';

/**
 * Default/empty metrics overview (used when VM is not available)
 */
const EMPTY_OVERVIEW: MetricsOverview = {
  qps: 0,
  success_rate: 100,
  p50_latency_ms: 0,
  p99_latency_ms: 0,
  active_connections: 0,
  streaming_connections: 0,
  error_count: 0,
  total_requests: 0,
  successful_requests: 0,
  failed_requests: 0,
  total_input_tokens: 0,
  total_output_tokens: 0,
  total_tokens: 0,
  total_cost: 0,
  total_cost_formatted: '$0.00',
  avg_latency_ms: null,
};

/**
 * Parse time range from query params
 */
function getTimeRange(params?: MetricsQueryParams) {
  if (params?.start_date && params?.end_date) {
    return { start: params.start_date, end: params.end_date };
  }
  // Default to last 1 hour
  return lastNTimeRange(1, 'h');
}

/**
 * Build workspace filter from params
 */
function buildFilters(params?: MetricsQueryParams): Record<string, string | string[]> {
  const filters: Record<string, string | string[]> = {};

  if (params?.route_id) {
    filters[LABELS.ROUTE_ID] = params.route_id;
  }
  if (params?.api_key_id) {
    filters[LABELS.API_KEY_ID] = params.api_key_id;
  }
  if (params?.model) {
    filters[LABELS.MODEL] = params.model;
  }
  // Note: is_synthetic filter removed - Gateway doesn't emit this label yet

  return filters;
}

/**
 * Format cost as currency string
 */
function formatCost(microCents: number): string {
  const dollars = microCents / 1_000_000;
  return `$${dollars.toFixed(2)}`;
}

/**
 * Hook for fetching realtime metrics overview using VictoriaMetrics batch queries
 */
export function useRealtimeMetricsOverview(
  params?: MetricsQueryParams,
  options?: Partial<UseQueryOptions<MetricsOverview, Error>>
) {
  const timeRange = getTimeRange(params);
  const filters = buildFilters(params);

  return useQuery<MetricsOverview, Error>({
    queryKey: ['metrics', 'overview', timeRange, filters],
    queryFn: async () => {
      try {
        // Calculate step for increase() - use full time range
        const start = new Date(timeRange.start).getTime();
        const end = new Date(timeRange.end).getTime();
        const durationMs = end - start;
        const step = `${Math.ceil(durationMs / 1000)}s`;

        const response = await metricsApi.batchQuery({
          queries: [
            // Total requests - use 'increase' to get count in time range
            {
              id: 'total_requests',
              query: {
                metric: METRICS.REQUESTS_TOTAL,
                aggregation: 'rate',
                filters,
                time_range: timeRange,
                step,
              },
            },
            // Successful requests
            {
              id: 'successful_requests',
              query: {
                metric: METRICS.REQUESTS_TOTAL,
                aggregation: 'rate',
                filters: { ...filters, [LABELS.STATUS]: 'success' },
                time_range: timeRange,
                step,
              },
            },
            // Failed requests
            {
              id: 'failed_requests',
              query: {
                metric: METRICS.REQUESTS_TOTAL,
                aggregation: 'rate',
                filters: { ...filters, [LABELS.STATUS]: 'error' },
                time_range: timeRange,
                step,
              },
            },
            // QPS (rate)
            {
              id: 'qps',
              query: {
                metric: METRICS.REQUESTS_TOTAL,
                aggregation: 'rate',
                filters,
                time_range: timeRange,
              },
            },
            // P50 latency
            {
              id: 'p50_latency',
              query: {
                metric: METRICS.REQUEST_DURATION_HISTOGRAM,
                aggregation: 'p50',
                filters,
                time_range: timeRange,
              },
            },
            // P99 latency
            {
              id: 'p99_latency',
              query: {
                metric: METRICS.REQUEST_DURATION_HISTOGRAM,
                aggregation: 'p99',
                filters,
                time_range: timeRange,
              },
            },
            // Average latency
            {
              id: 'avg_latency',
              query: {
                metric: METRICS.REQUEST_DURATION_HISTOGRAM,
                aggregation: 'avg',
                filters,
                time_range: timeRange,
              },
            },
            // Total input tokens
            {
              id: 'input_tokens',
              query: {
                metric: METRICS.TOKENS_TOTAL,
                aggregation: 'rate',
                filters: { ...filters, direction: 'input' },
                time_range: timeRange,
                step,
              },
            },
            // Total output tokens
            {
              id: 'output_tokens',
              query: {
                metric: METRICS.TOKENS_TOTAL,
                aggregation: 'rate',
                filters: { ...filters, direction: 'output' },
                time_range: timeRange,
                step,
              },
            },
            // Total cost
            {
              id: 'total_cost',
              query: {
                metric: METRICS.COST_MICRO_CENTS_TOTAL,
                aggregation: 'rate',
                filters,
                time_range: timeRange,
                step,
              },
            },
            // Error count (use requests with status=error)
            {
              id: 'error_count',
              query: {
                metric: METRICS.REQUESTS_TOTAL,
                aggregation: 'rate',
                filters: { ...filters, [LABELS.STATUS]: 'error' },
                time_range: timeRange,
                step,
              },
            },
            // Active connections (Gauge - use sum)
            {
              id: 'active_connections',
              query: {
                metric: METRICS.ACTIVE_CONNECTIONS_GAUGE,
                aggregation: 'sum',
                filters,
                time_range: timeRange,
              },
            },
            // Streaming connections (Gauge - use sum, same metric as active)
            {
              id: 'streaming_connections',
              query: {
                metric: METRICS.ACTIVE_CONNECTIONS_GAUGE,
                aggregation: 'sum',
                filters,
                time_range: timeRange,
              },
            },
          ],
          default_time_range: timeRange,
        });

        // Calculate duration in seconds for rate to count conversion
        const durationSeconds = durationMs / 1000;

        // Extract values from batch response
        const getValue = (id: string): number => {
          const result = response.results.find((r) => r.id === id);
          if (result?.response?.result?.[0]?.value) {
            return result.response.result[0].value;
          }
          return 0;
        };

        // For Counter metrics, multiply rate by duration to get count
        const getRateCount = (id: string): number => {
          return Math.round(getValue(id) * durationSeconds);
        };

        const totalRequests = getRateCount('total_requests');
        const successfulRequests = getRateCount('successful_requests');
        const failedRequests = getRateCount('failed_requests');
        const inputTokens = getRateCount('input_tokens');
        const outputTokens = getRateCount('output_tokens');
        const totalCostMicroCents = getRateCount('total_cost');
        const errorCount = getRateCount('error_count');

        const successRate = totalRequests > 0 ? (successfulRequests / totalRequests) * 100 : 100;

        return {
          qps: getValue('qps'),
          success_rate: successRate,
          p50_latency_ms: getValue('p50_latency') * 1000,
          p99_latency_ms: getValue('p99_latency') * 1000,
          active_connections: getValue('active_connections'),
          streaming_connections: getValue('streaming_connections'),
          error_count: errorCount,
          total_requests: totalRequests,
          successful_requests: successfulRequests,
          failed_requests: failedRequests,
          total_input_tokens: inputTokens,
          total_output_tokens: outputTokens,
          total_tokens: inputTokens + outputTokens,
          total_cost: totalCostMicroCents / 1_000_000,
          total_cost_formatted: formatCost(totalCostMicroCents),
          avg_latency_ms: getValue('avg_latency') * 1000 || null,
        };
      } catch {
        // Return empty data if VictoriaMetrics is not available
        console.warn('Metrics query failed, returning empty data');
        return EMPTY_OVERVIEW;
      }
    },
    refetchInterval: 10_000, // Refetch every 10 seconds
    staleTime: 5_000,
    ...options,
  });
}

/**
 * Error breakdown type
 */
export interface ErrorBreakdown {
  error_type: string;
  count: number;
  percentage: number;
}

/**
 * Route metrics type
 */
export interface RouteMetrics {
  route_id: string;
  route_name: string | null;
  qps: number;
  success_rate: number;
  p99_latency_ms: number;
  total_requests: number;
  total_tokens: number;
  total_cost: number;
  total_cost_formatted: string;
  avg_latency_ms: number | null;
}

/**
 * Hook for fetching route metrics breakdown
 */
export function useRealtimeRouteMetrics(
  params?: MetricsQueryParams,
  options?: Partial<UseQueryOptions<RouteMetrics[], Error>>
) {
  const timeRange = getTimeRange(params);
  const filters = buildFilters(params);

  return useQuery<RouteMetrics[], Error>({
    queryKey: ['metrics', 'routes', timeRange, filters],
    queryFn: async () => {
      try {
        // Calculate step for increase() - use full time range
        const start = new Date(timeRange.start).getTime();
        const end = new Date(timeRange.end).getTime();
        const durationMs = end - start;
        const step = `${Math.ceil(durationMs / 1000)}s`;

        // Query requests grouped by route
        const response = await metricsApi.query({
          metric: METRICS.REQUESTS_TOTAL,
          aggregation: 'rate',
          filters,
          group_by: [LABELS.ROUTE_ID],
          time_range: timeRange,
          step,
          limit: 10,
          order_by: 'value_desc',
        });

        if (!response.result) return [];

        // Calculate duration for rate to count conversion
        const durationSeconds = durationMs / 1000;

        return response.result.map((r) => ({
          route_id: r.labels[LABELS.ROUTE_ID] || 'unknown',
          route_name: null,
          qps: 0,
          success_rate: 100,
          p99_latency_ms: 0,
          total_requests: Math.round(r.value * durationSeconds), // rate * duration
          total_tokens: 0,
          total_cost: 0,
          total_cost_formatted: '$0.00',
          avg_latency_ms: null,
        }));
      } catch {
        return [];
      }
    },
    refetchInterval: 30_000,
    staleTime: 15_000,
    ...options,
  });
}

/**
 * Hook for fetching error breakdown
 */
export function useRealtimeErrorBreakdown(
  params?: MetricsQueryParams,
  options?: Partial<UseQueryOptions<ErrorBreakdown[], Error>>
) {
  const timeRange = getTimeRange(params);
  const filters = buildFilters(params);

  return useQuery<ErrorBreakdown[], Error>({
    queryKey: ['metrics', 'errors', timeRange, filters],
    queryFn: async () => {
      try {
        // Calculate step for increase() - use full time range
        const start = new Date(timeRange.start).getTime();
        const end = new Date(timeRange.end).getTime();
        const durationMs = end - start;
        const step = `${Math.ceil(durationMs / 1000)}s`;

        // Query failed requests grouped by error_type
        const response = await metricsApi.query({
          metric: METRICS.REQUESTS_TOTAL,
          aggregation: 'rate',
          filters: { ...filters, [LABELS.STATUS]: 'error' },
          group_by: [LABELS.ERROR_TYPE],
          time_range: timeRange,
          step,
          limit: 10,
          order_by: 'value_desc',
        });

        if (!response.result) return [];

        // Calculate duration for rate to count conversion
        const durationSeconds = durationMs / 1000;

        const total = response.result.reduce((sum, r) => sum + Math.round(r.value * durationSeconds), 0);

        return response.result.map((r) => {
          const count = Math.round(r.value * durationSeconds);
          return {
            error_type: r.labels[LABELS.ERROR_TYPE] || 'unknown',
            count,
            percentage: total > 0 ? (count / total) * 100 : 0,
          };
        });
      } catch {
        return [];
      }
    },
    refetchInterval: 30_000,
    staleTime: 15_000,
    ...options,
  });
}

/**
 * Combined hook for all realtime metrics
 */
export function useRealtimeMetrics(params?: MetricsQueryParams) {
  const overview = useRealtimeMetricsOverview(params);
  const routes = useRealtimeRouteMetrics(params);
  const errors = useRealtimeErrorBreakdown(params);

  return {
    overview,
    routes,
    errors,
    isLoading: overview.isLoading || routes.isLoading || errors.isLoading,
    isError: overview.isError || routes.isError || errors.isError,
    refetch: () => {
      overview.refetch();
      routes.refetch();
      errors.refetch();
    },
  };
}

/**
 * Hook for time series data (for charts)
 */
export function useMetricsTimeSeries(
  metric: string,
  params?: MetricsQueryParams & { step?: '1m' | '5m' | '15m' | '1h' },
  options?: Partial<UseQueryOptions<{ labels: Record<string, string>; values: [number, number][] }[], Error>>
) {
  const timeRange = getTimeRange(params);
  const filters = buildFilters(params);
  const step = params?.step || '5m';

  return useQuery({
    queryKey: ['metrics', 'timeseries', metric, timeRange, filters, step],
    queryFn: async () => {
      try {
        // Use 'increase' for Counter metrics to get per-interval values
        const response = await metricsApi.queryRange({
          metric,
          aggregation: 'rate',
          filters,
          time_range: timeRange,
          step,
        });

        return response.series || [];
      } catch {
        return [];
      }
    },
    refetchInterval: 60_000,
    staleTime: 30_000,
    ...options,
  });
}
