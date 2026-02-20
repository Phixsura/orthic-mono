/**
 * Dashboard Limits and Validation
 *
 * Re-exports grid constants from shared module and provides validation utilities.
 */

// Re-export limits and constants
export * from './dashboard/limits';

// Validation types and functions

import type { Panel, PanelQuery, Dashboard, DashboardVariable, DashboardLink, AlertRule } from './dashboard/core';
import type { ProjectDashboard } from './dashboard/project';
import {
  GRID_COLUMNS,
  MIN_PANEL_WIDTH,
  MAX_PANEL_WIDTH,
  MIN_PANEL_HEIGHT,
  MAX_PANEL_HEIGHT,
  MAX_PANELS_PER_DASHBOARD,
  MAX_QUERIES_PER_PANEL,
  MAX_VARIABLES_PER_DASHBOARD,
  MAX_ANNOTATIONS_PER_DASHBOARD,
  MAX_ROWS_PER_DASHBOARD,
  MAX_LINKS_PER_DASHBOARD,
  MAX_ALERTS_PER_DASHBOARD,
  MAX_DASHBOARD_SIZE_BYTES,
} from './dashboard/limits';

// ==================== Validation Types ====================

export interface ValidationError {
  field: string;
  message: string;
  code: string;
}

export interface ValidationResult {
  valid: boolean;
  errors: ValidationError[];
}

// ==================== Validation Functions ====================

export function validateGridPos(
  gridPos: Panel['gridPos'],
  panelId: string
): ValidationError[] {
  const errors: ValidationError[] = [];

  if (gridPos.x < 0 || gridPos.x >= GRID_COLUMNS) {
    errors.push({
      field: `panels.${panelId}.gridPos.x`,
      message: `X position must be between 0 and ${GRID_COLUMNS - 1}, got ${gridPos.x}`,
      code: 'INVALID_GRID_X',
    });
  }

  if (gridPos.y < 0) {
    errors.push({
      field: `panels.${panelId}.gridPos.y`,
      message: `Y position must be >= 0, got ${gridPos.y}`,
      code: 'INVALID_GRID_Y',
    });
  }

  if (gridPos.w < MIN_PANEL_WIDTH || gridPos.w > MAX_PANEL_WIDTH) {
    errors.push({
      field: `panels.${panelId}.gridPos.w`,
      message: `Width must be between ${MIN_PANEL_WIDTH} and ${MAX_PANEL_WIDTH}, got ${gridPos.w}`,
      code: 'INVALID_GRID_WIDTH',
    });
  }

  if (gridPos.h < MIN_PANEL_HEIGHT || gridPos.h > MAX_PANEL_HEIGHT) {
    errors.push({
      field: `panels.${panelId}.gridPos.h`,
      message: `Height must be between ${MIN_PANEL_HEIGHT} and ${MAX_PANEL_HEIGHT}, got ${gridPos.h}`,
      code: 'INVALID_GRID_HEIGHT',
    });
  }

  if (gridPos.x + gridPos.w > GRID_COLUMNS) {
    errors.push({
      field: `panels.${panelId}.gridPos`,
      message: `Panel extends beyond grid (x=${gridPos.x} + w=${gridPos.w} > ${GRID_COLUMNS})`,
      code: 'PANEL_OVERFLOW',
    });
  }

  return errors;
}

export function checkPanelOverlaps(panels: Panel[]): ValidationError[] {
  const errors: ValidationError[] = [];

  for (let i = 0; i < panels.length; i++) {
    for (let j = i + 1; j < panels.length; j++) {
      const a = panels[i];
      const b = panels[j];

      const aLeft = a.gridPos.x;
      const aRight = a.gridPos.x + a.gridPos.w;
      const aTop = a.gridPos.y;
      const aBottom = a.gridPos.y + a.gridPos.h;

      const bLeft = b.gridPos.x;
      const bRight = b.gridPos.x + b.gridPos.w;
      const bTop = b.gridPos.y;
      const bBottom = b.gridPos.y + b.gridPos.h;

      const overlapsX = aLeft < bRight && aRight > bLeft;
      const overlapsY = aTop < bBottom && aBottom > bTop;

      if (overlapsX && overlapsY) {
        errors.push({
          field: `panels`,
          message: `Panels "${a.title}" (${a.id}) and "${b.title}" (${b.id}) overlap`,
          code: 'PANEL_OVERLAP',
        });
      }
    }
  }

  return errors;
}

export function validateQuery(
  query: PanelQuery,
  panelId: string,
  queryIndex: number
): ValidationError[] {
  const errors: ValidationError[] = [];

  const metricRegex = /^[a-zA-Z_:][a-zA-Z0-9_:]*$/;
  if (!metricRegex.test(query.metric)) {
    errors.push({
      field: `panels.${panelId}.queries[${queryIndex}].metric`,
      message: `Invalid metric name format: "${query.metric}"`,
      code: 'INVALID_METRIC_NAME',
    });
  }

  const validAggregations = ['rate', 'sum', 'avg', 'min', 'max', 'count', 'increase'];
  if (!validAggregations.includes(query.aggregation)) {
    errors.push({
      field: `panels.${panelId}.queries[${queryIndex}].aggregation`,
      message: `Invalid aggregation: "${query.aggregation}"`,
      code: 'INVALID_AGGREGATION',
    });
  }

  if (query.filters) {
    for (const [key, value] of Object.entries(query.filters)) {
      if (!key || (typeof value === 'string' && !value)) {
        errors.push({
          field: `panels.${panelId}.queries[${queryIndex}].filters`,
          message: `Empty filter key or value`,
          code: 'INVALID_FILTER',
        });
      }
    }
  }

  if (query.groupBy) {
    const labelRegex = /^[a-zA-Z_][a-zA-Z0-9_]*$/;
    for (const label of query.groupBy) {
      if (!labelRegex.test(label)) {
        errors.push({
          field: `panels.${panelId}.queries[${queryIndex}].groupBy`,
          message: `Invalid label name format: "${label}"`,
          code: 'INVALID_LABEL_NAME',
        });
      }
    }
  }

  return errors;
}

export function validatePanel(panel: Panel): ValidationError[] {
  const errors: ValidationError[] = [];

  errors.push(...validateGridPos(panel.gridPos, panel.id));

  if (panel.queries && panel.queries.length > MAX_QUERIES_PER_PANEL) {
    errors.push({
      field: `panels.${panel.id}.queries`,
      message: `Panel has ${panel.queries.length} queries, max is ${MAX_QUERIES_PER_PANEL}`,
      code: 'TOO_MANY_QUERIES',
    });
  }

  if (panel.queries) {
    panel.queries.forEach((query, index) => {
      errors.push(...validateQuery(query, panel.id, index));
    });
  }

  if (!panel.title || panel.title.trim().length === 0) {
    errors.push({
      field: `panels.${panel.id}.title`,
      message: 'Panel title is required',
      code: 'MISSING_TITLE',
    });
  }

  return errors;
}

export function validateVariable(
  variable: DashboardVariable,
  index: number
): ValidationError[] {
  const errors: ValidationError[] = [];

  const nameRegex = /^[a-zA-Z_][a-zA-Z0-9_]*$/;
  if (!nameRegex.test(variable.name)) {
    errors.push({
      field: `variables[${index}].name`,
      message: `Invalid variable name format: "${variable.name}"`,
      code: 'INVALID_VARIABLE_NAME',
    });
  }

  const validTypes = ['query', 'custom', 'constant', 'datasource', 'interval', 'textbox', 'adhoc'];
  if (!validTypes.includes(variable.type)) {
    errors.push({
      field: `variables[${index}].type`,
      message: `Invalid variable type: "${variable.type}"`,
      code: 'INVALID_VARIABLE_TYPE',
    });
  }

  return errors;
}

export function validateLink(
  link: DashboardLink,
  index: number
): ValidationError[] {
  const errors: ValidationError[] = [];

  if (!link.title || link.title.trim().length === 0) {
    errors.push({
      field: `links[${index}].title`,
      message: 'Link title is required',
      code: 'MISSING_LINK_TITLE',
    });
  }

  const validTypes = ['dashboards', 'link'];
  if (!validTypes.includes(link.type)) {
    errors.push({
      field: `links[${index}].type`,
      message: `Invalid link type: "${link.type}"`,
      code: 'INVALID_LINK_TYPE',
    });
  }

  if (link.type === 'link' && link.url) {
    try {
      new URL(link.url);
    } catch {
      if (!link.url.startsWith('/') && !link.url.startsWith('./')) {
        errors.push({
          field: `links[${index}].url`,
          message: `Invalid URL: "${link.url}"`,
          code: 'INVALID_URL',
        });
      }
    }
  }

  return errors;
}

export function validateAlert(
  alert: AlertRule,
  index: number,
  panelIds: Set<string>
): ValidationError[] {
  const errors: ValidationError[] = [];

  if (!alert.name || alert.name.trim().length === 0) {
    errors.push({
      field: `alerts[${index}].name`,
      message: 'Alert name is required',
      code: 'MISSING_ALERT_NAME',
    });
  }

  if (!panelIds.has(alert.panelId)) {
    errors.push({
      field: `alerts[${index}].panelId`,
      message: `Alert references non-existent panel: "${alert.panelId}"`,
      code: 'INVALID_PANEL_REFERENCE',
    });
  }

  if (alert.frequency) {
    const freqRegex = /^\d+[smhd]$/;
    if (!freqRegex.test(alert.frequency)) {
      errors.push({
        field: `alerts[${index}].frequency`,
        message: `Invalid frequency format: "${alert.frequency}" (expected like "1m", "5m", "1h")`,
        code: 'INVALID_FREQUENCY',
      });
    }
  }

  if (alert.for) {
    const forRegex = /^\d+[smhd]$/;
    if (!forRegex.test(alert.for)) {
      errors.push({
        field: `alerts[${index}].for`,
        message: `Invalid "for" duration format: "${alert.for}" (expected like "5m", "10m")`,
        code: 'INVALID_FOR_DURATION',
      });
    }
  }

  return errors;
}

export function validateDashboard(
  dashboard: Dashboard | ProjectDashboard
): ValidationResult {
  const errors: ValidationError[] = [];

  let panels: Panel[] = [];
  if ('elements' in dashboard && dashboard.elements) {
    panels = dashboard.elements
      .filter((el): el is { type: 'panel'; id: string; data: Panel } => el.type === 'panel')
      .map((el) => el.data);
  } else if (dashboard.panels) {
    panels = dashboard.panels;
  }

  if (panels.length > MAX_PANELS_PER_DASHBOARD) {
    errors.push({
      field: 'panels',
      message: `Dashboard has ${panels.length} panels, max is ${MAX_PANELS_PER_DASHBOARD}`,
      code: 'TOO_MANY_PANELS',
    });
  }

  for (const panel of panels) {
    errors.push(...validatePanel(panel));
  }

  errors.push(...checkPanelOverlaps(panels));

  if (dashboard.variables && dashboard.variables.length > MAX_VARIABLES_PER_DASHBOARD) {
    errors.push({
      field: 'variables',
      message: `Dashboard has ${dashboard.variables.length} variables, max is ${MAX_VARIABLES_PER_DASHBOARD}`,
      code: 'TOO_MANY_VARIABLES',
    });
  }

  if (dashboard.variables) {
    dashboard.variables.forEach((variable, index) => {
      errors.push(...validateVariable(variable, index));
    });
  }

  if (dashboard.annotations && dashboard.annotations.length > MAX_ANNOTATIONS_PER_DASHBOARD) {
    errors.push({
      field: 'annotations',
      message: `Dashboard has ${dashboard.annotations.length} annotations, max is ${MAX_ANNOTATIONS_PER_DASHBOARD}`,
      code: 'TOO_MANY_ANNOTATIONS',
    });
  }

  if ('elements' in dashboard && dashboard.elements) {
    const rowCount = dashboard.elements.filter((el) => el.type === 'row').length;
    if (rowCount > MAX_ROWS_PER_DASHBOARD) {
      errors.push({
        field: 'elements',
        message: `Dashboard has ${rowCount} rows, max is ${MAX_ROWS_PER_DASHBOARD}`,
        code: 'TOO_MANY_ROWS',
      });
    }
  }

  if (dashboard.links && dashboard.links.length > MAX_LINKS_PER_DASHBOARD) {
    errors.push({
      field: 'links',
      message: `Dashboard has ${dashboard.links.length} links, max is ${MAX_LINKS_PER_DASHBOARD}`,
      code: 'TOO_MANY_LINKS',
    });
  }

  if (dashboard.links) {
    dashboard.links.forEach((link, index) => {
      errors.push(...validateLink(link, index));
    });
  }

  if (dashboard.alerts && dashboard.alerts.length > MAX_ALERTS_PER_DASHBOARD) {
    errors.push({
      field: 'alerts',
      message: `Dashboard has ${dashboard.alerts.length} alerts, max is ${MAX_ALERTS_PER_DASHBOARD}`,
      code: 'TOO_MANY_ALERTS',
    });
  }

  if (dashboard.alerts) {
    const panelIds = new Set(panels.map((p) => p.id));
    dashboard.alerts.forEach((alert, index) => {
      errors.push(...validateAlert(alert, index, panelIds));
    });
  }

  const jsonSize = new TextEncoder().encode(JSON.stringify(dashboard)).length;
  if (jsonSize > MAX_DASHBOARD_SIZE_BYTES) {
    errors.push({
      field: 'dashboard',
      message: `Dashboard size (${(jsonSize / 1024).toFixed(1)}KB) exceeds max (${MAX_DASHBOARD_SIZE_BYTES / 1024}KB)`,
      code: 'DASHBOARD_TOO_LARGE',
    });
  }

  if (!dashboard.title || dashboard.title.trim().length === 0) {
    errors.push({
      field: 'title',
      message: 'Dashboard title is required',
      code: 'MISSING_TITLE',
    });
  }

  return {
    valid: errors.length === 0,
    errors,
  };
}

export function isValidDashboard(dashboard: Dashboard | ProjectDashboard): boolean {
  return validateDashboard(dashboard).valid;
}
