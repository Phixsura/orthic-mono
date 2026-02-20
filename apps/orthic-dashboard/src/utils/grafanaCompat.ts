/**
 * Grafana Compatibility Utils
 *
 * Converts between Orthic dashboard format and Grafana dashboard JSON format.
 * Supports bidirectional import/export for interoperability.
 */

import type {
  GrafanaDashboard,
  GrafanaPanel,
  GrafanaTarget,
  GrafanaFieldConfig,
  GrafanaVariable,
  GrafanaAnnotation,
  ProjectDashboard,
  DashboardElement,
  RowElement,
  PanelElement,
} from '@/types/dashboard';
import type {
  Panel,
  PanelType,
  PanelQuery,
  TimeSeriesOptions,
  PieOptions,
  GaugeOptions,
  StatOptions,
  TextOptions,
  DashboardVariable,
  TimeRangePreset,
  Annotation,
  DatasourceRef,
} from '@/types/dashboard';

// ==================== Type Mappings ====================

/**
 * Map Orthic panel type to Grafana panel type
 */
const ORTHIC_TO_GRAFANA_TYPE: Record<PanelType, string> = {
  timeseries: 'timeseries',
  stat: 'stat',
  gauge: 'gauge',
  pie: 'piechart',
  text: 'text',
  table: 'table',
};

/**
 * Map Grafana panel type to Orthic panel type
 */
const GRAFANA_TO_ORTHIC_TYPE: Record<string, PanelType> = {
  timeseries: 'timeseries',
  graph: 'timeseries', // Legacy Grafana type
  stat: 'stat',
  singlestat: 'stat', // Legacy
  gauge: 'gauge',
  piechart: 'pie',
  pie: 'pie',
  text: 'text',
  table: 'timeseries', // Fallback
  bargauge: 'gauge',
};

/**
 * Parse Grafana refresh interval to seconds
 */
export function parseRefreshInterval(refresh?: string): number {
  if (!refresh || refresh === '') return 0;

  const match = refresh.match(/^(\d+)([smhd])$/);
  if (!match) return 0;

  const [, value, unit] = match;
  const num = parseInt(value, 10);

  switch (unit) {
    case 's':
      return num;
    case 'm':
      return num * 60;
    case 'h':
      return num * 3600;
    case 'd':
      return num * 86400;
    default:
      return 0;
  }
}

/**
 * Format seconds to Grafana refresh interval
 */
export function formatRefreshInterval(seconds: number): string {
  if (seconds <= 0) return '';
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)}h`;
  return `${Math.floor(seconds / 86400)}d`;
}

/**
 * Parse Grafana time range to preset
 */
export function parseTimeRangePreset(from: string, to: string): TimeRangePreset {
  if (to !== 'now') return 'custom';

  const presetMap: Record<string, TimeRangePreset> = {
    'now-15m': '15m',
    'now-30m': '30m',
    'now-1h': '1h',
    'now-3h': '3h',
    'now-6h': '6h',
    'now-12h': '12h',
    'now-24h': '24h',
    'now-2d': '2d',
    'now-7d': '7d',
    'now-30d': '30d',
  };

  return presetMap[from] ?? 'custom';
}

/**
 * Convert preset to Grafana time range
 */
export function presetToGrafanaTime(preset: TimeRangePreset): { from: string; to: string } {
  if (preset === 'custom') {
    return { from: 'now-1h', to: 'now' };
  }
  return { from: `now-${preset}`, to: 'now' };
}

// ==================== Export to Grafana ====================

/**
 * Convert Orthic dashboard to Grafana JSON format
 *
 * Grafana-style: Collapsed rows store their panels in row.panels array.
 * Our data model now matches Grafana: when row is collapsed, panels are stored in row.panels.
 */
export function exportToGrafana(dashboard: ProjectDashboard): GrafanaDashboard {
  const panels: GrafanaPanel[] = [];
  let nextId = 1;
  let currentY = 0;

  const elements = dashboard.elements || [];

  // Build Grafana panels structure
  for (const element of elements) {
    if (element.type === 'row') {
      const isCollapsed = element.collapsed;

      // Grafana-style: Get panels from row.panels if collapsed
      const rowPanels: GrafanaPanel[] = [];
      if (isCollapsed && element.panels && element.panels.length > 0) {
        // Panels are stored in row.panels (Grafana-style)
        for (const panelEl of element.panels) {
          rowPanels.push(convertPanelToGrafana(panelEl.data, nextId++));
        }
      }

      panels.push({
        id: nextId++,
        title: element.title,
        type: 'row',
        collapsed: isCollapsed,
        gridPos: element.gridPos ?? { x: 0, y: currentY, w: 24, h: 1 },
        panels: isCollapsed ? rowPanels : undefined,
      });
      currentY = (element.gridPos?.y ?? currentY) + 1;
    } else if (element.type === 'panel') {
      // Regular panel (not in collapsed row - those are in row.panels)
      panels.push(convertPanelToGrafana(element.data, nextId++));
      currentY = Math.max(currentY, element.data.gridPos.y + element.data.gridPos.h);
    }
  }

  return {
    uid: dashboard.id,
    title: dashboard.title,
    description: dashboard.description,
    tags: dashboard.tags ?? [],
    timezone: 'browser',
    schemaVersion: 39,
    version: dashboard.version,
    refresh: formatRefreshInterval(dashboard.time.refreshInterval),
    time: dashboard.time.preset === 'custom'
      ? {
          from: dashboard.time.from ?? 'now-1h',
          to: dashboard.time.to ?? 'now',
        }
      : presetToGrafanaTime(dashboard.time.preset),
    panels,
    templating: dashboard.variables
      ? { list: dashboard.variables.map(convertVariableToGrafana) }
      : { list: [] },
    annotations: dashboard.annotations
      ? { list: dashboard.annotations.map(convertAnnotationToGrafana) }
      : { list: [] },
    editable: true,
    graphTooltip: 1, // Shared crosshair
  };
}

/**
 * Convert Orthic panel to Grafana panel format
 *
 * Note: Both Orthic and Grafana use 24-column grid, so coordinates are 1:1
 */
function convertPanelToGrafana(panel: Panel, fallbackId: number): GrafanaPanel {
  const grafanaPanel: GrafanaPanel = {
    // Use preserved grafanaId if available, otherwise use fallback
    id: panel.grafanaId ?? fallbackId,
    title: panel.title,
    description: panel.description,
    type: ORTHIC_TO_GRAFANA_TYPE[panel.type] ?? 'timeseries',
    gridPos: {
      x: panel.gridPos.x,  // Both use 24-column grid
      y: panel.gridPos.y,
      w: panel.gridPos.w,
      h: panel.gridPos.h,
    },
    targets: panel.queries?.map((q, i) => convertQueryToGrafana(q, i)) ?? [],
    fieldConfig: createFieldConfig(panel),
    options: createPanelOptions(panel),
    // Datasource reference
    datasource: panel.datasource ? {
      type: panel.datasource.type,
      uid: panel.datasource.uid,
    } : undefined,
    // Panel repeat settings
    repeat: panel.repeat,
    repeatDirection: panel.repeatDirection,
    maxPerRow: panel.maxPerRow,
  };

  return grafanaPanel;
}

/**
 * Convert Orthic query to Grafana target
 */
function convertQueryToGrafana(query: PanelQuery, index: number): GrafanaTarget {
  const refId = String.fromCharCode(65 + index); // A, B, C, ...

  // Build PromQL expression
  let expr = query.metric;
  if (query.filters && Object.keys(query.filters).length > 0) {
    const filterParts = Object.entries(query.filters).map(([k, v]) => {
      if (Array.isArray(v)) {
        return `${k}=~"${v.join('|')}"`;
      }
      return `${k}="${v}"`;
    });
    expr = `${query.metric}{${filterParts.join(',')}}`;
  }

  // Apply aggregation
  if (query.aggregation === 'rate') {
    expr = `rate(${expr}[5m])`;
  } else if (query.aggregation === 'sum') {
    expr = `sum(${expr})`;
  } else if (query.aggregation === 'avg') {
    expr = `avg(${expr})`;
  }

  // Apply group by
  if (query.groupBy && query.groupBy.length > 0) {
    expr = `sum by (${query.groupBy.join(',')}) (${expr})`;
  }

  return {
    refId,
    expr,
    legendFormat: query.legend ?? '',
    range: true,
    instant: false,
    format: 'time_series',
    editorMode: 'code',
    // Include datasource if present
    datasource: query.datasource ? {
      type: query.datasource.type,
      uid: query.datasource.uid,
    } : undefined,
  };
}

/**
 * Convert Orthic variable to Grafana variable
 * Supports all 7 variable types
 */
function convertVariableToGrafana(variable: DashboardVariable): GrafanaVariable {
  const base: GrafanaVariable = {
    name: variable.name,
    label: variable.label,
    type: variable.type,
    multi: variable.multi,
    includeAll: variable.includeAll,
    hide: variable.hide,
    current: variable.current ? {
      selected: variable.current.selected,
      text: variable.current.text,
      value: variable.current.value,
    } : undefined,
    sort: variable.sort,
  };

  switch (variable.type) {
    case 'query':
      return {
        ...base,
        query: variable.query,
        datasource: variable.datasource ? {
          type: variable.datasource.type,
          uid: variable.datasource.uid,
        } : undefined,
        regex: variable.regex,
        refresh: variable.refresh,
        definition: variable.definition,
      };

    case 'custom':
    case 'interval':
      return {
        ...base,
        options: variable.options?.map((opt) => ({
          selected: opt.selected,
          text: opt.text,
          value: opt.value,
        })),
      };

    case 'constant':
      return {
        ...base,
        // For constant, store value in query field (Grafana convention)
        query: variable.value ?? '',
      };

    case 'datasource':
      return {
        ...base,
        // datasource variable type uses query for the datasource type filter
        query: variable.query,
        regex: variable.regex,
      };

    case 'textbox':
      return {
        ...base,
        // textbox uses query for default value
        query: variable.value ?? '',
      };

    case 'adhoc':
      return {
        ...base,
        datasource: variable.datasource ? {
          type: variable.datasource.type,
          uid: variable.datasource.uid,
        } : undefined,
        // Note: adhoc filters are stored separately in Grafana
      };

    default:
      // Fallback for legacy types
      if ((variable as { type: string }).type === 'label_values') {
        // Legacy label_values -> query
        const legacyVar = variable as DashboardVariable & { labelName?: string; metric?: string };
        return {
          ...base,
          type: 'query',
          query: legacyVar.metric
            ? `label_values(${legacyVar.metric}, ${legacyVar.labelName})`
            : `label_values(${legacyVar.labelName})`,
          refresh: 1,
        };
      }
      return base;
  }
}

/**
 * Convert Orthic annotation to Grafana annotation
 */
function convertAnnotationToGrafana(annotation: Annotation): GrafanaAnnotation {
  return {
    name: annotation.name,
    enable: annotation.enable,
    hide: annotation.hide,
    iconColor: annotation.iconColor,
    datasource: annotation.datasource ? {
      type: annotation.datasource.type,
      uid: annotation.datasource.uid,
    } : undefined,
    expr: annotation.expr,
    builtIn: annotation.builtIn,
  };
}

/**
 * Create Grafana field config from Orthic panel
 */
function createFieldConfig(panel: Panel): GrafanaFieldConfig {
  const config: GrafanaFieldConfig = {
    defaults: {
      color: { mode: 'palette-classic' },
    },
    overrides: [],
  };

  if (panel.options.type === 'timeseries') {
    const opts = panel.options.options as TimeSeriesOptions;
    config.defaults.custom = {
      lineWidth: opts.lineWidth,
      fillOpacity: opts.fill * 100,
      pointSize: opts.pointSize,
      stacking: opts.stacked ? { mode: 'normal' } : { mode: 'none' },
      drawStyle: opts.style === 'bars' ? 'bars' : 'line',
      lineInterpolation: 'linear',
    };
    if (opts.yAxisUnit) {
      config.defaults.unit = opts.yAxisUnit;
    }
  } else if (panel.options.type === 'gauge') {
    const opts = panel.options.options as GaugeOptions;
    config.defaults.min = opts.min;
    config.defaults.max = opts.max;
    config.defaults.unit = opts.unit;
    config.defaults.thresholds = {
      mode: 'absolute',
      steps: opts.thresholds.map((t) => ({ value: t.value, color: t.color })),
    };
  } else if (panel.options.type === 'stat') {
    const opts = panel.options.options as StatOptions;
    config.defaults.unit = opts.unit;
    config.defaults.decimals = opts.decimals;
    if (opts.thresholds) {
      config.defaults.thresholds = {
        mode: 'absolute',
        steps: opts.thresholds.map((t) => ({ value: t.value, color: t.color })),
      };
    }
  }

  return config;
}

/**
 * Create Grafana panel options from Orthic panel
 */
function createPanelOptions(panel: Panel): Record<string, unknown> {
  if (panel.options.type === 'timeseries') {
    const opts = panel.options.options as TimeSeriesOptions;
    return {
      legend: {
        displayMode: opts.showLegend ? 'list' : 'hidden',
        placement: 'bottom',
        showLegend: opts.showLegend,
      },
      tooltip: {
        mode: 'multi',
        sort: 'desc',
      },
    };
  }

  if (panel.options.type === 'pie') {
    const opts = panel.options.options as PieOptions;
    return {
      legend: {
        displayMode: opts.showLegend ? 'list' : 'hidden',
        placement: 'right',
        showLegend: opts.showLegend,
      },
      pieType: opts.donut ? 'donut' : 'pie',
      displayLabels: opts.showLabels ? ['name', 'value'] : [],
    };
  }

  if (panel.options.type === 'stat') {
    const opts = panel.options.options as StatOptions;
    return {
      colorMode: opts.colorMode,
      graphMode: opts.graphMode,
      textMode: opts.textMode,
      reduceOptions: {
        values: false,
        calcs: ['lastNotNull'],
        fields: '',
      },
    };
  }

  if (panel.options.type === 'gauge') {
    return {
      showThresholdLabels: false,
      showThresholdMarkers: true,
    };
  }

  if (panel.options.type === 'text') {
    const opts = panel.options.options as TextOptions;
    return {
      mode: opts.mode,
      content: opts.content,
    };
  }

  return {};
}

// ==================== Import from Grafana ====================

// Unique ID generator to avoid collisions during import
let importIdCounter = 0;
function generateUniqueId(prefix: string): string {
  importIdCounter++;
  return `${prefix}_${Date.now().toString(36)}${importIdCounter.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

/**
 * Convert Grafana dashboard JSON to Orthic format
 */
export function importFromGrafana(
  json: GrafanaDashboard,
  projectId: string
): ProjectDashboard {
  const now = new Date().toISOString();
  const elements: DashboardElement[] = [];

  // Reset counter for each import to keep IDs shorter
  importIdCounter = 0;

  let panelIndex = 0;
  for (const grafanaPanel of json.panels) {
    if (grafanaPanel.type === 'row') {
      // Handle row panel - Grafana-style: store collapsed panels in row.panels
      const isCollapsed = grafanaPanel.collapsed ?? false;
      const nestedPanels: PanelElement[] = [];

      // If collapsed, convert nested panels and store in row.panels (Grafana-style)
      if (isCollapsed && grafanaPanel.panels) {
        for (const nestedPanel of grafanaPanel.panels) {
          const orthicPanel = convertGrafanaToPanel(nestedPanel, panelIndex++);
          const panelElement: PanelElement = {
            type: 'panel',
            id: orthicPanel.id,
            data: orthicPanel,
          };
          nestedPanels.push(panelElement);
        }
      }

      const rowElement: RowElement = {
        type: 'row',
        // Use unique ID format to avoid collisions
        id: generateUniqueId('rw'),
        title: grafanaPanel.title ?? 'Row',
        collapsed: isCollapsed,
        panels: nestedPanels, // Grafana-style: panels stored in row when collapsed
        // Grafana-style: rows have gridPos for proper placement
        gridPos: {
          x: grafanaPanel.gridPos.x,
          y: grafanaPanel.gridPos.y,
          w: grafanaPanel.gridPos.w,
          h: grafanaPanel.gridPos.h,
        },
      };
      elements.push(rowElement);
    } else {
      // Regular panel
      const orthicPanel = convertGrafanaToPanel(grafanaPanel, panelIndex++);
      const panelElement: PanelElement = {
        type: 'panel',
        id: orthicPanel.id,
        data: orthicPanel,
      };
      elements.push(panelElement);
    }
  }

  const preset = parseTimeRangePreset(json.time.from, json.time.to);

  return {
    id: generateUniqueId('dashboard'),
    projectId,
    title: json.title,
    description: json.description,
    tags: json.tags,
    time: {
      preset,
      from: preset === 'custom' ? json.time.from : undefined,
      to: preset === 'custom' ? json.time.to : undefined,
      refreshInterval: parseRefreshInterval(json.refresh),
    },
    variables: json.templating?.list.map(convertGrafanaToVariable),
    annotations: json.annotations?.list.map(convertGrafanaToAnnotation),
    panels: [], // Empty array (elements is source of truth)
    elements,
    version: 1,
    createdAt: now,
    updatedAt: now,
  };
}

/**
 * Convert Grafana panel to Orthic panel
 *
 * Note: Both Orthic and Grafana use 24-column grid, so coordinates are 1:1
 */
function convertGrafanaToPanel(grafanaPanel: GrafanaPanel, _index: number): Panel {
  const type = GRAFANA_TO_ORTHIC_TYPE[grafanaPanel.type] ?? 'timeseries';
  const id = generateUniqueId('pn');

  // Both use 24-column grid - direct mapping
  const gridPos = {
    x: grafanaPanel.gridPos.x,
    y: grafanaPanel.gridPos.y,
    w: Math.max(1, grafanaPanel.gridPos.w),
    h: Math.max(1, grafanaPanel.gridPos.h),
  };

  // Convert queries
  const queries: PanelQuery[] =
    grafanaPanel.targets?.map((target, i) => convertGrafanaToQuery(target, i)) ?? [];

  // Convert datasource reference
  const datasource: DatasourceRef | undefined = grafanaPanel.datasource
    ? { type: grafanaPanel.datasource.type, uid: grafanaPanel.datasource.uid }
    : undefined;

  return {
    id,
    // Preserve Grafana's numeric ID for round-trip compatibility
    grafanaId: grafanaPanel.id,
    title: grafanaPanel.title,
    description: grafanaPanel.description,
    type,
    gridPos,
    queries: type !== 'text' ? queries : undefined,
    options: createOrthicOptions(type, grafanaPanel),
    // Datasource reference
    datasource,
    // Panel repeat settings
    repeat: grafanaPanel.repeat,
    repeatDirection: grafanaPanel.repeatDirection,
    maxPerRow: grafanaPanel.maxPerRow,
  };
}

/**
 * Convert Grafana target to Orthic query
 */
function convertGrafanaToQuery(target: GrafanaTarget, _index: number): PanelQuery {
  // Extract metric name from expression
  const expr = target.expr ?? target.expression ?? '';
  const metricMatch = expr.match(/([a-zA-Z_:][a-zA-Z0-9_:]*)/);
  const metric = metricMatch ? metricMatch[1] : 'unknown_metric';

  // Determine aggregation from expression (default to 'sum' as the base aggregation)
  type LocalAggregation = 'rate' | 'sum' | 'avg' | 'min' | 'max' | 'count' | 'increase';
  let aggregation: LocalAggregation = 'sum';
  if (expr.includes('rate(')) aggregation = 'rate';
  else if (expr.includes('increase(')) aggregation = 'increase';
  else if (expr.includes('avg(')) aggregation = 'avg';
  else if (expr.includes('min(')) aggregation = 'min';
  else if (expr.includes('max(')) aggregation = 'max';
  else if (expr.includes('count(')) aggregation = 'count';

  // Convert datasource reference
  const datasource: DatasourceRef | undefined = target.datasource
    ? { type: target.datasource.type, uid: target.datasource.uid }
    : undefined;

  return {
    id: generateUniqueId('query'),
    metric,
    aggregation,
    legend: target.legendFormat,
    datasource,
  };
}

/**
 * Convert Grafana variable to Orthic variable
 * Supports all 7 variable types
 */
function convertGrafanaToVariable(variable: GrafanaVariable): DashboardVariable {
  const base: DashboardVariable = {
    name: variable.name,
    label: variable.label ?? variable.name,
    type: variable.type,
    current: variable.current ? {
      text: variable.current.text,
      value: variable.current.value,
      selected: variable.current.selected,
    } : { text: '', value: '' },
    multi: variable.multi ?? false,
    includeAll: variable.includeAll ?? false,
    hide: variable.hide,
    sort: variable.sort,
  };

  switch (variable.type) {
    case 'query':
      return {
        ...base,
        query: variable.query,
        datasource: variable.datasource ? {
          type: variable.datasource.type,
          uid: variable.datasource.uid,
        } : undefined,
        regex: variable.regex,
        refresh: variable.refresh as 0 | 1 | 2 | undefined,
        definition: variable.definition,
      };

    case 'custom':
    case 'interval':
      return {
        ...base,
        options: variable.options?.map((opt) => ({
          text: opt.text,
          value: opt.value,
          selected: opt.selected,
        })),
      };

    case 'constant':
      return {
        ...base,
        // Grafana stores constant value in query field
        value: typeof variable.query === 'string' ? variable.query : '',
      };

    case 'datasource':
      return {
        ...base,
        query: variable.query,
        regex: variable.regex,
      };

    case 'textbox':
      return {
        ...base,
        // Grafana stores default value in query field
        value: typeof variable.query === 'string' ? variable.query : '',
      };

    case 'adhoc':
      return {
        ...base,
        datasource: variable.datasource ? {
          type: variable.datasource.type,
          uid: variable.datasource.uid,
        } : undefined,
        // Note: adhoc filters would need to be parsed from Grafana's format
      };

    default:
      return base;
  }
}

/**
 * Convert Grafana annotation to Orthic annotation
 */
function convertGrafanaToAnnotation(annotation: GrafanaAnnotation): Annotation {
  return {
    id: generateUniqueId('annotation'),
    name: annotation.name,
    enable: annotation.enable,
    hide: annotation.hide,
    iconColor: annotation.iconColor,
    datasource: annotation.datasource ? {
      type: annotation.datasource.type,
      uid: annotation.datasource.uid,
    } : undefined,
    expr: annotation.expr,
    builtIn: annotation.builtIn,
  };
}

/**
 * Create Orthic panel options from Grafana panel
 */
function createOrthicOptions(
  type: PanelType,
  grafanaPanel: GrafanaPanel
): Panel['options'] {
  const fieldConfig = grafanaPanel.fieldConfig;
  const options = grafanaPanel.options as Record<string, unknown> | undefined;

  switch (type) {
    case 'timeseries': {
      const custom = fieldConfig?.defaults?.custom as Record<string, unknown> | undefined;
      return {
        type: 'timeseries',
        options: {
          style:
            custom?.drawStyle === 'bars'
              ? 'bars'
              : custom?.fillOpacity && (custom.fillOpacity as number) > 50
                ? 'area'
                : 'line',
          showLegend: (options?.legend as Record<string, unknown>)?.showLegend !== false,
          stacked: (custom?.stacking as Record<string, unknown>)?.mode === 'normal',
          fill: ((custom?.fillOpacity as number) ?? 10) / 100,
          lineWidth: (custom?.lineWidth as number) ?? 2,
          pointSize: (custom?.pointSize as number) ?? 0,
          yAxisUnit: fieldConfig?.defaults?.unit,
        } as TimeSeriesOptions,
      };
    }
    case 'stat': {
      return {
        type: 'stat',
        options: {
          colorMode: (options?.colorMode as StatOptions['colorMode']) ?? 'value',
          graphMode: (options?.graphMode as StatOptions['graphMode']) ?? 'area',
          textMode: (options?.textMode as StatOptions['textMode']) ?? 'auto',
          unit: fieldConfig?.defaults?.unit,
          decimals: fieldConfig?.defaults?.decimals,
          thresholds: fieldConfig?.defaults?.thresholds?.steps.map((s) => ({
            value: s.value ?? 0,
            color: s.color,
          })),
        } as StatOptions,
      };
    }
    case 'gauge': {
      return {
        type: 'gauge',
        options: {
          min: fieldConfig?.defaults?.min ?? 0,
          max: fieldConfig?.defaults?.max ?? 100,
          unit: fieldConfig?.defaults?.unit,
          thresholds: fieldConfig?.defaults?.thresholds?.steps.map((s) => ({
            value: s.value ?? 0,
            color: s.color,
          })) ?? [
            { value: 0, color: '#00ff00' },
            { value: 70, color: '#ffff00' },
            { value: 90, color: '#ff0000' },
          ],
        } as GaugeOptions,
      };
    }
    case 'pie': {
      return {
        type: 'pie',
        options: {
          showLegend: (options?.legend as Record<string, unknown>)?.showLegend !== false,
          showLabels: Array.isArray(options?.displayLabels) && (options.displayLabels as string[]).length > 0,
          donut: options?.pieType === 'donut',
        } as PieOptions,
      };
    }
    case 'text': {
      return {
        type: 'text',
        options: {
          content: (options?.content as string) ?? '',
          mode: (options?.mode as TextOptions['mode']) ?? 'markdown',
        } as TextOptions,
      };
    }
    case 'table': {
      return {
        type: 'table',
        options: {},
      };
    }
    default: {
      return {
        type: 'timeseries',
        options: {
          style: 'line',
          showLegend: true,
          stacked: false,
          fill: 0.1,
          lineWidth: 2,
          pointSize: 0,
        } as TimeSeriesOptions,
      };
    }
  }
}

// ==================== Validation ====================

/**
 * Validate Grafana dashboard JSON and return detailed error
 */
export function validateGrafanaDashboardDetailed(json: unknown): { valid: boolean; error?: string } {
  if (!json || typeof json !== 'object') {
    return { valid: false, error: 'JSON must be an object' };
  }

  const dashboard = json as Record<string, unknown>;

  // Required fields
  if (typeof dashboard.title !== 'string') {
    return { valid: false, error: 'Missing or invalid "title" field (must be a string)' };
  }
  if (!Array.isArray(dashboard.panels)) {
    return { valid: false, error: 'Missing or invalid "panels" field (must be an array)' };
  }
  if (typeof dashboard.schemaVersion !== 'number') {
    return { valid: false, error: 'Missing or invalid "schemaVersion" field (must be a number)' };
  }

  // Validate time range
  if (!dashboard.time || typeof dashboard.time !== 'object') {
    return { valid: false, error: 'Missing or invalid "time" field (must be an object)' };
  }
  const time = dashboard.time as Record<string, unknown>;
  if (typeof time.from !== 'string' || typeof time.to !== 'string') {
    return { valid: false, error: 'Invalid "time" field: missing "from" or "to" (must be strings)' };
  }

  return { valid: true };
}

/**
 * Validate Grafana dashboard JSON (simple boolean version)
 */
export function validateGrafanaDashboard(json: unknown): json is GrafanaDashboard {
  return validateGrafanaDashboardDetailed(json).valid;
}
