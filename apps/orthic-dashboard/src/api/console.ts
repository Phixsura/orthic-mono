import { consoleApi, PaginatedResponse, PaginationParams } from './client';

// ==================== API Keys ====================
export interface ApiKey {
  id: string;
  name: string | null;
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

  update: async (id: string, data: Partial<Pick<ApiKey, 'name' | 'enabled' | 'expires_at' | 'metadata'>>) => {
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
export interface Provider {
  id: string;
  name: string;
  provider_type: string;
  mode: string;
  base_url: string;
  has_api_key: boolean;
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
  api_key: string;
  base_url?: string;
  models?: string[];
  enabled?: boolean;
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
};

// ==================== Routes ====================

// Routing strategies for RouteConfig
export type RoutingStrategy = 'single' | 'fallback' | 'weighted' | 'round_robin' | 'semantic' | 'smart';

// PII action settings
export type PiiAction = 'mask' | 'block' | 'allow';

// Route summary (list view) - matches RouteSummaryResponse from backend
export interface Route {
  id: string;
  name: string;
  description: string | null;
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
}

export const usageApi = {
  getOverview: async (params?: UsageQueryParams) => {
    const response = await consoleApi.get<UsageOverview>('/usage/overview', { params });
    return response.data;
  },

  getTimeseries: async (params?: UsageQueryParams & { bucket_size?: 'hour' | 'day' | 'week' | 'month' }) => {
    const response = await consoleApi.get<TimeSeriesResponse>('/usage/timeseries', { params });
    return response.data;
  },

  getByRoute: async (params?: UsageQueryParams) => {
    const response = await consoleApi.get<RouteUsageListResponse>('/usage/by-route', { params });
    return response.data;
  },

  getByApiKey: async (params?: UsageQueryParams) => {
    const response = await consoleApi.get<ApiKeyUsageListResponse>('/usage/by-api-key', { params });
    return response.data;
  },

  getByModel: async (params?: UsageQueryParams) => {
    const response = await consoleApi.get<ModelUsageListResponse>('/usage/by-model', { params });
    return response.data;
  },

  getRealtime: async (period: 'hour' | 'day' = 'hour') => {
    const response = await consoleApi.get<UsageOverview>('/usage/realtime', { params: { period } });
    return response.data;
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
