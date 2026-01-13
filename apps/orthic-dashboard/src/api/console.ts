import { consoleApi, PaginatedResponse, PaginationParams } from './client';

// ==================== API Keys ====================
export interface ApiKey {
  id: string;
  name: string | null;
  description: string | null;
  key_prefix: string;  // Backend uses key_prefix
  workspace_id: string;
  organization_id: string;
  creator_id: string;
  allowed_route_ids: string[] | null;
  rpm_limit: number | null;
  tpm_limit: number | null;
  rpd_limit: number | null;
  tpd_limit: number | null;
  enabled: boolean;
  expires_at: string | null;
  last_used_at: string | null;
  metadata: Record<string, unknown> | null;
  created_at: string;
  updated_at: string;
}

export interface CreateApiKeyRequest {
  name: string;
  description?: string;
  expires_at?: string;
  metadata?: Record<string, unknown>;
}

// Backend returns ApiKey fields flattened + secret
export interface CreateApiKeyResponse extends ApiKey {
  secret: string; // Only returned on creation
}

// Backend response format for API key list
interface ApiKeyListResponse {
  keys: ApiKey[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export const apiKeysApi = {
  list: async (params?: PaginationParams & { enabled?: boolean }) => {
    const response = await consoleApi.get<ApiKeyListResponse>('/keys', { params });
    // Transform to match the expected format by consuming components
    return { data: response.data.keys, ...response.data };
  },

  get: async (id: string) => {
    const response = await consoleApi.get<ApiKey>(`/keys/${id}`);
    return response.data;
  },

  create: async (data: CreateApiKeyRequest) => {
    const response = await consoleApi.post<CreateApiKeyResponse>('/keys', data);
    return response.data;
  },

  update: async (id: string, data: Partial<Pick<ApiKey, 'name' | 'description' | 'enabled' | 'expires_at' | 'metadata'>>) => {
    const response = await consoleApi.patch<ApiKey>(`/keys/${id}`, data);
    return response.data;
  },

  delete: async (id: string) => {
    await consoleApi.delete(`/keys/${id}`);
  },

  rotate: async (id: string) => {
    const response = await consoleApi.post<{ secret: string }>(`/keys/${id}/rotate`);
    return response.data;
  },
};

// ==================== Providers ====================
export interface CustomHeader {
  name: string;
  value: string;
}

export interface Provider {
  id: string;
  name: string;
  provider_type: string;
  mode: string;
  base_url: string;
  has_api_key: boolean;
  has_custom_headers: boolean;
  source: 'platform' | 'byok';
  workspace_id: string;
  organization_id: string;
  creator_id: string;
  enabled: boolean;
  metadata: Record<string, unknown> | null;
  created_at: string;
  updated_at: string;
}

export interface CreateProviderRequest {
  name: string;
  provider_type: string;
  api_key?: string;
  base_url?: string;
  custom_headers?: CustomHeader[];
  models?: string[];
  enabled?: boolean;
  metadata?: Record<string, unknown>;
}

// Backend response format for provider list
interface ProviderListResponse {
  providers: Provider[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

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

// Persisted provider model (from database)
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
  list: async (params?: { source?: string; provider_type?: string; enabled?: boolean; page?: number; per_page?: number }) => {
    const response = await consoleApi.get<ProviderListResponse>('/providers', { params });
    // Transform to match the expected format by consuming components
    return { data: response.data.providers, ...response.data };
  },

  get: async (id: string) => {
    const response = await consoleApi.get<Provider>(`/providers/${id}`);
    return response.data;
  },

  create: async (data: CreateProviderRequest) => {
    const response = await consoleApi.post<Provider>('/providers', data);
    return response.data;
  },

  update: async (id: string, data: Partial<Omit<CreateProviderRequest, 'type'>>) => {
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

// Routing strategies for RouteConfig
export type RoutingStrategy = 'single' | 'fallback' | 'weighted' | 'round_robin' | 'semantic' | 'smart';

// PII action settings
export type PiiAction = 'mask' | 'block' | 'allow';

// Route features parsed from active config YAML
export interface RouteFeatures {
  has_guardrails: boolean;   // guardrails section exists (PII, injection, content filter)
  has_cache: boolean;        // cache.exact or cache.semantic enabled
  has_quota: boolean;        // quota section exists (rpm, tpm, budget)
  has_prompt: boolean;       // prompt section exists (system prompt template)
  has_transform: boolean;    // transform section exists
  has_logging: boolean;      // logging.enabled = true
  has_retry: boolean;        // routing.retry exists
}

// Route summary (list view) - matches RouteSummaryResponse from backend
export interface Route {
  id: string;
  name: string;
  description: string | null;
  tags: string[] | null;
  enabled: boolean;
  rpm_limit: number | null;
  tpm_limit: number | null;
  rpd_limit: number | null;
  tpd_limit: number | null;
  pii_action: PiiAction | null;
  metadata: Record<string, unknown> | null;
  // Derived from active config
  primary_provider_id: string | null;
  primary_model: string | null;
  config_id: string | null;
  strategy: RoutingStrategy | null;
  // Features parsed from active config YAML (optional, backend may not return this yet)
  features: RouteFeatures | null;
  created_at: string;
  updated_at: string;
}

// Route configuration with YAML - matches RouteConfigResponse from backend
export interface RouteConfig {
  id: string;
  route_id: string;
  tag: string;
  strategy: RoutingStrategy;
  config_yaml: string;
  primary_provider_id: string | null;
  primary_model: string | null;
  is_active: boolean;
  metadata: Record<string, unknown> | null;
  created_at: string;
  updated_at: string;
}

// Full route with all configs - matches RouteDetailResponse from backend
export interface RouteWithConfigs {
  id: string;
  name: string;
  description: string | null;
  tags: string[] | null;
  enabled: boolean;
  rpm_limit: number | null;
  tpm_limit: number | null;
  rpd_limit: number | null;
  tpd_limit: number | null;
  pii_action: PiiAction | null;
  metadata: Record<string, unknown> | null;
  created_at: string;
  updated_at: string;
  configs: RouteConfig[];
  active_config: RouteConfig | null;
}

// Request to create a new route config
export interface CreateRouteConfigRequest {
  tag?: string;
  alias?: string;
  strategy: RoutingStrategy;
  config_yaml: string;
  metadata?: Record<string, unknown>;
}

// Request to create a new route
export interface CreateRouteRequest {
  name: string;
  description?: string;
  tags?: string[];
  rpm_limit?: number;
  tpm_limit?: number;
  rpd_limit?: number;
  tpd_limit?: number;
  pii_action?: PiiAction;
  metadata?: Record<string, unknown>;
  initial_config?: CreateRouteConfigRequest;
}

// Request to update a route
export interface UpdateRouteRequest {
  name?: string;
  description?: string;
  tags?: string[];
  enabled?: boolean;
  rpm_limit?: number;
  tpm_limit?: number;
  rpd_limit?: number;
  tpd_limit?: number;
  pii_action?: PiiAction;
  metadata?: Record<string, unknown>;
}

// Request to update a route config
export interface UpdateRouteConfigRequest {
  tag?: string;
  strategy?: RoutingStrategy;
  config_yaml?: string;
  metadata?: Record<string, unknown>;
}

// Backend response format for route list
interface RouteListResponse {
  routes: Route[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

export const routesApi = {
  list: async (params?: PaginationParams & { enabled?: boolean }) => {
    const response = await consoleApi.get<RouteListResponse>('/routes', { params });
    // Transform to match the expected format by consuming components
    return { data: response.data.routes, ...response.data };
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
    const response = await consoleApi.patch<RouteWithConfigs>(`/routes/${id}`, data);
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
    const response = await consoleApi.post<RouteConfig>(`/routes/${routeId}/configs/${configId}/activate`);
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
    try {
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
          { id: 'input_tokens', query: { metric: 'orthic_gateway_input_tokens_total', aggregation: 'rate', filters, time_range: timeRange } },
          { id: 'output_tokens', query: { metric: 'orthic_gateway_output_tokens_total', aggregation: 'rate', filters, time_range: timeRange } },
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
    } catch {
      // Return empty data if metrics not available
      return {
        total_requests: 0,
        successful_requests: 0,
        failed_requests: 0,
        success_rate: 100,
        total_input_tokens: 0,
        total_output_tokens: 0,
        total_tokens: 0,
        total_cost: 0,
        total_cost_formatted: '$0.00',
        avg_latency_ms: null,
      };
    }
  },

  /**
   * Get time series data via VictoriaMetrics range query
   */
  getTimeseries: async (params?: UsageQueryParams & { bucket_size?: string }): Promise<TimeSeriesResponse> => {
    try {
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
    } catch {
      return { data: [], bucket_size: '15m' };
    }
  },

  /**
   * Get usage by route via VictoriaMetrics grouped query
   */
  getByRoute: async (params?: UsageQueryParams): Promise<RouteUsageListResponse> => {
    try {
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
    } catch {
      return { items: [], total: 0, page: 1, per_page: 0, total_pages: 0 };
    }
  },

  /**
   * Get usage by API key via VictoriaMetrics grouped query
   */
  getByApiKey: async (params?: UsageQueryParams): Promise<ApiKeyUsageListResponse> => {
    try {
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
    } catch {
      return { items: [], total: 0, page: 1, per_page: 0, total_pages: 0 };
    }
  },

  /**
   * Get usage by model via VictoriaMetrics grouped query
   */
  getByModel: async (params?: UsageQueryParams): Promise<ModelUsageListResponse> => {
    try {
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
    } catch {
      return { items: [] };
    }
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
export interface ChatLog {
  logid: string;
  api_key_id: string | null;
  workspace_id: string | null;
  organization_id: string | null;
  model: string | null;
  provider: string | null;
  provider_id: string | null;
  route_id: string | null;
  is_streaming: boolean | null;
  prompt_content: string | null;
  response_content: string | null;
  tools_used: unknown[] | null;
  fallback_used: boolean | null;
  fallback_from_route_id: string | null;
  tokens_in: number | null;
  tokens_out: number | null;
  tokens_total: number | null;
  cost_usd: number | null;
  latency_ms: number | null;
  ttft_ms: number | null;
  status: string;
  status_code: number | null;
  error_message: string | null;
  risk_level: string | null;
  risk_types: string[] | null;
  created_at: string;
}

export const chatLogsApi = {
  list: async (
    params?: PaginationParams & {
      api_key_id?: string;
      route_id?: string;
      start_date?: string;
      end_date?: string;
    }
  ) => {
    const response = await consoleApi.get<PaginatedResponse<ChatLog>>('/chat-logs', { params });
    return response.data;
  },

  get: async (id: string) => {
    const response = await consoleApi.get<ChatLog & { request: unknown; response: unknown }>(`/chat-logs/${id}`);
    return response.data;
  },
};

// ==================== Settings ====================
export const settingsApi = {
  list: async () => {
    const response = await consoleApi.get<Record<string, unknown>>('/settings');
    return response.data;
  },

  get: async (key: string) => {
    const response = await consoleApi.get<{ value: unknown }>(`/settings/${key}`);
    return response.data;
  },

  set: async (key: string, value: unknown) => {
    const response = await consoleApi.put<{ value: unknown }>(`/settings/${key}`, { value });
    return response.data;
  },
};
