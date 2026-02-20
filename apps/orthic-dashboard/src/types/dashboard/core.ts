/**
 * Core Dashboard Types
 *
 * Shared types for both built-in and custom dashboards.
 * These are the fundamental building blocks for all dashboard functionality.
 */

import type { Aggregation } from '@/api/metrics';

// ==================== Datasource ====================

/**
 * Datasource reference for Grafana compatibility
 */
export interface DatasourceRef {
  /** Datasource type (e.g., "prometheus", "loki") */
  type: string;
  /** Datasource UID */
  uid: string;
}

// ==================== Grid Position ====================

/**
 * Panel grid position (Grafana-compatible 24-column grid)
 */
export interface GridPosition {
  x: number; // Column (0-23 for 24-column grid)
  y: number; // Row (0-based, auto-increments)
  w: number; // Width in columns (1-24)
  h: number; // Height in rows (1 row = 30px)
}

// ==================== Panel Query ====================

/**
 * Panel query configuration
 */
export interface PanelQuery {
  /** Unique query identifier within the panel */
  id: string;
  /** Metric name (e.g., orthic_gateway_requests_total) */
  metric: string;
  /** Aggregation method */
  aggregation: Aggregation;
  /** Label filters */
  filters?: Record<string, string | string[]>;
  /** Group by labels */
  groupBy?: string[];
  /** Query legend (for chart legend) */
  legend?: string;
  /** Query color (hex) */
  color?: string;
  /** Datasource reference (Grafana compatibility) */
  datasource?: DatasourceRef;
}

// ==================== Panel Types ====================

/**
 * Panel visualization type
 */
export type PanelType = 'timeseries' | 'pie' | 'gauge' | 'stat' | 'text' | 'table';

/**
 * Time series chart style
 */
export type TimeSeriesStyle = 'line' | 'area' | 'bars';

/**
 * Time series panel options
 */
export interface TimeSeriesOptions {
  style: TimeSeriesStyle;
  showLegend: boolean;
  legendPosition?: 'bottom' | 'right';
  legendMode?: 'list' | 'table';
  legendValues?: {
    min?: boolean;
    max?: boolean;
    avg?: boolean;
    current?: boolean;
    total?: boolean;
  };
  stacked: boolean;
  fill: number; // 0-1 opacity for area fill
  lineWidth: number;
  pointSize: number;
  yAxisLabel?: string;
  yAxisUnit?: string;
}

/**
 * Pie chart panel options
 */
export interface PieOptions {
  showLegend: boolean;
  legendPosition?: 'bottom' | 'right';
  legendMode?: 'list' | 'table';
  legendValues?: {
    min?: boolean;
    max?: boolean;
    avg?: boolean;
    current?: boolean;
    total?: boolean;
  };
  showLabels: boolean;
  donut: boolean;
}

/**
 * Gauge panel options
 */
export interface GaugeOptions {
  min: number;
  max: number;
  thresholds: { value: number; color: string }[];
  unit?: string;
}

/**
 * Stat panel options
 */
export interface StatOptions {
  colorMode: 'value' | 'background' | 'none';
  graphMode: 'none' | 'area';
  textMode: 'auto' | 'value' | 'value_and_name' | 'name';
  unit?: string;
  decimals?: number;
  thresholds?: { value: number; color: string }[];
}

/**
 * Text panel options
 */
export interface TextOptions {
  content: string;
  mode: 'markdown' | 'html';
}

/**
 * Table panel options
 */
export interface TableOptions {
  showLegend?: boolean;
  legendPosition?: 'bottom' | 'right';
  legendMode?: 'list' | 'table';
  legendValues?: {
    min?: boolean;
    max?: boolean;
    avg?: boolean;
    current?: boolean;
    total?: boolean;
  };
}

/**
 * Union of all panel options
 */
export type PanelOptions =
  | { type: 'timeseries'; options: TimeSeriesOptions }
  | { type: 'pie'; options: PieOptions }
  | { type: 'gauge'; options: GaugeOptions }
  | { type: 'stat'; options: StatOptions }
  | { type: 'text'; options: TextOptions }
  | { type: 'table'; options: TableOptions };

// ==================== Panel ====================

/**
 * Dashboard panel definition
 */
export interface Panel {
  /** Unique panel ID (string format) */
  id: string;
  /** Grafana-compatible numeric ID (preserved on import/export) */
  grafanaId?: number;
  /** Panel title */
  title: string;
  /** Panel description */
  description?: string;
  /** Panel type */
  type: PanelType;
  /** Grid position */
  gridPos: GridPosition;
  /** Queries for data panels (not for text) */
  queries?: PanelQuery[];
  /** Panel-specific options */
  options: PanelOptions;
  /** Whether panel is collapsed (for row panels) */
  collapsed?: boolean;
  /** Datasource reference (Grafana compatibility) */
  datasource?: DatasourceRef;
  /** Variable name to repeat panel by (Grafana compatibility) */
  repeat?: string;
  /** Repeat direction: horizontal or vertical */
  repeatDirection?: 'h' | 'v';
  /** Maximum panels per row when repeating horizontally */
  maxPerRow?: number;
  /** Drilldown configuration for click interactions */
  drilldown?: {
    /** Target tab to navigate to */
    targetTab?: 'overview' | 'traffic' | 'performance' | 'costs' | 'security';
    /** Filter dimension to set on click */
    filterDimension?: string;
    /** Whether clicking opens a detail panel */
    openDetail?: boolean;
  };
}

// ==================== Dashboard Time & Variables ====================

/**
 * Time range preset
 */
export type TimeRangePreset =
  | '15m'
  | '30m'
  | '1h'
  | '3h'
  | '6h'
  | '12h'
  | '24h'
  | '2d'
  | '7d'
  | '30d'
  | 'custom';

/**
 * Dashboard time settings
 */
export interface DashboardTimeSettings {
  preset: TimeRangePreset;
  from?: string;
  to?: string;
  refreshInterval: number;
}

/**
 * Variable type (Grafana-compatible)
 */
export type VariableType =
  | 'query'
  | 'custom'
  | 'constant'
  | 'datasource'
  | 'interval'
  | 'textbox'
  | 'adhoc';

/**
 * Variable option
 */
export interface VariableOption {
  text: string;
  value: string;
  selected?: boolean;
}

/**
 * Dashboard variable for templating (Grafana-compatible)
 */
export interface DashboardVariable {
  name: string;
  label: string;
  type: VariableType;
  current: {
    text: string | string[];
    value: string | string[];
    selected?: boolean;
  };
  multi?: boolean;
  includeAll?: boolean;
  hide?: 0 | 1 | 2;
  sort?: number;
  query?: string | { query: string; refId: string };
  datasource?: DatasourceRef;
  regex?: string;
  refresh?: 0 | 1 | 2;
  definition?: string;
  options?: VariableOption[];
  value?: string;
  filters?: Array<{
    key: string;
    operator: string;
    value: string;
  }>;
  /** @deprecated Use query instead */
  labelName?: string;
  /** @deprecated Use datasource/query instead */
  metric?: string;
  /** @deprecated Use options instead */
  customOptions?: { label: string; value: string }[];
}

/**
 * Dashboard annotation (Grafana-compatible)
 */
export interface Annotation {
  id: string;
  name: string;
  enable: boolean;
  hide?: boolean;
  iconColor?: string;
  datasource?: DatasourceRef;
  expr?: string;
  builtIn?: number;
  step?: string;
  titleFormat?: string;
  textFormat?: string;
  tagsField?: string;
}

/**
 * Dashboard link type
 */
export type DashboardLinkType = 'dashboards' | 'link';

/**
 * Dashboard link
 */
export interface DashboardLink {
  id: string;
  type: DashboardLinkType;
  title: string;
  url?: string;
  targetBlank?: boolean;
  keepTime?: boolean;
  includeVars?: boolean;
  asDropdown?: boolean;
  tags?: string[];
  icon?: string;
  tooltip?: string;
}

/**
 * Alert severity
 */
export type AlertSeverity = 'critical' | 'error' | 'warning' | 'info';

/**
 * Alert state
 */
export type AlertState = 'ok' | 'alerting' | 'pending' | 'nodata' | 'paused';

/**
 * Alert condition
 */
export interface AlertCondition {
  type: 'query' | 'threshold';
  query?: {
    queryRef: string;
    params: string[];
  };
  reducer?: {
    type: 'avg' | 'sum' | 'min' | 'max' | 'count' | 'last' | 'median' | 'diff' | 'percent_diff';
    params: string[];
  };
  evaluator?: {
    type: 'gt' | 'lt' | 'within_range' | 'outside_range' | 'no_value';
    params: number[];
  };
}

/**
 * Alert notification
 */
export interface AlertNotification {
  uid: string;
  name?: string;
}

/**
 * Alert rule
 */
export interface AlertRule {
  id: string;
  panelId: string;
  name: string;
  message?: string;
  frequency?: string;
  for?: string;
  noDataState?: 'alerting' | 'no_data' | 'keep_state' | 'ok';
  executionErrorState?: 'alerting' | 'keep_state';
  severity?: AlertSeverity;
  conditions?: AlertCondition[];
  notifications?: AlertNotification[];
  labels?: Record<string, string>;
  annotations?: Record<string, string>;
  enabled?: boolean;
}

// ==================== Dashboard ====================

/**
 * Base dashboard definition
 */
export interface Dashboard {
  id: string;
  title: string;
  description?: string;
  tags?: string[];
  time: DashboardTimeSettings;
  variables?: DashboardVariable[];
  annotations?: Annotation[];
  links?: DashboardLink[];
  alerts?: AlertRule[];
  panels: Panel[];
  version: number;
  createdAt: string;
  updatedAt: string;
}

// ==================== Factories ====================

let grafanaIdCounter = 1;

export function resetGrafanaIdCounter(startValue = 1): void {
  grafanaIdCounter = startValue;
}

export function getNextGrafanaId(): number {
  return grafanaIdCounter++;
}

export function createDefaultTimeSeriesOptions(): TimeSeriesOptions {
  return {
    style: 'line',
    showLegend: true,
    stacked: false,
    fill: 0.1,
    lineWidth: 2,
    pointSize: 0,
  };
}

export function createDefaultPieOptions(): PieOptions {
  return {
    showLegend: true,
    showLabels: true,
    donut: false,
  };
}

export function createDefaultGaugeOptions(): GaugeOptions {
  return {
    min: 0,
    max: 100,
    thresholds: [
      { value: 0, color: '#00ff00' },
      { value: 70, color: '#ffff00' },
      { value: 90, color: '#ff0000' },
    ],
  };
}

export function createDefaultStatOptions(): StatOptions {
  return {
    colorMode: 'value',
    graphMode: 'area',
    textMode: 'auto',
    decimals: 2,
  };
}

export function createDefaultTextOptions(): TextOptions {
  return {
    content: '# Title\n\nAdd your content here.',
    mode: 'markdown',
  };
}

export function createPanel(
  type: PanelType,
  title: string,
  gridPos?: Partial<GridPosition>
): Panel {
  const id = `pn_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`;

  const defaultGridPos: GridPosition = {
    x: gridPos?.x ?? 0,
    y: gridPos?.y ?? 0,
    w: gridPos?.w ?? 12,
    h: gridPos?.h ?? 9,
  };

  let options: PanelOptions;
  switch (type) {
    case 'timeseries':
      options = { type: 'timeseries', options: createDefaultTimeSeriesOptions() };
      break;
    case 'pie':
      options = { type: 'pie', options: createDefaultPieOptions() };
      break;
    case 'gauge':
      options = { type: 'gauge', options: createDefaultGaugeOptions() };
      break;
    case 'stat':
      options = { type: 'stat', options: createDefaultStatOptions() };
      break;
    case 'text':
      options = { type: 'text', options: createDefaultTextOptions() };
      break;
    case 'table':
      options = { type: 'table', options: {} };
      break;
  }

  return {
    id,
    grafanaId: getNextGrafanaId(),
    title,
    type,
    gridPos: defaultGridPos,
    queries: type !== 'text' ? [] : undefined,
    options,
  };
}

export function createDashboard(title: string): Dashboard {
  const id = `db_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`;
  const now = new Date().toISOString();

  return {
    id,
    title,
    time: {
      preset: '1h',
      refreshInterval: 30,
    },
    panels: [],
    version: 1,
    createdAt: now,
    updatedAt: now,
  };
}

export function createPanelQuery(metric: string, aggregation: Aggregation = 'rate'): PanelQuery {
  return {
    id: `qy_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
    metric,
    aggregation,
  };
}
