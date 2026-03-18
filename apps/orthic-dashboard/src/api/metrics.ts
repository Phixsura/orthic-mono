/**
 * Metrics API Client - VictoriaMetrics Integration
 *
 * Provides unified metrics query API via orthic-console proxy to VictoriaMetrics.
 *
 * Endpoints:
 * - POST /api/admin/metrics/query - Single instant query
 * - POST /api/admin/metrics/batch - Batch queries
 * - POST /api/admin/metrics/query_range - Range query (time series)
 * - GET /api/admin/metrics/labels - List available labels
 * - GET /api/admin/metrics/label/:name/values - List label values
 *
 * See: docs/design/metrics-dashboard-v2.md
 */

import { consoleApi } from './client';

// ==================== Generated Types ====================
// Types are derived from Rust DTOs via OpenAPI → openapi-typescript.
// Run `pnpm run generate-api` to regenerate after backend DTO changes.
// DO NOT hand-write types that exist in the OpenAPI schema.
import type { components } from './types/console';

// ==================== Frontend-only Types ====================
// These types have no OpenAPI schema counterpart.

/** Aggregation types supported by the metrics API */
export type Aggregation =
  | 'sum'
  | 'avg'
  | 'min'
  | 'max'
  | 'count'
  | 'rate'
  | 'increase'
  | 'p50'
  | 'p90'
  | 'p95'
  | 'p99'
  | 'count_distinct';

/** Step sizes for time series queries */
export type StepSize = '30s' | '1m' | '5m' | '15m' | '1h' | '6h' | '1d' | '1w' | (string & {});

/** Ordering options for query results */
export type OrderBy = 'value_asc' | 'value_desc' | 'label_asc' | 'label_desc';

/** Filter expression with operator support (frontend-only, not in OpenAPI) */
export interface FilterExpression {
  label: string;
  operator: '=' | '!=' | '=~' | '!~' | '>' | '<' | '>=' | '<=';
  value: string;
}

/** Raw PromQL query request (frontend-only) */
export interface PromQLQueryRequest {
  query: string;
  time_range: TimeRange;
  step?: StepSize;
}

// ==================== Generated Type Aliases ====================

export type TimeRange = components['schemas']['TimeRange'];
export type MetricResult = components['schemas']['MetricResult'];
export type MetricSeries = components['schemas']['MetricSeries'];
export type QueryMeta = components['schemas']['QueryMeta'];
export type MetricsResponse = components['schemas']['MetricsQueryResponse'];
export type MetricsQuery = components['schemas']['MetricsQueryRequest'];
export type BatchMetricsQueryRequest = components['schemas']['BatchMetricsQueryRequest'];
export type BatchQueryResult = components['schemas']['BatchQueryResult'];
export type BatchMetricsQueryResponse = components['schemas']['BatchMetricsQueryResponse'];
export type MetricType = components['schemas']['MetricType'];
export type MetricCategory = components['schemas']['MetricCategory'];
export type MetricInfo = components['schemas']['MetricInfo'];
export type CategoryInfo = components['schemas']['CategoryInfo'];
export type AggregationOption = components['schemas']['AggregationOption'];
export type AggregationsInfo = components['schemas']['AggregationsInfo'];
export type MetricsRegistryResponse = components['schemas']['MetricsRegistryResponse'];

// ==================== API Client ====================

export const metricsApi = {
  /**
   * Get the metrics registry with all available metrics
   */
  getRegistry: async (): Promise<MetricsRegistryResponse> => {
    const response = await consoleApi.get<MetricsRegistryResponse>('/metrics/registry');
    return response.data;
  },

  /**
   * Execute a single instant metrics query
   */
  query: async (req: MetricsQuery): Promise<MetricsResponse> => {
    const response = await consoleApi.post<MetricsResponse>('/metrics/query', req);
    return response.data;
  },

  /**
   * Execute a single range metrics query (time series)
   */
  queryRange: async (req: MetricsQuery): Promise<MetricsResponse> => {
    const response = await consoleApi.post<MetricsResponse>('/metrics/query_range', req);
    return response.data;
  },

  /**
   * Execute batch metrics queries (for Dashboard efficiency)
   */
  batchQuery: async (req: BatchMetricsQueryRequest): Promise<BatchMetricsQueryResponse> => {
    const response = await consoleApi.post<BatchMetricsQueryResponse>('/metrics/batch', req);
    return response.data;
  },

  /**
   * List available label names
   */
  listLabels: async (timeRange?: TimeRange): Promise<string[]> => {
    const params = timeRange ? { start: timeRange.start, end: timeRange.end } : {};
    const response = await consoleApi.get<string[]>('/metrics/labels', { params });
    return response.data;
  },

  /**
   * List values for a specific label
   */
  listLabelValues: async (labelName: string, timeRange?: TimeRange): Promise<string[]> => {
    const params = timeRange ? { start: timeRange.start, end: timeRange.end } : {};
    const response = await consoleApi.get<string[]>(`/metrics/label/${labelName}/values`, {
      params,
    });
    return response.data;
  },

  /**
   * Execute raw PromQL query (for advanced users)
   */
  queryPromQL: async (req: PromQLQueryRequest): Promise<MetricsResponse> => {
    const response = await consoleApi.post<MetricsResponse>('/metrics/promql', req);
    return response.data;
  },
};

// ==================== Helper Functions ====================

/**
 * Create a time range from relative time strings
 * @example createTimeRange('now-1h', 'now')
 */
export function createTimeRange(start: string, end: string): TimeRange {
  return { start, end };
}

/**
 * Create time range for last N minutes/hours/days
 */
export function lastNTimeRange(n: number, unit: 'm' | 'h' | 'd'): TimeRange {
  return {
    start: `now-${n}${unit}`,
    end: 'now',
  };
}

/**
 * Create time range from Date objects
 */
export function dateTimeRange(start: Date, end: Date): TimeRange {
  return {
    start: start.toISOString(),
    end: end.toISOString(),
  };
}

// ==================== Predefined Metric Names ====================

/**
 * All supported metrics with orthic_gateway_ prefix
 *
 * Naming Convention (synced with orthic-telemetry/src/metrics.rs):
 * - Counter: _total suffix (OpenMetrics standard)
 * - Histogram: _seconds suffix (Prometheus naming convention for latency histograms)
 * - Gauge: _gauge suffix (orthic convention)
 */
export const METRICS = {
  // ============================================================================
  // 1. Core Request Metrics (Counter + Histogram)
  // ============================================================================
  REQUESTS_TOTAL: 'orthic_gateway_requests_total',
  // NOTE: Uses `_seconds` suffix per Prometheus naming convention
  REQUEST_DURATION_SECONDS: 'orthic_gateway_request_duration_seconds',
  TOKENS_TOTAL: 'orthic_gateway_tokens_total',
  COST_MICRO_CENTS_TOTAL: 'orthic_gateway_cost_micro_cents_total',
  // NOTE: Uses `_seconds` suffix per Prometheus naming convention
  TIME_TO_FIRST_TOKEN_SECONDS: 'orthic_gateway_time_to_first_token_seconds',

  // ============================================================================
  // 2. API Key Metrics (Counter)
  // ============================================================================
  API_KEY_REQUESTS_TOTAL: 'orthic_gateway_api_key_requests_total',
  API_KEY_TOKENS_TOTAL: 'orthic_gateway_api_key_tokens_total',
  API_KEY_COST_MICRO_CENTS_TOTAL: 'orthic_gateway_api_key_cost_micro_cents_total',

  // ============================================================================
  // 3. Cache Metrics (Counter + Histogram)
  // ============================================================================
  CACHE_OPERATIONS_TOTAL: 'orthic_gateway_cache_operations_total',
  CACHE_SIMILARITY_HISTOGRAM: 'orthic_gateway_cache_similarity_histogram',
  CACHE_TOKENS_SAVED_TOTAL: 'orthic_gateway_cache_tokens_saved_total',
  CACHE_COST_SAVED_MICRO_CENTS_TOTAL: 'orthic_gateway_cache_cost_saved_micro_cents_total',

  // ============================================================================
  // 4. Quota Metrics (Counter + Gauge)
  // ============================================================================
  QUOTA_REMAINING_GAUGE: 'orthic_gateway_quota_remaining_gauge',
  QUOTA_LIMIT_GAUGE: 'orthic_gateway_quota_limit_gauge',
  QUOTA_EXCEEDED_TOTAL: 'orthic_gateway_quota_exceeded_total',
  BUDGET_USED_GAUGE: 'orthic_gateway_budget_used_gauge',
  BUDGET_LIMIT_GAUGE: 'orthic_gateway_budget_limit_gauge',
  API_KEY_QUOTA_REMAINING_GAUGE: 'orthic_gateway_api_key_quota_remaining_gauge',

  // ============================================================================
  // 5. Routing Metrics (Counter + Gauge)
  // ============================================================================
  ROUTE_MATCHES_TOTAL: 'orthic_gateway_route_matches_total',
  ROUTING_DECISIONS_TOTAL: 'orthic_gateway_routing_decisions_total',
  FALLBACKS_TOTAL: 'orthic_gateway_fallbacks_total',
  RETRIES_TOTAL: 'orthic_gateway_retries_total',
  SMART_ROUTING_SCORE_GAUGE: 'orthic_gateway_smart_routing_score_gauge',

  // ============================================================================
  // 6. Provider Metrics (Counter + Histogram + Gauge)
  // ============================================================================
  PROVIDER_REQUESTS_TOTAL: 'orthic_gateway_provider_requests_total',
  // NOTE: Uses `_seconds` suffix per Prometheus naming convention
  PROVIDER_DURATION_SECONDS: 'orthic_gateway_provider_duration_seconds',
  PROVIDER_UP_GAUGE: 'orthic_gateway_provider_up_gauge',
  PROVIDER_RATE_LIMIT_REMAINING_GAUGE: 'orthic_gateway_provider_rate_limit_remaining_gauge',

  // ============================================================================
  // 7. Guardrails Metrics (Counter + Histogram)
  // ============================================================================
  GUARDRAILS_TOTAL: 'orthic_gateway_guardrails_total',
  // NOTE: Uses `_seconds` suffix per Prometheus naming convention
  GUARDRAILS_DURATION_SECONDS: 'orthic_gateway_guardrails_duration_seconds',

  // ============================================================================
  // 8. System Metrics (Gauge)
  // ============================================================================
  ACTIVE_REQUESTS_GAUGE: 'orthic_gateway_active_requests_gauge',
  ACTIVE_CONNECTIONS_GAUGE: 'orthic_gateway_active_connections_gauge',
  CONCURRENCY_CURRENT_GAUGE: 'orthic_gateway_concurrency_current_gauge',
  CONCURRENCY_QUEUE_SIZE_GAUGE: 'orthic_gateway_concurrency_queue_size_gauge',
} as const;

/**
 * Common label names
 */
export const LABELS = {
  WORKSPACE_ID: 'workspace_id',
  ROUTE_ID: 'route_id',
  API_KEY_ID: 'api_key_id',
  MODEL: 'model',
  PROVIDER: 'provider',
  STATUS: 'status',
  ERROR_TYPE: 'error_type',
  TOKEN_TYPE: 'token_type',
  IS_SYNTHETIC: 'is_synthetic',
  END_USER: 'end_user',
} as const;

// ==================== Legacy Types (for backward compatibility) ====================

export interface MetricsOverview {
  qps: number;
  success_rate: number;
  p50_latency_ms: number;
  p99_latency_ms: number;
  active_connections: number;
  streaming_connections: number;
  error_count: number;
  total_requests: number;
  successful_requests: number;
  failed_requests: number;
  total_input_tokens: number;
  total_output_tokens: number;
  total_tokens: number;
  total_cost: number;
  total_cost_formatted: string;
  avg_latency_ms: number | null;
}

export interface MetricsQueryParams {
  start_date?: string;
  end_date?: string;
  route_id?: string;
  api_key_id?: string;
  model?: string;
  include_synthetic?: boolean;
  realtime_range?: string;
}
