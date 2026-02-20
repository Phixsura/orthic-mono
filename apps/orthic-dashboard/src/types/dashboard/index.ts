/**
 * Dashboard Types - Shared Module
 *
 * This module exports all dashboard-related types and utilities.
 * Used by both built-in and custom dashboards.
 *
 * @example
 * ```ts
 * import { Panel, PanelQuery, createPanel } from '@/types/dashboard';
 * import { RowElement, PanelElement } from '@/types/dashboard';
 * import { Project, ProjectDashboard } from '@/types/dashboard';
 * import { GRID_COLUMNS, GRID_ROW_HEIGHT } from '@/types/dashboard';
 * ```
 */

// Core types (Panel, Query, Dashboard, etc.)
export * from './core';

// Element types (Row, Panel elements)
export * from './elements';

// Project types
export * from './project';

// Grafana compatibility types
export * from './grafana';

// Grid constants and limits
export * from './limits';

// Built-in dashboard panel definitions
export * from './builtinPanels';
