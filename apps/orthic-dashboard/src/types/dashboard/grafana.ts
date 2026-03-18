/**
 * Grafana Compatibility Types
 *
 * Types for Grafana JSON format import/export.
 * Compatible with Grafana schemaVersion 39.
 */

// ==================== Grafana Dashboard ====================

/**
 * Grafana dashboard JSON format (schemaVersion 39)
 */
export interface GrafanaDashboard {
  uid: string;
  title: string;
  description?: string;
  tags: string[];
  timezone: 'browser' | 'utc' | string;
  schemaVersion: number;
  version: number;
  refresh?: string;
  time: {
    from: string;
    to: string;
  };
  panels: GrafanaPanel[];
  templating?: {
    list: GrafanaVariable[];
  };
  annotations?: {
    list: GrafanaAnnotation[];
  };
  editable?: boolean;
  graphTooltip?: 0 | 1 | 2;
  fiscalYearStartMonth?: number;
  liveNow?: boolean;
  weekStart?: string;
}

// ==================== Grafana Panel ====================

/**
 * Grafana panel format
 */
export interface GrafanaPanel {
  id: number;
  title: string;
  description?: string;
  type: string;
  gridPos: {
    x: number;
    y: number;
    w: number;
    h: number;
  };
  options?: Record<string, unknown>;
  fieldConfig?: GrafanaFieldConfig;
  targets?: GrafanaTarget[];
  collapsed?: boolean;
  panels?: GrafanaPanel[];
  pluginVersion?: string;
  datasource?: {
    type: string;
    uid: string;
  };
  transparent?: boolean;
  repeat?: string;
  repeatDirection?: 'h' | 'v';
  maxPerRow?: number;
}

/**
 * Grafana field configuration
 */
export interface GrafanaFieldConfig {
  defaults: {
    color?: {
      mode: 'palette-classic' | 'thresholds' | 'fixed' | string;
      fixedColor?: string;
    };
    unit?: string;
    decimals?: number;
    min?: number;
    max?: number;
    thresholds?: {
      mode: 'absolute' | 'percentage';
      steps: Array<{ value: number | null; color: string }>;
    };
    mappings?: Array<{
      type: 'value' | 'range' | 'regex' | 'special';
      options: Record<string, unknown>;
    }>;
    custom?: Record<string, unknown>;
  };
  overrides?: Array<{
    matcher: { id: string; options: unknown };
    properties: Array<{ id: string; value: unknown }>;
  }>;
}

// ==================== Grafana Target (Query) ====================

/**
 * Grafana query target
 */
export interface GrafanaTarget {
  refId: string;
  datasource?: {
    type: string;
    uid: string;
  };
  expr?: string;
  expression?: string;
  legendFormat?: string;
  range?: boolean;
  instant?: boolean;
  interval?: string;
  format?: 'time_series' | 'table' | 'heatmap';
  hide?: boolean;
  exemplar?: boolean;
  editorMode?: 'code' | 'builder';
}

// ==================== Grafana Variable ====================

/**
 * Grafana variable
 */
export interface GrafanaVariable {
  name: string;
  type: 'query' | 'custom' | 'constant' | 'datasource' | 'interval' | 'textbox' | 'adhoc';
  label?: string;
  hide?: 0 | 1 | 2;
  multi?: boolean;
  includeAll?: boolean;
  current?: {
    selected?: boolean;
    text: string | string[];
    value: string | string[];
  };
  query?: string | { query: string; refId: string };
  options?: Array<{
    selected?: boolean;
    text: string;
    value: string;
  }>;
  datasource?: {
    type: string;
    uid: string;
  };
  regex?: string;
  sort?: number;
  refresh?: number;
  definition?: string;
}

// ==================== Grafana Annotation ====================

/**
 * Grafana annotation
 */
export interface GrafanaAnnotation {
  name: string;
  datasource?: {
    type: string;
    uid: string;
  };
  enable: boolean;
  hide?: boolean;
  iconColor?: string;
  expr?: string;
  builtIn?: number;
  step?: string;
  titleFormat?: string;
  textFormat?: string;
  tagsField?: string;
}

// ==================== Built-in Dashboard Types ====================

/**
 * Built-in dashboard type identifiers
 * Includes both legacy tabs (routes, keys, providers, errors) and new redesigned tabs (traffic, performance, security)
 */
export type BuiltInDashboardType =
  | 'overview'
  | 'routes'    // legacy
  | 'keys'      // legacy
  | 'providers' // legacy
  | 'errors'    // legacy
  | 'costs'
  | 'traffic'     // new
  | 'performance' // new
  | 'security'    // new
  | 'reliability' // new - Provider Health, Fallback, Retry, Concurrency
  | 'end-users';  // new - Per-user analytics

/**
 * Built-in dashboard metadata
 */
export interface BuiltInDashboardMeta {
  type: BuiltInDashboardType;
  title: string;
  description: string;
  icon: string;
}

/**
 * Built-in dashboard registry
 */
export const BUILT_IN_DASHBOARDS: BuiltInDashboardMeta[] = [
  {
    type: 'overview',
    title: 'Overview',
    description: 'System overview with key metrics',
    icon: 'LayoutDashboard',
  },
  {
    type: 'routes',
    title: 'Routes',
    description: 'Route performance and traffic',
    icon: 'Route',
  },
  {
    type: 'keys',
    title: 'API Keys',
    description: 'API key usage and quotas',
    icon: 'Key',
  },
  {
    type: 'providers',
    title: 'Providers',
    description: 'Provider performance and costs',
    icon: 'Cloud',
  },
  {
    type: 'errors',
    title: 'Errors',
    description: 'Error rates and analysis',
    icon: 'AlertTriangle',
  },
  {
    type: 'costs',
    title: 'Costs',
    description: 'Cost tracking and billing',
    icon: 'DollarSign',
  },
];
