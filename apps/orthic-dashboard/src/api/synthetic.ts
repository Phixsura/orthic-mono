import { consoleApi } from './client';
import type { components } from './types/console';

// ==================== Types (from generated OpenAPI schema) ====================

export type ScenarioOverrides = components['schemas']['ScenarioOverridesDto'];
export type ScenarioConfig = components['schemas']['ScenarioConfigDto'];
export type SyntheticStats = components['schemas']['SyntheticStatsDto'];
export type SyntheticConfig = components['schemas']['SyntheticConfigResponse'];
export type SyntheticStatus = components['schemas']['SyntheticStatusResponse'];
export type StartSyntheticRequest = components['schemas']['StartSyntheticRequest'];
export type SyntheticActionResponse = components['schemas']['SyntheticActionResponse'];

// Hand-written: ScenarioTemplate is not exposed in the OpenAPI schema (backend returns
// it from a non-DTO internal list). Keep hand-written until the backend adds a DTO.
export interface ScenarioTemplate {
  id: string;
  name: string;
  description?: string;
  scenario_type: string;
  config: ScenarioOverrides;
  is_system: boolean;
}

// Hand-written: TestSyntheticRequest/Response are not in the OpenAPI schema.
// The /synthetic/test endpoint is not documented via utoipa.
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

// ==================== API ====================

export const syntheticApi = {
  /** Get current synthetic traffic status */
  getStatus: async () => {
    const response = await consoleApi.get<SyntheticStatus>('/synthetic/status');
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

  /** Send a single test request */
  test: async (data: TestSyntheticRequest) => {
    const response = await consoleApi.post<TestSyntheticResponse>('/synthetic/test', data);
    return response.data;
  },

};
