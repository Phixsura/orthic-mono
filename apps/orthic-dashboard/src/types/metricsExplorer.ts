/**
 * Metrics Explorer Types
 *
 * Types for the Grafana-style panel editor and query builder.
 */

// ==================== Visualization Types ====================

export type VisualizationType = 'line' | 'bar' | 'stat' | 'gauge' | 'table' | 'pie';

export type QueryBuilderTab = 'query' | 'transform' | 'alert';

// ==================== Operation Types ====================

export type OperationCategory =
  | 'aggregations'
  | 'range_functions'
  | 'functions'
  | 'binary_operations'
  | 'trigonometric'
  | 'time_functions';

export interface OperationParam {
  name: string;
  type: 'label' | 'number' | 'string';
  required?: boolean;
  default?: string | number;
}

export interface Operation {
  id: string;
  name: string;
  category: OperationCategory;
  description?: string;
  params?: OperationParam[];
}

export interface AppliedOperation {
  id: string;
  operation: Operation;
  params: Record<string, string | number | string[]>;
}

// ==================== Filter Types ====================

export type FilterOperator = '=' | '!=' | '=~' | '!~' | '>' | '<' | '>=' | '<=';

export interface FilterRow {
  id: string;
  label: string;
  operator: FilterOperator;
  value: string;
}

// ==================== Query Types ====================

export type QueryMode = 'builder' | 'code';

export type QueryType = 'range' | 'instant';

export const MIN_INTERVAL_OPTIONS = ['auto', '10s', '30s', '1m', '5m', '10m', '15m', '30m', '1h'] as const;

export type MinInterval = (typeof MIN_INTERVAL_OPTIONS)[number];

export interface Query {
  id: string;
  refId: string; // A, B, C, ...
  mode: QueryMode;
  // Builder mode fields
  metric: string;
  groupBy: string[];
  filters: FilterRow[];
  operations: AppliedOperation[];
  // Code mode field
  promql: string;
  // Common fields
  legendFormat: string;
  visible: boolean;
  collapsed: boolean;
  // Query options
  minInterval: MinInterval;
  queryType: QueryType;
}

// ==================== Axis Types ====================

export type YAxisUnit =
  | 'none'
  | 'short'
  | 'percent'
  | 'percentunit'
  | 'bytes'
  | 'decbytes'
  | 'bits'
  | 'decbits'
  | 'bytesRate'
  | 'Bps'
  | 'bps'
  | 'reqps'
  | 'ops'
  | 'rps'
  | 'wps'
  | 'iops'
  | 'duration'
  | 'durationS'
  | 'hertz'
  | 'currencyUSD'
  | 'currencyEUR'
  | 'currencyCNY';

export interface AxisConfig {
  showX: boolean;
  showY: boolean;
  yAxisLabel: string;
  yAxisUnit: YAxisUnit;
  yAxisMin: string; // '' = auto
  yAxisMax: string; // '' = auto
  yAxisDecimals: 'auto' | '0' | '1' | '2' | '3';
  yAxisScale: 'linear' | 'log2' | 'log10';
}

// ==================== Panel Configuration ====================

export interface LegendValues {
  min: boolean;
  max: boolean;
  avg: boolean;
  current: boolean;
  total: boolean;
}

export interface PanelConfig {
  title: string;
  description: string;
  queries: Query[];
  visualization: VisualizationType;
  // Legend options
  legendVisible: boolean;
  legendPosition: 'bottom' | 'right';
  legendMode: 'list' | 'table';
  legendValues: LegendValues;
  // Tooltip options
  tooltipMode: 'single' | 'all' | 'hidden';
  // Graph styles
  fillOpacity: number;
  lineWidth: number;
  pointSize: number;
  gradientFill: boolean;
  // Axis options
  axis: AxisConfig;
}

// ==================== Operation Category Info ====================

export interface OperationCategoryInfo {
  id: OperationCategory;
  name: string;
  icon: string;
}

// ==================== Batch Query Types ====================

export interface BatchQueryResult {
  id: string;
  response?: {
    series?: Array<{ labels: Record<string, string>; values: [number, number][] }>;
    result?: Array<{ labels: Record<string, string>; value: number }>;
  };
  error?: string;
}

export interface BatchQueryResults {
  results: BatchQueryResult[];
}
