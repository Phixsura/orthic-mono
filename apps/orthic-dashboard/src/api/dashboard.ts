/**
 * Dashboard API Client
 *
 * Provides API methods for dashboard projects and custom dashboards.
 */

import { consoleApi } from './client';

// ==================== Generated Types ====================
// Types are derived from Rust DTOs via OpenAPI → openapi-typescript.
// Run `pnpm run generate-api` to regenerate after backend DTO changes.
// DO NOT hand-write types that exist in the OpenAPI schema.
import type { components } from './types/console';

export type DashboardProject = components['schemas']['DashboardProjectResponse'];

/**
 * Dashboard element (unified array - Grafana style)
 */
export interface DashboardElement {
  type: 'row' | 'panel';
  id: string;
  // Row-specific fields
  title?: string;
  collapsed?: boolean;
  // Panel-specific fields
  data?: DashboardPanel;
}

/**
 * Dashboard content structure (stored as JSONB)
 * Grafana-style format with unified elements array
 */
export interface DashboardContent {
  time: {
    preset: string;
    from?: string | null;
    to?: string | null;
    refreshInterval: number;
  };
  elements: DashboardElement[];
  variables: DashboardVariable[];
}

/**
 * Dashboard panel configuration
 */
export interface DashboardPanel {
  id: string;
  title: string;
  type: 'timeseries' | 'stat' | 'gauge' | 'table' | 'pie' | 'text';
  gridPos: {
    x: number;
    y: number;
    w: number;
    h: number;
  };
  queries?: DashboardQuery[];
  options?: Record<string, unknown>;
}

/**
 * Dashboard query configuration
 */
export interface DashboardQuery {
  id: string;
  metric: string;
  aggregation: 'rate' | 'sum' | 'avg' | 'min' | 'max' | 'count' | 'increase';
  filters?: Record<string, string>;
  groupBy?: string[];
  legendFormat?: string;
}

/**
 * Dashboard variable for templating
 */
export interface DashboardVariable {
  id: string;
  name: string;
  type: 'query' | 'custom' | 'constant' | 'interval';
  label?: string;
  current?: { text: string; value: string };
  options?: Array<{ text: string; value: string }>;
  query?: string;
}

// Dashboard with typed content (generated type has content: unknown)
export type Dashboard = Omit<components['schemas']['DashboardResponse'], 'content'> & {
  content: DashboardContent;
};

export type DashboardSummary = components['schemas']['DashboardSummaryResponse'];

// ==================== Request/Response Types ====================

export type CreateDashboardProjectRequest = components['schemas']['CreateDashboardProjectRequest'];
export type UpdateDashboardProjectRequest = components['schemas']['UpdateDashboardProjectRequest'];

// Create/Update requests use typed DashboardContent (generated type has content: unknown)
export type CreateDashboardRequest = Omit<components['schemas']['CreateDashboardRequest'], 'content'> & {
  content: DashboardContent;
};
export type UpdateDashboardRequest = Omit<components['schemas']['UpdateDashboardRequest'], 'content'> & {
  content?: DashboardContent;
};
export type DuplicateDashboardRequest = components['schemas']['DuplicateDashboardRequest'];
export type ImportGrafanaRequest = components['schemas']['ImportGrafanaDashboardRequest'];

export interface ListDashboardsParams {
  project_id?: string;
  tag?: string;
  title?: string;
}

interface DashboardProjectListResponse {
  projects: DashboardProject[];
}

interface DashboardListResponse {
  dashboards: DashboardSummary[];
}

interface ExportDashboardResponse {
  grafana_json: Record<string, unknown>;
}

// DashboardVersion with typed content (generated type has content: unknown)
export type DashboardVersion = Omit<components['schemas']['DashboardVersionResponse'], 'content'> & {
  content: DashboardContent;
};

export type DashboardVersionListItem = components['schemas']['DashboardVersionListItem'];

interface DashboardVersionListResponse {
  versions: DashboardVersionListItem[];
}

export interface CreateVersionRequest {
  message?: string;
}

export interface RestoreVersionRequest {
  version: number;
}

// ==================== API Client ====================

/**
 * Dashboard Projects API
 */
export const dashboardProjectsApi = {
  /**
   * List all dashboard projects.
   * Note: This endpoint is unpaginated. Add pagination when the dataset grows.
   */
  list: async (): Promise<DashboardProject[]> => {
    const response = await consoleApi.get<DashboardProjectListResponse>('/dashboard-projects');
    return response.data.projects;
  },

  /**
   * Get a dashboard project by ID
   */
  get: async (id: string): Promise<DashboardProject> => {
    const response = await consoleApi.get<DashboardProject>(`/dashboard-projects/${id}`);
    return response.data;
  },

  /**
   * Create a new dashboard project
   */
  create: async (data: CreateDashboardProjectRequest): Promise<DashboardProject> => {
    const response = await consoleApi.post<DashboardProject>('/dashboard-projects', data);
    return response.data;
  },

  /**
   * Update a dashboard project
   */
  update: async (id: string, data: UpdateDashboardProjectRequest): Promise<DashboardProject> => {
    const response = await consoleApi.patch<DashboardProject>(`/dashboard-projects/${id}`, data);
    return response.data;
  },

  /**
   * Delete a dashboard project (cascades to dashboards)
   */
  delete: async (id: string): Promise<void> => {
    await consoleApi.delete(`/dashboard-projects/${id}`);
  },
};

/**
 * Dashboards API
 */
export const dashboardsApi = {
  /**
   * List dashboards.
   * Note: This endpoint is unpaginated. Add pagination when the dataset grows.
   */
  list: async (params?: ListDashboardsParams): Promise<DashboardSummary[]> => {
    const response = await consoleApi.get<DashboardListResponse>('/dashboards', { params });
    return response.data.dashboards;
  },

  /**
   * Get a dashboard by ID (with full content)
   */
  get: async (id: string): Promise<Dashboard> => {
    const response = await consoleApi.get<Dashboard>(`/dashboards/${id}`);
    return response.data;
  },

  /**
   * Create a new dashboard
   */
  create: async (data: CreateDashboardRequest): Promise<Dashboard> => {
    const response = await consoleApi.post<Dashboard>('/dashboards', data);
    return response.data;
  },

  /**
   * Update a dashboard
   */
  update: async (id: string, data: UpdateDashboardRequest): Promise<Dashboard> => {
    const response = await consoleApi.patch<Dashboard>(`/dashboards/${id}`, data);
    return response.data;
  },

  /**
   * Delete a dashboard
   */
  delete: async (id: string): Promise<void> => {
    await consoleApi.delete(`/dashboards/${id}`);
  },

  /**
   * Duplicate a dashboard
   */
  duplicate: async (id: string, data: DuplicateDashboardRequest): Promise<Dashboard> => {
    const response = await consoleApi.post<Dashboard>(`/dashboards/${id}/duplicate`, data);
    return response.data;
  },

  /**
   * Import a Grafana dashboard
   */
  import: async (data: ImportGrafanaRequest): Promise<Dashboard> => {
    const response = await consoleApi.post<Dashboard>('/dashboards/import', data);
    return response.data;
  },

  /**
   * Export a dashboard as Grafana JSON
   */
  export: async (id: string): Promise<Record<string, unknown>> => {
    const response = await consoleApi.get<ExportDashboardResponse>(`/dashboards/${id}/export`);
    return response.data.grafana_json;
  },

  // ==================== Version Management ====================

  /**
   * List version history for a dashboard
   */
  listVersions: async (id: string, limit?: number): Promise<DashboardVersionListItem[]> => {
    const response = await consoleApi.get<DashboardVersionListResponse>(
      `/dashboards/${id}/versions`,
      { params: { limit } }
    );
    return response.data.versions;
  },

  /**
   * Create a version snapshot
   */
  createVersion: async (id: string, data?: CreateVersionRequest): Promise<DashboardVersion> => {
    const response = await consoleApi.post<DashboardVersion>(`/dashboards/${id}/versions`, data);
    return response.data;
  },

  /**
   * Get a specific version
   */
  getVersion: async (id: string, version: number): Promise<DashboardVersion> => {
    const response = await consoleApi.get<DashboardVersion>(`/dashboards/${id}/versions/${version}`);
    return response.data;
  },

  /**
   * Restore a dashboard to a previous version
   */
  restore: async (id: string, version: number): Promise<Dashboard> => {
    const response = await consoleApi.post<Dashboard>(`/dashboards/${id}/restore`, { version });
    return response.data;
  },
};
