/**
 * Project Types
 *
 * Types for organizing custom dashboards into projects.
 * Projects are top-level folders that contain dashboards.
 */

import type { Dashboard } from './core';
import type { DashboardElement } from './elements';

// ==================== Project ====================

/**
 * Project folder for organizing custom dashboards
 * Single-level hierarchy: Project -> Dashboards (no nested folders)
 */
export interface Project {
  /** Unique project ID */
  id: string;
  /** Project name */
  name: string;
  /** Project description */
  description?: string;
  /** Created timestamp */
  createdAt: string;
  /** Updated timestamp */
  updatedAt: string;
}

/**
 * Create a new project
 */
export function createProject(name: string, description?: string): Project {
  const id = `dp_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`;
  const now = new Date().toISOString();

  return {
    id,
    name,
    description,
    createdAt: now,
    updatedAt: now,
  };
}

// ==================== Project Dashboard ====================

/**
 * Dashboard with project association (Grafana-style structure)
 */
export interface ProjectDashboard extends Dashboard {
  /** Project ID this dashboard belongs to */
  projectId: string;
  /** Unified elements array (rows and panels mixed) */
  elements: DashboardElement[];
}

/**
 * Create a dashboard within a project
 */
export function createProjectDashboard(projectId: string, title: string): ProjectDashboard {
  const id = `db_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`;
  const now = new Date().toISOString();

  return {
    id,
    projectId,
    title,
    time: {
      preset: '1h',
      refreshInterval: 30,
    },
    panels: [],
    elements: [],
    version: 1,
    createdAt: now,
    updatedAt: now,
  };
}

// ==================== Utility Types ====================

/**
 * Dashboard list item for sidebar/navigation
 */
export interface DashboardListItem {
  id: string;
  title: string;
  projectId?: string;
  projectName?: string;
  isBuiltIn: boolean;
  builtInType?: string;
  updatedAt?: string;
}

/**
 * Dashboard navigation state
 */
export interface DashboardNavState {
  /** Currently selected project ID (null for built-in) */
  selectedProjectId: string | null;
  /** Currently selected dashboard ID */
  selectedDashboardId: string | null;
  /** Whether showing built-in or custom dashboards */
  viewMode: 'builtin' | 'custom';
}
