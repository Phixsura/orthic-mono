import { consoleApi, PaginatedResponse, PaginationParams } from './client';

// ==================== Generated Types ====================
// Types are derived from Rust DTOs via OpenAPI → openapi-typescript.
// Run `pnpm run generate-api` to regenerate after backend DTO changes.
// DO NOT hand-write types that exist in the OpenAPI schema.
import type { components } from './types/console';

// ==================== Pagination Helpers ====================

/** Backend response shape for limit/offset paginated endpoints. */
interface OffsetPaginationResponse<T> {
  data: T[];
  pagination: { total: number; limit: number; offset: number; has_more: boolean };
}

/**
 * Convert a backend limit/offset paginated response to the frontend
 * page-based PaginatedResponse format used by all list views.
 */
function toPagePagination<T>(
  response: OffsetPaginationResponse<T>,
  page: number,
  per_page: number,
): PaginatedResponse<T> {
  return {
    data: response.data,
    total: response.pagination.total,
    page,
    per_page,
    total_pages: Math.ceil(response.pagination.total / per_page),
  };
}

// ==================== API Keys ====================
export type ApiKey = components['schemas']['ApiKeyResponse'];
export type CreateApiKeyRequest = components['schemas']['CreateApiKeyRequest'];
export type CreateApiKeyResponse = components['schemas']['ApiKeyWithSecretResponse'];

// Backend response format for API key list
interface ApiKeyListResponse {
  keys: ApiKey[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export const apiKeysApi = {
  list: async (params?: PaginationParams & { enabled?: boolean }): Promise<PaginatedResponse<ApiKey>> => {
    const response = await consoleApi.get<ApiKeyListResponse>('/keys', { params });
    const { keys, ...pagination } = response.data;
    return { data: keys, ...pagination };
  },

  get: async (id: string) => {
    const response = await consoleApi.get<ApiKey>(`/keys/${id}`);
    return response.data;
  },

  create: async (data: CreateApiKeyRequest) => {
    const response = await consoleApi.post<CreateApiKeyResponse>('/keys', data);
    return response.data;
  },

  update: async (id: string, data: Partial<components['schemas']['UpdateApiKeyRequest']>) => {
    const response = await consoleApi.patch<ApiKey>(`/keys/${id}`, data);
    return response.data;
  },

  delete: async (id: string) => {
    await consoleApi.delete(`/keys/${id}`);
  },

  rotate: async (id: string) => {
    const response = await consoleApi.post<CreateApiKeyResponse>(`/keys/${id}/rotate`);
    return response.data;
  },
};

// ==================== Providers ====================
export type CustomHeader = components['schemas']['CustomHeader'];
export type Provider = components['schemas']['ProviderResponse'];
export type CreateProviderRequest = components['schemas']['CreateProviderRequest'];
export type UpdateProviderRequest = components['schemas']['UpdateProviderRequest'];

// Backend response format for provider list
interface ProviderListResponse {
  providers: Provider[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

// Hand-written: ModelInfo, TestConnection*, ListModels*, ProviderModel, RefreshModels*
// are not in the generated OpenAPI schema. These endpoints use inline response types
// in the backend and are not annotated with utoipa DTOs. Keep hand-written until the
// backend adds proper DTOs and regenerates the schema.

export interface ModelInfo {
  id: string;
  name?: string;
  owned_by?: string;
}

export interface TestConnectionRequest {
  provider_type: string;
  mode?: string;
  base_url?: string;
  api_key: string;
}

export interface TestConnectionResponse {
  success: boolean;
  error?: string;
  models?: ModelInfo[];
}

export interface ListModelsResponse {
  models: ModelInfo[];
}

export interface ProviderModel {
  id: string;
  provider_id: string;
  model_id: string;
  display_name: string | null;
  owned_by: string | null;
  enabled: boolean;
  capabilities: Record<string, unknown> | null;
  context_length: number | null;
  metadata: Record<string, unknown> | null;
  discovered_at: string;
  updated_at: string;
}

export interface ListPersistedModelsResponse {
  models: ProviderModel[];
}

export interface RefreshModelsResponse {
  models: ProviderModel[];
  refreshed_at: string;
}

export const providersApi = {
  list: async (params?: { source?: string; provider_type?: string; enabled?: boolean; page?: number; per_page?: number }): Promise<PaginatedResponse<Provider>> => {
    const response = await consoleApi.get<ProviderListResponse>('/providers', { params });
    const { providers, ...pagination } = response.data;
    return { data: providers, ...pagination };
  },

  get: async (id: string) => {
    const response = await consoleApi.get<Provider>(`/providers/${id}`);
    return response.data;
  },

  create: async (data: CreateProviderRequest) => {
    const response = await consoleApi.post<Provider>('/providers', data);
    return response.data;
  },

  update: async (id: string, data: UpdateProviderRequest & { metadata?: unknown }) => {
    const response = await consoleApi.patch<Provider>(`/providers/${id}`, data);
    return response.data;
  },

  delete: async (id: string) => {
    await consoleApi.delete(`/providers/${id}`);
  },

  testConnection: async (data: TestConnectionRequest) => {
    const response = await consoleApi.post<TestConnectionResponse>('/providers/test', data);
    return response.data;
  },

  listModels: async (providerId: string) => {
    const response = await consoleApi.get<ListModelsResponse>(`/providers/${providerId}/models`);
    return response.data;
  },

  // Persisted models management
  listPersistedModels: async (providerId: string, enabledOnly?: boolean) => {
    const response = await consoleApi.get<ListPersistedModelsResponse>(
      `/providers/${providerId}/models/persisted`,
      { params: { enabled_only: enabledOnly } }
    );
    return response.data;
  },

  refreshModels: async (providerId: string) => {
    const response = await consoleApi.post<RefreshModelsResponse>(
      `/providers/${providerId}/models/refresh`
    );
    return response.data;
  },

  updateModelEnabled: async (providerId: string, modelId: string, enabled: boolean) => {
    const response = await consoleApi.patch<ProviderModel>(
      `/providers/${providerId}/models/${modelId}`,
      { enabled }
    );
    return response.data;
  },

  batchUpdateModels: async (providerId: string, modelIds: string[], enabled: boolean) => {
    await consoleApi.patch(`/providers/${providerId}/models/batch`, {
      model_ids: modelIds,
      enabled,
    });
  },
};

// ==================== Routes ====================

// Frontend-only type aliases for routing strategy and PII action
export type RoutingStrategy = 'single' | 'fallback' | 'weighted' | 'round_robin' | 'semantic' | 'smart';
export type PiiAction = 'mask' | 'block' | 'allow';

export type RouteFeatures = components['schemas']['RouteFeatures'];
export type Route = components['schemas']['RouteSummaryResponse'];
export type RouteConfig = components['schemas']['RouteConfigResponse'];
export type CreateRouteConfigRequest = components['schemas']['CreateRouteConfigRequest'];
export type CreateRouteRequest = components['schemas']['CreateRouteRequest'];
export type UpdateRouteRequest = components['schemas']['UpdateRouteRequest'];
export type RouteResponse = components['schemas']['RouteResponse'];

// RouteWithConfigs is a frontend-flattened view of the backend's nested response.
// The backend returns {route: RouteResponse, configs: RouteConfigResponse[]},
// and routesApi.get() transforms it into this flat structure for UI convenience.
export interface RouteWithConfigs {
  id: string;
  name: string;
  description: string | null;
  enabled: boolean;
  metadata?: unknown;
  tags?: string[] | null;
  created_at: string;
  updated_at: string;
  configs: RouteConfig[];
  active_config: RouteConfig | null;
}

// Request to update a route config
export type UpdateRouteConfigRequest = components['schemas']['UpdateRouteConfigRequest'];

// Backend response format for route list
interface RouteListResponse {
  routes: Route[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export const routesApi = {
  list: async (params?: PaginationParams & { enabled?: boolean }): Promise<PaginatedResponse<Route>> => {
    const response = await consoleApi.get<RouteListResponse>('/routes', { params });
    const { routes, ...pagination } = response.data;
    return { data: routes, ...pagination };
  },

  get: async (id: string) => {
    // Backend returns { route: {...}, configs: [...] }, transform to flat RouteWithConfigs
    const response = await consoleApi.get<{ route: Route; configs: RouteConfig[] }>(`/routes/${id}`);
    const { route, configs } = response.data;
    const activeConfig = configs.find(c => c.is_active) || null;
    return {
      ...route,
      configs,
      active_config: activeConfig,
    } as RouteWithConfigs;
  },

  create: async (data: CreateRouteRequest) => {
    const response = await consoleApi.post<RouteWithConfigs>('/routes', data);
    return response.data;
  },

  update: async (id: string, data: UpdateRouteRequest) => {
    const response = await consoleApi.patch<RouteResponse>(`/routes/${id}`, data);
    return response.data;
  },

  delete: async (id: string) => {
    await consoleApi.delete(`/routes/${id}`);
  },

  // Config operations
  createConfig: async (routeId: string, data: CreateRouteConfigRequest) => {
    const response = await consoleApi.post<RouteConfig>(`/routes/${routeId}/configs`, data);
    return response.data;
  },

  updateConfig: async (routeId: string, configId: string, data: UpdateRouteConfigRequest) => {
    const response = await consoleApi.patch<RouteConfig>(`/routes/${routeId}/configs/${configId}`, data);
    return response.data;
  },

  deleteConfig: async (routeId: string, configId: string) => {
    await consoleApi.delete(`/routes/${routeId}/configs/${configId}`);
  },

  activateConfig: async (routeId: string, configId: string) => {
    const response = await consoleApi.post<RouteConfig>(`/routes/${routeId}/configs/${configId}/promote`);
    return response.data;
  },
};

// ==================== Usage ====================

// Full usage overview matching backend UsageOverviewResponse
export interface UsageOverview {
  total_requests: number;
  successful_requests: number;
  failed_requests: number;
  success_rate: number; // 0-100 percentage
  total_input_tokens: number;
  total_output_tokens: number;
  total_tokens: number;
  total_cost: number; // micro-cents
  total_cost_formatted: string;
  avg_latency_ms: number | null;
}

// Time-series data point matching backend UsageDataPointResponse
export interface UsageDataPoint {
  time_bucket: string;
  request_count: number;
  input_tokens: number;
  output_tokens: number;
  total_cost: number;
}

// Time-series response matching backend TimeSeriesResponse
export interface TimeSeriesResponse {
  data: UsageDataPoint[];
  bucket_size: string;
}

// Route usage matching backend RouteUsageResponse
export interface RouteUsage {
  route_id: string;
  request_count: number;
  input_tokens: number;
  output_tokens: number;
  total_tokens: number;
  total_cost: number;
  total_cost_formatted: string;
  avg_latency_ms: number | null;
}

export interface RouteUsageListResponse {
  items: RouteUsage[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

// API key usage matching backend ApiKeyUsageResponse
export interface ApiKeyUsage {
  api_key_id: string;
  request_count: number;
  successful_requests: number;
  failed_requests: number;
  success_rate: number;
  input_tokens: number;
  output_tokens: number;
  total_tokens: number;
  total_cost: number;
  total_cost_formatted: string;
  avg_latency_ms: number | null;
}

export interface ApiKeyUsageListResponse {
  items: ApiKeyUsage[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

// Model usage matching backend ModelUsageResponse
export interface ModelUsage {
  model: string;
  request_count: number;
  input_tokens: number;
  output_tokens: number;
  total_tokens: number;
  total_cost: number;
  total_cost_formatted: string;
  avg_latency_ms: number | null;
}

export interface ModelUsageListResponse {
  items: ModelUsage[];
}

// Common query params
export interface UsageQueryParams {
  start_date?: string;
  end_date?: string;
  route_id?: string;
  api_key_id?: string;
  model?: string;
  include_synthetic?: boolean;
}

// Helper to convert params to metrics time range
function toMetricsTimeRange(params?: UsageQueryParams): { start: string; end: string } {
  return {
    start: params?.start_date || new Date(Date.now() - 24 * 60 * 60 * 1000).toISOString(),
    end: params?.end_date || new Date().toISOString(),
  };
}

// Helper to convert params to metrics filters
function toMetricsFilters(params?: UsageQueryParams): Record<string, string | string[]> {
  const filters: Record<string, string | string[]> = {};
  if (params?.route_id) filters['route_id'] = params.route_id;
  if (params?.api_key_id) filters['api_key_id'] = params.api_key_id;
  if (params?.model) filters['model'] = params.model;
  // Note: is_synthetic filter removed - Gateway doesn't emit this label yet
  return filters;
}

// Helper to convert bucket_size to step (pass through to VictoriaMetrics)
function toMetricsStep(bucketSize?: string): string {
  // New fine-grained steps from Metrics.tsx getBucketSize
  if (bucketSize && ['30s', '1m', '5m', '15m', '1h', '6h'].includes(bucketSize)) {
    return bucketSize;
  }
  // Legacy bucket_size values for backwards compatibility
  switch (bucketSize) {
    case 'hour': return '1h';
    case 'day': return '1d';
    case 'week': return '1w';
    case 'month': return '1w';
    default: return '15m';
  }
}

export const usageApi = {
  /**
   * Get usage overview via VictoriaMetrics batch query
   */
  getOverview: async (params?: UsageQueryParams): Promise<UsageOverview> => {
    const timeRange = toMetricsTimeRange(params);
    const filters = toMetricsFilters(params);

    // Calculate duration for rate-based total calculation
    const start = new Date(timeRange.start).getTime();
    const end = new Date(timeRange.end).getTime();
    const durationSeconds = Math.ceil((end - start) / 1000);

    const response = await consoleApi.post<{
      results: Array<{
        id: string;
        response?: { result?: Array<{ value: [number, string] }> };
      }>;
    }>('/metrics/batch', {
      queries: [
        // Use 'rate' and multiply by duration to get approximate counts
        { id: 'total_requests', query: { metric: 'orthic_gateway_requests_total', aggregation: 'rate', filters, time_range: timeRange } },
        { id: 'success_requests', query: { metric: 'orthic_gateway_requests_total', aggregation: 'rate', filters: { ...filters, status: 'success' }, time_range: timeRange } },
        { id: 'failed_requests', query: { metric: 'orthic_gateway_requests_total', aggregation: 'rate', filters: { ...filters, status: 'error' }, time_range: timeRange } },
        // NOTE: orthic_gateway_tokens_total uses 'direction' label to distinguish input/output
        { id: 'input_tokens', query: { metric: 'orthic_gateway_tokens_total', aggregation: 'rate', filters: { ...filters, direction: 'input' }, time_range: timeRange } },
        { id: 'output_tokens', query: { metric: 'orthic_gateway_tokens_total', aggregation: 'rate', filters: { ...filters, direction: 'output' }, time_range: timeRange } },
        { id: 'total_cost', query: { metric: 'orthic_gateway_cost_micro_cents_total', aggregation: 'rate', filters, time_range: timeRange } },
        { id: 'avg_latency', query: { metric: 'orthic_gateway_request_duration_seconds', aggregation: 'avg', filters, time_range: timeRange } },
      ],
      default_time_range: timeRange,
    });

    // Multiply rate by duration to get total count
    const getRateValue = (id: string): number => {
      const result = response.data.results.find((r) => r.id === id);
      const val = result?.response?.result?.[0]?.value?.[1];
      const rate = val ? parseFloat(val) : 0;
      return Math.round(rate * durationSeconds);
    };

    const getValue = (id: string): number => {
      const result = response.data.results.find((r) => r.id === id);
      const val = result?.response?.result?.[0]?.value?.[1];
      return val ? parseFloat(val) : 0;
    };

    // Use getRateValue for Counter metrics, getValue for others
    const totalRequests = getRateValue('total_requests');
    const successfulRequests = getRateValue('success_requests');
    const failedRequests = getRateValue('failed_requests');
    const inputTokens = getRateValue('input_tokens');
    const outputTokens = getRateValue('output_tokens');
    const totalCost = getRateValue('total_cost');
    const avgLatency = getValue('avg_latency');

    return {
      total_requests: totalRequests,
      successful_requests: successfulRequests,
      failed_requests: failedRequests,
      success_rate: totalRequests > 0 ? (successfulRequests / totalRequests) * 100 : 100,
      total_input_tokens: inputTokens,
      total_output_tokens: outputTokens,
      total_tokens: inputTokens + outputTokens,
      total_cost: totalCost,
      total_cost_formatted: `$${(totalCost / 100_000_000).toFixed(4)}`,
      avg_latency_ms: avgLatency > 0 ? avgLatency * 1000 : null,
    };
  },

  /**
   * Get time series data via VictoriaMetrics range query
   */
  getTimeseries: async (params?: UsageQueryParams & { bucket_size?: string }): Promise<TimeSeriesResponse> => {
    const timeRange = toMetricsTimeRange(params);
    const filters = toMetricsFilters(params);
    const step = toMetricsStep(params?.bucket_size);

    // Parse step to seconds for rate multiplication
    const stepSeconds = (() => {
      const match = step.match(/^(\d+)([smhd])$/);
      if (!match) return 300;
      const [, num, unit] = match;
      const n = parseInt(num);
      switch (unit) {
        case 's': return n;
        case 'm': return n * 60;
        case 'h': return n * 3600;
        case 'd': return n * 86400;
        default: return 300;
      }
    })();

    // Query requests time series - use 'rate' and multiply by step
    const response = await consoleApi.post<{
      series?: Array<{ values: [number, number][] }>;
    }>('/metrics/query_range', {
      metric: 'orthic_gateway_requests_total',
      aggregation: 'rate',
      filters,
      time_range: timeRange,
      step,
    });

    const data: UsageDataPoint[] = (response.data.series?.[0]?.values || []).map(([ts, value]) => ({
      time_bucket: new Date(ts).toISOString(),
      request_count: Math.round(value * stepSeconds), // rate * step = count per interval
      input_tokens: 0,
      output_tokens: 0,
      total_cost: 0,
    }));

    return {
      data,
      bucket_size: step,
    };
  },

  /**
   * Get usage by route via VictoriaMetrics grouped query
   */
  getByRoute: async (params?: UsageQueryParams): Promise<RouteUsageListResponse> => {
    const timeRange = toMetricsTimeRange(params);
    const filters = toMetricsFilters(params);

    // Calculate duration for rate-based total
    const start = new Date(timeRange.start).getTime();
    const end = new Date(timeRange.end).getTime();
    const durationSeconds = Math.ceil((end - start) / 1000);

    const response = await consoleApi.post<{
      result?: Array<{ labels: Record<string, string>; value: number }>;
    }>('/metrics/query', {
      metric: 'orthic_gateway_requests_total',
      aggregation: 'rate',
      filters,
      group_by: ['route_id'],
      time_range: timeRange,
      limit: 100,
      order_by: 'value_desc',
    });

    const items: RouteUsage[] = (response.data.result || []).map((r) => ({
      route_id: r.labels['route_id'] || 'unknown',
      request_count: Math.round(r.value * durationSeconds), // rate * duration
      input_tokens: 0,
      output_tokens: 0,
      total_tokens: 0,
      total_cost: 0,
      total_cost_formatted: '$0.00',
      avg_latency_ms: null,
    }));

    return {
      items,
      total: items.length,
      page: 1,
      per_page: items.length,
      total_pages: 1,
    };
  },

  /**
   * Get usage by API key via VictoriaMetrics grouped query
   */
  getByApiKey: async (params?: UsageQueryParams): Promise<ApiKeyUsageListResponse> => {
    const timeRange = toMetricsTimeRange(params);
    const filters = toMetricsFilters(params);

    // Calculate duration for rate-based total
    const start = new Date(timeRange.start).getTime();
    const end = new Date(timeRange.end).getTime();
    const durationSeconds = Math.ceil((end - start) / 1000);

    const response = await consoleApi.post<{
      result?: Array<{ labels: Record<string, string>; value: number }>;
    }>('/metrics/query', {
      metric: 'orthic_gateway_requests_total',
      aggregation: 'rate',
      filters,
      group_by: ['api_key_id'],
      time_range: timeRange,
      limit: 100,
      order_by: 'value_desc',
    });

    const items: ApiKeyUsage[] = (response.data.result || []).map((r) => {
      const count = Math.round(r.value * durationSeconds);
      return {
        api_key_id: r.labels['api_key_id'] || 'unknown',
        request_count: count,
        successful_requests: count,
        failed_requests: 0,
        success_rate: 100,
        input_tokens: 0,
        output_tokens: 0,
        total_tokens: 0,
        total_cost: 0,
        total_cost_formatted: '$0.00',
        avg_latency_ms: null,
      };
    });

    return {
      items,
      total: items.length,
      page: 1,
      per_page: items.length,
      total_pages: 1,
    };
  },

  /**
   * Get usage by model via VictoriaMetrics grouped query
   */
  getByModel: async (params?: UsageQueryParams): Promise<ModelUsageListResponse> => {
    const timeRange = toMetricsTimeRange(params);
    const filters = toMetricsFilters(params);

    // Calculate duration for rate-based total
    const start = new Date(timeRange.start).getTime();
    const end = new Date(timeRange.end).getTime();
    const durationSeconds = Math.ceil((end - start) / 1000);

    const response = await consoleApi.post<{
      result?: Array<{ labels: Record<string, string>; value: number }>;
    }>('/metrics/query', {
      metric: 'orthic_gateway_requests_total',
      aggregation: 'rate',
      filters,
      group_by: ['model'],
      time_range: timeRange,
      limit: 100,
      order_by: 'value_desc',
    });

    const items: ModelUsage[] = (response.data.result || []).map((r) => ({
      model: r.labels['model'] || 'unknown',
      request_count: Math.round(r.value * durationSeconds), // rate * duration
      input_tokens: 0,
      output_tokens: 0,
      total_tokens: 0,
      total_cost: 0,
      total_cost_formatted: '$0.00',
      avg_latency_ms: null,
    }));

    return { items };
  },

  /**
   * Get realtime metrics (deprecated, use useRealtimeMetricsOverview hook instead)
   */
  getRealtime: async (period: 'hour' | 'day' = 'hour'): Promise<UsageOverview> => {
    const now = new Date();
    const start = new Date(now.getTime() - (period === 'hour' ? 60 * 60 * 1000 : 24 * 60 * 60 * 1000));
    return usageApi.getOverview({
      start_date: start.toISOString(),
      end_date: now.toISOString(),
    });
  },
};

// ==================== Chat Logs ====================
export type ChatLog = components['schemas']['ChatLogResponse'];

export const chatLogsApi = {
  list: async (
    params?: PaginationParams & {
      api_key_id?: string;
      route_id?: string;
      status?: string;
      start_time?: string;
      end_time?: string;
      session_id?: string;
      trace_id?: string;
    }
  ): Promise<PaginatedResponse<ChatLog>> => {
    const { page = 1, per_page = 20, ...rest } = params || {};
    const response = await consoleApi.get<OffsetPaginationResponse<ChatLog>>('/chat-logs', {
      params: { limit: per_page, offset: (page - 1) * per_page, ...rest },
    });
    return toPagePagination(response.data, page, per_page);
  },

  get: async (id: string) => {
    const response = await consoleApi.get<ChatLog & { request: unknown; response: unknown }>(`/chat-logs/${id}`);
    return response.data;
  },
};

// ==================== Sessions ====================
// Hand-written: Session and SessionDetail are not in the generated OpenAPI schema.
// The /chat-logs/sessions endpoints return aggregated views built in the handler,
// not via utoipa-annotated DTOs. Keep hand-written until the backend adds DTOs.

export interface Session {
  session_id: string;
  request_count: number;
  total_tokens_in: number;
  total_tokens_out: number;
  total_cost_usd: number;
  avg_latency_ms?: number | null;
  success_count: number;
  error_count: number;
  models: string[];
  first_request_at: string;
  last_request_at: string;
}

export interface SessionDetail {
  session_id: string;
  request_count: number;
  total_tokens_in: number;
  total_tokens_out: number;
  total_cost_usd: number;
  success_count: number;
  error_count: number;
  requests: ChatLog[];
}

export const sessionsApi = {
  list: async (
    params?: PaginationParams
  ): Promise<PaginatedResponse<Session>> => {
    const { page = 1, per_page = 20 } = params || {};
    const response = await consoleApi.get<OffsetPaginationResponse<Session>>('/chat-logs/sessions', {
      params: { limit: per_page, offset: (page - 1) * per_page },
    });
    return toPagePagination(response.data, page, per_page);
  },

  get: async (sessionId: string): Promise<SessionDetail> => {
    const response = await consoleApi.get<SessionDetail>(`/chat-logs/sessions/${sessionId}`);
    return response.data;
  },
};

// ==================== Audit Logs ====================
// Hand-written: AuditLogEntry is not in the generated OpenAPI schema.
// The /audit-logs endpoints return rows directly from the database query,
// not via utoipa-annotated DTOs. Keep hand-written until the backend adds a DTO.

export interface AuditLogEntry {
  id: number;
  actor_id: string;
  actor_type: string;
  actor_ip?: string | null;
  action: string;
  resource_type: string;
  resource_id?: string | null;
  details?: Record<string, unknown> | null;
  user_agent?: string | null;
  status: string;
  error_message?: string | null;
  created_at: string;
}

export const auditLogsApi = {
  list: async (
    params?: PaginationParams & {
      action?: string;
      resource_type?: string;
      status?: string;
      start_time?: string;
      end_time?: string;
    }
  ): Promise<PaginatedResponse<AuditLogEntry>> => {
    const { page = 1, per_page = 20, ...rest } = params || {};
    const response = await consoleApi.get<OffsetPaginationResponse<AuditLogEntry>>('/audit-logs', {
      params: { limit: per_page, offset: (page - 1) * per_page, ...rest },
    });
    return toPagePagination(response.data, page, per_page);
  },

  get: async (id: number) => {
    const response = await consoleApi.get<AuditLogEntry>(`/audit-logs/${id}`);
    return response.data;
  },
};

// ==================== Playground Sessions ====================

export interface PlaygroundSessionSummary {
  id: string;
  name: string;
  route_name: string | null;
  message_count: number;
  created_at: string;
  updated_at: string;
}

export interface PlaygroundSession {
  id: string;
  workspace_id: string;
  name: string;
  route_name: string | null;
  messages: unknown[];
  settings?: Record<string, unknown> | null;
  created_at: string;
  updated_at: string;
}

interface PlaygroundSessionListResponse {
  data: PlaygroundSessionSummary[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export const playgroundSessionsApi = {
  list: async (params?: PaginationParams): Promise<PaginatedResponse<PlaygroundSessionSummary>> => {
    const { page = 1, per_page = 50 } = params || {};
    const response = await consoleApi.get<PlaygroundSessionListResponse>('/playground/sessions', {
      params: { page, per_page },
    });
    const { data, total, total_pages } = response.data;
    return { data, total, page, per_page, total_pages };
  },

  get: async (id: string): Promise<PlaygroundSession> => {
    const response = await consoleApi.get<PlaygroundSession>(`/playground/sessions/${id}`);
    return response.data;
  },

  create: async (data: { name: string; route_name?: string; settings?: Record<string, unknown> }): Promise<PlaygroundSession> => {
    const response = await consoleApi.post<PlaygroundSession>('/playground/sessions', data);
    return response.data;
  },

  update: async (id: string, data: { name?: string; route_name?: string; messages?: unknown[]; settings?: Record<string, unknown> }): Promise<PlaygroundSession> => {
    const response = await consoleApi.patch<PlaygroundSession>(`/playground/sessions/${id}`, data);
    return response.data;
  },

  delete: async (id: string): Promise<void> => {
    await consoleApi.delete(`/playground/sessions/${id}`);
  },
};

// ==================== Model Catalog ====================
export interface ModelCatalogEntry {
  provider_type: string;
  model_id: string;
  mode: string;
  input_cost_per_million_tokens: number;
  output_cost_per_million_tokens: number;
  max_input_tokens: number;
  max_output_tokens: number;
  supports_vision: boolean;
  supports_function_calling: boolean;
  supports_streaming: boolean;
  source: string;
}

interface ModelCatalogListResponse {
  models: ModelCatalogEntry[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export interface CatalogFilters {
  provider_types: string[];
  modes: string[];
  total_models: number;
}

export interface ModelCatalogParams extends PaginationParams {
  provider_type?: string;
  mode?: string;
  search?: string;
  supports_vision?: boolean;
  supports_function_calling?: boolean;
}

export const modelCatalogApi = {
  list: async (params?: ModelCatalogParams): Promise<PaginatedResponse<ModelCatalogEntry>> => {
    const response = await consoleApi.get<ModelCatalogListResponse>('/model-catalog', { params });
    const { models, ...pagination } = response.data;
    return { data: models, ...pagination };
  },

  getFilters: async (): Promise<CatalogFilters> => {
    const response = await consoleApi.get<CatalogFilters>('/model-catalog/filters');
    return response.data;
  },

  getExchangeRates: async (): Promise<ExchangeRates> => {
    const response = await consoleApi.get<ExchangeRates>('/model-catalog/exchange-rates');
    return response.data;
  },
};

export interface ExchangeRates {
  usd_cny: number;
  updated_at: string;
  source: string;
}

// ==================== Prompt Templates ====================

export interface PromptTemplate {
  id: string;
  workspace_id: string;
  name: string;
  description?: string;
  template: string;
  mode: string;
  variables_schema?: Record<string, unknown>;
  tags: string[];
  is_published: boolean;
  version: number;
  creator_id: string;
  created_at: string;
  updated_at: string;
}

export interface PromptTemplateSummary {
  id: string;
  name: string;
  description?: string;
  mode: string;
  tags: string[];
  is_published: boolean;
  version: number;
  creator_id: string;
  created_at: string;
  updated_at: string;
}

interface PromptTemplateListResponse {
  data: PromptTemplateSummary[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export interface PromptTemplateListParams extends PaginationParams {
  search?: string;
  tag?: string;
}

export const promptTemplatesApi = {
  list: async (params?: PromptTemplateListParams): Promise<PaginatedResponse<PromptTemplateSummary>> => {
    const response = await consoleApi.get<PromptTemplateListResponse>('/prompt-templates', { params });
    const { data, total, page, per_page, total_pages } = response.data;
    return { data, total, page, per_page, total_pages };
  },

  get: async (id: string): Promise<PromptTemplate> => {
    const response = await consoleApi.get<PromptTemplate>(`/prompt-templates/${id}`);
    return response.data;
  },

  create: async (data: {
    name: string;
    template: string;
    description?: string;
    mode?: string;
    variables_schema?: Record<string, unknown>;
    tags?: string[];
  }): Promise<PromptTemplate> => {
    const response = await consoleApi.post<PromptTemplate>('/prompt-templates', data);
    return response.data;
  },

  update: async (id: string, data: {
    name?: string;
    template?: string;
    description?: string;
    mode?: string;
    variables_schema?: Record<string, unknown>;
    tags?: string[];
    is_published?: boolean;
  }): Promise<PromptTemplate> => {
    const response = await consoleApi.patch<PromptTemplate>(`/prompt-templates/${id}`, data);
    return response.data;
  },

  delete: async (id: string): Promise<void> => {
    await consoleApi.delete(`/prompt-templates/${id}`);
  },

  listVersions: async (id: string): Promise<PromptTemplateSummary[]> => {
    const response = await consoleApi.get<{ versions: PromptTemplateSummary[] }>(`/prompt-templates/${id}/versions`);
    return response.data.versions;
  },

  publish: async (id: string): Promise<PromptTemplate> => {
    const response = await consoleApi.post<PromptTemplate>(`/prompt-templates/${id}/publish`);
    return response.data;
  },

  test: async (id: string, variables: Record<string, unknown>): Promise<string> => {
    const response = await consoleApi.post<{ rendered: string }>(`/prompt-templates/${id}/test`, { variables });
    return response.data.rendered;
  },

  listTags: async (): Promise<string[]> => {
    const response = await consoleApi.get<{ tags: string[] }>('/prompt-templates/tags');
    return response.data.tags;
  },
};

