/**
 * Dashboard Limits and Grid Constants
 *
 * Defines hard limits and grid configuration for dashboards.
 * These values are shared between built-in and custom dashboards.
 */

// ==================== Hard Limits ====================

/** Maximum number of panels per dashboard */
export const MAX_PANELS_PER_DASHBOARD = 100;

/** Maximum number of queries per panel */
export const MAX_QUERIES_PER_PANEL = 20;

/** Maximum dashboard JSON size in bytes (1MB) */
export const MAX_DASHBOARD_SIZE_BYTES = 1024 * 1024;

/** Maximum number of versions to keep per dashboard */
export const MAX_VERSIONS_TO_KEEP = 50;

/** Maximum number of rows per dashboard */
export const MAX_ROWS_PER_DASHBOARD = 50;

/** Maximum number of variables per dashboard */
export const MAX_VARIABLES_PER_DASHBOARD = 30;

/** Maximum number of annotations per dashboard */
export const MAX_ANNOTATIONS_PER_DASHBOARD = 20;

/** Maximum number of links per dashboard */
export const MAX_LINKS_PER_DASHBOARD = 20;

/** Maximum number of alert rules per dashboard */
export const MAX_ALERTS_PER_DASHBOARD = 50;

// ==================== Grid Constants (Grafana-compatible) ====================

/** Total number of grid columns (Grafana standard) */
export const GRID_COLUMNS = 24;

/** Grid row height in pixels (Grafana standard: 30px) */
export const GRID_ROW_HEIGHT = 30;

/** Grid margin between panels [horizontal, vertical] - for built-in dashboards */
export const GRID_MARGIN: [number, number] = [2, 1];

/** Grid margin between panels [horizontal, vertical] - for custom dashboards */
export const GRID_MARGIN_CUSTOM: [number, number] = [2, 2];

/** Grid container padding [horizontal, vertical] */
export const GRID_CONTAINER_PADDING: [number, number] = [0, 0];

/**
 * Responsive breakpoints (Grafana-compatible)
 */
export const GRID_BREAKPOINTS = {
  lg: 1200,
  md: 996,
  sm: 768,
  xs: 480,
  xxs: 0,
} as const;

/**
 * Columns per breakpoint (Grafana-compatible)
 */
export const GRID_COLS = {
  lg: 24,
  md: 24,
  sm: 12,
  xs: 6,
  xxs: 2,
} as const;

/** Minimum panel width in columns */
export const MIN_PANEL_WIDTH = 2;

/** Maximum panel width in columns */
export const MAX_PANEL_WIDTH = 24;

/** Minimum panel height in rows */
export const MIN_PANEL_HEIGHT = 2;

/** Maximum panel height in rows */
export const MAX_PANEL_HEIGHT = 100;

/** Default panel width (half of 24-column grid) */
export const DEFAULT_PANEL_WIDTH = 12;

/** Default panel height (8 rows = 240px) */
export const DEFAULT_PANEL_HEIGHT = 8;
