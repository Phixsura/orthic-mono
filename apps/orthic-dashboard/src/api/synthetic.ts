import { consoleApi } from './client';

// ==================== Types ====================

export interface ScenarioOverrides {
  latency_ms?: [number, number];
  tokens?: [number, number];
  error_rate?: number;
  error_type?: string;
}

export interface ScenarioConfig {
  scenario_id: string;
  weight: number;
  overrides?: ScenarioOverrides;
}

export interface SyntheticStats {
  success_count: number;
  error_count: number;
  total_tokens: number;
  avg_latency_ms: number;
}

export interface SyntheticConfig {
  id: string;
  workspace_id: string;
  enabled: boolean;
  requests_per_minute: number;
  scenarios: ScenarioConfig[];
  route_id?: string;
  api_key_id?: string;
  is_running: boolean;
  started_at?: string;
  stopped_at?: string;
  requests_sent: number;
  stats?: SyntheticStats;
}

export interface SyntheticStatus {
  enabled: boolean;
  is_running: boolean;
  config?: SyntheticConfig;
}

export interface ScenarioTemplate {
  id: string;
  name: string;
  description?: string;
  scenario_type: string;
  config: ScenarioOverrides;
  is_system: boolean;
}

export interface StartSyntheticRequest {
  requests_per_minute: number;
  scenarios: ScenarioConfig[];
  route_id?: string;
  api_key_id?: string;
}

export interface UpdateSyntheticRequest {
  requests_per_minute?: number;
  scenarios?: ScenarioConfig[];
  route_id?: string;
  api_key_id?: string;
}

export interface TestSyntheticRequest {
  scenario_id: string;
  overrides?: ScenarioOverrides;
}

export interface TestTokens {
  input: number;
  output: number;
}

export interface TestSyntheticResponse {
  success: boolean;
  latency_ms: number;
  tokens?: TestTokens;
  error?: string;
  metrics_recorded: string[];
}

export interface SyntheticActionResponse {
  success: boolean;
  message: string;
}

// ==================== API ====================

export const syntheticApi = {
  /** Get current synthetic traffic status */
  getStatus: async () => {
    const response = await consoleApi.get<SyntheticStatus>('/synthetic/status');
    return response.data;
  },

  /** Get current synthetic traffic config */
  getConfig: async () => {
    const response = await consoleApi.get<SyntheticConfig>('/synthetic/config');
    return response.data;
  },

  /** List available scenario templates */
  listScenarios: async (systemOnly?: boolean) => {
    const params = systemOnly !== undefined ? { system_only: systemOnly } : undefined;
    const response = await consoleApi.get<{ scenarios: ScenarioTemplate[] }>('/synthetic/scenarios', { params });
    return response.data.scenarios;
  },

  /** Start synthetic traffic */
  start: async (data: StartSyntheticRequest) => {
    const response = await consoleApi.post<SyntheticActionResponse>('/synthetic/start', data);
    return response.data;
  },

  /** Stop synthetic traffic */
  stop: async () => {
    const response = await consoleApi.post<SyntheticActionResponse>('/synthetic/stop');
    return response.data;
  },

  /** Update synthetic traffic config */
  update: async (data: UpdateSyntheticRequest) => {
    const response = await consoleApi.patch<SyntheticConfig>('/synthetic/config', data);
    return response.data;
  },

  /** Send a single test request */
  test: async (data: TestSyntheticRequest) => {
    const response = await consoleApi.post<TestSyntheticResponse>('/synthetic/test', data);
    return response.data;
  },

  /** Enable synthetic traffic feature */
  enable: async () => {
    const response = await consoleApi.post<SyntheticActionResponse>('/synthetic/enable');
    return response.data;
  },

  /** Disable synthetic traffic feature */
  disable: async () => {
    const response = await consoleApi.post<SyntheticActionResponse>('/synthetic/disable');
    return response.data;
  },
};
