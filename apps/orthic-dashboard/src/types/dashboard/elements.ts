/**
 * Dashboard Elements Types
 *
 * Unified element system for Grafana-style dashboards.
 * Elements are the building blocks that make up a dashboard:
 * - RowElement: Collapsible group for organizing panels
 * - PanelElement: Wrapper for a dashboard panel
 */

import type { Panel } from './core';

// ==================== Row Element ====================

/**
 * Row element - a collapsible group for organizing panels
 *
 * Grafana-style: When collapsed, panels are stored inside the row's `panels` array.
 * This ensures panels move with their parent row when dragged.
 */
export interface RowElement {
  type: 'row';
  id: string;
  title: string;
  collapsed: boolean;
  /** Panels stored inside this row when collapsed (Grafana approach) */
  panels?: PanelElement[];
  /** Grid position (Grafana-style: rows also have gridPos for proper placement) */
  gridPos: {
    x: number;
    y: number;
    w: number;
    h: number;
  };
}

// ==================== Panel Element ====================

/**
 * Panel element - wrapper for a dashboard panel
 */
export interface PanelElement {
  type: 'panel';
  id: string;
  data: Panel;
}

// ==================== Unified Element ====================

/**
 * Unified dashboard element (row or panel)
 */
export type DashboardElement = RowElement | PanelElement;

// ==================== Factories ====================

/**
 * Create a new row element
 * @param title - Row title
 * @param y - Y position in grid (default 0, caller should calculate proper position)
 */
export function createRowElement(title: string, y: number = 0): RowElement {
  return {
    type: 'row',
    id: `rw_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
    title,
    collapsed: false,
    panels: [],
    gridPos: { x: 0, y, w: 24, h: 1 },
  };
}

/**
 * Create a panel element from a panel
 */
export function createPanelElement(panel: Panel): PanelElement {
  return {
    type: 'panel',
    id: panel.id,
    data: panel,
  };
}

// ==================== Type Guards ====================

/**
 * Check if element is a row
 */
export function isRowElement(element: DashboardElement): element is RowElement {
  return element.type === 'row';
}

/**
 * Check if element is a panel
 */
export function isPanelElement(element: DashboardElement): element is PanelElement {
  return element.type === 'panel';
}

// ==================== Helpers ====================

/**
 * Get all panels from elements array (flattened, including from collapsed rows)
 */
export function getAllPanelsFromElements(elements: DashboardElement[]): Panel[] {
  const panels: Panel[] = [];

  for (const element of elements) {
    if (element.type === 'panel') {
      panels.push(element.data);
    } else if (element.type === 'row' && element.panels) {
      // Also get panels stored in collapsed rows
      for (const panelElement of element.panels) {
        panels.push(panelElement.data);
      }
    }
  }

  return panels;
}

/**
 * Get visible panels from elements array (excludes panels in collapsed rows)
 */
export function getVisiblePanelsFromElements(elements: DashboardElement[]): Panel[] {
  const panels: Panel[] = [];

  for (const element of elements) {
    if (element.type === 'panel') {
      panels.push(element.data);
    }
    // Skip panels in collapsed rows - they are not visible
  }

  return panels;
}

/**
 * Find element by ID
 */
export function findElementById(
  elements: DashboardElement[],
  id: string
): DashboardElement | undefined {
  for (const element of elements) {
    if (element.id === id) {
      return element;
    }
    // Also check inside collapsed rows
    if (element.type === 'row' && element.panels) {
      const found = element.panels.find((p) => p.id === id);
      if (found) return found;
    }
  }
  return undefined;
}

/**
 * Calculate next available Y position for new element
 */
export function getNextYPosition(elements: DashboardElement[]): number {
  let maxY = 0;

  for (const element of elements) {
    if (element.type === 'row') {
      const bottom = element.gridPos.y + element.gridPos.h;
      if (bottom > maxY) maxY = bottom;
    } else if (element.type === 'panel') {
      const bottom = element.data.gridPos.y + element.data.gridPos.h;
      if (bottom > maxY) maxY = bottom;
    }
  }

  return maxY;
}
